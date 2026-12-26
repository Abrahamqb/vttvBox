//! Transiciones que se interpolan al pintar, para poder cambiar de destino a medias.

use gpui::Window;
use std::time::{Duration, Instant};

/// Qué parte va, de 0 a 1, de una transición de `total` empezada en `since`. Pide otro
/// fotograma mientras dure.
pub(crate) fn passed(
    since: Option<Instant>,
    total: Duration,
    window: &mut Window,
    cx: &gpui::App,
) -> f32 {
    let now = cx.background_executor().now();
    let t = since.map_or(1., |since| {
        now.saturating_duration_since(since).as_secs_f32() / total.as_secs_f32()
    });
    if t >= 1. || cx.reduce_motion() {
        return 1.;
    }
    window.request_animation_frame();
    t
}

/// `cubic-bezier(x1, 0, x2, 1)`, las curvas del prototipo.
pub(crate) fn ease(x1: f32, x2: f32) -> impl Fn(f32) -> f32 {
    move |x| {
        let (mut low, mut high) = (0., 1.);
        for _ in 0..20 {
            let t: f32 = (low + high) / 2.;
            let at = 3. * (1. - t) * t * ((1. - t) * x1 + t * x2) + t * t * t;
            if at < x {
                low = t;
            } else {
                high = t;
            }
        }
        (3. * (1. - low) * low * low + low * low * low).clamp(0., 1.)
    }
}
