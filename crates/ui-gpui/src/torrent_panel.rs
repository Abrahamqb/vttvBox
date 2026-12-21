//! Motor de torrents (HU-07, AD-34): su estado, el aviso antes de activarlo y el botón para
//! apagarlo. Sin lógica de negocio: llama al caso de uso `Torrents`.

use crate::addons_panel::button;
use crate::input::{self, Spot, actions::Back};
use crate::theme;
use application::{TORRENT_WARNING, Torrents};
use gpui::{ClickEvent, Context, FontWeight, SharedString, Window, div, prelude::*, px};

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
const DIALOG: &str = "torrents";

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
                        tracing::warn!(%error, "no se pudo activar el motor de torrents");
                        Engine::Failed(error.to_string())
                    }
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn turn_off(&mut self, cx: &mut Context<Self>) {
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
        Engine::Stopping => "Motor de torrents: apagando y borrando sus datos…".into(),
        Engine::Failed(why) => format!("Motor de torrents: {why}"),
    }
}

impl Render for TorrentPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let line = div()
            .flex()
            .items_center()
            .gap_2()
            .child(SharedString::from(status(&self.engine)));
        let line = match (&self.service, &self.engine) {
            (Err(why), _) => line.child(
                div()
                    .text_color(theme::text_secondary())
                    .child(SharedString::from(format!("(no disponible: {why})"))),
            ),
            (Ok(_), Engine::Off | Engine::Failed(_)) => line.child(input::clickable(
                button("torrents-on", "Activar", theme::selection_fill()),
                Spot::new("torrents/on"),
                cx,
                |panel, _: &ClickEvent, _, cx| panel.ask(cx),
            )),
            (Ok(_), Engine::On) => line.child(input::clickable(
                button("torrents-off", "Apagar", theme::surface_2()),
                Spot::new("torrents/off"),
                cx,
                |panel, _: &ClickEvent, _, cx| panel.turn_off(cx),
            )),
            _ => line,
        };
        let warning = (self.engine == Engine::Asking).then(|| {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded_md()
                .bg(theme::surface_2())
                .border_1()
                .border_color(theme::warning())
                .child(div().font_weight(FontWeight::BOLD).child("Aviso"))
                .child(TORRENT_WARNING)
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(input::clickable(
                            button(
                                "torrents-accept",
                                "Acepto, activar",
                                theme::selection_fill(),
                            ),
                            Spot::new("torrents/accept").in_dialog(DIALOG),
                            cx,
                            |panel, _: &ClickEvent, _, cx| panel.accept(cx),
                        ))
                        .child(
                            // La acción segura es el foco de partida del diálogo.
                            input::clickable(
                                button("torrents-reject", "No acepto", theme::surface_2()),
                                Spot::new("torrents/reject").in_dialog(DIALOG).initial(),
                                cx,
                                |panel, _: &ClickEvent, _, cx| panel.reject(cx),
                            ),
                        ),
                )
        });
        div()
            .max_w(px(560.))
            .on_action(cx.listener(|panel, _: &Back, _, cx| {
                if panel.engine == Engine::Asking {
                    panel.reject(cx);
                } else {
                    cx.propagate();
                }
            }))
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .child(line)
            .children(warning.map(input::dialog))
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
            status(&Engine::Failed("sin red".into())),
            "Motor de torrents: sin red"
        );
    }
}
