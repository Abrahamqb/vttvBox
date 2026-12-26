//! La clave de TMDB. El almacén nativo de GPUI la mantiene fuera de SQLite.
use crate::compose::{CREDENTIAL, Provided, ProviderSetup};
use crate::input::{self, Spot};
use crate::messages::VAULT;
use crate::theme;
use crate::widgets::{
    button::{button, confirm_button},
    collection_name,
    text_field::{Submit, TextField},
};
use gpui::{
    Context, Div, Entity, EventEmitter, Task, Window, anchored, div, point, prelude::*, px,
};

const DIALOG: &str = "delete-key";

/// Panel de la clave de TMDB (HU-123).
pub struct MetadataPanel {
    setup: Option<ProviderSetup>,
    field: Entity<TextField>,
    pending: Option<Task<()>>,
    note: &'static str,
    /// Hay una clave en el almacén del sistema. La de la aplicación no cuenta.
    saved: bool,
    /// Se está preguntando si quitar la clave guardada.
    deleting: bool,
    /// El campo de la clave está a la vista.
    open: bool,
}

impl EventEmitter<Provided> for MetadataPanel {}

#[derive(Copy, Clone)]
enum Action {
    /// Usar la clave escrita en el campo.
    Key,
    /// Quitar la guardada y volver a la de la aplicación.
    Delete,
}

