//! Selección por dispositivo. El almacén nativo de GPUI mantiene la clave fuera de SQLite.
use crate::compose::{CREDENTIAL, ProviderServices, ProviderSetup};
use crate::input::{self, Spot};
use crate::messages::VAULT;
use crate::theme;
use crate::widgets::{
    button::{RING_ROOM, button},
    collection_name,
    selectable::chip,
    text_field::{Submit, TextField},
};
use application::{IMAGE_CHOICES_MB, MetadataSource};
use gpui::{
    Context, Div, Entity, EventEmitter, Task, Window, anchored, div, point, prelude::*, px,
};

const DIALOG: &str = "delete-key";

/// Panel del proveedor de metadatos y de las imágenes guardadas.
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
    /// Espacio para imágenes elegido, en MB. `None` si no hay dónde guardarlas.
    image_mb: Option<u32>,
    resizing: Option<Task<()>>,
}

impl EventEmitter<ProviderServices> for MetadataPanel {}

#[derive(Copy, Clone)]
enum Action {
    Cinemeta,
    Tmdb,
    Delete,
}

impl MetadataPanel {
    /// Crea el panel; sin `setup` no se puede cambiar de proveedor.
    pub fn new(setup: Option<ProviderSetup>, cx: &mut Context<Self>) -> Self {
        let field = cx.new(|cx| TextField::secret("settings/tmdb-key", "Tu clave de TMDB", cx));
        cx.subscribe(&field, |this, _, _: &Submit, cx| {
            this.apply(Action::Tmdb, cx)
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
        let image_mb = setup
            .as_ref()
            .and_then(|setup| setup.images.as_ref())
            .map(|images| images.mb());
        Self {
            image_mb,
            resizing: None,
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
            Action::Tmdb => MetadataSource::Tmdb,
            _ => MetadataSource::Cinemeta,
        };
        let entered = self.field.read(cx).text().trim().to_owned();
        // Con TMDB en uso el campo solo sirve para cambiar la clave: vacío no hay nada que hacer.
        if matches!(action, Action::Tmdb)
            && self.source == MetadataSource::Tmdb
            && entered.is_empty()
        {
            self.note = "Pega la clave nueva en el campo.";
            cx.notify();
            return;
        }
        self.field.update(cx, |field, cx| field.set_text("", cx));
        self.note = match action {
            Action::Tmdb => "Validando la clave…",
            _ => "Guardando…",
        };
        let read = (matches!(action, Action::Delete)
            || matches!(action, Action::Tmdb) && entered.is_empty())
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
                let write = matches!(action, Action::Tmdb) && !entered.is_empty();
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
                Ok::<_, &'static str>(provider)
            }
            .await;
            this.update(cx, |this, cx| {
                this.pending = None;
                match result {
                    Ok(provider) => cx.emit(provider),
                    Err(error) => this.note = error,
                }
                cx.notify();
            })
            .ok();
        }));
        cx.notify();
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

    fn choose_space(&mut self, mb: u32, cx: &mut Context<Self>) {
        let images = self.setup.as_ref().and_then(|setup| setup.images.clone());
        let (Some(images), None) = (images, &self.resizing) else {
            return;
        };
        self.resizing = Some(cx.spawn(async move |this, cx| {
            // Bajar el tope borra archivos: fuera del hilo de la interfaz.
            let result = cx
                .background_executor()
                .spawn(async move { images.set_mb(mb) })
                .await;
            this.update(cx, |this, cx| {
                this.resizing = None;
                match result {
                    Ok(()) => {
                        this.image_mb = Some(mb);
                        this.note = "";
                    }
                    Err(error) => {
                        tracing::warn!(%error, "no se pudo guardar el espacio para imágenes");
                        this.note = "No se pudo guardar tu elección en este dispositivo.";
                    }
                }
                cx.notify();
            })
            .ok();
        }));
    }

    fn image_space(&self, chosen: u32, cx: &mut Context<Self>) -> Div {
        let choices = IMAGE_CHOICES_MB.map(|mb| {
            let label = match mb {
                1024.. => format!("{} GB", mb / 1024),
                _ => format!("{mb} MB"),
            };
            input::clickable(
                chip(format!("settings-images-{mb}"), label, mb == chosen),
                Spot::new(format!("settings/images/{mb}")),
                cx,
                move |this, _, _, cx| this.choose_space(mb, cx),
            )
        });
        super::group("Espacio para imágenes")
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .ml(px(-RING_ROOM))
                    .children(choices),
            )
            .child(super::note(
                "Se guardan para no descargarlas cada vez. Al llegar al límite se borran primero \
                 las que llevas más tiempo sin ver.",
            ))
    }
}

