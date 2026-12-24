//! Avatar de un perfil (AD-148): un personaje de blobatar, el mismo para cada id. Sin fondo ni
//! círculo: la figura es el avatar. Al señalarlo o enfocarlo respira, parpadea y mira alrededor,
//! con la animación de reposo de blobatar (`idle.ts`) reescrita aquí. El de la barra mueve los ojos
//! siempre (AD-152).

mod faces;

use faces::FACES;
use gpui::{
    App, Bounds, Div, Global, Length, PathBuilder, Pixels, Task, Window, canvas, div, point,
    prelude::*, rgb,
};
use std::collections::HashMap;
use std::time::{Duration, Instant};

/// Un trazo de una forma, en un lienzo de 100 por 100.
enum Step {
    M([f32; 2]),
    L([f32; 2]),
    /// Control y final.
    Q([f32; 4]),
    /// Primer control, segundo control y final.
    C([f32; 6]),
}

struct Eye {
    center: [f32; 2],
    /// Grados en sentido horario: el parpadeo cierra en este eje.
    lean: f32,
    shape: &'static [Step],
}

struct Face {
    head: u32,
    eye: u32,
    body: &'static [&'static [Step]],
    eyes: [Eye; 2],
    idle: Idle,
}

/// Ritmos propios de un personaje, en milisegundos salvo hacia dónde mira.
struct Idle {
    phase: f32,
    bob: f32,
    blink: f32,
    blink_phase: f32,
    saccade: f32,
    saccade_phase: f32,
    look_x: f32,
    look_y: f32,
}

/// Lo que dura una respiración y una subida (cada una va y vuelve).
const BREATHE_MS: f32 = 2800.;
const BOB_MS: f32 = 3400.;
/// Lo que tarda en animarse del todo o en quedarse quieto.
const RAMP: Duration = Duration::from_millis(400);
/// Sin pintarse durante este tiempo, empieza otra vez desde quieto.
const GAP: Duration = Duration::from_millis(500);

/// Las miradas: posición del ciclo y hacia dónde. Cada una se sostiene y salta a la siguiente.
const SACCADE: [[f32; 3]; 13] = [
    [0., 0., 0.],
    [0.15, 0., 0.],
    [0.165, -0.8, -0.9],
    [0.31, -0.8, -0.9],
    [0.325, 1., 0.1],
    [0.47, 1., 0.1],
    [0.485, -0.15, 0.85],
    [0.63, -0.15, 0.85],
    [0.645, 0.75, -0.8],
    [0.79, 0.75, -0.8],
    [0.805, -1., -0.15],
    [0.985, -1., -0.15],
    [1., 0., 0.],
];
/// Cómo se estrecha y gira cada ojo al mirar: posición, ancho, diferencia entre ojos, alto y giro.
const WRAP: [[f32; 5]; 13] = [
    [0., 0., 0., 0., 0.],
    [0.15, 0., 0., 0., 0.],
    [0.165, -0.0176, 0.008, -0.027, 0.648],
    [0.31, -0.0176, 0.008, -0.027, 0.648],
    [0.325, -0.022, -0.01, -0.003, 0.09],
    [0.47, -0.022, -0.01, -0.003, 0.09],
    [0.485, -0.0033, 0.0015, -0.0255, -0.115],
    [0.63, -0.0033, 0.0015, -0.0255, -0.115],
    [0.645, -0.0165, -0.0075, -0.024, -0.54],
    [0.79, -0.0165, -0.0075, -0.024, -0.54],
    [0.805, -0.022, 0.01, -0.0045, 0.135],
    [0.985, -0.022, 0.01, -0.0045, 0.135],
    [1., 0., 0., 0., 0.],
];