impl MetadataPanel {
    /// Crea el panel; sin `setup` no se puede cambiar la clave.
    pub fn new(setup: Option<ProviderSetup>, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextField::secret("settings/tmdb-key", "Tu clave de TMDB", cx));
        cx.subscribe(&field, |this, _, _: &Submit, cx| {
            this.apply(Action::Key, cx)
        })
        .detach();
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
        let entered = self.field.read(cx).text().trim().to_owned();
        if matches!(action, Action::Key) {
            if entered.is_empty() {
                self.note = "Introduce una clave de API de TMDB.";
                cx.notify();
                return;
            }
            // La clave escrita no se queda en el campo una vez enviada.
            self.field.update(cx, |field, cx| field.set_text("", cx));
        }
        self.note = match action {
            Action::Key => "Validando la clave…",
            Action::Delete => "Guardando…",
        };
        self.pending = Some(cx.spawn(async move |this, cx| {
            let result: Result<Provided, &'static str> = async {
                match action {
                    Action::Key => {
                        let (setup, key) = (setup.clone(), entered.clone());
                        let provider = cx
                            .background_executor()
                            .spawn(async move { setup.build(Some(&key), true) })
                            .await?;
                        cx.update(|cx| {
                            cx.write_credentials(CREDENTIAL, "tmdb", entered.as_bytes())
                        })
                        .await
                        .map_err(|_| VAULT)?;
                        Ok(Ok(provider))
                    }
                    Action::Delete => {
                        cx.update(|cx| cx.delete_credentials(CREDENTIAL))
                            .await
                            .map_err(|_| VAULT)?;
                        // Sin clave de la aplicación el catálogo pasa a decir que falta una.
                        Ok(setup.build(None, false))
                    }
                }
            }
            .await;
            this.update(cx, |this, cx| {
                this.pending = None;
                match result {
                    Ok(provider) => {
                        this.saved = matches!(action, Action::Key);
                        this.open = false;
                        this.note = "";
                        cx.emit(provider);
                    }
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
            input::refocus("settings/change-key", cx);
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
            "¿Quitar la clave de TMDB?".into(),
            div()
                .text_color(theme::text_secondary())
                .child(if self.app_key() {
                    "Se usará la clave de la aplicación."
                } else {
                    "El catálogo no cargará hasta que añadas otra."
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

    /// Si la aplicación trae su propia clave.
    fn app_key(&self) -> bool {
        self.setup.as_ref().is_some_and(|setup| setup.app_key)
    }

    /// El campo de la clave con sus botones.
    fn key_form(&self, cx: &mut Context<Self>) -> Div {
        div()
            .self_stretch()
            .flex()
            .flex_col()
            .items_start()
            .gap_2()
            .child(div().w_full().child(self.field.clone()))
            .children((!self.note.is_empty()).then(|| super::note(self.note)))
            .child(super::note(
                "Se guarda en el almacén de credenciales del sistema.",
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
                        confirm_button("settings/tmdb-confirm", "Guardar clave"),
                        Spot::new("settings/tmdb-confirm"),
                        cx,
                        |this, _, _, cx| this.apply(Action::Key, cx),
                    )),
            )
    }
}

impl Render for MetadataPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = if self.saved {
            "Metadatos en español. En uso: tu clave de API."
        } else if self.app_key() {
            "Metadatos en español. En uso: la clave de API de la aplicación."
        } else {
            "Metadatos en español. Falta una clave de API."
        };
        let change = (!self.open).then(|| {
            let text = if self.saved {
                "Cambiar clave"
            } else {
                "Usar una clave propia"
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
        super::group("TMDB")
            .w_full()
            .child(super::note(state))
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

    /// Panel en una ventana con teclado. `app_key`: si la aplicación trae su propia clave.
    fn page(
        app_key: bool,
        cx: &mut TestAppContext,
    ) -> (Entity<MetadataPanel>, &mut gpui::VisualTestContext) {
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let db = Arc::new(SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let mut setup = ProviderSetup::new(db);
        setup.app_key = app_key;
        let (page, cx) =
            cx.add_window_view(|_, cx| Page(cx.new(|cx| MetadataPanel::new(Some(setup), cx))));
        cx.run_until_parked();
        let panel = page.read_with(cx, |page, _| page.0.clone());
        (panel, cx)
    }

    /// Cuenta los cambios de clave: con catálogo y sin él.
    fn changes(
        panel: &Entity<MetadataPanel>,
        cx: &mut gpui::VisualTestContext,
    ) -> Arc<[AtomicUsize; 2]> {
        let seen = Arc::new([AtomicUsize::new(0), AtomicUsize::new(0)]);
        let count = seen.clone();
        cx.update(|_, cx| {
            cx.subscribe(panel, move |_, provider: &Provided, _| {
                count[usize::from(provider.is_err())].fetch_add(1, Ordering::SeqCst);
            })
            .detach();
        });
        seen
    }

    fn painted(key: &str, cx: &mut gpui::VisualTestContext) -> bool {
        cx.update(|_, cx| input::is_painted_for_test(key, cx))
    }

    fn focused(key: &str, cx: &mut gpui::VisualTestContext) {
        cx.update(|window, cx| assert!(input::is_focused(key, window, cx), "{key}"));
    }

    fn save(panel: &Entity<MetadataPanel>, cx: &mut gpui::VisualTestContext) {
        panel.update(cx, |panel, cx| {
            panel.saved = true;
            cx.notify();
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn the_field_opens_and_closes_and_only_a_saved_key_can_be_removed(cx: &mut TestAppContext) {
        let (panel, cx) = page(true, cx);
        assert!(painted("settings/change-key", cx));
        assert!(!painted("settings/tmdb-key", cx) && !painted("settings/delete-key", cx));

        cx.update(|window, cx| input::focus_for_test("settings/change-key", window, cx));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        focused("settings/tmdb-key", cx);
        panel.update(cx, |panel, cx| {
            panel.apply(Action::Key, cx);
            assert!(panel.pending.is_none(), "sin clave no hay qué validar");
            assert_eq!(panel.note, "Introduce una clave de API de TMDB.");
        });
        cx.simulate_input("a-medias");
        // Con las flechas, que es lo mismo que hace el mando.
        cx.simulate_keystrokes("down");
        focused("settings/tmdb-confirm", cx);
        cx.simulate_keystrokes("left");
        focused("settings/tmdb-cancel", cx);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(!painted("settings/tmdb-key", cx));
        focused("settings/change-key", cx);
        panel.read_with(cx, |panel, cx| assert_eq!(panel.field.read(cx).text(), ""));

        save(&panel, cx);
        cx.simulate_keystrokes("right");
        focused("settings/delete-key", cx);
    }

    /// CA-123.6: sin clave de la aplicación el catálogo se queda sin proveedor y lo dice.
    #[gpui::test]
    fn the_saved_key_is_only_deleted_after_confirming(cx: &mut TestAppContext) {
        let (panel, cx) = page(false, cx);
        let seen = changes(&panel, cx);
        save(&panel, cx);
        // Enter en el foco inicial cancela, Escape también, y solo «Quitar clave» borra.
        for (keys, deleted) in [("enter", 0), ("escape", 0), ("right enter", 1)] {
            cx.update(|window, cx| input::focus_for_test("settings/delete-key", window, cx));
            cx.simulate_keystrokes("enter");
            cx.run_until_parked();
            assert!(cx.update(|_, cx| input::has_dialog_for_test(DIALOG, cx)));
            assert_eq!(seen[1].load(Ordering::SeqCst), 0, "aún no se confirmó");
            cx.simulate_keystrokes(keys);
            cx.run_until_parked();
            assert!(!cx.update(|_, cx| input::has_dialog_for_test(DIALOG, cx)));
            assert_eq!(seen[1].load(Ordering::SeqCst), deleted, "{keys}");
        }
        assert!(!panel.read_with(cx, |panel, _| panel.saved));
        assert!(!painted("settings/delete-key", cx));
    }

    #[gpui::test]
    fn a_rejected_key_changes_nothing_and_an_accepted_one_is_saved(cx: &mut TestAppContext) {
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
        let mut setup = ProviderSetup::new(db);
        setup.tmdb_api = server.uri();
        let (panel, cx) = cx.add_window_view(|_, cx| MetadataPanel::new(Some(setup), cx));
        let seen = changes(&panel, cx);

        for (key, note, events) in [
            (
                "mala",
                "TMDB no aceptó esa clave. Revísala e inténtalo de nuevo.",
                0,
            ),
            ("buena", "", 1),
        ] {
            panel.update(cx, |panel, cx| {
                panel.open = true;
                panel.field.update(cx, |field, cx| field.set_text(key, cx));
                panel.apply(Action::Key, cx);
            });
            cx.run_until_parked();
            assert_eq!(panel.read_with(cx, |panel, _| panel.note), note);
            assert_eq!(seen[0].load(Ordering::SeqCst), events);
            // Rechazada, el campo sigue abierto con el motivo; aceptada, se cierra.
            assert_eq!(panel.read_with(cx, |panel, _| panel.open), events == 0);
            // Solo la clave aceptada queda guardada.
            assert_eq!(panel.read_with(cx, |panel, _| panel.saved), events == 1);
            // La clave no se queda en el campo.
            panel.read_with(cx, |panel, cx| assert_eq!(panel.field.read(cx).text(), ""));
        }
    }
}
