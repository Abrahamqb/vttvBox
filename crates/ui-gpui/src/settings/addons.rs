//! Los addons en Configuración, Fuentes (HU-28, HU-76): los instalados y, en un panel aparte,
//! instalar por dirección o desde un archivo. Sin lógica de negocio: la validación, el aviso y
//! el guardado viven en `application`.

use crate::input::{self, Spot};
use crate::screens::library::{ActiveLibrary, DiscardSilent, TestCount, TestSources};
use crate::settings::{checkbox, label, rows, switch};
use crate::theme;
use crate::widgets::button::{button, confirm_button, icon_button};
use crate::widgets::collection_name::{actions, card, scrim};
use crate::widgets::icon;
use crate::widgets::side_panel::{SidePanel, over_window};
use crate::widgets::text_field::{Submit, TextField};
use application::{ADDON_WARNING, AddonError, DEFAULT_TEST_COUNT, MAX_TEST_COUNT, ManageAddons};
use domain::Addon;
use gpui::{
    AnyElement, ClickEvent, Context, Div, Entity, FontWeight, PathPromptOptions, ScrollHandle,
    Window, div, prelude::*, rems,
};
use std::path::{Path, PathBuf};

/// Nombre del diálogo que confirma quitar y exportar, para contener el foco en él.
pub(crate) const DIALOG: &str = "addons";

/// El panel «Agregar addon».
const ADD: &str = "addons-add";

/// Ejemplo del campo: dominio reservado `.invalid`, nunca una dirección real (AD-35).
const EXAMPLE: &str = "https://ejemplo.invalid/manifest.json";

/// Lo que espera confirmación.
#[derive(Clone)]
enum Ask {
    Remove(Addon),
    Export,
}

/// Una operación sobre la lista: qué se dice mientras dura y si falla.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Job {
    Load,
    Install,
    Remove,
}

/// Panel de addons: ver, agregar, quitar, exportar e importar.
pub struct AddonsPanel {
    service: Result<ManageAddons, String>,
    addons: Vec<Addon>,
    url: Entity<TextField>,
    /// Cuántas fuentes se prueban solas (CA-122.10).
    count: Entity<TextField>,
    adding: bool,
    /// Hay que aceptar los riesgos: nunca se ha hecho en este dispositivo (CA-76.4).
    must_accept: bool,
    /// Casilla «Entiendo los riesgos» (CA-02.7, CA-02.8).
    accepted: bool,
    list_scroll: ScrollHandle,
    asking: Option<Ask>,
    busy: Option<&'static str>,
    message: Option<String>,
    /// Resultado de exportar o importar.
    notice: Option<String>,
}

/// Nombre que se propone al exportar.
const FILE: &str = "addons-vttvbox.json";

impl AddonsPanel {
    /// Crea el panel. Con un error en `service` muestra su texto.
    pub fn new(service: Result<ManageAddons, String>, cx: &mut Context<Self>) -> Self {
        let url = cx.new(|cx| {
            let mut url = TextField::new("addons/field", EXAMPLE, cx);
            url.dialog = Some(ADD);
            url.initial = true;
            url
        });
        cx.subscribe(&url, |panel, _, _: &Submit, cx| panel.install(cx))
            .detach();
        let count = cx.new(|cx| {
            let mut count = TextField::new("addons/test-count", "1-99", cx);
            count.set_text(&TestCount::get(cx).to_string(), cx);
            count
        });
        cx.observe(&count, |_, field, cx| Self::count_typed(&field, cx))
            .detach();
        cx.subscribe(&count, |panel, _, _: &Submit, cx| panel.show_count(cx))
            .detach();
        let mut panel = Self {
            service,
            addons: Vec::new(),
            url,
            count,
            adding: false,
            must_accept: true,
            accepted: false,
            list_scroll: ScrollHandle::new(),
            asking: None,
            busy: None,
            message: None,
            notice: None,
        };
        panel.run(cx, Job::Load, |service| service.list());
        panel
    }

    /// Deja en el campo solo un número de 1 a 99 y lo aplica. Vacío, sigue valiendo el anterior.
    fn count_typed(field: &Entity<TextField>, cx: &mut Context<Self>) {
        let text = field.read(cx).text().to_owned();
        let clean = clean_count(&text);
        let count = clean.parse::<u32>().ok();
        field.update(cx, |field, cx| {
            field.invalid = count.is_none();
            if clean != text {
                field.set_text(&clean, cx);
            }
        });
        if let Some(count) = count
            && count != TestCount::get(cx)
        {
            ActiveLibrary::set_test_count(count, cx);
        }
    }

    /// Escribe en el campo el número que rige.
    fn show_count(&self, cx: &mut Context<Self>) {
        let count = TestCount::get(cx).to_string();
        self.count
            .update(cx, |field, cx| field.set_text(&count, cx));
    }

