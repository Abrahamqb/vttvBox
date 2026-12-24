//! Selección por dispositivo. El almacén nativo de GPUI mantiene la clave fuera de SQLite.
use crate::compose::{CREDENTIAL, ProviderServices, ProviderSetup};
use crate::input::{self, Spot};
use crate::messages::{NO_KEY, VAULT};
use crate::theme;
use crate::widgets::{
    button::{button, confirm_button},
    collection_name,
    icon::{self, glyph},
    text_field::{Submit, TextField},
};
use application::MetadataSource;
use gpui::{
    Context, Div, Entity, EventEmitter, FontWeight, Stateful, Task, Window,
    accesskit::{Role, Toggled},
    anchored, div, point,
    prelude::*,
    px, rems, rgb,
};

const DIALOG: &str = "delete-key";

/// Panel del proveedor de metadatos (HU-104).
pub struct MetadataPanel {
    setup: Option<ProviderSetup>,
    field: Entity<TextField>,
    pending: Option<Task<()>>,
    note: &'static str,
    /// Hay una clave en el almacén del sistema. La de `TMDB_API_KEY` no cuenta.
    saved: bool,
    /// Se está preguntando si quitar la clave guardada.
    deleting: bool,
    /// Proveedor en uso.
    pub source: MetadataSource,
    /// El campo de la clave está a la vista.
    open: bool,
}

impl EventEmitter<ProviderServices> for MetadataPanel {}

#[derive(Copy, Clone)]
enum Action {
    Cinemeta,
    /// TMDB con la clave que ya hay.
    Tmdb,
    /// TMDB con la clave escrita en el campo.
    Key,
    Delete,
}