/// Curva `cubic-bezier` de CSS: el valor en la fracción `x` del tiempo.
fn ease([x1, y1, x2, y2]: [f32; 4], x: f32) -> f32 {
    let along = |a: f32, b: f32, t: f32| {
        let (c, d) = (3. * a, 3. * (b - a) - 3. * a);
        (((1. - c - d) * t + d) * t + c) * t
    };
    let mut t = x;
    for _ in 0..8 {
        let error = along(x1, x2, t) - x;
        let slope = (along(x1, x2, t + 1e-3) - along(x1, x2, t - 1e-3)) / 2e-3;
        if error.abs() < 1e-5 || slope.abs() < 1e-6 {
            break;
        }
        t -= error / slope;
    }
    along(y1, y2, t)
}

/// Parte del ciclo en que empieza el parpadeo.
const BLINK: f32 = 0.972;

const IN_OUT: [f32; 4] = [0.42, 0., 0.58, 1.];
const IN: [f32; 4] = [0.42, 0., 1., 1.];
const OUT: [f32; 4] = [0., 0., 0.58, 1.];

/// Valor de la columna `col` en `u`, en línea recta entre las filas de `table`.
fn stops<const N: usize>(u: f32, table: &[[f32; N]], col: usize) -> f32 {
    table
        .windows(2)
        .find(|pair| u <= pair[1][0])
        .map_or(0., |pair| {
            let (a, b) = (&pair[0], &pair[1]);
            a[col] + (b[col] - a[col]) * (u - a[0]) / (b[0] - a[0])
        })
}

/// Un fotograma: lo que se mueve cada parte.
#[derive(Debug, PartialEq)]
struct Frame {
    breathe: [f32; 2],
    bob: f32,
    look: [f32; 2],
    /// Alto de los ojos: 1 abiertos.
    blink: f32,
    /// Ancho, diferencia entre ojos, alto y giro del escorzo.
    wrap: [f32; 4],
    /// Escala y altura del realce al señalar.
    lift: [f32; 2],
}

/// Por dónde va, de 0 a `turns`, algo que se repite. En `f64`: tras días abierta, un `f32` ya no
/// distingue dos fotogramas.
fn cycle(t: f64, phase: f32, period: f32, turns: f64) -> f32 {
    ((t + f64::from(phase)) / f64::from(period)).rem_euclid(turns) as f32
}

/// El fotograma en `t` milisegundos, con amplitud `amp` de 0 a 1.
fn idle_at(idle: &Idle, t: f64, amp: f32) -> Frame {
    // Ida y vuelta: la vuelta recorre la misma curva al revés.
    let swing = |phase: f32, period: f32| {
        let u = cycle(t, phase, period, 2.);
        ease(IN_OUT, if u > 1. { 2. - u } else { u })
    };
    let breathe = swing(idle.phase, BREATHE_MS);
    let glance = cycle(t, idle.saccade_phase, idle.saccade, 1.);
    // Un parpadeo corto al final de cada ciclo: cierra y abre.
    let blink = cycle(t, idle.blink_phase, idle.blink, 1.);
    let shut = if blink < BLINK {
        0.
    } else if blink < 0.986 {
        ease(IN, (blink - BLINK) / 0.014)
    } else {
        1. - ease(OUT, (blink - 0.986) / 0.014)
    };
    let (x, y) = (idle.look_x, idle.look_y);
    Frame {
        breathe: [1. + 0.022 * amp * breathe, 1. - 0.018 * amp * breathe],
        bob: -1.1 * amp * swing(idle.bob, BOB_MS),
        look: [
            stops(glance, &SACCADE, 1) * x * amp,
            stops(glance, &SACCADE, 2) * y * amp,
        ],
        blink: 1. - 0.92 * amp * shut,
        wrap: [
            stops(glance, &WRAP, 1) * x.abs() * amp,
            stops(glance, &WRAP, 2) * x * amp,
            stops(glance, &WRAP, 3) * y.abs() * amp,
            stops(glance, &WRAP, 4) * x * y * amp,
        ],
        lift: [1. + 0.04 * amp, -1.5 * amp],
    }
}

