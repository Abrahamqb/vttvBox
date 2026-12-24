//! Ondas de espera (HU-63, AD-104): un punto y tres círculos finos que salen de él. Solo piden
//! fotogramas mientras se pintan.

use crate::theme;
use gpui::{
    App, BorderStyle, Bounds, Div, Global, Pixels, Rgba, Window, canvas, div, point, prelude::*,
    px, quad, rems, size,
};
use std::time::{Duration, Instant};

const WITH_DATA: Duration = Duration::from_millis(2400);
const WITHOUT_DATA: Duration = Duration::from_millis(4800);
/// Lo que tarda el tercer círculo en aparecer o irse, para que no salte. Más corto, el segundo
/// retrocedería al recolocarse.
const THIRD: Duration = Duration::from_millis(1200);
/// Sin pintarse durante este tiempo, la siguiente espera empieza desde el punto.
const GAP: Duration = Duration::from_millis(500);
const STROKE: f32 = 1.75;

#[derive(Clone, Copy)]
struct Clock {
    /// Periodos recorridos; avanza y no se recalcula, así cambiar de ritmo no salta.
    beat: f32,
    /// Peso del tercer círculo, de 0 a 1.
    third: f32,
    seen: Instant,
}

impl Clock {
    fn advance(&mut self, now: Instant, fast: bool) {
        let passed = now.saturating_duration_since(self.seen).as_secs_f32();
        let (period, third) = if fast {
            (WITH_DATA, 1.)
        } else {
            (WITHOUT_DATA, 0.)
        };
        self.beat += passed / period.as_secs_f32();
        let step = passed / THIRD.as_secs_f32();
        self.third += (third - self.third).clamp(-step, step);
        self.seen = now;
    }
}

#[derive(Default)]
struct Running(Option<Clock>);

impl Global for Running {}

/// Escala (del diámetro) y opacidad del círculo `i`; `None` si aún no ha salido. Con el peso
/// `third` a 0 quedan dos, repartidos por igual.
fn ring(beat: f32, i: u8, third: f32) -> Option<(f32, f32)> {
    let offset = match i {
        1 => 0.5 - third / 6.,
        _ => f32::from(i) / 3.,
    };
    let p = beat - offset;
    if p < 0. {
        return None;
    }
    let p = p.fract();
    let scale = 0.15 + 0.85 * (1. - (1. - p).powi(2));
    let alpha = if p < 0.2 {
        p / 0.2
    } else {
        1. - (p - 0.2) / 0.8
    };
    Some((scale, 0.9 * alpha))
}

fn circle(
    window: &mut Window,
    around: Bounds<Pixels>,
    diameter: Pixels,
    fill: Rgba,
    stroke: f32,
    color: Rgba,
) {
    let corner = point(
        around.center().x - diameter / 2.,
        around.center().y - diameter / 2.,
    );
    window.paint_quad(quad(
        Bounds::new(corner, size(diameter, diameter)),
        diameter / 2.,
        fill,
        px(stroke),
        color,
        BorderStyle::Solid,
    ));
}

/// Ondas de `side` rem de lado; `fast`, al ritmo de cuando llegan datos.
pub fn waves(side: f32, fast: bool) -> Div {
    let paint = canvas(
        |_, _, _| {},
        move |bounds, (), window: &mut Window, cx: &mut App| {
            if !bounds.intersects(&window.content_mask().bounds) {
                return;
            }
            window.request_animation_frame();
            let now = cx.background_executor().now();
            let running = cx.default_global::<Running>();
            let mut clock = match running.0 {
                Some(clock) if now - clock.seen < GAP => clock,
                _ => Clock {
                    beat: 0.,
                    third: f32::from(u8::from(fast)),
                    seen: now,
                },
            };
            clock.advance(now, fast);
            running.0 = Some(clock);
            let none = Rgba::default();
            // El borde oscuro las distingue sobre un vídeo claro.
            let shade = |alpha: f32| Rgba {
                a: 0.35 * alpha,
                ..theme::video_bg()
            };
            let light = |a: f32| Rgba { a, ..theme::text() };
            for i in 0..3 {
                let Some((scale, alpha)) = ring(clock.beat, i, clock.third) else {
                    continue;
                };
                let alpha = if i == 2 { alpha * clock.third } else { alpha };
                let diameter = bounds.size.width * scale;
                circle(
                    window,
                    bounds,
                    diameter + px(2.),
                    none,
                    STROKE + 2.,
                    shade(alpha),
                );
                circle(window, bounds, diameter, none, STROKE, light(alpha));
            }
            let dot = bounds.size.width * 0.08;
            circle(window, bounds, dot + px(2.), shade(1.), 0., none);
            circle(window, bounds, dot, light(1.), 0., none);
        },
    )
    .size_full();
    div().flex_none().size(rems(side)).child(paint)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings_leave_one_third_apart_and_a_change_of_pace_does_not_jump() {
        assert!(ring(0., 0, 1.).is_some());
        assert_eq!(ring(0.3, 1, 1.), None);
        assert!(ring(0.34, 1, 1.).is_some());
        // Sin datos son dos, a medio periodo.
        assert_eq!(ring(1.75, 1, 0.), ring(1.25, 0, 0.));

        let start = Instant::now();
        let mut clock = Clock {
            beat: 0.,
            third: 1.,
            seen: start,
        };
        clock.advance(start + WITH_DATA / 2, true);
        assert!((clock.beat - 0.5).abs() < 1e-3);
        // Sin datos sigue desde donde iba, a la mitad de ritmo, y el tercero se va poco a poco.
        let half = start + WITH_DATA / 2;
        clock.advance(half + Duration::from_millis(300), false);
        assert!((clock.beat - (0.5 + 300. / 4800.)).abs() < 1e-3);
        assert!((clock.third - 0.75).abs() < 1e-3);
    }
}