impl Render for MetadataPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active = match self.source {
            MetadataSource::Cinemeta => "Cinemeta",
            MetadataSource::Tmdb => "TMDB",
        };
        let control = |key: &'static str, label: &'static str, action, cx: &mut Context<Self>| {
            input::clickable(
                button(key, label, theme::surface_2()),
                Spot::new(key),
                cx,
                move |this, _, _, cx| this.apply(action, cx),
            )
        };
        let tmdb = self.source == MetadataSource::Tmdb;
        let (activate, key_note) = match (tmdb, self.saved) {
            (false, false) => (
                "Activar TMDB",
                "Para usar TMDB, pega tu clave y pulsa «Activar TMDB». Se guarda en el almacén \
                 de claves de tu sistema. Si la tienes en TMDB_API_KEY, deja el campo vacío.",
            ),
            (false, true) => (
                "Activar TMDB",
                "Tu clave de TMDB ya está guardada. Para usarla, deja el campo vacío y pulsa \
                 «Activar TMDB». Si pegas otra, la sustituye.",
            ),
            (true, false) => (
                "Guardar clave",
                "TMDB está activo. Si pegas una clave y pulsas «Guardar clave», se guarda en el \
                 almacén de claves de tu sistema.",
            ),
            (true, true) => (
                "Cambiar clave",
                "Tu clave está guardada en el almacén de claves de tu sistema. Para cambiarla, \
                 pega la nueva y pulsa «Cambiar clave». Si la quitas, vuelves a Cinemeta.",
            ),
        };
        let provider = super::group("Proveedor en uso")
            .child(active)
            .child(super::note(if tmdb {
                "Cinemeta no necesita clave y muestra los títulos y las sinopsis en inglés."
            } else {
                "Cinemeta muestra los títulos y las sinopsis en inglés. Con TMDB los ves en español."
            }))
            .when(tmdb, |view| {
                view.child(control(
                    "settings/cinemeta",
                    "Usar Cinemeta",
                    Action::Cinemeta,
                    cx,
                ))
            });
        let key = super::group("Clave de TMDB")
            .w_full()
            .child(super::note(key_note))
            .child(div().w_full().child(self.field.clone()))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(control("settings/tmdb", activate, Action::Tmdb, cx))
                    .when(self.saved, |row| {
                        row.child(input::clickable(
                            button(
                                "settings/delete-key",
                                "Quitar clave guardada",
                                theme::surface_2(),
                            ),
                            Spot::new("settings/delete-key"),
                            cx,
                            |this, _, _, cx| this.ask_delete(cx),
                        ))
                    }),
            )
            .child(super::note(self.note));
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_6()
            .child(provider)
            .child(key)
            .children(self.image_mb.map(|mb| self.image_space(mb, cx)))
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

    #[gpui::test]
    fn the_image_space_is_chosen_with_the_keyboard_and_remembered(cx: &mut TestAppContext) {
        use application::{ImageSpace, ManageSettings};
        cx.update(|cx| cx.bind_keys(input::actions::bindings()));
        let db = Arc::new(SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let settings = ManageSettings::new(db.clone());
        // Sin imágenes pedidas no se toca la carpeta.
        let cache = infra_store::DiskImages::new("sin-uso".into());
        let setup = ProviderSetup::new(db.clone(), db)
            .with_images(ImageSpace::new(Arc::new(cache), settings.clone()));
        let (page, cx) =
            cx.add_window_view(|_, cx| Page(cx.new(|cx| MetadataPanel::new(Some(setup), cx))));
        cx.run_until_parked();
        let panel = page.read_with(cx, |page, _| page.0.clone());
        assert_eq!(panel.read_with(cx, |panel, _| panel.image_mb), Some(512));
        cx.update(|window, cx| input::focus_for_test("settings/images/1024", window, cx));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(panel.read_with(cx, |panel, _| panel.image_mb), Some(1024));
        assert_eq!(settings.image_mb(), Ok(Some(1024)));
        cx.update(|window, cx| assert!(input::is_focused("settings/images/1024", window, cx)));
    }

    #[gpui::test]
    fn only_the_actions_that_apply_are_shown(cx: &mut TestAppContext) {
        let db = Arc::new(SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let setup = ProviderSetup::new(db.clone(), db);
        let (page, cx) =
            cx.add_window_view(|_, cx| Page(cx.new(|cx| MetadataPanel::new(Some(setup), cx))));
        cx.run_until_parked();
        let panel = page.read_with(cx, |page, _| page.0.clone());

        // (con TMDB, con clave guardada) y qué se ve: «Usar Cinemeta» y «Quitar clave guardada».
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
            let shown = cx.update(|_, cx| {
                ["settings/cinemeta", "settings/delete-key", "settings/tmdb"]
                    .map(|key| input::is_painted_for_test(key, cx))
            });
            assert_eq!(shown, [tmdb, saved, true], "tmdb {tmdb}, guardada {saved}");
        }

        // Con TMDB en uso y el campo vacío no se revalida ni se reconstruye el catálogo.
        panel.update(cx, |panel, cx| {
            panel.source = MetadataSource::Tmdb;
            panel.apply(Action::Tmdb, cx);
            assert!(panel.pending.is_none());
            assert_eq!(panel.note, "Pega la clave nueva en el campo.");
        });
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
            ("buena", "Validando la clave…", 1, MetadataSource::Tmdb),
        ] {
            panel.update(cx, |panel, cx| {
                panel.field.update(cx, |field, cx| field.set_text(key, cx));
                panel.apply(Action::Tmdb, cx);
            });
            cx.run_until_parked();
            assert_eq!(panel.read_with(cx, |panel, _| panel.note), note);
            assert_eq!(switched.load(Ordering::SeqCst), events);
            assert_eq!(checked.source(), source);
            // Solo la clave aceptada queda guardada.
            assert_eq!(panel.read_with(cx, |panel, _| panel.saved), events == 1);
            // La clave no se queda en el campo.
            panel.read_with(cx, |panel, cx| assert_eq!(panel.field.read(cx).text(), ""));
        }
    }
}