impl MetadataPanel {
    /// Crea el panel; sin `setup` no se puede cambiar de proveedor.
    pub fn new(setup: Option<ProviderSetup>, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextField::secret("settings/tmdb-key", "Tu clave de TMDB", cx));
        cx.subscribe(&field, |this, _, _: &Submit, cx| {
            this.apply(Action::Key, cx)
        })
        .detach();
        let source = setup
            .as_ref()
            .map(ProviderSetup::source)
            .unwrap_or_default();
        let read = cx.read_credentials(CREDENTIAL);
        cx.spawn(async move |this, cx| {
            // Un almacén que no se puede leer no se avisa aquí: lo dirá la acción que lo use.
            if let Ok(Some(_)) = read.await {
                this.update(cx, |this, cx| {
                    this.saved = true;
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        Self {
            open: false,
            saved: false,
            deleting: false,
            field,
            setup,
            source,
            pending: None,
            note: "",
        }
    }

    fn apply(&mut self, action: Action, cx: &mut Context<Self>) {
        if self.pending.is_some() {
            return;
        }
        let Some(setup) = self.setup.clone() else {
            return;
        };
        let source = match action {
            Action::Tmdb | Action::Key => MetadataSource::Tmdb,
            _ => MetadataSource::Cinemeta,
        };
        // Elegir el que ya está en uso no reconstruye el catálogo.
        if matches!(action, Action::Cinemeta | Action::Tmdb) && source == self.source {
            return;
        }
        let entered = match action {
            Action::Key => self.field.read(cx).text().trim().to_owned(),
            _ => String::new(),
        };
        if matches!(action, Action::Key) && entered.is_empty() {
            self.note = if self.source == MetadataSource::Tmdb {
                "Pega la clave nueva en el campo."
            } else {
                NO_KEY
            };
            cx.notify();
            return;
        }
        // La clave escrita no se queda en el campo una vez enviada.
        if matches!(action, Action::Key) {
            self.field.update(cx, |field, cx| field.set_text("", cx));
        }
        self.note = match action {
            Action::Tmdb | Action::Key => "Validando la clave…",
            _ => "Guardando…",
        };
        let read = matches!(action, Action::Delete | Action::Tmdb)
            .then(|| cx.read_credentials(CREDENTIAL));
        self.pending = Some(cx.spawn(async move |this, cx| {
            let result = async {
                let saved = match read {
                    None => None,
                    Some(task) => task
                        .await
                        .map_err(|_| VAULT)?
                        .map(|(_, bytes)| String::from_utf8(bytes).map_err(|_| VAULT))
                        .transpose()?,
                };
                // Sin ninguna clave no hay qué validar: se pide.
                if matches!(action, Action::Tmdb) && saved.is_none() && !setup.env_key {
                    return Ok(None);
                }
                let write = !entered.is_empty();
                let key = if write {
                    Some(entered.clone())
                } else {
                    saved.clone()
                };
                let factory = setup.clone();
                let provider = cx
                    .background_executor()
                    .spawn(async move { factory.build(source, key.as_deref(), true) })
                    .await?;
                if write {
                    cx.update(|cx| cx.write_credentials(CREDENTIAL, "tmdb", entered.as_bytes()))
                        .await
                        .map_err(|_| VAULT)?;
                    this.update(cx, |this, _| this.saved = true).ok();
                }
                if matches!(action, Action::Delete) && saved.is_some() {
                    cx.update(|cx| cx.delete_credentials(CREDENTIAL))
                        .await
                        .map_err(|_| VAULT)?;
                    this.update(cx, |this, _| this.saved = false).ok();
                }
                setup.save(provider.source)?;
                Ok::<_, &'static str>(Some(provider))
            }
            .await;
            this.update(cx, |this, cx| {
                this.pending = None;
                match result {
                    Ok(Some(provider)) => {
                        this.open = false;
                        this.note = "";
                        this.field.update(cx, |field, cx| field.set_text("", cx));
                        cx.emit(provider);
                    }
                    Ok(None) => this.open_field(cx),
                    Err(error) => this.note = error,
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
    }

    fn open_field(&mut self, cx: &mut Context<Self>) {
        if self.pending.is_none() {
            self.open = true;
            self.note = "";
            input::refocus("settings/tmdb-key", cx);
            cx.notify();
        }
    }

    fn close_field(&mut self, cx: &mut Context<Self>) {
        if self.pending.is_none() {
            self.open = false;
            self.note = "";
            self.field.update(cx, |field, cx| field.set_text("", cx));
            input::refocus("settings/tmdb", cx);
            cx.notify();
        }
    }

    fn ask_delete(&mut self, cx: &mut Context<Self>) {
        if self.pending.is_none() {
            self.deleting = true;
            input::open_dialog(DIALOG, cx);
            cx.notify();
        }
    }

    fn close_delete(&mut self, cx: &mut Context<Self>) {
        self.deleting = false;
        input::close_dialog(DIALOG, cx);
        cx.notify();
    }

    fn confirmation(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let modal = collection_name::modal(
            DIALOG,
            "¿Quitar tu clave de TMDB?".into(),
            div()
                .text_color(theme::text_secondary())
                .child(if self.source == MetadataSource::Tmdb {
                    "Volverás a Cinemeta, con los títulos y las sinopsis en inglés. Para usar \
                     TMDB otra vez tendrás que pegar la clave."
                } else {
                    "Para usar TMDB otra vez tendrás que pegar la clave."
                })
                .into_any_element(),
            "Quitar clave",
            true,
            None,
            |this, cx| {
                this.close_delete(cx);
                this.apply(Action::Delete, cx);
            },
            Self::close_delete,
            cx,
        );
        // El panel va dentro de la página: el velo se ancla a la ventana para taparla entera.
        let view = window.viewport_size();
        div().absolute().child(
            anchored()
                .position(point(px(0.), px(0.)))
                .child(div().relative().w(view.width).h(view.height).child(modal)),
        )
    }

    /// Tarjeta de un proveedor: entera es un solo control, con una muestra de cómo se lee un
    /// título en su idioma. La muestra son textos sin nodo propio: el lector no los recibe.
    fn card(&self, source: MetadataSource, cx: &mut Context<Self>) -> Stateful<Div> {
        let (key, action, name, detail, title, line) = match source {
            MetadataSource::Cinemeta => (
                "settings/cinemeta",
                Action::Cinemeta,
                "Cinemeta",
                "Textos en inglés, sin clave",
                "The Last Lighthouse",
                "A keeper finds a letter in the tide.",
            ),
            MetadataSource::Tmdb => (
                "settings/tmdb",
                Action::Tmdb,
                "TMDB",
                "Textos en español, con tu clave gratuita",
                "El último faro",
                "Un farero encuentra una carta en la marea.",
            ),
        };
        let current = self.source == source;
        let sample = div().flex().items_center().gap_3().child(poster()).child(
            div()
                .flex_1()
                .min_w_0()
                .text_sm()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(div().text_color(theme::text_secondary()).child(line)),
        );
        let in_use = current.then(|| {
            div()
                .flex()
                .items_center()
                .gap_1()
                .text_sm()
                .child(glyph(icon::CHECK, theme::ivory()))
                .child("En uso")
        });
        let about = div()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .gap_2()
                    .child(div().font_weight(FontWeight::BOLD).child(name))
                    .children(in_use),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(theme::text_secondary())
                    .child(detail),
            );
        let card = div()
            .id(key)
            .role(Role::RadioButton)
            .aria_label(format!("{name}. {detail}"))
            .aria_toggled(if current {
                Toggled::True
            } else {
                Toggled::False
            })
            // Dos al lado mientras quepan 16 rem por tarjeta; si no, una bajo otra.
            .flex_1()
            .flex_basis(rems(16.))
            .min_w_0()
            .flex()
            .flex_col()
            .justify_between()
            .gap_4()
            .p_4()
            .rounded_lg()
            .child(sample)
            .child(about);
        let card = if current {
            card.bg(theme::surface_2())
        } else {
            theme::pointer(card.bg(theme::surface_color()))
        };
        input::clickable(card, Spot::new(key), cx, move |this, _, _, cx| {
            this.apply(action, cx)
        })
    }

    /// El campo de la clave con sus botones.
    fn key_form(&self, cx: &mut Context<Self>) -> Div {
        let confirm = if self.source == MetadataSource::Tmdb {
            "Cambiar clave"
        } else {
            "Activar TMDB"
        };
        div()
            .self_stretch()
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .child(div().w_full().child(self.field.clone()))
            .children((!self.note.is_empty()).then(|| super::note(self.note)))
            .child(super::note(
                "La clave se guarda en el almacén de claves de tu sistema.",
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_4()
                    .child(input::clickable(
                        button("settings/tmdb-cancel", "Cancelar", theme::surface_2()),
                        Spot::new("settings/tmdb-cancel"),
                        cx,
                        |this, _, _, cx| this.close_field(cx),
                    ))
                    .child(input::clickable(
                        confirm_button("settings/tmdb-confirm", confirm),
                        Spot::new("settings/tmdb-confirm"),
                        cx,
                        |this, _, _, cx| this.apply(Action::Key, cx),
                    )),
            )
    }
}

/// Póster de la muestra: luna, cielo y mar. Es el mismo en las dos, porque lo que cambia con el
/// proveedor es el texto.
fn poster() -> Div {
    div()
        .flex_none()
        .w(rems(3.))
        .h(rems(4.5))
        .flex()
        .flex_col()
        .items_center()
        .justify_between()
        .pt_3()
        .rounded_md()
        .overflow_hidden()
        .bg(rgb(0x2F6F73))
        .child(div().size(rems(1.25)).rounded_full().bg(theme::ivory()))
        .child(
            div()
                .w_full()
                .h(rems(1.25))
                .rounded_b_md()
                .bg(rgb(0x1D4A4D)),
        )
}

impl Render for MetadataPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cards = div()
            .id("settings-provider")
            .role(Role::RadioGroup)
            .aria_label("Proveedor")
            .self_stretch()
            .flex()
            .flex_wrap()
            .gap_2()
            .child(self.card(MetadataSource::Cinemeta, cx))
            .child(self.card(MetadataSource::Tmdb, cx));
        // Abrir el campo: para cambiar la guardada, o para guardar una si vale la del entorno.
        let change =
            (!self.open && (self.saved || self.source == MetadataSource::Tmdb)).then(|| {
                let text = if self.saved {
                    "Cambiar clave de TMDB"
                } else {
                    "Guardar una clave"
                };
                input::clickable(
                    button("settings/change-key", text, theme::surface_2()),
                    Spot::new("settings/change-key"),
                    cx,
                    |this, _, _, cx| this.open_field(cx),
                )
            });
        // Con el campo abierto solo se decide sobre la clave nueva.
        let delete = (self.saved && !self.open).then(|| {
            input::clickable(
                button(
                    "settings/delete-key",
                    "Quitar clave guardada",
                    theme::surface_2(),
                ),
                Spot::new("settings/delete-key"),
                cx,
                |this, _, _, cx| this.ask_delete(cx),
            )
        });
        super::group("Proveedor")
            .w_full()
            .child(cards)
            .children(self.open.then(|| self.key_form(cx)))
            .children((!self.open && !self.note.is_empty()).then(|| super::note(self.note)))
            .child(
                div()
                    .pt_2()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .children(change)
                    .children(delete),
            )
            .when(self.deleting, |view| {
                view.child(self.confirmation(window, cx))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use infra_store::SqliteStore;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use wiremock::matchers::{path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    struct Page(Entity<MetadataPanel>);

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            input::root(div().size_full().child(self.0.clone()), cx)
        }
    }

    /// Panel en una ventana con teclado, sin clave en `TMDB_API_KEY`, con `source` en uso y con
    /// dónde guardar imágenes.
    fn page(
        source: MetadataSource,
        cx: &mut TestAppContext,
    ) -> (
        Entity<MetadataPanel>,
        ProviderSetup,
        &mut gpui::VisualTestContext,
    ) {
        use application::{ImageSpace, ManageSettings};
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let db = Arc::new(SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        // Sin imágenes pedidas no se toca la carpeta.
        let cache = infra_store::DiskImages::new("sin-uso".into());
        let images = ImageSpace::new(Arc::new(cache), ManageSettings::new(db.clone()));
        let mut setup = ProviderSetup::new(db.clone(), db).with_images(images);
        setup.env_key = false;
        setup.save(source).unwrap();
        let checked = setup.clone();
        let (page, cx) =
            cx.add_window_view(|_, cx| Page(cx.new(|cx| MetadataPanel::new(Some(setup), cx))));
        cx.run_until_parked();
        let panel = page.read_with(cx, |page, _| page.0.clone());
        (panel, checked, cx)
    }

    fn press(key: &str, cx: &mut gpui::VisualTestContext) {
        cx.update(|window, cx| input::focus_for_test(key, window, cx));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
    }

    fn painted(key: &str, cx: &mut gpui::VisualTestContext) -> bool {
        cx.update(|_, cx| input::is_painted_for_test(key, cx))
    }

    fn focused(key: &str, cx: &mut gpui::VisualTestContext) {
        cx.update(|window, cx| assert!(input::is_focused(key, window, cx), "{key}"));
    }

    #[gpui::test]
    fn only_the_actions_that_apply_are_shown(cx: &mut TestAppContext) {
        let (panel, _, cx) = page(MetadataSource::Cinemeta, cx);

        // (con TMDB, con clave guardada) y qué se ve: «Cambiar clave» y «Quitar clave guardada».
        for (tmdb, saved) in [(false, false), (false, true), (true, true), (true, false)] {
            panel.update(cx, |panel, cx| {
                panel.source = match tmdb {
                    true => MetadataSource::Tmdb,
                    false => MetadataSource::Cinemeta,
                };
                panel.saved = saved;
                cx.notify();
            });
            cx.run_until_parked();
            let shown = [
                "settings/cinemeta",
                "settings/tmdb",
                "settings/tmdb-key",
                "settings/change-key",
                "settings/delete-key",
                // El espacio para imágenes vive en Almacenamiento (CA-101.1).
                "settings/images/512",
            ]
            .map(|key| painted(key, cx));
            let expected = [true, true, false, saved || tmdb, saved, false];
            assert_eq!(shown, expected, "tmdb {tmdb}, guardada {saved}");
        }

        // Con las flechas, que es lo mismo que hace el mando, se llega a cambiar y a quitar.
        panel.update(cx, |panel, cx| {
            panel.saved = true;
            cx.notify();
        });
        cx.run_until_parked();
        cx.update(|window, cx| input::focus_for_test("settings/cinemeta", window, cx));
        cx.simulate_keystrokes("down");
        focused("settings/delete-key", cx);
        cx.simulate_keystrokes("left");
        focused("settings/change-key", cx);

        // Con TMDB en uso no se revalida ni se reconstruye el catálogo.
        panel.update(cx, |panel, cx| {
            panel.source = MetadataSource::Tmdb;
            panel.apply(Action::Tmdb, cx);
            assert!(panel.pending.is_none());
            panel.apply(Action::Key, cx);
            assert!(panel.pending.is_none());
            assert_eq!(panel.note, "Pega la clave nueva en el campo.");
        });
    }

    #[gpui::test]
    fn choosing_tmdb_without_a_key_opens_the_focused_field(cx: &mut TestAppContext) {
        let (panel, setup, cx) = page(MetadataSource::Cinemeta, cx);
        assert!(!painted("settings/tmdb-key", cx));
        // Las dos tarjetas se recorren con las flechas, que es lo mismo que hace el mando.
        cx.update(|window, cx| input::focus_for_test("settings/cinemeta", window, cx));
        cx.simulate_keystrokes("right");
        focused("settings/tmdb", cx);
        cx.simulate_keystrokes("left");
        focused("settings/cinemeta", cx);
        cx.simulate_keystrokes("right enter");
        cx.run_until_parked();
        focused("settings/tmdb-key", cx);
        assert_eq!(setup.source(), MetadataSource::Cinemeta);

        cx.simulate_input("a-medias");
        // Volver a la tarjeta lleva al campo sin perder lo escrito.
        press("settings/tmdb", cx);
        focused("settings/tmdb-key", cx);
        panel.read_with(cx, |panel, cx| {
            assert_eq!(panel.field.read(cx).text(), "a-medias")
        });
        cx.simulate_keystrokes("down");
        focused("settings/tmdb-confirm", cx);
        cx.simulate_keystrokes("left");
        focused("settings/tmdb-cancel", cx);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(!painted("settings/tmdb-key", cx));
        focused("settings/tmdb", cx);
        panel.read_with(cx, |panel, cx| assert_eq!(panel.field.read(cx).text(), ""));
    }

    #[gpui::test]
    fn cinemeta_is_chosen_with_one_action(cx: &mut TestAppContext) {
        let (panel, setup, cx) = page(MetadataSource::Tmdb, cx);
        let switched = Arc::new(AtomicUsize::new(0));
        let count = switched.clone();
        cx.update(|_, cx| {
            cx.subscribe(&panel, move |_, _: &ProviderServices, _| {
                count.fetch_add(1, Ordering::SeqCst);
            })
            .detach();
        });
        // Sin clave guardada y con TMDB en uso se ofrece guardar una.
        press("settings/change-key", cx);
        focused("settings/tmdb-key", cx);
        press("settings/cinemeta", cx);
        assert_eq!(setup.source(), MetadataSource::Cinemeta);
        assert_eq!(switched.load(Ordering::SeqCst), 1);
        assert!(!painted("settings/tmdb-key", cx));
    }

    #[gpui::test]
    fn the_saved_key_is_only_deleted_after_confirming(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let db = Arc::new(SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let setup = ProviderSetup::new(db.clone(), db);
        let (page, cx) =
            cx.add_window_view(|_, cx| Page(cx.new(|cx| MetadataPanel::new(Some(setup), cx))));
        let panel = page.read_with(cx, |page, _| page.0.clone());
        let deletions = Arc::new(AtomicUsize::new(0));
        let count = deletions.clone();
        cx.update(|_, cx| {
            cx.subscribe(&panel, move |_, _: &ProviderServices, _| {
                count.fetch_add(1, Ordering::SeqCst);
            })
            .detach();
        });
        panel.update(cx, |panel, cx| {
            panel.saved = true;
            cx.notify();
        });
        cx.run_until_parked();
        // Enter en el foco inicial cancela, Escape también, y solo «Quitar clave» borra.
        for (keys, deleted) in [("enter", 0), ("escape", 0), ("right enter", 1)] {
            cx.update(|window, cx| input::focus_for_test("settings/delete-key", window, cx));
            cx.simulate_keystrokes("enter");
            cx.run_until_parked();
            assert!(cx.update(|_, cx| input::has_dialog_for_test(DIALOG, cx)));
            assert_eq!(deletions.load(Ordering::SeqCst), 0, "aún no se confirmó");
            cx.simulate_keystrokes(keys);
            cx.run_until_parked();
            assert!(!cx.update(|_, cx| input::has_dialog_for_test(DIALOG, cx)));
            assert_eq!(deletions.load(Ordering::SeqCst), deleted, "{keys}");
        }
    }

    #[gpui::test]
    fn a_rejected_key_keeps_the_provider_and_an_accepted_one_switches(cx: &mut TestAppContext) {
        let runtime = tokio::runtime::Runtime::new().unwrap();
        let server = runtime.block_on(async {
            let server = MockServer::start().await;
            Mock::given(path("/authentication"))
                .and(query_param("api_key", "buena"))
                .respond_with(
                    ResponseTemplate::new(200).set_body_raw(r#"{"success":true}"#, "text/json"),
                )
                .mount(&server)
                .await;
            Mock::given(path("/authentication"))
                .respond_with(ResponseTemplate::new(401))
                .mount(&server)
                .await;
            server
        });
        let db = Arc::new(SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let mut setup = ProviderSetup::new(db.clone(), db);
        setup.tmdb_api = server.uri();
        let checked = setup.clone();
        let (panel, cx) = cx.add_window_view(|_, cx| MetadataPanel::new(Some(setup), cx));
        let switched = Arc::new(AtomicUsize::new(0));
        let count = switched.clone();
        cx.update(|_, cx| {
            cx.subscribe(&panel, move |_, _: &ProviderServices, _| {
                count.fetch_add(1, Ordering::SeqCst);
            })
            .detach();
        });

        for (key, note, events, source) in [
            (
                "mala",
                "TMDB no aceptó esa clave. Revísala e inténtalo de nuevo.",
                0,
                MetadataSource::Cinemeta,
            ),
            ("buena", "", 1, MetadataSource::Tmdb),
        ] {
            panel.update(cx, |panel, cx| {
                panel.open = true;
                panel.field.update(cx, |field, cx| field.set_text(key, cx));
                panel.apply(Action::Key, cx);
            });
            cx.run_until_parked();
            assert_eq!(panel.read_with(cx, |panel, _| panel.note), note);
            assert_eq!(switched.load(Ordering::SeqCst), events);
            assert_eq!(checked.source(), source);
            // Rechazada, el campo sigue abierto con el motivo; aceptada, se cierra.
            assert_eq!(panel.read_with(cx, |panel, _| panel.open), events == 0);
            // Solo la clave aceptada queda guardada.
            assert_eq!(panel.read_with(cx, |panel, _| panel.saved), events == 1);
            // La clave no se queda en el campo.
            panel.read_with(cx, |panel, cx| assert_eq!(panel.field.read(cx).text(), ""));
        }
    }
}