/// Cuánto más lejos miran los ojos de la barra: a su tamaño, la mirada de blobatar no llega a un píxel.
const FARTHER: f32 = 4.;

/// Solo los ojos: el cuerpo ni respira ni se realza.
fn eyes_at(idle: &Idle, t: f64) -> Frame {
    let frame = idle_at(idle, t, 1.);
    Frame {
        look: frame.look.map(|to| to * FARTHER),
        breathe: [1., 1.],
        bob: 0.,
        lift: [1., 0.],
        ..frame
    }
}

/// Los milisegundos que los ojos siguen quietos; 0 si se están moviendo.
fn eyes_rest(idle: &Idle, t: f64) -> f32 {
    let blink = cycle(t, idle.blink_phase, idle.blink, 1.);
    let glance = cycle(t, idle.saccade_phase, idle.saccade, 1.);
    let held = SACCADE
        .windows(2)
        .find(|pair| glance < pair[1][0])
        .filter(|pair| pair[0][1..] == pair[1][1..])
        .map_or(0., |pair| pair[1][0] - glance);
    ((BLINK - blink).max(0.) * idle.blink).min(held * idle.saccade)
}

fn turn([x, y]: [f32; 2], degrees: f32) -> [f32; 2] {
    let (sin, cos) = degrees.to_radians().sin_cos();
    [x * cos - y * sin, x * sin + y * cos]
}

/// Dónde cae un punto del cuerpo: subida, respiración y realce, estas dos desde el centro.
fn placed(frame: &Frame, [x, y]: [f32; 2]) -> [f32; 2] {
    let [sx, sy] = frame.breathe;
    let [lift, rise] = frame.lift;
    [
        50. + (x - 50.) * sx * lift,
        50. + (y + frame.bob - 50.) * sy * lift + rise,
    ]
}

/// Lo mismo para un punto de un ojo (`side`: -1 el primero y 1 el segundo), que además parpadea
/// en su eje, se escorza y mira.
fn eye_placed(frame: &Frame, eye: &Eye, side: f32, [x, y]: [f32; 2]) -> [f32; 2] {
    let [cx, cy] = eye.center;
    let [width, differential, height, rotation] = frame.wrap;
    let [x1, y1] = turn([x - cx, y - cy], -eye.lean);
    let [x2, y2] = turn([x1, y1 * frame.blink], eye.lean);
    let [x3, y3] = turn(
        [x2 * (1. + width + differential * side), y2 * (1. + height)],
        rotation * side,
    );
    placed(frame, [x3 + cx + frame.look[0], y3 + cy + frame.look[1]])
}

fn fill(
    window: &mut Window,
    bounds: Bounds<Pixels>,
    shape: &[Step],
    color: u32,
    place: impl Fn([f32; 2]) -> [f32; 2],
) {
    let at = |x: f32, y: f32| {
        let [x, y] = place([x, y]);
        bounds.origin
            + point(
                bounds.size.width * (x / 100.),
                bounds.size.height * (y / 100.),
            )
    };
    let mut path = PathBuilder::fill();
    for step in shape {
        match *step {
            Step::M([x, y]) => path.move_to(at(x, y)),
            Step::L([x, y]) => path.line_to(at(x, y)),
            Step::Q([a, b, x, y]) => path.curve_to(at(x, y), at(a, b)),
            Step::C([a, b, c, d, x, y]) => path.cubic_bezier_to(at(x, y), at(a, b), at(c, d)),
        }
    }
    path.close();
    // Las formas son constantes del programa: si una no se pudiera trazar, se omite.
    if let Ok(path) = path.build() {
        window.paint_path(path, rgb(color));
    }
}

/// Un avatar que se está animando.
#[derive(Clone, Copy)]
struct Wake {
    amp: f32,
    since: Instant,
    seen: Instant,
}

