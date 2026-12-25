//! Sección Rendimiento (HU-107): lo que se puede apagar para que el equipo trabaje menos.

use crate::widgets::avatar::LiveAvatar;
use gpui::{Context, Div, FontWeight, div, prelude::*};

/// Interruptor del avatar de la barra.
pub fn live_avatar<V: 'static>(
    cx: &mut Context<V>,
    choose: impl Fn(&mut V, bool, &mut Context<V>) + 'static,
) -> Div {
    let name = "Animar el avatar de la barra";
    let title = div().font_weight(FontWeight::BOLD).child(name);
    let still = cx.reduce_motion();
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(super::switch(
            "settings/live-avatar",
            name,
            title,
            LiveAvatar::on(cx),
            cx,
            choose,
        ))
        .child(super::note(if still {
            "Ahora no se mueve porque las animaciones están desactivadas en tu sistema."
        } else {
            "Cada movimiento de los ojos redibuja la ventana entera. Desactivado, el avatar es \
             estático y baja el uso de CPU y GPU."
        }))
}