    /// Cuántas fuentes se prueban, bajo el interruptor encendido.
    fn count_row(&self, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .child(
                label(
                    "Fuentes que se prueban",
                    "De 1 a 99. Cuantas más, más tarda y más datos gasta.",
                )
                .min_w(rems(15.)),
            )
            .child(div().w(rems(4.)).flex_none().child(self.count.clone()))
            .child(input::clickable(
                button("addons-test-default", "Default", theme::surface_2()),
                Spot::new("addons/test-default"),
                cx,
                |panel, _: &ClickEvent, _, cx| {
                    ActiveLibrary::set_test_count(DEFAULT_TEST_COUNT, cx);
                    panel.show_count(cx);
                },
            ))
    }

    /// Adónde van las que no cargan, bajo el interruptor encendido (HU-124).
    fn discard_row(cx: &mut Context<Self>) -> impl IntoElement {
        let name = "Descartar las fuentes que no carguen";
        switch(
            "addons/discard-silent",
            name,
            label(
                name,
                "Las deja al final de toda la lista. Si se desactiva, quedan detrás de las \
                 probadas que sí cargan.",
            ),
            DiscardSilent::on(cx),
            cx,
            |_, on, cx| {
                ActiveLibrary::set_discard_silent(on, cx);
                cx.notify();
            },
        )
    }

