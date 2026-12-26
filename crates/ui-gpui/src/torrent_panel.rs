//! Motor de torrents (HU-07, AD-34): el control de su estado (Fuentes) y, aparte, el aviso
//! antes de activarlo. Sin lógica de negocio: llama al caso de uso `Torrents`.

use crate::input::{self, Spot};
use crate::screens::library::Languages;
use crate::settings::{checkbox, group, label, rows, switch};
use crate::theme;
use crate::widgets::button::{RING_ROOM, button, confirm_button};
use crate::widgets::collection_name::{actions, card, scrim};
use crate::widgets::selectable::chip;
use application::{CACHE_CHOICES_GB, TORRENT_WARNING, TorrentError, Torrents};
use gpui::{ClickEvent, Context, Div, FontWeight, Window, div, prelude::*, px, rems};

/// Estado del motor de torrents en la interfaz.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Engine {
    /// Apagado.
    Off,
    /// Se muestra el aviso y se espera la respuesta del usuario (CA-07.1).
    Asking,
    /// Encendiéndose.
    Starting,
    /// Encendido.
    On,
    /// Apagándose.
    Stopping,
    /// No arrancó, con el texto que se muestra.
    Failed(String),
}

/// Nombre del diálogo del aviso, para contener el foco en él.
pub(crate) const DIALOG: &str = "torrents";

/// Panel que pide el consentimiento y enciende o apaga el motor de torrents.
pub struct TorrentPanel {
    service: Result<Torrents, String>,
    engine: Engine,
    /// La casilla «Mantener siempre activo» del aviso; se guarda al aceptar (CA-07.6).
    keep: bool,
}

impl TorrentPanel {
    /// Crea el panel con el estado real del motor. Con un error en `service` muestra su texto.
    pub fn new(service: Result<Torrents, String>) -> Self {
        // Cambiar de proveedor crea otra vista sin apagar el motor.
        let on = service.as_ref().is_ok_and(Torrents::is_on);
        Self {
            service,
            engine: if on { Engine::On } else { Engine::Off },
            keep: false,
        }
    }

    /// Enciende el motor sin preguntar si la persona lo pidió al aceptar el aviso (CA-07.6).
    pub fn resume(&mut self, cx: &mut Context<Self>) {
        if self.engine == Engine::Off && self.service.as_ref().is_ok_and(Torrents::always_on) {
            self.start(cx);
        }
    }

    /// Estado del motor.
    pub const fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Caso de uso de torrents, si está disponible.
    pub fn torrents(&self) -> Option<Torrents> {
        self.service.clone().ok()
    }

    /// Muestra el aviso; activar el motor exige aceptarlo (CA-07.1, CA-08.3).
    pub fn ask(&mut self, cx: &mut Context<Self>) {
        if matches!(self.engine, Engine::Off | Engine::Failed(_)) {
            self.engine = Engine::Asking;
            self.keep = self.service.as_ref().is_ok_and(Torrents::always_on);
            input::open_dialog(DIALOG, cx);
            cx.notify();
        }
    }

    /// Rechaza el aviso: el motor sigue apagado.
    pub(crate) fn reject(&mut self, cx: &mut Context<Self>) {
        input::close_dialog(DIALOG, cx);
        self.engine = Engine::Off;
        cx.notify();
    }

    /// Acepta el aviso y enciende el motor. Recuerda si se pidió que se encienda siempre.
    pub(crate) fn accept(&mut self, cx: &mut Context<Self>) {
        if self.service.is_err() {
            return;
        }
        input::close_dialog(DIALOG, cx);
        self.set_always_on(self.keep);
        self.start(cx);
    }

    fn set_always_on(&self, on: bool) {
        if let Ok(service) = &self.service
            && let Err(error) = service.set_always_on(on)
        {
            tracing::warn!(%error, "no se pudo guardar si el motor de torrents sigue activo");
        }
    }