impl Wake {
    /// Acerca la amplitud a 1 o a 0 según pase el tiempo, sin saltos.
    fn advance(&mut self, now: Instant, active: bool) {
        let step = now.saturating_duration_since(self.seen).as_secs_f32() / RAMP.as_secs_f32();
        self.amp += (f32::from(u8::from(active)) - self.amp).clamp(-step, step);
        self.seen = now;
    }
}

#[derive(Default)]
struct Waking(HashMap<i64, Wake>);

impl Global for Waking {}

/// Tiempo y amplitud del avatar de `id`; `None` si está quieto y no necesita más fotogramas.
fn wake(id: i64, active: bool, cx: &mut App) -> Option<(f64, f32)> {
    let now = cx.background_executor().now();
    let waking = &mut cx.default_global::<Waking>().0;
    let old = waking
        .remove(&id)
        .filter(|wake| now.saturating_duration_since(wake.seen) < GAP);
    if !active && old.is_none() {
        return None;
    }
    let mut wake = old.unwrap_or(Wake {
        amp: 0.,
        since: now,
        seen: now,
    });
    wake.advance(now, active);
    if !active && wake.amp <= 0. {
        return None;
    }
    waking.insert(id, wake);
    let t = now.saturating_duration_since(wake.since).as_secs_f64() * 1000.;
    Some((t, wake.amp))
}

/// Si se anima el avatar de la barra (HU-107).
pub(crate) struct LiveAvatar(pub bool);

impl Global for LiveAvatar {}

impl LiveAvatar {
    /// Encendido mientras no se apague.
    pub(crate) fn on(cx: &App) -> bool {
        cx.try_global::<Self>().is_none_or(|live| live.0)
    }
}

/// Los ojos del avatar de la barra: desde cuándo se mueven y la espera hasta el próximo gesto.
struct Watching {
    since: Instant,
    /// Al reemplazarla se cancela la espera anterior.
    _next: Task<()>,
}

impl Global for Watching {}

/// El fotograma de ahora. Mientras los ojos están quietos no se pide ninguno: un temporizador
/// despierta a la vista cuando toca moverlos.
fn watch(idle: &Idle, window: &Window, cx: &mut App) -> Frame {
    let now = cx.background_executor().now();
    let since = cx.try_global::<Watching>().map_or(now, |eyes| eyes.since);
    let t = now.saturating_duration_since(since).as_secs_f64() * 1000.;
    let rest = eyes_rest(idle, t);
    let next = if rest > 0. {
        let view = window.current_view();
        let timer = cx
            .background_executor()
            .timer(Duration::from_secs_f32(rest / 1000.));
        cx.spawn(async move |cx| {
            timer.await;
            cx.update(|cx| cx.notify(view));
        })
    } else {
        window.request_animation_frame();
        Task::ready(())
    };
    cx.set_global(Watching { since, _next: next });
    eyes_at(idle, t)
}

/// Si los ojos de la barra se están animando.
#[cfg(test)]
pub(crate) fn watching_for_test(cx: &App) -> bool {
    cx.has_global::<Watching>()
}

/// La amplitud del avatar de `id`, si se está animando.
#[cfg(test)]
pub(crate) fn amp_for_test(id: i64, cx: &mut App) -> Option<f32> {
    cx.default_global::<Waking>()
        .0
        .get(&id)
        .map(|wake| wake.amp)
}

fn face(id: i64) -> &'static Face {
    &FACES[id.rem_euclid(FACES.len() as i64) as usize]
}

/// Qué se anima de un avatar.
#[derive(Clone, Copy)]
pub(crate) enum Life {
    /// Los ojos, siempre, salvo que se apague en Rendimiento.
    Eyes,
    /// Todo él, mientras se señala o se enfoca.
    Whole(bool),
}

