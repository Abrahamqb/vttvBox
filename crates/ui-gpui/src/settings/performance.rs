//! Sección Rendimiento (HU-107): lo que se puede apagar para que el equipo trabaje menos.

use crate::player::monitor::Monitor;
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

/// Interruptor del monitor de recursos del reproductor (CA-119.1).
pub fn resource_monitor<V: 'static>(
    cx: &mut Context<V>,
    choose: impl Fn(&mut V, bool, &mut Context<V>) + 'static,
) -> Div {
    let name = "Mostrar el monitor de recursos en el reproductor";
    let title = div().font_weight(FontWeight::BOLD).child(name);
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(super::switch(
            "settings/resource-monitor",
            name,
            title,
            Monitor::offered(cx),
            cx,
            choose,
        ))
        .child(super::note(
            "Botón junto a los subtítulos. Panel con fotogramas perdidos, componente que \
             decodifica y uso de CPU, GPU y memoria.",
        ))
}