    fn start(&mut self, cx: &mut Context<Self>) {
        let Ok(service) = self.service.clone() else {
            return;
        };
        self.engine = Engine::Starting;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { service.turn_on() })
                .await;
            this.update(cx, |panel, cx| {
                panel.engine = match result {
                    Ok(()) => Engine::On,
                    Err(error) => {
                        tracing::warn!(
                            category = category(&error),
                            "no se pudo activar el motor de torrents"
                        );
                        Engine::Failed(crate::messages::START_TORRENTS.into())
                    }
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Apaga el motor y llama a `done` al terminar.
    pub(crate) fn turn_off(
        &mut self,
        done: impl FnOnce(&mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.engine != Engine::On {
            return;
        }
        let Ok(service) = self.service.clone() else {
            return;
        };
        self.engine = Engine::Stopping;
        cx.notify();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .spawn(async move { service.turn_off() })
                .await;
            this.update(cx, |panel, cx| {
                panel.engine = Engine::Off;
                cx.notify();
                done(cx);
            })
            .ok();
        })
        .detach();
    }
}

/// Cómo está el motor, bajo su nombre.
fn status(engine: &Engine, always_on: bool) -> String {
    match engine {
        Engine::Off | Engine::Asking => "Inactivo.".into(),
        Engine::Starting => "Activando…".into(),
        Engine::On if always_on => "Activo. Inicio automático con vttvBox.".into(),
        Engine::On => "Activo.".into(),
        Engine::Stopping => "Desactivando…".into(),
        Engine::Failed(why) => why.clone(),
    }
}

impl TorrentPanel {
    /// El motor y sus ajustes. Solo Configuración → Fuentes lo pinta.
    pub fn control(&self, cx: &mut Context<Self>) -> Div {
        let name = "Motor de torrents";
        let Ok(service) = &self.service else {
            let off = rows().child(label(name, "No disponible."));
            return group("Torrents").child(off);
        };
        let engine = switch(
            "torrents/engine",
            name,
            label(name, status(&self.engine, service.always_on())),
            matches!(self.engine, Engine::On | Engine::Starting),
            cx,
            Self::choose_engine,
        );
        let chosen = service.cache_gb();
        let choices = CACHE_CHOICES_GB.map(|gb| {
            input::clickable(
                chip(
                    format!("torrents-space-{gb}"),
                    format!("{gb} GB"),
                    gb == chosen,
                ),
                Spot::new(format!("torrents/space/{gb}")),
                cx,
                move |panel, _: &ClickEvent, _, cx| panel.choose_space(gb, cx),
            )
        });
        let space = div()
            .flex()
            .flex_wrap()
            .items_center()
            .child(
                label(
                    "Espacio para streaming",
                    "Caché en disco. Elimina lo ya reproducido.",
                )
                .min_w(rems(15.)),
            )
            .child(div().flex().mr(px(-RING_ROOM)).children(choices));
        let automatic = service.auto_check();
        let check = Languages::on(cx).then(|| {
            let name = "Comprobar el idioma de las fuentes";
            switch(
                "torrents/check",
                name,
                label(
                    name,
                    "Al abrir «Elegir fuente», analiza las 5 con más semillas y sin idioma indicado.",
                ),
                automatic,
                cx,
                Self::choose_check,
            )
        });
        group("Torrents").child(rows().child(engine).child(space).children(check))
    }

    fn choose_engine(&mut self, on: bool, cx: &mut Context<Self>) {
        if on {
            self.ask(cx);
        } else if self.engine == Engine::On {
            // Apagarlo a mano retira el permiso; cambiar de perfil, no (CA-07.7).
            self.set_always_on(false);
            self.turn_off(|_| {}, cx);
        }
    }

    fn choose_check(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Ok(service) = &self.service
            && let Err(error) = service.set_auto_check(on)
        {
            tracing::warn!(%error, "no se pudo guardar la comprobación automática");
        }
        cx.notify();
    }

    fn choose_space(&mut self, gb: u32, cx: &mut Context<Self>) {
        if let Ok(service) = &self.service
            && let Err(error) = service.set_cache_gb(gb)
        {
            tracing::warn!(%error, "no se pudo guardar el espacio para streaming");
        }
        cx.notify();
    }
}

/// El aviso de consentimiento (CA-07.1, AD-34), superpuesto a la ventana. Se monta aparte del
/// control para que se vea desde cualquier pantalla que pida encender el motor, como una fuente.
impl Render for TorrentPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let warning = (self.engine == Engine::Asking).then(|| {
            card()
                .text_sm()
                .border_color(theme::warning())
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child("¿Activar el motor de torrents?"),
                )
                .child(TORRENT_WARNING)
                .child(checkbox(
                    "torrents/keep",
                    DIALOG,
                    "Mantener siempre activo",
                    Some("Inicio automático con vttvBox, sin confirmación."),
                    self.keep,
                    cx,
                    |panel: &mut Self, cx| {
                        panel.keep = !panel.keep;
                        cx.notify();
                    },
                ))
                .child(
                    actions()
                        .child(
                            // La acción segura es el foco de partida del diálogo.
                            input::clickable(
                                button("torrents-reject", "Cancelar", theme::surface_2()),
                                Spot::new("torrents/reject").in_dialog(DIALOG).initial(),
                                cx,
                                |panel, _: &ClickEvent, _, cx| panel.reject(cx),
                            ),
                        )
                        .child(input::clickable(
                            confirm_button("torrents-accept", "Aceptar y activar"),
                            Spot::new("torrents/accept").in_dialog(DIALOG),
                            cx,
                            |panel, _: &ClickEvent, _, cx| panel.accept(cx),
                        )),
                )
        });
        // Sin envoltorio: el velo se posiciona respecto a la ventana, no a un hueco sin tamaño.
        let Some(warning) = warning else {
            return div().into_any_element();
        };
        let overlay = scrim().child(warning);
        input::dialog(DIALOG, overlay, cx)
    }
}