/// La figura; quien la usa pone el tamaño.
pub(crate) fn avatar(id: i64, life: Life) -> Div {
    let paint = canvas(
        |_, _, _| {},
        move |bounds, (), window: &mut Window, cx: &mut App| {
            let face = face(id);
            let moves = !cx.reduce_motion() && bounds.intersects(&window.content_mask().bounds);
            let frame = match life {
                Life::Eyes if moves && LiveAvatar::on(cx) => watch(&face.idle, window, cx),
                Life::Eyes => {
                    if cx.has_global::<Watching>() {
                        cx.remove_global::<Watching>();
                    }
                    idle_at(&face.idle, 0., 0.)
                }
                Life::Whole(active) => {
                    let moving = moves.then(|| wake(id, active, cx)).flatten();
                    if moving.is_some() {
                        window.request_animation_frame();
                    }
                    let (t, amp) = moving.unwrap_or_default();
                    idle_at(&face.idle, t, amp)
                }
            };
            // Cada forma se pinta aparte: juntas, donde se solapan quedaría un hueco.
            for shape in face.body {
                fill(window, bounds, shape, face.head, |p| placed(&frame, p));
            }
            for (eye, side) in face.eyes.iter().zip([-1., 1.]) {
                fill(window, bounds, eye.shape, face.eye, |p| {
                    eye_placed(&frame, eye, side, p)
                });
            }
        },
    )
    .size_full();
    div().flex_none().rounded_full().child(paint)
}

