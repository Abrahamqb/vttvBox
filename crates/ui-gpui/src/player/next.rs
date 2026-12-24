//! Pasar solo al siguiente episodio (HU-80, AD-130): cuándo hay aviso y qué forma tiene, la foto
//! que crece hasta llenar la ventana y la pantalla del final.

use super::controls::{Command, Step};
use super::loading;
use super::view::{PlayerAction, PlayerView, REFRESH_INFO};
use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::button::{RING_ROOM, glass_button, ivory_button};
use application::{PlaybackInfo, PlaybackState};
use gpui::{
    Animation, AnimationExt, AnyElement, Bounds, ClickEvent, Context, Div, FontWeight, Image,
    MouseButton, MouseDownEvent, MouseUpEvent, ObjectFit, Pixels, RenderImage, SharedString, Size,
    Stateful, Task, Window, accesskit::Role, deferred, div, img, linear_color_stop,
    linear_gradient, point, prelude::*, px, relative, rems, rgba, size,
};
use std::{
    cell::Cell,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

/// El aviso sale en los últimos segundos (CA-80.1).
const NOTICE_SECS: f64 = 15.;
/// Un vídeo más corto que esto no es un episodio, sino a menudo un aviso del addon: saltar llevaría
/// de uno a otro y los daría por vistos.
const EPISODE_MIN: f64 = 60.;
/// Si faltaba más que esto al acabar, el vídeo se cortó y no se pasa solo.
const CUT_SHORT: f64 = 3.;
/// En los últimos es tarjeta aunque la persona no se mueva (CA-80.2).
const CARD_SECS: f64 = 5.;
const RESIZE: Duration = Duration::from_millis(280);
pub(super) const GROW: Duration = Duration::from_millis(460);
/// Recién salidos los controles, un clic donde estaba la píldora sigue siendo del aviso.
const GUARD: Duration = Duration::from_millis(500);
/// Cuándo entra el texto de la pantalla del final y cuánto tarda.
const END_WAIT: f32 = 360.;
const END_FADE: f32 = 180.;
const PLAY_SPOT: &str = "player/next/play";
const GO: &str = "player-next-go";

// Medidas del prototipo, en rem: crecen en modo televisión.
pub(super) const EDGE: f32 = 1.5;
const PILL_W: f32 = 13.25;
const CARD_W: f32 = 27.;
const ACTION_H: f32 = 3.;
const ACTION_GAP: f32 = 0.5;
const PHOTO_GAP: f32 = 1.;
/// Menos ancho que esto no admite los dos botones uno al lado del otro.
const ROW_W: f32 = 23.;
/// Lo que ocupa la cabecera cuando se ven los controles.
const HEADER: f32 = 4.;
/// Una foto más baja que esto no se enseña.
const PHOTO_MIN: f32 = 4.;

/// Lo que se sabe del episodio que sigue.
#[derive(Clone)]
pub(crate) struct NextUp {
    /// Nombre de la serie.
    pub series: SharedString,
    /// «3. Llamigos».
    pub name: SharedString,
    /// Miniatura, cuando ya se descargó.
    pub art: Option<Arc<Image>>,
    /// Ya hay con qué seguir (CA-81.1).
    pub ready: bool,
    /// La persona quitó el aviso de este episodio.
    pub stayed: bool,
}

impl PartialEq for NextUp {
    fn eq(&self, other: &Self) -> bool {
        let photo = |next: &Self| next.art.as_ref().map(|art| art.id());
        (
            &self.series,
            &self.name,
            self.ready,
            self.stayed,
            photo(self),
        ) == (
            &other.series,
            &other.name,
            other.ready,
            other.stayed,
            photo(other),
        )
    }
}

/// El tamaño y el sitio del aviso, en rem. `open` va de la píldora (0) a la tarjeta (1).
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Shape {
    pub width: f32,
    pub bottom: f32,
    pub photo: f32,
    pub open: f32,
    pub alpha: f32,
    /// Los botones van uno sobre otro.
    pub stacked: bool,
}

/// Antes de salir: la píldora un poco más abajo y sin verse.
const AWAY: Shape = Shape {
    width: PILL_W,
    bottom: EDGE - 0.5,
    photo: 0.,
    open: 0.,
    alpha: 0.,
    stacked: false,
};

const PILL: Shape = Shape {
    bottom: EDGE,
    alpha: 1.,
    ..AWAY
};

impl Default for Shape {
    fn default() -> Self {
        AWAY
    }
}

/// El paso animado de una forma a otra.
#[derive(Default)]
pub(super) struct Motion {
    from: Shape,
    to: Shape,
    resized: Option<Instant>,
    /// La forma que se ve ahora.
    painted: Shape,
}

impl Motion {
    /// La forma que toca pintar de camino a `target`.
    // Se interpola aquí y no con `with_animation`: su id cambiaría con cada paso y se llevaría el
    // clic a medias y el anuncio del lector de pantalla.
    pub(super) fn step(&mut self, target: Shape, window: &mut Window, cx: &gpui::App) -> Shape {
        if target != self.to {
            self.from = self.painted;
            self.to = target;
            self.resized = Some(cx.background_executor().now());
        }
        let t = ease(0.2, 0.)(passed(self.resized, RESIZE, window, cx));
        self.painted = self.from.towards(target, t);
        self.painted
    }
}

impl Shape {
    /// La píldora sobre una banda de `band` rem (0 sin controles).
    pub(super) fn pill(band: f32) -> Self {
        Self {
            bottom: band + EDGE,
            ..PILL
        }
    }

    /// La tarjeta que cabe entera en una ventana de `view` rem sobre una banda de `band` rem (0
    /// sin controles).
    pub(super) fn card(view: Size<f32>, band: f32) -> Self {
        let (bottom, top) = if band > 0. {
            (band + EDGE, HEADER)
        } else {
            (EDGE, EDGE)
        };
        let widest = (view.width - 2. * EDGE).max(0.);
        let stacked = widest < ROW_W;
        let rows = if stacked { 2. } else { 1. };
        let actions = rows * ACTION_H + (rows - 1.) * ACTION_GAP;
        let tallest = (view.height - bottom - top - actions - PHOTO_GAP).max(0.);
        let width = CARD_W
            .min(widest)
            .min(tallest * 16. / 9.)
            .max(ROW_W.min(widest));
        let photo = (width * 9. / 16.).min(tallest);
        Self {
            width,
            bottom,
            photo: if photo < PHOTO_MIN { 0. } else { photo },
            open: 1.,
            alpha: 1.,
            stacked,
        }
    }

    fn towards(self, to: Self, t: f32) -> Self {
        let at = |from: f32, to: f32| from + (to - from) * t;
        Self {
            width: at(self.width, to.width),
            bottom: at(self.bottom, to.bottom),
            photo: at(self.photo, to.photo),
            open: at(self.open, to.open),
            alpha: at(self.alpha, to.alpha),
            stacked: to.stacked,
        }
    }

    /// Dónde está en la ventana la foto, o la píldora si no la tiene.
    pub(super) fn rect(self, viewport: Size<Pixels>, rem: Pixels) -> Bounds<Pixels> {
        let rows = if self.stacked && self.open > 0. {
            2. * ACTION_H + ACTION_GAP
        } else {
            ACTION_H
        };
        let (under, height) = if self.photo > 0. {
            (self.bottom + rows + PHOTO_GAP * self.open, self.photo)
        } else {
            (self.bottom, ACTION_H)
        };
        let origin = point(
            viewport.width - rem * (EDGE + self.width),
            viewport.height - rem * (under + height),
        );
        Bounds::new(origin, size(rem * self.width, rem * height))
    }
}

/// Dónde estaba la píldora en la esquina.
pub(crate) fn pill_rect(viewport: Size<Pixels>, rem: Pixels) -> Bounds<Pixels> {
    PILL.rect(viewport, rem)
}

/// Lo que falta, si se sabe la duración, es la de un episodio y se sabe por dónde va.
pub(super) fn left(info: &PlaybackInfo) -> Option<f64> {
    let duration = info
        .duration_secs
        .filter(|d| d.is_finite() && *d >= EPISODE_MIN)?;
    let position = info.position_secs.filter(|p| p.is_finite())?;
    Some((duration - position).max(0.))
}

/// Cuánto se ha llenado la píldora cuando faltan `left` segundos.
pub(super) fn filled(left: f64) -> f32 {
    (1. - left / NOTICE_SECS).clamp(0., 1.) as f32
}

/// Lo que el reproductor anterior le pasa al nuevo para que la foto crezca.
pub(crate) struct Departure {
    from: Bounds<Pixels>,
    art: Option<Arc<Image>>,
    /// El último fotograma, para que se vea detrás mientras crece.
    behind: Option<Arc<RenderImage>>,
}

struct Arrival {
    from: Bounds<Pixels>,
    behind: Option<Arc<RenderImage>>,
    _done: Task<()>,
}

#[derive(Default)]
pub(super) struct UpNext {
    pub episode: Option<NextUp>,
    /// Lo que falta, mientras es momento del aviso.
    left: Option<f64>,
    /// Lo que faltaba en la lectura anterior y cuándo llegó la última: entre las dos el relleno
    /// corre seguido.
    before: f64,
    read_at: Option<Instant>,
    /// El aviso llegó a salir y sigue en pie: solo así se pasa solo (CA-80.3).
    seen: bool,
    motion: Motion,
    /// Alto de la banda de controles, medido al pintarla.
    pub band: Rc<Cell<Pixels>>,
    guard: Option<Task<()>>,
    armed: bool,
    arrival: Option<Arrival>,
    /// Se llegó con la foto creciendo: la apertura entra suave sobre ella.
    pub arrived: bool,
    /// El vídeo llegó antes de que acabara de crecer: se funde la foto sola.
    pub bare_fade: bool,
    /// Ya se pintó la pantalla del final: la foto llena la ventana.
    pub end_shown: bool,
}

impl UpNext {
    /// Otro medio en el mismo reproductor. Devuelve si se veía la pantalla del final.
    pub(super) fn restart(&mut self) -> bool {
        let ended = self.end_shown;
        self.left = None;
        self.seen = false;
        self.motion = Motion::default();
        self.guard = None;
        self.armed = false;
        self.end_shown = false;
        ended
    }
}

impl PlayerView {
    /// Se ve el aviso. Con el panel de pistas abierto no: las teclas y el sitio son suyos.
    pub(super) fn noticing(&self) -> bool {
        self.started
            && !self.tracks.open
            && self.message.is_none()
            && self.can_seek()
            && self.upnext.left.is_some()
            && self
                .upnext
                .episode
                .as_ref()
                .is_some_and(|next| !next.stayed)
    }

    /// Se ve la pantalla del final: terminó y hay a dónde seguir (CA-80.6).
    pub(super) fn ending(&self) -> bool {
        self.info.state == PlaybackState::Ended
            && self.message.is_none()
            && self.upnext.episode.is_some()
    }

    /// El aviso salió, nadie lo quitó y el vídeo llegó a su final.
    pub(super) fn announced(&self) -> bool {
        self.upnext.seen
            && self.upnext.left.is_some_and(|left| left <= CUT_SHORT)
            && self
                .upnext
                .episode
                .as_ref()
                .is_some_and(|next| !next.stayed)
    }

    /// En cada lectura del estado. En pausa la posición no cambia y la cuenta se detiene.
    pub(super) fn read_notice(&mut self, cx: &mut Context<Self>) {
        if !self.started || !self.can_seek() {
            return;
        }
        let Some(left) = left(&self.info) else {
            return;
        };
        if left > NOTICE_SECS {
            if self.upnext.left.is_some() {
                self.upnext.restart();
                cx.notify();
            }
            return;
        }
        if self.upnext.left != Some(left) {
            self.upnext.before = self.upnext.left.unwrap_or(left);
            self.upnext.left = Some(left);
            self.upnext.read_at = Some(cx.background_executor().now());
            cx.notify();
        }
        self.upnext.seen |= self.noticing();
    }

    /// Quita el aviso sin salir: este episodio ya no salta solo (CA-80.4).
    pub(super) fn stay(&mut self, cx: &mut Context<Self>) {
        let Some(next) = &mut self.upnext.episode else {
            return;
        };
        next.stayed = true;
        self.upnext.seen = false;
        self.upnext.guard = None;
        cx.emit(PlayerAction::Stayed);
        cx.notify();
    }

    /// Los controles acaban de salir bajo el puntero de quien iba al aviso.
    pub(super) fn guard_notice(&mut self, cx: &mut Context<Self>) {
        if !self.noticing() && self.intro_now().is_none() {
            return;
        }
        self.upnext.guard = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(GUARD).await;
            this.update(cx, |view, cx| {
                view.upnext.guard = None;
                cx.notify();
            })
            .ok();
        }));
    }

    /// Pulsar donde estaba la píldora. Se atiende antes que nada de lo que haya debajo, que
    /// puede haber cambiado entre pulsar y soltar.
    pub(super) fn press_notice(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // En los últimos segundos era tarjeta, y en esa esquina estaba «Ver créditos».
        let notice = self.noticing() && self.upnext.left.is_some_and(|left| left > CARD_SECS);
        self.upnext.armed = event.button == MouseButton::Left
            && self.upnext.guard.is_some()
            && (notice || self.intro_now().is_some())
            && pill_rect(window.viewport_size(), window.rem_size()).contains(&event.position);
        if self.upnext.armed {
            cx.stop_propagation();
        }
    }

    pub(super) fn release_notice(
        &mut self,
        event: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if std::mem::take(&mut self.upnext.armed) {
            cx.stop_propagation();
            if pill_rect(window.viewport_size(), window.rem_size()).contains(&event.position) {
                let command = if self.noticing() {
                    Command::Episode(Step::Next)
                } else {
                    Command::SkipIntro
                };
                self.perform(command, window, cx);
            }
        }
    }

    /// Lo que el reproductor del siguiente episodio necesita para que la foto crezca desde donde
    /// está el aviso. `None` fuera de él: se pasa como siempre.
    pub(crate) fn depart(&mut self, window: &mut Window) -> Option<Departure> {
        if !(self.noticing() || self.ending()) {
            return None;
        }
        let next = self.upnext.episode.as_ref()?;
        let art = next.art.clone();
        let viewport = window.viewport_size();
        let from = if self.upnext.end_shown {
            Bounds::new(point(px(0.), px(0.)), viewport)
        } else if self.upnext.seen || self.upnext.left.is_some() {
            self.upnext.motion.painted.rect(viewport, window.rem_size())
        } else {
            pill_rect(viewport, window.rem_size())
        };
        Some(Departure {
            from,
            art,
            behind: self.frame.take(),
        })
    }

    /// Termina el paso al episodio siguiente en el reproductor nuevo, desde donde lo dejó el
    /// anterior.
    pub(crate) fn arrive(
        &mut self,
        departure: Departure,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let done = cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(GROW).await;
            this.update_in(cx, Self::arrived).ok();
        });
        if departure.art.is_some() {
            self.cover.art = departure.art;
        }
        self.upnext.arrived = true;
        self.upnext.arrival = Some(Arrival {
            from: departure.from,
            behind: departure.behind,
            _done: done,
        });
        cx.notify();
    }

    /// La foto ya llena la ventana.
    fn arrived(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drop_arrival(window);
        if self.started {
            self.upnext.bare_fade = true;
            self.fade(cx);
        }
        cx.notify();
    }

    /// La foto aún crece.
    pub(super) fn arriving(&self) -> bool {
        self.upnext.arrival.is_some()
    }

    pub(super) fn drop_arrival(&mut self, window: &mut Window) {
        if let Some(old) = self.upnext.arrival.take().and_then(|a| a.behind) {
            window.drop_image(old).ok();
        }
    }

    /// La foto creciendo, con el último fotograma detrás; `None` si ya no crece.
    pub(super) fn growing(&self, window: &Window) -> Option<Vec<AnyElement>> {
        let arrival = self.upnext.arrival.as_ref()?;
        let behind = arrival.behind.as_ref().map(|frame| {
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(
                    img(frame.clone())
                        .size_full()
                        .object_fit(ObjectFit::Contain),
                )
                .into_any_element()
        });
        let art = self.cover.art.clone();
        Some(
            behind
                .into_iter()
                .chain([grown("player-next-grow", art, arrival.from, window)])
                .collect(),
        )
    }

    /// La pantalla del final (CA-80.6).
    pub(super) fn end_screen(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(next) = self.upnext.episode.clone() else {
            return div();
        };
        let viewport = window.viewport_size();
        let from = if self.upnext.seen || self.upnext.motion.painted.open > 0. {
            self.upnext.motion.painted.rect(viewport, window.rem_size())
        } else {
            pill_rect(viewport, window.rem_size())
        };
        self.upnext.end_shown = true;
        // El panel de pistas iba en la banda, que ya no está: abierto se quedaría con las teclas.
        self.tracks_from_button = false;
        self.close_tracks(window, cx);
        // El foco de partida; con el ratón no se ve su anillo.
        if self.focus.is_focused(window) {
            input::refocus(PLAY_SPOT, cx);
        }
        let rem = window.rem_size();
        let width = (viewport.width - rem * 6.).min(rem * 45.);
        let title = theme::title_size(&next.name, 3.25, width, window, cx);
        let play = input::clickable(
            ivory_button("player-next-play", "Siguiente episodio")
                .debug_selector(|| "player-next-play".into()),
            Spot::new(PLAY_SPOT).initial(),
            cx,
            |view, _, window, cx| view.perform(Command::Episode(Step::Next), window, cx),
        );
        let again = input::clickable(
            glass_button("player-next-again", "Ver de nuevo")
                .debug_selector(|| "player-next-again".into()),
            Spot::new("player/next/again"),
            cx,
            |_, _, _, cx| cx.emit(PlayerAction::Replay),
        );
        let content = div()
            .absolute()
            .left(rems(3.))
            .bottom(rems(5.5))
            .w(width)
            .flex()
            .flex_col()
            .items_start()
            .child(
                div()
                    .text_size(rems(1.125))
                    .line_height(rems(1.75))
                    .child(next.series.clone()),
            )
            .child(
                div()
                    .debug_selector(|| "player-next-title".into())
                    .max_w_full()
                    .mt_1()
                    .mb(rems(1.75) - rems(RING_ROOM / 16.))
                    .text_size(rems(title))
                    .line_height(relative(1.25))
                    .line_clamp(2)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(next.name.clone()),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .ml(px(-RING_ROOM))
                    .child(play)
                    .child(again),
            );
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .occlude()
            .debug_selector(|| "player-end".into())
            .child(grown("player-end-grow", next.art.clone(), from, window))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .children(theme::photo_shade(
                        theme::bg(),
                        theme::text_edge(window, cx),
                    ))
                    .child(content)
                    .with_animation(
                        "player-end-text",
                        Animation::new(Duration::from_millis((END_WAIT + END_FADE) as u64)),
                        |text, t| {
                            let shown = (t * (END_WAIT + END_FADE) - END_WAIT) / END_FADE;
                            text.opacity(shown.clamp(0., 1.))
                        },
                    ),
            )
    }

    /// El aviso: píldora o tarjeta, abajo a la derecha.
    pub(super) fn notice(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (Some(next), Some(left)) = (self.upnext.episode.clone(), self.upnext.left) else {
            return div().into_any_element();
        };
        let rem = window.rem_size();
        let card = self.visible || left <= CARD_SECS;
        let target = if card {
            let view = window.viewport_size();
            let view = size(view.width / rem, view.height / rem);
            let band = if self.visible {
                self.upnext.band.get() / rem
            } else {
                0.
            };
            Shape::card(view, band)
        } else {
            PILL
        };
        let shape = self.upnext.motion.step(target, window, cx);
        let (from, to) = (self.upnext.motion.from, self.upnext.motion.to);

        let radius = rems(0.75);
        let photo = div()
            .h(rems(shape.photo))
            .mb(rems(PHOTO_GAP * shape.open))
            .opacity(shape.open)
            .debug_selector(|| "player-next-card".into())
            .relative()
            .w_full()
            .flex_none()
            .rounded(radius)
            .overflow_hidden()
            .bg(theme::surface_2())
            .children(next.art.clone().map(|art| {
                img(art)
                    .size_full()
                    .rounded(radius)
                    .object_fit(ObjectFit::Cover)
            }))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .rounded(radius)
                    .bg(linear_gradient(
                        0.,
                        linear_color_stop(
                            gpui::Rgba {
                                a: 0.86,
                                ..theme::bg()
                            },
                            0.,
                        ),
                        linear_color_stop(
                            gpui::Rgba {
                                a: 0.,
                                ..theme::bg()
                            },
                            0.58,
                        ),
                    )),
            )
            .child(
                div()
                    .absolute()
                    .left_4()
                    .right_4()
                    .bottom(rems(0.875))
                    .flex()
                    .items_baseline()
                    .gap_4()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(next.name.clone()),
                    )
                    // Fuera del nombre accesible y sin región viva: no se anuncia cada segundo.
                    .children(
                        next.ready
                            .then(|| div().flex_none().child(format!("{} s", left.ceil()))),
                    ),
            );

        // Sin con qué seguir no hay cuenta: ni se llena ni dice cuánto falta.
        let done = if next.ready {
            let t = passed(self.upnext.read_at, REFRESH_INFO, window, cx);
            let before = filled(self.upnext.before);
            Some(before + (filled(left) - before) * t)
        } else {
            None
        };
        let go = go_button("player-next-go", "Siguiente episodio", card, done)
            .map(|go| {
                if to.stacked || !card {
                    go.w_full()
                } else {
                    go.flex_1().min_w_0()
                }
            })
            .on_click(cx.listener(|view, _: &ClickEvent, window, cx| {
                view.perform(Command::Episode(Step::Next), window, cx);
            }));
        let stay = card.then(|| {
            let guarded = self.upnext.guard.is_some();
            action("player-next-stay", "Ver créditos")
                .px_6()
                .child("Ver créditos")
                .bg(theme::video_glass())
                .hover(|style| style.bg(theme::hover()))
                .when(!guarded, |stay| {
                    stay.on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.stay(cx)))
                })
        });
        // Se anuncia una vez, al salir (CA-80.7).
        let announce = div()
            .id("player-next-status")
            .debug_selector(|| "player-next-status".into())
            .role(Role::Status)
            .aria_label(SharedString::from(format!(
                "Siguiente episodio: {}",
                self.upnext
                    .episode
                    .as_ref()
                    .map_or("", |next| next.name.as_ref())
            )));
        let notice = div()
            .absolute()
            .right(rems(EDGE))
            .bottom(rems(shape.bottom))
            .w(rems(shape.width))
            .opacity(shape.alpha)
            .flex()
            .flex_col()
            .occlude()
            .child(announce)
            .children((from.photo > 0. || to.photo > 0.).then_some(photo))
            .child(
                div()
                    .flex()
                    .when(to.stacked, |row| row.flex_col().gap(rems(ACTION_GAP)))
                    .child(go)
                    // Crece dentro del ancho del aviso: a medio abrir no se sale de la ventana.
                    .children(stay.map(|stay| {
                        let slot = div().flex().flex_col().opacity(shape.open);
                        if to.stacked {
                            slot.child(stay)
                        } else {
                            slot.min_w_0()
                                .overflow_hidden()
                                .max_w(rems(12. * shape.open))
                                .ml(rems(ACTION_GAP * shape.open))
                                .child(stay)
                        }
                    })),
            );
        deferred(notice).with_priority(2).into_any_element()
    }

    /// Mientras dura la guarda, ni la banda recibe clics.
    pub(super) fn notice_guard(&self) -> Option<gpui::Deferred> {
        let offered = self.noticing() || self.intro_now().is_some();
        (self.upnext.guard.is_some() && offered).then(|| {
            deferred(
                div()
                    .debug_selector(|| "player-next-guard".into())
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w_full()
                    .h(self.upnext.band.get())
                    .occlude(),
            )
            .with_priority(1)
        })
    }

    /// La apertura tras crecer la foto: entra suave sobre ella.
    pub(super) fn entering(&self, screen: Div) -> Vec<AnyElement> {
        if !self.upnext.arrived {
            return vec![screen.into_any_element()];
        }
        vec![
            photo(self.cover.art.clone(), px(0.))
                .absolute()
                .top_0()
                .left_0()
                .into_any_element(),
            screen
                .with_animation(
                    "player-loading-in",
                    Animation::new(loading::FADE),
                    |screen, shown| screen.opacity(shown),
                )
                .into_any_element(),
        ]
    }

    /// La foto sola fundiéndose con el vídeo, cuando este llegó antes de la apertura.
    pub(super) fn leaving_photo(&self) -> AnyElement {
        photo(self.cover.art.clone(), px(0.))
            .absolute()
            .top_0()
            .left_0()
            .with_animation(
                "player-photo-out",
                Animation::new(loading::FADE),
                |photo, gone| photo.opacity(1. - gone),
            )
            .into_any_element()
    }
}

