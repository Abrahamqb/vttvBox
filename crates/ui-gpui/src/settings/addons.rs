//! Sección Addons de Configuración (HU-28): instalar por dirección de manifiesto tras leer el
//! aviso y aceptar los riesgos, ver los instalados y quitarlos con confirmación. Sin lógica de
//! negocio: la validación, el aviso y el guardado viven en `application`.

use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::button::icon_button;
use crate::widgets::button::{button, plain_button};
use crate::widgets::collection_name::{actions, card, scrim};
use crate::widgets::icon;
use crate::widgets::text_field::{Submit, TextField};
use application::{ADDON_WARNING, AddonError, ManageAddons};
use domain::Addon;
use gpui::{
    ClickEvent, Context, Div, Entity, FontWeight, PathPromptOptions, ScrollHandle, Window,
    anchored, div, point, prelude::*, px,
};
use std::path::{Path, PathBuf};

/// Nombre del diálogo de confirmación al quitar, para contener el foco en él.
pub(crate) const DIALOG: &str = "addons";

/// Ejemplo del campo: dominio reservado `.invalid`, nunca una dirección real (AD-35).
const EXAMPLE: &str = "https://ejemplo.invalid/manifest.json";

pub struct AddonsPanel {
    service: Result<ManageAddons, String>,
    addons: Vec<Addon>,
    url: Entity<TextField>,
    /// Casilla «Entiendo los riesgos» (CA-02.7, CA-02.8).
    accepted: bool,
    list_scroll: ScrollHandle,
    /// Addon que espera la confirmación para quitarse.
    removing: Option<Addon>,
    busy: Option<&'static str>,
    message: Option<String>,
    /// Resultado de exportar o importar.
    notice: Option<String>,
}

/// Nombre que se propone al exportar.
const FILE: &str = "addons-vttvbox.json";

impl AddonsPanel {
    pub fn new(service: Result<ManageAddons, String>, cx: &mut Context<Self>) -> Self {
        let url = cx.new(|cx| TextField::new("addons/field", EXAMPLE, cx));
        cx.subscribe(&url, |panel, _, _: &Submit, cx| panel.install(cx))
            .detach();
        let mut panel = Self {
            service,
            addons: Vec::new(),
            url,
            accepted: false,
            list_scroll: ScrollHandle::new(),
            removing: None,
            busy: None,
            message: None,
            notice: None,
        };
        panel.run(cx, false, |service| service.list());
        panel
    }