    /// Ejecuta una operación del caso de uso en el executor de fondo y muestra su resultado.
    /// Si se instala, cierra el panel; si falla, conserva la dirección escrita (diseno.md,
    /// mockup 12).
    fn run(
        &mut self,
        cx: &mut Context<Self>,
        job: Job,
        op: impl FnOnce(&ManageAddons) -> Result<Vec<Addon>, AddonError> + Send + 'static,
    ) {
        let service = match &self.service {
            Ok(service) => service.clone(),
            Err(message) => {
                self.message = Some(message.clone());
                return;
            }
        };
        self.notice = None;
        self.busy = match job {
            Job::Load => None,
            Job::Install => Some("Instalando…"),
            Job::Remove => Some("Quitando…"),
        };
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { op(&service) })
                .await;
            this.update(cx, |panel, cx| {
                panel.busy = None;
                match result {
                    Ok(addons) => {
                        panel.addons = addons;
                        panel.message = None;
                        if job == Job::Install {
                            panel.close_add(cx);
                        }
                    }
                    Err(error) => {
                        tracing::warn!(%error, "operación de addons fallida");
                        panel.message = Some(
                            match job {
                                Job::Load => crate::messages::ADDONS,
                                Job::Install => crate::messages::addon(&error),
                                Job::Remove => crate::messages::REMOVE_ADDON,
                            }
                            .into(),
                        );
                    }
                }
                panel.url.update(cx, |url, _| {
                    url.invalid = panel.message.is_some() && job == Job::Install
                });
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Pide dónde guardar la lista de addons y la escribe (CA-67.1).
    fn export(&mut self, cx: &mut Context<Self>) {
        let Some(service) = self.start_file(cx) else {
            return;
        };
        let picked = cx.prompt_for_new_path(Path::new(""), Some(FILE));
        cx.spawn(async move |this, cx| {
            let done = match picked.await {
                Ok(Ok(Some(path))) => {
                    this.update(cx, |panel, cx| panel.work("Exportando…", cx))
                        .ok();
                    let path = with_json(path);
                    let saved = cx
                        .background_executor()
                        .spawn(async move { service.export(&path) })
                        .await;
                    Some(saved)
                }
                Ok(Err(error)) => Some(Err(AddonError::Storage(error.to_string()))),
                // Se canceló.
                _ => None,
            };
            this.update(cx, |panel, cx| {
                panel.busy = None;
                match done {
                    Some(Ok(1)) => panel.notice = Some("Se exportó 1 addon.".into()),
                    Some(Ok(n)) => panel.notice = Some(format!("Se exportaron {n} addons.")),
                    Some(Err(error)) => panel.file_failed(&error, false),
                    None => {}
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Pide un archivo e instala sus addons; antes hay que aceptar los riesgos (CA-67.2).
    fn import(&mut self, cx: &mut Context<Self>) {
        if self.busy.is_none() && self.must_accept && !self.accepted {
            self.notice = None;
            self.file_failed(&AddonError::WarningNotAccepted, true);
            return cx.notify();
        }
        let Some(service) = self.start_file(cx) else {
            return;
        };
        let accepted = self.accepted;
        let picked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Importar".into()),
        });
        cx.spawn(async move |this, cx| {
            let done = match picked.await.map(|picked| picked.map(|paths| paths?.pop())) {
                Ok(Ok(Some(path))) => {
                    this.update(cx, |panel, cx| panel.work("Importando…", cx))
                        .ok();
                    let read = cx
                        .background_executor()
                        .spawn(async move { service.import(&path, accepted) })
                        .await;
                    Some(read)
                }
                Ok(Err(error)) => Some(Err(AddonError::Storage(error.to_string()))),
                _ => None,
            };
            this.update(cx, |panel, cx| {
                panel.busy = None;
                match done {
                    Some(Ok(result)) => {
                        let (notice, failed) = crate::messages::imported(&result);
                        panel.notice = Some(notice);
                        panel.message = failed;
                        panel.addons = result.addons;
                        panel.close_add(cx);
                    }
                    Some(Err(error)) => panel.file_failed(&error, true),
                    None => {}
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Ocupa el panel mientras se elige el archivo. `None` si no se puede empezar.
    fn start_file(&mut self, cx: &mut Context<Self>) -> Option<ManageAddons> {
        if self.busy.is_some() || self.asking.is_some() {
            return None;
        }
        self.notice = None;
        self.message = self.service.as_ref().err().cloned();
        let service = self.service.clone().ok()?;
        self.work("Eligiendo archivo…", cx);
        Some(service)
    }

    fn work(&mut self, label: &'static str, cx: &mut Context<Self>) {
        self.busy = Some(label);
        cx.notify();
    }

    fn file_failed(&mut self, error: &AddonError, importing: bool) {
        tracing::warn!(%error, importing, "no se pudo exportar o importar los addons");
        self.message = Some(crate::messages::addon_file(error, importing).into());
    }

    fn open_add(&mut self, cx: &mut Context<Self>) {
        self.message = self.service.as_ref().err().cloned();
        self.notice = None;
        self.must_accept = !(self.service.as_ref()).is_ok_and(ManageAddons::warning_accepted);
        self.adding = true;
        input::open_dialog(ADD, cx);
        cx.notify();
    }

    /// Cierra «Agregar addon» sin dejar nada a medias (CA-28.6).
    fn close_add(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.adding) {
            return;
        }
        input::close_dialog(ADD, cx);
        self.accepted = false;
        self.url.update(cx, |url, cx| {
            url.invalid = false;
            url.set_text("", cx);
        });
        cx.notify();
    }

    fn install(&mut self, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        let url = self.url.read(cx).text().trim().to_owned();
        if url.is_empty() {
            self.message = Some("Introduce la URL del manifiesto.".into());
        } else if self.must_accept && !self.accepted {
            self.message = Some(crate::messages::addon(&AddonError::WarningNotAccepted).into());
        } else {
            let accepted = self.accepted;
            return self.run(cx, Job::Install, move |service| service.add(&url, accepted));
        }
        cx.notify();
    }

    /// Pregunta antes de quitar un addon.
    pub(crate) fn ask_remove(&mut self, addon: Addon, cx: &mut Context<Self>) {
        self.ask(Ask::Remove(addon), cx);
    }

    fn ask(&mut self, ask: Ask, cx: &mut Context<Self>) {
        if self.busy.is_none() && self.asking.is_none() {
            self.asking = Some(ask);
            input::open_dialog(DIALOG, cx);
            cx.notify();
        }
    }

    fn confirm(&mut self, cx: &mut Context<Self>) {
        let Some(ask) = self.asking.take() else {
            return;
        };
        input::close_dialog(DIALOG, cx);
        match ask {
            Ask::Remove(addon) => self.run(cx, Job::Remove, move |service| {
                service.remove(&addon.manifest_url)
            }),
            Ask::Export => self.export(cx),
        }
        cx.notify();
    }

    /// Cierra la confirmación sin hacer nada (Escape o «Cancelar»).
    pub(crate) fn dismiss(&mut self, cx: &mut Context<Self>) {
        if self.asking.take().is_some() {
            input::close_dialog(DIALOG, cx);
            cx.notify();
        }
    }

    fn row(&self, index: usize, addon: &Addon, cx: &mut Context<Self>) -> impl IntoElement {
        let target = addon.clone();
        let key = format!("addons/remove/{}", addon.manifest_url);
        let detail = detail(addon);
        div()
            .debug_selector(|| detail.clone())
            .flex()
            .gap_2()
            .items_center()
            .child(label(addon.name.clone(), detail))
            .child(input::clickable(
                icon_button(
                    ("remove", index),
                    icon::TRASH,
                    format!("Quitar {}", addon.name),
                    Some(&key),
                    theme::text_secondary(),
                ),
                // La identidad del addon, no su posición: al quitar otro el foco no pasa a su vecino.
                Spot::new(key.clone()).in_list(&self.list_scroll, index),
                cx,
                move |panel, _: &ClickEvent, _, cx| panel.ask_remove(target.clone(), cx),
            ))
    }

    fn confirmation(&self, ask: &Ask, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let (title, body, action) = match ask {
            Ask::Remove(addon) => (
                format!("¿Quitar el addon «{}»?", addon.name),
                "Sus fuentes, catálogos y subtítulos dejan de estar disponibles. Se puede reinstalar.",
                button("addons-confirm", "Quitar addon", theme::surface_2())
                    .text_color(theme::error()),
            ),
            Ask::Export => (
                "¿Exportar los addons?".into(),
                "El archivo incluye la URL completa de cada addon, que puede contener claves. No lo compartas.",
                confirm_button("addons-confirm", "Exportar"),
            ),
        };
        let cancel = input::clickable(
            button("addons-decline", "Cancelar", theme::surface_2()),
            // La acción segura es el foco de partida del diálogo.
            Spot::new("addons/decline").in_dialog(DIALOG).initial(),
            cx,
            |panel, _: &ClickEvent, _, cx| panel.dismiss(cx),
        );
        let confirm = input::clickable(
            action,
            Spot::new("addons/confirm").in_dialog(DIALOG),
            cx,
            |panel, _: &ClickEvent, _, cx| panel.confirm(cx),
        );
        let card = card()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(body)
            .child(actions().child(cancel).child(confirm));
        input::dialog(DIALOG, over_window(scrim().child(card), window), cx)
    }

    /// «Agregar addon»: la dirección, el aviso y las dos maneras de instalar.
    fn add_panel(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let warning = if self.must_accept {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_4()
                .rounded_lg()
                .bg(theme::surface_2())
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .text_color(theme::warning())
                        .child("Antes de instalar"),
                )
                .child(ADDON_WARNING)
                .child(checkbox(
                    "addons/accept",
                    ADD,
                    "Entiendo los riesgos",
                    None,
                    self.accepted,
                    cx,
                    |panel: &mut Self, cx| {
                        panel.accepted = !panel.accepted;
                        panel.message = None;
                        cx.notify();
                    },
                ))
        } else {
            // Ya se aceptó: el aviso sigue a la vista (RF-12.1), sin volver a preguntar.
            div()
                .text_sm()
                .text_color(theme::text_secondary())
                .child(ADDON_WARNING)
        };
        let import = input::clickable(
            button("addons-import", "Importar archivo", theme::surface_2()),
            Spot::new("addons/import").in_dialog(ADD),
            cx,
            |panel, _: &ClickEvent, _, cx| panel.import(cx),
        );
        let install = input::clickable(
            confirm_button("addons-install", "Instalar"),
            Spot::new("addons/install").in_dialog(ADD),
            cx,
            |panel, _: &ClickEvent, _, cx| panel.install(cx),
        );
        let field = div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_sm().child("URL del manifiesto"))
            .child(self.url.clone());
        let body = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(field)
            .child(warning)
            .children(self.feedback())
            // En columna: tras la casilla, el teclado y el mando llegan primero a «Instalar».
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(install.text_center())
                    .child(import.text_center()),
            );
        let panel = SidePanel {
            dialog: ADD,
            subject: String::new(),
            title: "Agregar addon",
            close_key: "addons/close",
            note: None,
        }
        .render(vec![body.into_any_element()], Self::close_add, cx);
        over_window(div().absolute().inset_0().child(panel), window)
    }

    /// Lo que está pasando, o el error de lo último, junto a donde se pidió.
    fn feedback(&self) -> Vec<AnyElement> {
        let boxed = |text: &str, border| {
            div()
                .self_stretch()
                .px_3()
                .py_2()
                .rounded_md()
                .bg(theme::surface_2())
                .border_1()
                .border_color(border)
                .child(text.to_owned())
                .into_any_element()
        };
        let busy = self.busy.map(|text| div().child(text).into_any_element());
        let notice = (self.notice.as_ref()).map(|text| boxed(text, theme::border()));
        let message = (self.message.as_ref()).map(|text| boxed(text, theme::error()));
        [busy, notice, message].into_iter().flatten().collect()
    }
}

/// Qué ofrece un addon y desde qué servidor. Nunca su dirección entera: puede llevar claves
/// (CA-76.3).
fn detail(addon: &Addon) -> String {
    let list = |items: &[String], name: fn(&str) -> &str| {
        let text = (items.iter().map(|item| name(item)))
            .collect::<Vec<_>>()
            .join(", ");
        let mut letters = text.chars();
        (letters.next()).map(|first| first.to_uppercase().chain(letters).collect::<String>())
    };
    let resources = list(&addon.resources, |resource| match resource {
        "stream" => "fuentes",
        "catalog" => "catálogos",
        "subtitles" => "subtítulos",
        "meta" => "información",
        other => other,
    });
    let types = list(&addon.types, |kind| match kind {
        "movie" => "películas",
        "series" => "series",
        "channel" => "canales",
        "tv" => "televisión",
        "events" => "eventos",
        "other" => "otros",
        other => other,
    });
    let version = (addon.version.as_ref()).map(|version| format!("Versión {version}"));
    [resources, types, version, host(&addon.manifest_url)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
}

/// Las cifras de `text`, sin ceros delante y con el tope aplicado.
fn clean_count(text: &str) -> String {
    let digits: String = text.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_start_matches('0');
    if digits.len() > 2 {
        MAX_TEST_COUNT.to_string()
    } else {
        digits.to_owned()
    }
}

fn host(url: &str) -> Option<String> {
    let rest = url.split_once("://")?.1;
    let server = rest.split(['/', '?', '#']).next()?;
    // Sin usuario ni contraseña.
    Some(server.rsplit('@').next()?.to_owned())
}

/// El diálogo del sistema no pone la extensión. Si ya hay un `.json` con ese nombre se respeta
/// lo escrito, porque el sistema no preguntó si reemplazarlo.
fn with_json(path: PathBuf) -> PathBuf {
    let json = path.with_extension("json");
    if path.extension().is_none() && !json.exists() {
        json
    } else {
        path
    }
}

impl Render for AddonsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let export = (!self.addons.is_empty()).then(|| {
            input::clickable(
                button("addons-export", "Exportar", theme::surface_2()),
                Spot::new("addons/export"),
                cx,
                |panel, _: &ClickEvent, _, cx| panel.ask(Ask::Export, cx),
            )
        });
        let add = input::clickable(
            confirm_button("addons-add", "Agregar"),
            Spot::new("addons/add"),
            cx,
            |panel, _: &ClickEvent, _, cx| panel.open_add(cx),
        );
        let title = div().flex_1().font_weight(FontWeight::BOLD).child("Addons");
        let head = div()
            .self_stretch()
            .flex()
            .items_center()
            .gap_2()
            .child(title)
            .children(export)
            .child(add);
        let list = if self.addons.is_empty() {
            rows().child(
                div()
                    .py_3()
                    .text_color(theme::text_secondary())
                    .child("Sin addons instalados."),
            )
        } else {
            let addons: Vec<_> = (self.addons.iter().enumerate())
                .map(|(i, addon)| self.row(i, addon, cx).into_any_element())
                .collect();
            rows().children(addons)
        };
        // Se desplaza la página de Configuración; el manejador sirve para que el foco encuentre
        // cada fila.
        let list = list.id("addon-list").track_scroll(&self.list_scroll);
        let name = "Probar conexión automáticamente";
        let test = switch(
            "addons/test-sources",
            name,
            label(
                name,
                "Al abrir «Elegir fuente», prueba las primeras y aparta las que no \
                 responden. Se conecta a ellas aunque no las elijas. Los torrents solo se prueban \
                 con su motor activo.",
            ),
            TestSources::on(cx),
            cx,
            |panel, on, cx| {
                ActiveLibrary::set_test_sources(on, cx);
                panel.show_count(cx);
                cx.notify();
            },
        );
        let count = TestSources::on(cx).then(|| self.count_row(cx));
        let discard = TestSources::on(cx).then(|| Self::discard_row(cx));
        let feedback = if self.adding { vec![] } else { self.feedback() };
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_3()
            .child(head)
            .children(feedback)
            .child(list)
            .child(rows().child(test).children(count).children(discard))
            .children((self.asking.clone()).map(|ask| self.confirmation(&ask, window, cx)))
            .children(self.adding.then(|| self.add_panel(window, cx)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use application::{AddonSource, AddonStore};
    use gpui::{ClipboardItem, Modifiers, TestAppContext, VisualTestContext};
    use std::sync::{Arc, Mutex};

    struct Source;

    impl AddonSource for Source {
        fn fetch(&self, url: &str) -> Result<Addon, AddonError> {
            match url.contains("addon") {
                true => Ok(Addon {
                    manifest_url: url.into(),
                    name: "Prueba".into(),
                    version: Some("1.2.3".into()),
                    resources: vec!["stream".into()],
                    types: vec!["movie".into()],
                }),
                false => Err(AddonError::NotAnAddon("no hay manifiesto".into())),
            }
        }
    }

    #[derive(Default)]
    struct Store(Mutex<Vec<Addon>>, Mutex<bool>);

    impl AddonStore for Store {
        fn list(&self) -> Result<Vec<Addon>, AddonError> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn save(&self, addon: &Addon) -> Result<(), AddonError> {
            self.0.lock().unwrap().push(addon.clone());
            Ok(())
        }
        fn remove(&self, url: &str) -> Result<(), AddonError> {
            self.0.lock().unwrap().retain(|a| a.manifest_url != url);
            Ok(())
        }
        fn warning_accepted(&self) -> Result<bool, AddonError> {
            Ok(*self.1.lock().unwrap())
        }
        fn accept_warning(&self) -> Result<(), AddonError> {
            *self.1.lock().unwrap() = true;
            Ok(())
        }
    }

    struct Page(Entity<AddonsPanel>);

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            input::root(div().size_full().child(self.0.clone()), cx)
        }
    }

    fn open(cx: &mut TestAppContext) -> (Entity<AddonsPanel>, &mut VisualTestContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let service = ManageAddons::new(Arc::new(Source), Arc::new(Store::default()))
            .with_file(Arc::new(infra_store::JsonAddons));
        let (page, cx) =
            cx.add_window_view(|_, cx| Page(cx.new(|cx| AddonsPanel::new(Ok(service), cx))));
        cx.run_until_parked();
        (page.read_with(cx, |page, _| page.0.clone()), cx)
    }

    fn click(key: &str, cx: &mut VisualTestContext) {
        let at = cx.update(|_, cx| input::center_for_test(key, cx));
        cx.simulate_click(at, Modifiers::default());
        cx.run_until_parked();
    }

    fn painted(key: &str, cx: &mut VisualTestContext) -> bool {
        cx.update(|_, cx| input::is_painted_for_test(key, cx))
    }

    fn typed(panel: &Entity<AddonsPanel>, cx: &VisualTestContext) -> String {
        panel.read_with(cx, |p, cx| p.url.read(cx).text().to_owned())
    }

    fn names(panel: &Entity<AddonsPanel>, cx: &VisualTestContext) -> Vec<String> {
        panel.read_with(cx, |p, _| p.addons.iter().map(|a| a.name.clone()).collect())
    }

    fn focus(key: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| input::focus_for_test(key, window, cx));
    }

    /// Abre «Agregar addon» y escribe la dirección, que tiene el foco.
    fn write(address: &str, cx: &mut VisualTestContext) {
        click("addons/add", cx);
        cx.update(|window, cx| assert!(input::is_focused("addons/field", window, cx)));
        cx.simulate_input(address);
    }

    fn message(panel: &Entity<AddonsPanel>, cx: &VisualTestContext) -> Option<String> {
        panel.read_with(cx, |p, _| p.message.clone())
    }

    /// CA-122.1: empieza apagado, rige al momento y se guarda.
    #[gpui::test]
    fn testing_the_sources_is_switched_on_and_off(cx: &mut TestAppContext) {
        use crate::screens::library::LibrarySession;
        let store = infra_store::SqliteStore::open(Path::new(":memory:")).unwrap();
        let settings = application::ManageSettings::new(Arc::new(store));
        cx.update(|cx| {
            cx.set_global(ActiveLibrary(Some(LibrarySession {
                profile: domain::ProfileId(1),
                preferences: Default::default(),
                service: Err("sin listas".into()),
                collections: Err("sin colecciones".into()),
                catalog: None,
                settings: Some(settings.clone()),
            })));
        });
        let (panel, cx) = open(cx);
        assert_eq!(settings.test_sources(), Ok(false));
        for on in [true, false, true] {
            click("addons/test-sources", cx);
            assert_eq!(settings.test_sources(), Ok(on));
            assert_eq!(cx.update(|_, cx| TestSources::on(cx)), on);
            // CA-122.10: cuántas se prueban solo se ve encendido.
            assert_eq!(painted("addons/test-count", cx), on);
            assert_eq!(painted("addons/discard-silent", cx), on);
        }
        let shown = |cx: &VisualTestContext| {
            panel.read_with(cx, |p, cx| p.count.read(cx).text().to_owned())
        };
        assert_eq!(shown(cx), "10");
        // Vacío no cambia nada; las letras se descartan y de 99 no pasa.
        for (typed, left, saved) in [
            ("25", "25", 25),
            ("", "", 25),
            ("0", "", 25),
            ("a7", "7", 7),
            ("150", "99", 99),
        ] {
            panel.update(cx, |p, cx| {
                p.count.update(cx, |field, cx| field.set_text(typed, cx));
            });
            cx.run_until_parked();
            assert_eq!(shown(cx), left);
            assert_eq!(settings.test_count(), Ok(saved));
        }
        click("addons/test-default", cx);
        assert_eq!(shown(cx), "10");
        assert_eq!(settings.test_count(), Ok(10));
        // CA-124.1: empieza encendido, rige al momento y se guarda.
        assert_eq!(settings.discard_silent(), Ok(true));
        for on in [false, true] {
            click("addons/discard-silent", cx);
            assert_eq!(settings.discard_silent(), Ok(on));
            assert_eq!(cx.update(|_, cx| DiscardSilent::on(cx)), on);
        }
    }

    /// CA-76.2 y CA-76.4: el formulario solo se ve al agregar, y los riesgos se aceptan una vez.
    #[gpui::test]
    fn installing_needs_the_risks_accepted_only_the_first_time(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx);
        assert!(!painted("addons/field", cx));

        write("https://addon.invalid/manifest.json", cx);
        cx.simulate_keystrokes("enter");
        // Sin aceptar no agrega nada y explica por qué.
        assert!(names(&panel, cx).is_empty());
        assert_eq!(
            message(&panel, cx).as_deref(),
            Some("Marca «Entiendo los riesgos» para instalar.")
        );
        click("addons/accept", cx);
        click("addons/install", cx);

        // Instalado: se cierra el panel y aparece en la lista (CA-28.4).
        assert_eq!(names(&panel, cx), ["Prueba"]);
        assert!(!painted("addons/field", cx));
        let detail = "Fuentes · Películas · Versión 1.2.3 · addon.invalid";
        assert!(cx.debug_bounds(detail).is_some());

        // Ni al agregar otro ni tras quitarlos todos se vuelve a pedir.
        click("addons/remove/https://addon.invalid/manifest.json", cx);
        click("addons/confirm", cx);
        assert!(names(&panel, cx).is_empty());
        write("https://addon.invalid/otro", cx);
        assert_eq!(typed(&panel, cx), "https://addon.invalid/otro");
        assert!(!painted("addons/accept", cx));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(names(&panel, cx), ["Prueba"]);
    }

    /// Al abrir la sección decía «Quitando…» mientras leía la lista.
    #[gpui::test]
    fn reading_the_list_does_not_say_that_something_is_being_removed(cx: &mut TestAppContext) {
        let service = ManageAddons::new(Arc::new(Source), Arc::new(Store::default()));
        let panel = cx.new(|cx| AddonsPanel::new(Ok(service), cx));
        assert_eq!(panel.read_with(cx, |p, _| p.busy), None);
    }

    #[test]
    fn a_row_never_shows_what_the_address_carries() {
        for (url, shown) in [
            ("https://a.invalid/clave=1/manifest.json", Some("a.invalid")),
            ("https://yo:clave@a.invalid:80?clave", Some("a.invalid:80")),
            ("clave", None),
        ] {
            assert_eq!(host(url).as_deref(), shown);
        }
    }

    #[gpui::test]
    fn a_failed_install_keeps_the_typed_address_and_the_list(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx);
        write("https://otra.invalid/x", cx);
        click("addons/accept", cx);
        click("addons/install", cx);

        assert!(names(&panel, cx).is_empty());
        assert_eq!(typed(&panel, cx), "https://otra.invalid/x");
        assert_eq!(
            message(&panel, cx).as_deref(),
            Some("La URL no corresponde a un addon. Revisa que esté completa.")
        );
        // La casilla sigue marcada: corregir la dirección basta para reintentar.
        assert!(panel.read_with(cx, |p, cx| p.accepted && p.url.read(cx).invalid));
    }

    #[gpui::test]
    fn closing_clears_the_field_and_the_box(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx);
        for how in ["escape", "close"] {
            write("abc", cx);
            click("addons/accept", cx);
            if how == "escape" {
                cx.simulate_keystrokes("escape");
            } else {
                click("addons/close", cx);
            }
            assert_eq!(typed(&panel, cx), "");
            assert!(!panel.read_with(cx, |p, _| p.accepted || p.adding));
            cx.update(|window, cx| {
                assert_eq!(input::top_dialog(cx), None);
                assert!(input::is_focused("addons/add", window, cx), "{how}");
            });
        }
    }

    #[gpui::test]
    fn the_field_selects_and_pastes_an_address(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx);
        cx.update(|_, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(
                " https://addon.invalid/m \n".into(),
            ))
        });
        write("viejo", cx);
        cx.simulate_keystrokes("ctrl-a ctrl-v");

        assert_eq!(typed(&panel, cx), "https://addon.invalid/m");
    }

    /// CA-67.1 y CA-67.2: exportar, quitar e importar devuelve el addon.
    #[gpui::test]
    fn an_exported_addon_comes_back_by_importing_after_accepting(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx);
        let path = std::env::temp_dir().join(format!("vttvbox-export-{}", std::process::id()));
        let json = path.with_extension("json");
        let _ = std::fs::remove_file(&json);
        let url = "https://addon.invalid/m";
        assert!(
            !painted("addons/export", cx),
            "sin addons no hay qué exportar"
        );
        write(url, cx);
        click("addons/accept", cx);
        click("addons/install", cx);

        // Cancelar el diálogo no deja nada a medias.
        click("addons/export", cx);
        assert!(!cx.did_prompt_for_new_path(), "antes avisa de las claves");
        click("addons/confirm", cx);
        cx.simulate_new_path_selection(|_| None);
        cx.run_until_parked();
        assert!(panel.read_with(cx, |p, _| p.busy.is_none() && p.notice.is_none()));

        click("addons/export", cx);
        assert!(!cx.did_prompt_for_new_path(), "antes avisa de las claves");
        click("addons/confirm", cx);
        cx.simulate_new_path_selection(|_| Some(path));
        cx.run_until_parked();
        let notice = |cx: &VisualTestContext| panel.read_with(cx, |p, _| p.notice.clone());
        assert_eq!(notice(cx).as_deref(), Some("Se exportó 1 addon."));
        assert!(std::fs::read_to_string(&json).unwrap().contains(url));

        click(&format!("addons/remove/{url}"), cx);
        click("addons/confirm", cx);
        click("addons/add", cx);
        click("addons/import", cx);
        let picked = json.clone();
        cx.simulate_path_prompt_response(|_| Some(vec![picked]));
        cx.run_until_parked();
        assert_eq!(names(&panel, cx), ["Prueba"]);
        assert_eq!(notice(cx).as_deref(), Some("Se agregó 1 addon."));
        assert!(panel.read_with(cx, |p, _| p.message.is_none() && !p.accepted));
        std::fs::remove_file(&json).unwrap();
    }