/// La figura con `room` alrededor para el anillo de foco: se pinta por dentro del elemento, y sin
/// ese hueco la figura lo taparía. El margen negativo lo descuenta, así que no cambia de sitio.
pub(crate) fn ringed_avatar(id: i64, size: impl Into<Length>, room: Pixels, life: Life) -> Div {
    let face = avatar(id, life)
        .size(size.into())
        .debug_selector(|| "avatar-face".into());
    div()
        .debug_selector(|| "avatar-ring".into())
        .flex_none()
        .rounded_full()
        .p(room)
        .m(-room)
        .child(face)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_in_a_row_look_different_and_any_id_has_a_face() {
        let looks: Vec<_> = (100..124)
            .map(|id| {
                let face = face(id);
                (face.head, face.eyes[0].center.map(f32::to_bits))
            })
            .collect();
        for (i, look) in looks.iter().enumerate() {
            assert!(!looks[i + 1..].contains(look), "{i} se repite");
        }
        assert!(std::ptr::eq(face(-1), face(23)));
        assert!(std::ptr::eq(face(i64::MIN), face(i64::MIN.rem_euclid(24))));
        assert!(std::ptr::eq(face(i64::MAX), face(i64::MAX % 24)));
    }

    #[test]
    fn with_no_amplitude_nothing_moves() {
        for face in &FACES {
            for t in [0., 1234., 98_765.] {
                let frame = idle_at(&face.idle, t, 0.);
                assert_eq!(placed(&frame, [13., 87.]), [13., 87.]);
                let eye = &face.eyes[1];
                let [x, y] = eye_placed(&frame, eye, 1., eye.center);
                assert!((x - eye.center[0]).abs() < 1e-3 && (y - eye.center[1]).abs() < 1e-3);
                assert_eq!(frame.blink, 1.);
            }
        }
    }

    #[test]
    fn the_blink_almost_closes_in_the_middle_of_its_window() {
        let idle = &FACES[0].idle;
        // A 0,986 del ciclo, contando el desfase propio.
        let t = f64::from(idle.blink * 1.986 - idle.blink_phase);
        assert!((idle_at(idle, t, 1.).blink - 0.08).abs() < 0.02);
        assert_eq!(idle_at(idle, t - f64::from(idle.blink) * 0.5, 1.).blink, 1.);
    }

    /// CA-107.5: durante la espera los ojos no cambian y, al acabar, se mueven. También tras un mes.
    #[test]
    fn the_eyes_hold_still_exactly_while_no_frame_is_asked_for() {
        for face in &FACES {
            let idle = &face.idle;
            for start in [0., 30. * 86_400_000.] {
                let (mut t, end) = (start, start + 20_000.);
                let mut rested = 0.;
                while t < end {
                    let rest = f64::from(eyes_rest(idle, t));
                    if rest < 1. {
                        t += 1.;
                        continue;
                    }
                    let now = eyes_at(idle, t);
                    for part in [0.3, 0.6, 0.95] {
                        let later = eyes_at(idle, t + rest * part);
                        assert_eq!(later.blink, now.blink);
                        for (a, b) in later.look.iter().zip(now.look) {
                            assert!((a - b).abs() < 1e-3);
                        }
                    }
                    assert_ne!(eyes_at(idle, t + rest + 30.), now);
                    rested += rest;
                    t += rest + 1.;
                }
                assert!(rested > 0.75 * 20_000., "quietos {rested} ms de 20 s");
            }
        }
    }

    /// Los puntos del contorno, con las curvas partidas en tramos rectos.
    fn outline(shape: &[Step]) -> Vec<[f32; 2]> {
        let mut points: Vec<[f32; 2]> = Vec::new();
        for step in shape {
            let from = points.last().copied().unwrap_or_default();
            let mut curve = |c: [f32; 2], d: [f32; 2], to: [f32; 2]| {
                points.extend((1..=8u8).map(|i| {
                    let (t, u) = (f32::from(i) / 8., 1. - f32::from(i) / 8.);
                    [0, 1].map(|k| {
                        u * u * u * from[k]
                            + 3. * u * u * t * c[k]
                            + 3. * u * t * t * d[k]
                            + t * t * t * to[k]
                    })
                }));
            };
            match *step {
                Step::M(to) | Step::L(to) => points.push(to),
                Step::Q([a, b, x, y]) => {
                    let third = |p: f32, c: f32| p + (c - p) * 2. / 3.;
                    curve(
                        [third(from[0], a), third(from[1], b)],
                        [third(x, a), third(y, b)],
                        [x, y],
                    );
                }
                Step::C([a, b, c, d, x, y]) => curve([a, b], [c, d], [x, y]),
            }
        }
        points
    }

    fn inside(shape: &[[f32; 2]], [x, y]: [f32; 2]) -> bool {
        let crossings = (0..shape.len()).filter(|&i| {
            let ([ax, ay], [bx, by]) = (shape[i], shape[(i + 1) % shape.len()]);
            (ay > y) != (by > y) && x < ax + (y - ay) / (by - ay) * (bx - ax)
        });
        crossings.count() % 2 == 1
    }

    /// CA-107.1: los ojos de la barra miran lejos sin salirse de la cara.
    #[test]
    fn the_farther_look_stays_inside_every_face() {
        for (n, face) in FACES.iter().enumerate() {
            let body: Vec<_> = face.body.iter().map(|shape| outline(shape)).collect();
            for look in SACCADE {
                let glance = f64::from(look[0] * face.idle.saccade - face.idle.saccade_phase);
                let frame = eyes_at(&face.idle, glance);
                for (eye, side) in face.eyes.iter().zip([-1., 1.]) {
                    for point in outline(eye.shape) {
                        let at = eye_placed(&frame, eye, side, point);
                        assert!(
                            body.iter().any(|shape| inside(shape, at)),
                            "el ojo de {n} se sale en {at:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_amplitude_ramps_both_ways_without_jumping() {
        let start = Instant::now();
        let mut wake = Wake {
            amp: 0.,
            since: start,
            seen: start,
        };
        wake.advance(start + RAMP / 2, true);
        assert!((wake.amp - 0.5).abs() < 1e-3);
        wake.advance(start + RAMP / 4 * 3, false);
        assert!((wake.amp - 0.25).abs() < 1e-3);
        wake.advance(start + RAMP * 2, false);
        assert_eq!(wake.amp, 0.);
    }
}