    /// Ejecuta una operación del caso de uso en el executor de fondo y muestra su resultado.
    /// Si `installing` y sale bien, vacía el campo y desmarca la casilla; si falla, conserva
    /// la dirección escrita (diseno.md, mockup 12).
    fn run(
        &mut self,
        cx: &mut Context<Self>,
        installing: bool,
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
        self.busy = Some(if installing {
            "Instalando…"
        } else {
            "Quitando…"
        });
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
                        if installing {
                            panel.clear(cx);
                        }
                    }
                    Err(error) => {
                        tracing::warn!(%error, "operación de addons fallida");
                        panel.message = Some(crate::messages::addon(&error, installing).into());
                    }
                }
                panel.url.update(cx, |url, _| {
                    url.invalid = panel.message.is_some() && installing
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
        if self.busy.is_none() && !self.accepted {
            self.notice = None;
            self.file_failed(&AddonError::WarningNotAccepted, true);
            return cx.notify();
        }
        let Some(service) = self.start_file(cx) else {
            return;
        };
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
                        .spawn(async move { service.import(&path, true) })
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
                        panel.accepted = false;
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
        if self.busy.is_some() || self.removing.is_some() {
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

    /// «Exportar» e «Importar», y el aviso de lo que lleva el archivo.
    fn file_buttons(&self, cx: &mut Context<Self>) -> Div {
        let export = if self.addons.is_empty() {
            plain_button("addons-export", "Exportar", theme::surface_2())
                .text_color(theme::text_disabled())
                .into_any_element()
        } else {
            input::clickable(
                button("addons-export", "Exportar", theme::surface_2()),
                Spot::new("addons/export"),
                cx,
                |panel, _: &ClickEvent, _, cx| panel.export(cx),
            )
            .into_any_element()
        };
        let import = input::clickable(
            button("addons-import", "Importar", theme::surface_2()),
            Spot::new("addons/import"),
            cx,
            |panel, _: &ClickEvent, _, cx| panel.import(cx),
        );
        div()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_sm()
                    .text_color(theme::text_secondary())
                    .child("El archivo exportado lleva la dirección completa de cada addon, que puede incluir tus claves. No lo compartas."),
            )
            .child(export)
            .child(import)
    }

    /// Vacía el campo y desmarca la casilla (CA-28.6).
    fn clear(&mut self, cx: &mut Context<Self>) {
        self.accepted = false;
        self.url.update(cx, |url, cx| {
            url.invalid = false;
            url.set_text("", cx);
        });
        cx.notify();
    }

    fn can_install(&self, cx: &Context<Self>) -> bool {
        self.accepted && self.busy.is_none() && !self.url.read(cx).text().trim().is_empty()
    }

    fn install(&mut self, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        if !self.accepted {
            self.message = Some("Marca «Entiendo los riesgos» para instalar.".into());
        } else if self.url.read(cx).text().trim().is_empty() {
            self.message = Some("Escribe la dirección del addon.".into());
        } else {
            let url = self.url.read(cx).text().trim().to_owned();
            return self.run(cx, true, move |service| service.add(&url, true));
        }
        cx.notify();
    }

    pub(crate) fn ask_remove(&mut self, addon: Addon, cx: &mut Context<Self>) {
        if self.busy.is_none() && self.removing.is_none() {
            self.removing = Some(addon);
            input::open_dialog(DIALOG, cx);
            cx.notify();
        }
    }

    fn confirm_remove(&mut self, cx: &mut Context<Self>) {
        if let Some(addon) = self.removing.take() {
            input::close_dialog(DIALOG, cx);
            self.run(cx, false, move |service| {
                service.remove(&addon.manifest_url)
            });
            cx.notify();
        }
    }

    /// Cierra la confirmación sin quitar nada (Escape o «Cancelar»).
    pub(crate) fn dismiss(&mut self, cx: &mut Context<Self>) {
        if self.removing.take().is_some() {
            input::close_dialog(DIALOG, cx);
            cx.notify();
        }
    }

    fn row(&self, index: usize, addon: &Addon, cx: &mut Context<Self>) -> impl IntoElement {
        let target = addon.clone();
        let details = [
            addon
                .version
                .as_ref()
                .map(|version| format!("Versión {version}")),
            (!addon.resources.is_empty()).then(|| {
                format!(
                    "Ofrece: {}",
                    addon
                        .resources
                        .iter()
                        .map(|resource| match resource.as_str() {
                            "stream" => "fuentes",
                            "catalog" => "catálogos",
                            "subtitles" => "subtítulos",
                            "meta" => "información",
                            other => other,
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }),
            (!addon.types.is_empty()).then(|| {
                format!(
                    "Para: {}",
                    addon
                        .types
                        .iter()
                        .map(|kind| match kind.as_str() {
                            "movie" => "películas",
                            "series" => "series",
                            "channel" => "canales",
                            "tv" => "televisión",
                            other => other,
                        })
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }),
        ];
        div()
            .flex()
            .gap_2()
            .items_center()
            .p_2()
            .rounded_md()
            .bg(theme::surface_color())
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .child(addon.name.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme::text_secondary())
                            .truncate()
                            .child(addon.manifest_url.clone()),
                    )
                    .children(details.into_iter().flatten().map(|text| {
                        div()
                            .debug_selector(|| text.clone())
                            .text_xs()
                            .text_color(theme::text_secondary())
                            .child(text)
                    })),
            )
            .child(input::clickable(
                icon_button(
                    ("remove", index),
                    icon::TRASH,
                    format!("Quitar {}", addon.name),
                    Some(&format!("addons/remove/{}", addon.manifest_url)),
                    theme::error(),
                ),
                // La identidad del addon, no su posición: al quitar otro el foco no pasa a su vecino.
                Spot::new(format!("addons/remove/{}", addon.manifest_url))
                    .in_list(&self.list_scroll, index),
                cx,
                move |panel, _: &ClickEvent, _, cx| panel.ask_remove(target.clone(), cx),
            ))
    }

    fn confirmation(
        &self,
        addon: &Addon,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let cancel = input::clickable(
            button("remove-cancel", "Cancelar", theme::surface_2()),
            // La acción segura es el foco de partida del diálogo.
            Spot::new("addons/decline").in_dialog(DIALOG).initial(),
            cx,
            |panel, _: &ClickEvent, _, cx| panel.dismiss(cx),
        );
        let confirm = input::clickable(
            button("remove-confirm", "Quitar addon", theme::surface_2()).text_color(theme::error()),
            Spot::new("addons/confirm").in_dialog(DIALOG),
            cx,
            |panel, _: &ClickEvent, _, cx| panel.confirm_remove(cx),
        );
        let card = card()
            .border_color(theme::warning())
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("¿Quitar el addon «{}»?", addon.name)),
            )
            .child("Sus fuentes dejarán de aparecer. Puedes volver a instalarlo cuando quieras.")
            .child(actions().child(cancel).child(confirm));
        // El panel va dentro de la página: el velo se ancla a la ventana para taparla entera.
        let view = window.viewport_size();
        input::dialog(
            DIALOG,
            // Fuera del flujo, para no empujar la página al abrirse.
            div().absolute().child(
                anchored().position(point(px(0.), px(0.))).child(
                    scrim()
                        .relative()
                        .w(view.width)
                        .h(view.height)
                        .occlude()
                        .child(card),
                ),
            ),
            cx,
        )
    }

    /// Casilla «Entiendo los riesgos».
    fn checkbox(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mark = div()
            .size(px(18.))
            .flex_none()
            .rounded_sm()
            .border_1()
            .border_color(theme::text_secondary())
            .flex()
            .items_center()
            .justify_center()
            .children(
                self.accepted
                    .then(|| div().size(px(10.)).rounded_sm().bg(theme::accent())),
            );
        input::clickable(
            theme::pointer(div().id("addons-accept"))
                .flex()
                .items_center()
                .gap_2()
                .px_1()
                .rounded_md()
                .child(mark)
                .child("Entiendo los riesgos"),
            Spot::new("addons/accept"),
            cx,
            |panel, _: &ClickEvent, _, cx| {
                panel.accepted = !panel.accepted;
                cx.notify();
            },
        )
    }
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

fn heading(text: &'static str) -> Div {
    div().text_xl().font_weight(FontWeight::BOLD).child(text)
}

impl Render for AddonsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_install = self.can_install(cx);
        let install = if can_install {
            input::clickable(
                button("install", "Instalar", theme::selection_fill()),
                Spot::new("addons/install"),
                cx,
                |panel, _: &ClickEvent, _, cx| panel.install(cx),
            )
            .into_any_element()
        } else {
            // Deshabilitado: sin puntero, sin foco, y se explica por qué.
            plain_button("install", "Instalar", theme::surface_2())
                .text_color(theme::text_disabled())
                .into_any_element()
        };
        let cancel = input::clickable(
            button("cancel", "Cancelar", theme::surface_2()),
            Spot::new("addons/cancel"),
            cx,
            |panel, _: &ClickEvent, _, cx| {
                panel.message = None;
                panel.notice = None;
                panel.clear(cx);
            },
        );
        let warning = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_3()
            .rounded_md()
            .bg(theme::surface_2())
            .border_1()
            .border_color(theme::warning())
            .child(
                div()
                    .font_weight(FontWeight::BOLD)
                    .text_color(theme::warning())
                    .child("Antes de instalar"),
            )
            .child(ADDON_WARNING)
            .child(self.checkbox(cx));

        let rows: Vec<_> = (self.addons.iter().enumerate())
            .map(|(i, a)| self.row(i, a, cx).into_any_element())
            .collect();
        let list = if rows.is_empty() {
            div()
                .text_color(theme::text_secondary())
                .child("Aún no tienes addons instalados.")
                .into_any_element()
        } else {
            div()
                .id("addon-list")
                // Se desplaza la página de Configuración; el manejador sirve para que el
                // foco encuentre cada fila.
                .track_scroll(&self.list_scroll)
                .flex()
                .flex_col()
                .gap_2()
                .children(rows)
                .into_any_element()
        };

        div()
            .w_full()
            .max_w(px(640.))
            .flex()
            .flex_col()
            .gap_3()
            .child(heading("Agregar addon"))
            .child(div().text_sm().child("Dirección del addon"))
            .child(self.url.clone())
            .child(warning)
            .children(self.message.clone().map(|m| {
                div()
                    .p_2()
                    .rounded_md()
                    .bg(theme::surface_2())
                    .border_1()
                    .border_color(theme::error())
                    .child(m)
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap_2()
                    .children((!self.accepted).then(|| {
                        div()
                            .flex_1()
                            .text_sm()
                            .text_color(theme::text_secondary())
                            .child("Marca «Entiendo los riesgos» para instalar.")
                    }))
                    .child(cancel)
                    .child(install),
            )
            .children((self.removing.clone()).map(|addon| self.confirmation(&addon, window, cx)))
            .children(self.busy.map(|label| div().child(label)))
            .child(heading("Addons instalados"))
            .child(self.file_buttons(cx))
            .children(self.notice.clone().map(|notice| {
                div()
                    .p_2()
                    .rounded_md()
                    .bg(theme::surface_2())
                    .border_1()
                    .border_color(theme::border())
                    .child(notice)
            }))
            .child(list)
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
    struct Store(Mutex<Vec<Addon>>);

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

    #[gpui::test]
    fn installing_needs_the_risks_box_and_an_address(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx);
        assert!(names(&panel, cx).is_empty());
        assert!(
            !painted("addons/install", cx),
            "Instalar sin casilla no se puede alcanzar"
        );

        focus("addons/field", cx);
        cx.simulate_input("https://addon.invalid/manifest.json");
        cx.simulate_keystrokes("enter");

        // Sin aceptar, Enter no agrega nada y explica por qué.
        assert!(names(&panel, cx).is_empty());
        assert!(panel.read_with(cx, |p, _| p.message.is_some()));

        click("addons/accept", cx);
        assert!(painted("addons/install", cx));
        click("addons/install", cx);

        // Instalado: aparece en la lista y el formulario queda limpio (CA-28.4).
        assert_eq!(names(&panel, cx), ["Prueba"]);
        for text in ["Versión 1.2.3", "Ofrece: fuentes", "Para: películas"] {
            assert!(cx.debug_bounds(text).is_some(), "{text}");
        }
        assert_eq!(typed(&panel, cx), "");
        assert!(!panel.read_with(cx, |p, _| p.accepted));
        assert!(!painted("addons/install", cx));
    }

    #[gpui::test]
    fn a_failed_install_keeps_the_typed_address_and_the_list(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx);
        focus("addons/field", cx);
        cx.simulate_input("https://otra.invalid/x");
        click("addons/accept", cx);
        click("addons/install", cx);

        assert!(names(&panel, cx).is_empty());
        assert_eq!(typed(&panel, cx), "https://otra.invalid/x");
        let (message, invalid) = panel.read_with(cx, |p, cx| {
            (
                p.message.clone().unwrap_or_default(),
                p.url.read(cx).invalid,
            )
        });
        assert_eq!(
            message,
            "Esta dirección no es de un addon. Revisa que esté completa."
        );
        assert!(invalid);
        // La casilla sigue marcada: corregir la dirección basta para reintentar.
        assert!(panel.read_with(cx, |p, _| p.accepted));
    }

    #[gpui::test]
    fn cancel_clears_the_field_and_the_box(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx);
        focus("addons/field", cx);
        cx.simulate_input("abc");
        click("addons/accept", cx);

        click("addons/cancel", cx);

        assert_eq!(typed(&panel, cx), "");
        assert!(!panel.read_with(cx, |p, _| p.accepted));
    }

    #[gpui::test]
    fn the_field_selects_and_pastes_an_address(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx);
        cx.update(|_, cx| {
            cx.write_to_clipboard(ClipboardItem::new_string(
                " https://addon.invalid/m \n".into(),
            ))
        });
        focus("addons/field", cx);
        cx.simulate_input("viejo");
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
        focus("addons/field", cx);
        cx.simulate_input(url);
        click("addons/accept", cx);
        click("addons/install", cx);

        // Cancelar el diálogo no deja nada a medias.
        click("addons/export", cx);
        cx.simulate_new_path_selection(|_| None);
        cx.run_until_parked();
        assert!(panel.read_with(cx, |p, _| p.busy.is_none() && p.notice.is_none()));

        click("addons/export", cx);
        cx.simulate_new_path_selection(|_| Some(path));
        cx.run_until_parked();
        let notice = |cx: &VisualTestContext| panel.read_with(cx, |p, _| p.notice.clone());
        assert_eq!(notice(cx).as_deref(), Some("Se exportó 1 addon."));
        assert!(std::fs::read_to_string(&json).unwrap().contains(url));

        click(&format!("addons/remove/{url}"), cx);
        click("addons/confirm", cx);
        click("addons/import", cx);
        assert!(!cx.did_prompt_for_paths(), "antes se aceptan los riesgos");
        assert_eq!(
            panel.read_with(cx, |p, _| p.message.clone()).as_deref(),
            Some("Marca «Entiendo los riesgos» para importar.")
        );

        click("addons/accept", cx);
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
    fn removing_asks_first_and_cancel_keeps_the_addon(cx: &mut TestAppContext) {
        let (panel, cx) = open(cx);
        focus("addons/field", cx);
        cx.simulate_input("https://addon.invalid/m");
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
        let (_, cx) = open(cx);
        focus("addons/field", cx);
        cx.simulate_input("x");
        for next in ["addons/accept", "addons/cancel"] {
            cx.simulate_keystrokes("down");
            cx.update(|window, cx| assert!(input::is_focused(next, window, cx), "{next}"));
        }
        // Enter alterna la casilla, como el botón principal del mando.
        focus("addons/accept", cx);
        cx.simulate_keystrokes("enter");
        assert!(painted("addons/install", cx));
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
        for text in ["Versión ", "Ofrece: ", "Para: "] {
            assert!(cx.debug_bounds(text).is_none(), "{text}");
        }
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
