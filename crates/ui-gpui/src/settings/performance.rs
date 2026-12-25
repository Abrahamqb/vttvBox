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
            "Desactivado por la opción de reducir animaciones del sistema."
        } else {
            "Animación de parpadeo y mirada. Consume CPU y GPU de forma continua."
        }))
}