/// Lo único que se registra de un fallo de torrent: su texto puede traer nombres o direcciones.
pub(crate) fn category(error: &TorrentError) -> &'static str {
    match error {
        TorrentError::NotFound => "plazo agotado",
        TorrentError::NoVideo => "sin video",
        TorrentError::NoSpace => "sin espacio",
        TorrentError::Off => "motor apagado",
        TorrentError::Start(_) => "arranque",
        TorrentError::Open(_) => "apertura",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use application::{ManageSettings, MediaSource, TorrentEngine};
    use domain::TorrentFile;
    use std::sync::Arc;

    struct Off;

    impl TorrentEngine for Off {
        fn is_on(&self) -> bool {
            false
        }
        fn turn_on(&self) -> Result<(), TorrentError> {
            Ok(())
        }
        fn turn_off(&self) {}
        fn open(&self, _: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError> {
            Err(TorrentError::Off)
        }
    }

    struct Page(gpui::Entity<TorrentPanel>);

    impl Render for Page {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let control = self.0.update(cx, |panel, cx| panel.control(cx));
            input::root(div().size_full().child(control), cx)
        }
    }

    /// CA-65.8: la comprobación automática empieza encendida y se apaga desde Fuentes.
    #[gpui::test]
    fn the_automatic_check_is_switched_off_and_on(cx: &mut gpui::TestAppContext) {
        let store = infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap();
        let settings = ManageSettings::new(Arc::new(store));
        let torrents = Torrents::new(Arc::new(Off)).remembering(settings.clone());
        let (_, cx) = cx.add_window_view(|_, cx| {
            let panel = cx.new(|_| TorrentPanel::new(Ok(torrents)));
            cx.observe(&panel, |_, _, cx| cx.notify()).detach();
            Page(panel)
        });
        cx.run_until_parked();
        assert_eq!(settings.check_languages(), Ok(true));
        for (key, on) in [("torrents/check", false), ("torrents/check", true)] {
            let at = cx.update(|_, cx| input::center_for_test(key, cx));
            cx.simulate_click(at, gpui::Modifiers::default());
            assert_eq!(settings.check_languages(), Ok(on));
        }
    }

    #[test]
    fn the_status_says_whether_the_engine_is_on() {
        assert!(status(&Engine::Asking, false).starts_with("Inactivo."));
        assert_eq!(status(&Engine::On, false), "Activo.");
        assert!(status(&Engine::On, true).contains("Inicio automático"));
        assert_eq!(
            status(
                &Engine::Failed(crate::messages::START_TORRENTS.into()),
                false
            ),
            "No se pudo activar el motor de torrents. Inténtalo de nuevo."
        );
    }
}