/// La forma común de los botones que salen sobre el vídeo.
fn action(id: &'static str, name: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_pointer()
        .debug_selector(move || id.into())
        .role(Role::Button)
        .aria_label(name)
        .h(rems(ACTION_H))
        .flex_none()
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .text_lg()
        .font_weight(FontWeight::SEMIBOLD)
        .whitespace_nowrap()
}

/// El botón que se llena: marfil con `light` y, si no, oscuro. `done` es la parte llena, de 0 a
/// 1; sin ella no se llena.
pub(super) fn go_button(
    id: &'static str,
    name: &'static str,
    light: bool,
    done: Option<f32>,
) -> Stateful<Div> {
    let (rest, full, text) = if light {
        let rest = if done.is_some() {
            theme::ivory_rest()
        } else {
            theme::ivory()
        };
        (rest, theme::ivory(), theme::on_ivory())
    } else {
        (rgba(0x121212CC), rgba(0x383838D4), theme::text())
    };
    // Borde duro: un degradado de dos paradas pegadas respeta la píldora redondeada.
    let split = move |full: gpui::Rgba, done: f32| {
        linear_gradient(
            90.,
            linear_color_stop(full, done),
            linear_color_stop(rest, done + 0.001),
        )
    };
    let level = div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .rounded_full()
        .map(|level| match done {
            Some(done) => level.bg(split(full, done)).when(light, |level| {
                level.group_hover(GO, move |style| style.bg(split(rgba(0xFFFAECFF), done)))
            }),
            None => level.bg(rest),
        });
    action(id, name)
        .group(GO)
        .relative()
        .text_color(text)
        .child(level)
        .child(div().relative().child(name))
}

