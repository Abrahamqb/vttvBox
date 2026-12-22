//! Selección por dispositivo. El almacén nativo de GPUI mantiene la clave fuera de SQLite.
use crate::compose::{CREDENTIAL, ProviderServices, ProviderSetup};
use crate::input::{self, Spot};
use crate::messages::VAULT;
use crate::theme;
use crate::widgets::{
    button::button,
    text_field::{Submit, TextField},
};
use application::MetadataSource;
use gpui::{Context, Entity, EventEmitter, Task, Window, div, prelude::*};

pub struct MetadataPanel {
    setup: Option<ProviderSetup>,
    field: Entity<TextField>,
    pending: Option<Task<()>>,
    note: &'static str,
    pub source: MetadataSource,
}

impl EventEmitter<ProviderServices> for MetadataPanel {}

#[derive(Copy, Clone)]
enum Action {
    Cinemeta,
    Tmdb,
    Delete,
}

impl MetadataPanel {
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
        Self {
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
                }
                if matches!(action, Action::Delete) && saved.is_some() {
                    cx.update(|cx| cx.delete_credentials(CREDENTIAL))
                        .await
                        .map_err(|_| VAULT)?;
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
}

impl Render for MetadataPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active = match self.source {
            MetadataSource::Cinemeta => "Cinemeta",
            MetadataSource::Tmdb => "TMDB",
        };
        let control = |key: &'static str, label: &'static str, action, cx: &mut Context<Self>| {
            input::clickable(
                button(key, label, theme::selection_fill()),
                Spot::new(key),
                cx,
                move |this, _, _, cx| this.apply(action, cx),
            )
        };
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap_3()
            .child(format!("En uso: {active}"))
            .child(super::note(
                "Cinemeta muestra los textos en inglés. Con TMDB los ves en español.",
            ))
            .child(control(
                "settings/cinemeta",
                "Usar Cinemeta",
                Action::Cinemeta,
                cx,
            ))
            .child(super::note(
                "Para usar TMDB pega tu clave. Se guarda en el almacén de claves de tu sistema. \
                 Si ya tienes una, deja el campo vacío.",
            ))
            .child(div().w_full().child(self.field.clone()))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(control("settings/tmdb", "Activar TMDB", Action::Tmdb, cx))
                    .child(control(
                        "settings/delete-key",
                        "Quitar clave guardada",
                        Action::Delete,
                        cx,
                    )),
            )
            .child(super::note(self.note))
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
            // La clave no se queda en el campo.
            panel.read_with(cx, |panel, cx| assert_eq!(panel.field.read(cx).text(), ""));
        }
    }
}