    #[gpui::test]
    fn importing_the_first_time_needs_the_risks_accepted(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx);
        click("addons/add", cx);
        click("addons/import", cx);
        assert!(!cx.did_prompt_for_paths());
        assert_eq!(
            message(&panel, cx).as_deref(),
            Some("Marca «Entiendo los riesgos» para importar.")
        );
        click("addons/accept", cx);
        click("addons/import", cx);
        assert!(cx.did_prompt_for_paths());
    }

    #[gpui::test]
    fn removing_asks_first_and_cancel_keeps_the_addon(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx);
        write("https://addon.invalid/m", cx);
        click("addons/accept", cx);
        click("addons/install", cx);
        assert!(painted("addons/remove/https://addon.invalid/m", cx));

        let place = |cx: &mut gpui::VisualTestContext| {
            cx.update(|_, cx| input::center_for_test("addons/remove/https://addon.invalid/m", cx))
        };
        let before = place(cx);
        click("addons/remove/https://addon.invalid/m", cx);
        // Abrirlo no mueve la página.
        assert_eq!(place(cx), before);
        // El velo tapa la ventana entera aunque el diálogo cuelgue de la página.
        let window = cx.update(|window, _| window.viewport_size());
        let scrim = cx.debug_bounds("dialog-scrim").expect("el velo");
        assert_eq!((scrim.origin, scrim.size), (Default::default(), window));
        cx.update(|window, cx| {
            assert_eq!(input::top_dialog(cx), Some(DIALOG));
            // La acción segura es el foco de partida y el mando la alcanza como el teclado.
            assert!(input::is_focused("addons/decline", window, cx));
        });
        cx.simulate_keystrokes("enter");
        assert_eq!(names(&panel, cx), ["Prueba"]);
        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));

        click("addons/remove/https://addon.invalid/m", cx);
        click("addons/confirm", cx);
        assert!(names(&panel, cx).is_empty());
    }

    #[gpui::test]
    fn escape_closes_the_removal_notice_without_removing(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx);
        let addon = Addon {
            manifest_url: "https://a.invalid/m".into(),
            name: "A".into(),
            version: None,
            resources: Vec::new(),
            types: Vec::new(),
        };
        panel.update(cx, |p, cx| {
            p.addons = vec![addon.clone()];
            p.ask_remove(addon, cx);
        });
        cx.run_until_parked();

        panel.update(cx, |p, cx| p.dismiss(cx));

        cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
        assert_eq!(names(&panel, cx), ["A"]);
    }

    #[gpui::test]
    fn arrows_walk_the_form_in_order(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx);
        write("x", cx);
        cx.simulate_keystrokes("down");
        cx.update(|window, cx| assert!(input::is_focused("addons/accept", window, cx)));
        // Enter alterna la casilla, como el botón principal del mando.
        cx.simulate_keystrokes("enter");
        assert!(panel.read_with(cx, |p, _| p.accepted));
        cx.simulate_keystrokes("down");
        cx.update(|window, cx| assert!(input::is_focused("addons/install", window, cx)));
    }

    #[gpui::test]
    fn removing_an_addon_keeps_the_focus_on_the_one_that_had_it(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx);
        let addon = |name: &str| Addon {
            manifest_url: format!("https://{name}.invalid/manifest.json"),
            name: name.into(),
            version: None,
            resources: Vec::new(),
            types: Vec::new(),
        };
        panel.update(cx, |p, cx| {
            p.addons = vec![addon("a"), addon("b"), addon("c")];
            cx.notify();
        });
        cx.run_until_parked();
        assert!(
            cx.debug_bounds("a.invalid").is_some(),
            "solo lo que declara"
        );
        let remove_b = format!("addons/remove/{}", addon("b").manifest_url);
        focus(&remove_b, cx);

        panel.update(cx, |p, cx| {
            p.addons.remove(0);
            cx.notify();
        });
        cx.run_until_parked();

        cx.update(|window, cx| assert!(input::is_focused(&remove_b, window, cx)));
    }
}