/// Qué parte va, de 0 a 1, de una transición de `total` empezada en `since`. Pide otro
/// fotograma mientras dure.
fn passed(since: Option<Instant>, total: Duration, window: &mut Window, cx: &gpui::App) -> f32 {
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

/// Una foto que llena su caja, o la superficie neutra si no hay ninguna.
fn photo(art: Option<Arc<Image>>, radius: Pixels) -> Div {
    div()
        .size_full()
        .rounded(radius)
        .overflow_hidden()
        .bg(theme::surface_2())
        .children(art.map(|art| {
            img(art)
                .size_full()
                .rounded(radius)
                .object_fit(ObjectFit::Cover)
        }))
}

/// La foto creciendo desde `from` hasta la ventana, con las esquinas yéndose a 0.
fn grown(
    id: &'static str,
    art: Option<Arc<Image>>,
    from: Bounds<Pixels>,
    window: &Window,
) -> AnyElement {
    let viewport = window.viewport_size();
    let radius = window.rem_size() * 0.75;
    div()
        .absolute()
        .debug_selector(move || id.into())
        .with_animation(
            id,
            Animation::new(GROW).with_easing(ease(0.3, 0.1)),
            move |frame, t| {
                let rest = 1. - t;
                frame
                    .left(from.origin.x * rest)
                    .top(from.origin.y * rest)
                    .w(from.size.width + (viewport.width - from.size.width) * t)
                    .h(from.size.height + (viewport.height - from.size.height) * t)
                    .child(photo(art.clone(), radius * rest))
            },
        )
        .into_any_element()
}

/// `cubic-bezier(x1, 0, x2, 1)`, las curvas del prototipo.
fn ease(x1: f32, x2: f32) -> impl Fn(f32) -> f32 {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn at(position: Option<f64>, duration: Option<f64>) -> Option<f64> {
        left(&PlaybackInfo {
            position_secs: position,
            duration_secs: duration,
            ..PlaybackInfo::default()
        })
    }

    #[test]
    fn what_is_left_needs_both_the_duration_and_the_position() {
        assert_eq!(at(Some(85.), Some(100.)), Some(15.));
        assert_eq!(at(Some(101.), Some(100.)), Some(0.));
        for (position, duration) in [
            (None, Some(100.)),
            (Some(1.), None),
            (Some(1.), Some(0.)),
            (Some(5.), Some(10.)),
        ] {
            assert_eq!(at(position, duration), None);
        }
        assert_eq!(
            [filled(15.), filled(7.5), filled(0.)],
            [0., 0.5, 1.],
            "se llena con el tiempo que queda"
        );
    }

    #[test]
    fn the_curves_start_and_end_where_they_should() {
        for curve in [ease(0.2, 0.), ease(0.3, 0.1)] {
            assert!(curve(0.) < 0.001 && curve(1.) > 0.999);
            assert!(curve(0.5) > 0.5, "salida suave");
        }
    }

    /// El prototipo, y ventanas estrechas, bajas o en modo televisión.
    #[test]
    fn the_card_always_fits_the_window() {
        let desktop = Shape::card(size(100., 56.25), 0.);
        assert_eq!((desktop.width, desktop.photo), (27., 27. * 9. / 16.));
        assert_eq!(desktop.bottom, EDGE);
        for (width, height, rem) in [
            (1600., 900., 16.),
            (960., 600., 16.),
            (960., 600., 20.),
            (640., 480., 20.),
            (360., 640., 16.),
            (400., 300., 20.),
        ] {
            let viewport = size(px(width), px(height));
            let view = size(width / rem, height / rem);
            for band in [0., 8., 11.] {
                let card = Shape::card(view, band);
                let rect = card.rect(viewport, px(rem));
                assert!(
                    rect.left() >= px(0.) && rect.right() <= viewport.width,
                    "{view:?} {band}: {card:?}"
                );
                // Con sitio de sobra no toca la cabecera; sin él, la foto se quita entera.
                if card.photo > 0. {
                    assert!(rect.top() >= px(0.), "{view:?} {band}: {card:?}");
                }
                assert!(rect.bottom() <= viewport.height);
            }
        }
        assert!(Shape::card(size(18., 32.), 0.).stacked);
        assert!(!Shape::card(size(48., 30.), 9.).stacked);
    }
}
