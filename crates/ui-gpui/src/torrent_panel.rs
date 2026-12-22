//! Motor de torrents (HU-07, AD-34): el control de su estado (Privacidad) y, aparte, el aviso
//! antes de activarlo. Sin lógica de negocio: llama al caso de uso `Torrents`.

use crate::input::{self, Spot};
use crate::settings::group;
use crate::theme;
use crate::widgets::button::button;
use crate::widgets::selectable::selectable;
use application::{CACHE_CHOICES_GB, TORRENT_WARNING, TorrentError, Torrents};
use gpui::{ClickEvent, Context, Div, FontWeight, SharedString, Window, div, prelude::*, px};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Engine {
    Off,
    /// Se muestra el aviso y se espera la respuesta del usuario (CA-07.1).
    Asking,
    Starting,
    On,
    Stopping,
    Failed(String),
}

/// Nombre del diálogo del aviso, para contener el foco en él.
pub(crate) const DIALOG: &str = "torrents";

pub struct TorrentPanel {
    service: Result<Torrents, String>,
    engine: Engine,
}

impl TorrentPanel {
    pub fn new(service: Result<Torrents, String>) -> Self {
        // El motor arranca apagado siempre (CA-07.5).
        Self {
            service,
            engine: Engine::Off,
        }
    }

    pub const fn engine(&self) -> &Engine {
        &self.engine
    }

    pub fn torrents(&self) -> Option<Torrents> {
        self.service.clone().ok()
    }

    /// Muestra el aviso; activar el motor exige aceptarlo (CA-07.1, CA-08.3).
    pub fn ask(&mut self, cx: &mut Context<Self>) {
        if matches!(self.engine, Engine::Off | Engine::Failed(_)) {
            self.engine = Engine::Asking;
            input::open_dialog(DIALOG, cx);
            cx.notify();
        }
    }

    pub(crate) fn reject(&mut self, cx: &mut Context<Self>) {
        input::close_dialog(DIALOG, cx);
        self.engine = Engine::Off;
        cx.notify();
    }

    fn accept(&mut self, cx: &mut Context<Self>) {
        let Ok(service) = self.service.clone() else {
            return;
        };
        input::close_dialog(DIALOG, cx);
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

/// Texto del estado del motor.
fn status(engine: &Engine) -> String {
    match engine {
        Engine::Off | Engine::Asking => "Motor de torrents: apagado".into(),
        Engine::Starting => "Motor de torrents: activando…".into(),
        Engine::On => "Motor de torrents: activo".into(),
        Engine::Stopping => "Motor de torrents: desactivando…".into(),
        Engine::Failed(why) => why.clone(),
    }
}

impl TorrentPanel {
    /// Estado y encendido o apagado del motor. Solo Configuración → Privacidad lo pinta.
    pub fn control(&self, cx: &mut Context<Self>) -> Div {
        let line = div()
            .flex()
            .items_center()
            .gap_2()
            .text_sm()
            .child(SharedString::from(status(&self.engine)));
        let line = match (&self.service, &self.engine) {
            (Err(_), _) => line.child(
                div()
                    .text_color(theme::text_secondary())
                    .child("El motor de torrents no está disponible."),
            ),
            (Ok(_), Engine::Off | Engine::Failed(_)) => line.child(input::clickable(
                button("torrents-on", "Activar", theme::selection_fill()),
                Spot::new("torrents/on"),
                cx,
                |panel, _: &ClickEvent, _, cx| panel.ask(cx),
            )),
            (Ok(_), Engine::On) => line.child(input::clickable(
                button("torrents-off", "Desactivar", theme::surface_2()),
                Spot::new("torrents/off"),
                cx,
                |panel, _: &ClickEvent, _, cx| panel.turn_off(|_| {}, cx),
            )),
            _ => line,
        };
        let note = || div().text_sm().text_color(theme::text_secondary());
        let panel = div().flex().flex_col().gap_6().child(
            group("Torrents")
                .child(
                    note()
                        .child("Reproduce fuentes de torrent. Está apagado hasta que lo actives."),
                )
                .child(line),
        );
        let Ok(service) = &self.service else {
            return panel;
        };
        let chosen = service.cache_gb();
        let choices = CACHE_CHOICES_GB.map(|gb| {
            input::clickable(
                selectable(
                    format!("torrents-space-{gb}"),
                    format!("{gb} GB"),
                    gb == chosen,
                ),
                Spot::new(format!("torrents/space/{gb}")),
                cx,
                move |panel, _: &ClickEvent, _, cx| panel.choose_space(gb, cx),
            )
        });
        panel.child(
            group("Espacio para streaming")
                .child(div().flex().flex_wrap().gap_2().children(choices))
                .child(note().child("Lo que ya viste se borra solo para no pasar de este límite.")),
        )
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
            div()
                .w_full()
                .max_w(px(560.))
                .flex()
                .flex_col()
                .gap_3()
                .p_6()
                .rounded(px(12.))
                .bg(theme::glass_panel())
                .text_color(theme::text())
                .text_sm()
                .border_1()
                .border_color(theme::warning())
                .child(
                    div()
                        .font_weight(FontWeight::BOLD)
                        .child("¿Activar el motor de torrents?"),
                )
                .child(TORRENT_WARNING)
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(input::clickable(
                            button(
                                "torrents-accept",
                                "Aceptar y activar",
                                theme::selection_fill(),
                            ),
                            Spot::new("torrents/accept").in_dialog(DIALOG),
                            cx,
                            |panel, _: &ClickEvent, _, cx| panel.accept(cx),
                        ))
                        .child(
                            // La acción segura es el foco de partida del diálogo.
                            input::clickable(
                                button("torrents-reject", "Cancelar", theme::surface_2()),
                                Spot::new("torrents/reject").in_dialog(DIALOG).initial(),
                                cx,
                                |panel, _: &ClickEvent, _, cx| panel.reject(cx),
                            ),
                        ),
                )
        });
        // Sin envoltorio: el velo se posiciona respecto a la ventana, no a un hueco sin tamaño.
        let Some(warning) = warning else {
            return div().into_any_element();
        };
        let overlay = div()
            .absolute()
            .inset_0()
            .p_4()
            .flex()
            .items_center()
            .justify_center()
            .bg(theme::scrim())
            .child(warning);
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

    #[test]
    fn the_status_says_whether_the_engine_is_on() {
        assert_eq!(status(&Engine::Asking), "Motor de torrents: apagado");
        assert_eq!(status(&Engine::On), "Motor de torrents: activo");
        assert_eq!(
            status(&Engine::Failed(crate::messages::START_TORRENTS.into())),
            "No se pudo activar el motor de torrents. Inténtalo de nuevo."
        );
    }
}
