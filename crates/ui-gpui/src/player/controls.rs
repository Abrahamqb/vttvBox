use super::monitor::Monitor;
use super::view::PlayerView;
use crate::input::actions::Activate;
use crate::theme;
use crate::widgets::button::{hint, hint_while, icon_button, icon_text_button, named, square};
use crate::widgets::help::{self, help};
use crate::widgets::icon::{self, glyph};
use application::PlaybackState;
use gpui::{
    Animation, AnimationExt, App, ClickEvent, Context, Div, FontWeight, KeyBinding, MouseButton,
    Pixels, SharedString, Stateful, Window,
    accesskit::{Role, Toggled},
    actions, canvas, deferred, div,
    prelude::*,
    px, relative, rems,
};
use std::{cell::Cell, rc::Rc, time::Duration};

pub(super) const CONTEXT: &str = "Player";
pub(super) const TRACKS_DIALOG: &str = "player/tracks";

actions!(
    playback,
    [
        Fullscreen,
        Mute,
        ChooseTracks,
        TogglePause,
        PreviousEpisode,
        NextEpisode,
        ToggleMonitor
    ]
);

/// Teclas del reproductor.
pub(crate) fn bindings() -> Vec<KeyBinding> {
    vec![
        // El último manda: Espacio pausa y, si el panel de pistas lo deja pasar, elige la fila.
        KeyBinding::new("space", Activate, Some(CONTEXT)),
        KeyBinding::new("space", TogglePause, Some(CONTEXT)),
        KeyBinding::new("f", Fullscreen, Some(CONTEXT)),
        KeyBinding::new("m", Mute, Some(CONTEXT)),
        KeyBinding::new("t", ChooseTracks, Some(CONTEXT)),
        KeyBinding::new("i", ToggleMonitor, Some(CONTEXT)),
        KeyBinding::new("p", PreviousEpisode, Some(CONTEXT)),
        KeyBinding::new("n", NextEpisode, Some(CONTEXT)),
    ]
}

#[derive(Clone, Copy)]
pub(super) enum Command {
    Back,
    Pause,
    Seek(f64),
    Volume(f64),
    Mute,
    Fullscreen,
    Tracks,
    Episode(Step),
    SkipIntro,
    Monitor,
}

/// A qué episodio se pasa.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// Al episodio anterior.
    Previous,
    /// Al episodio siguiente.
    Next,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Slider {
    Progress,
    Volume,
}

pub(super) const MUTE: &str = "player-mute";
pub(super) const PAUSE: &str = "player-pause";

/// Botón de la banda que se puede elegir con el mando.
pub(super) struct Stop {
    pub(super) id: &'static str,
    name: &'static str,
    pub(super) command: Command,
}

/// Los botones que se pueden pulsar ahora, de izquierda a derecha como en la banda.
pub(super) fn stops(view: &PlayerView, window: &Window, cx: &App) -> Vec<Stop> {
    let seek = view.can_seek();
    let there = |step| view.episodes.is_some_and(|episodes| episodes.has(step));
    let (_, pause) = pause_face(view);
    let (_, fullscreen) = fullscreen_face(window);
    [
        (true, MUTE, "Volumen", Command::Mute),
        (
            there(Step::Previous),
            "player-previous",
            "Episodio anterior",
            Command::Episode(Step::Previous),
        ),
        (
            seek,
            "player-back-10",
            "Retroceder 10 s",
            Command::Seek(-10.),
        ),
        (
            seek || view.info.state == PlaybackState::Ended,
            PAUSE,
            pause,
            Command::Pause,
        ),
        (
            seek,
            "player-forward-10",
            "Avanzar 10 s",
            Command::Seek(10.),
        ),
        (
            there(Step::Next),
            "player-next",
            "Episodio siguiente",
            Command::Episode(Step::Next),
        ),
        (
            Monitor::offered(cx) && view.status().is_none(),
            "player-monitor",
            "Monitor de recursos",
            Command::Monitor,
        ),
        (
            view.has_tracks(),
            "player-tracks",
            "Audio y subtítulos",
            Command::Tracks,
        ),
        (true, "player-fullscreen", fullscreen, Command::Fullscreen),
    ]
    .into_iter()
    .filter(|(there, ..)| *there)
    .map(|(_, id, name, command)| Stop { id, name, command })
    .collect()
}

fn pause_face(view: &PlayerView) -> (&'static [u8], &'static str) {
    match view.info.state {
        PlaybackState::Ended => (icon::ROTATE_CCW, "Ver de nuevo"),
        PlaybackState::Paused => (icon::PLAY, "Reanudar"),
        _ => (icon::PAUSE, "Pausar"),
    }
}

fn fullscreen_face(window: &Window) -> (&'static [u8], &'static str) {
    if window.is_fullscreen() {
        (icon::MINIMIZE, "Salir de pantalla completa")
    } else {
        (icon::MAXIMIZE, "Pantalla completa")
    }
}

/// El nombre de lo elegido con el mando, entre los dos tiempos (CA-121.6).
fn chosen_name(view: &PlayerView, window: &Window, cx: &mut App) -> Option<Stateful<Div>> {
    let id = view.chosen?;
    let stop = stops(view, window, cx)
        .into_iter()
        .find(|stop| stop.id == id)?;
    let arrows = (id == MUTE).then(|| help(help::Button::Navigate, cx));
    Some(
        div()
            .id("player-chosen")
            .debug_selector(|| "player-chosen".to_owned())
            .role(Role::Status)
            .aria_label(stop.name)
            .flex()
            .items_center()
            .gap_1()
            .child(stop.name)
            .children(arrows),
    )
}

/// El botón ya pintado, con su selector de pruebas y su orden.
fn control(
    el: Stateful<Div>,
    id: &'static str,
    command: Command,
    cx: &mut Context<PlayerView>,
) -> Stateful<Div> {
    el.debug_selector(|| id.to_owned()).on_click(cx.listener(
        move |view, _: &ClickEvent, window, cx| {
            view.perform(command, window, cx);
        },
    ))
}

/// Botón de la banda o la cabecera que solo lleva icono; ninguno toma el foco.
fn icon_control(
    id: &'static str,
    data: &'static [u8],
    name: &'static str,
    command: Command,
    cx: &mut Context<PlayerView>,
) -> Stateful<Div> {
    control(
        icon_button(id, data, name, None, theme::text()),
        id,
        command,
        cx,
    )
}

pub(super) fn header(
    title: SharedString,
    message: Option<&str>,
    cx: &mut Context<PlayerView>,
) -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .w_full()
        .bg(theme::video_glass())
        .px_6()
        .pt_2()
        .pb_2()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .child(
                    // El margen negativo de los iconos de los extremos quita el aire del botón:
                    // su dibujo empieza donde el tiempo y la barra.
                    icon_control("player-back", icon::ARROW_LEFT, "Volver", Command::Back, cx)
                        .ml(rems(-1.)),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_xl()
                        .font_weight(FontWeight::BOLD)
                        .child(title),
                ),
        )
        .children(message.map(|text| div().child(SharedString::from(text.to_owned()))))
}

/// El «volver» de la pantalla de apertura, donde el de la cabecera.
pub(super) fn loading_back(cx: &mut Context<PlayerView>) -> Div {
    div().absolute().top_0().left_0().px_6().pt_2().child(
        icon_control("player-back", icon::ARROW_LEFT, "Volver", Command::Back, cx).ml(rems(-1.)),
    )
}

pub(super) fn band(view: &PlayerView, window: &Window, cx: &mut Context<PlayerView>) -> Div {
    let duration = view.duration();
    let position = view
        .preview(Slider::Progress)
        .zip(duration)
        .map(|(fraction, duration)| fraction * duration)
        .or(view.info.position_secs);
    let progress = position
        .zip(duration)
        .map_or(0., |(pos, total)| pos / total);
    let volume = view.preview(Slider::Volume).unwrap_or(view.volume() / 100.);
    let (pause_icon, pause_label) = pause_face(view);
    let chosen = |el, id| crate::input::chosen_ring(el, view.chosen == Some(id));
    let fill = theme::surface_2();
    let pause = match view.info.state {
        PlaybackState::Ended => control(
            icon_text_button("player-pause", pause_icon, pause_label, fill, theme::text())
                .role(Role::Button)
                .aria_label(pause_label)
                .h(rems(2.75)),
            "player-pause",
            Command::Pause,
            cx,
        ),
        // Es el principal: se distingue por el tamaño del icono.
        PlaybackState::Playing | PlaybackState::Paused => {
            let face = square("player-pause", glyph(pause_icon, theme::text()).size_6());
            let face = named(theme::pointer(face), pause_label, None);
            control(face, "player-pause", Command::Pause, cx)
        }
        _ => disabled("player-pause", pause_icon, pause_label),
    };
    // Los saltos llevan además cuánto saltan.
    let jump = |id, data, name, seconds, cx: &mut Context<PlayerView>| {
        let enabled = view.can_seek();
        let tint = if enabled {
            theme::text()
        } else {
            theme::text_disabled()
        };
        let face = div()
            .id(id)
            .h(rems(2.75))
            .px_2()
            .rounded_md()
            .flex()
            .items_center()
            .gap_1()
            .text_color(tint)
            .child(glyph(data, tint))
            .child("10");
        let face = named(face, name, None);
        if enabled {
            let face = control(theme::pointer(face), id, Command::Seek(seconds), cx);
            chosen(face, id)
        } else {
            face
        }
    };
    // Solo en una serie; apagados si no hay a dónde ir.
    let step = |id, data, name, step, cx: &mut Context<PlayerView>| {
        let there = view.episodes.map(|episodes| episodes.has(step))?;
        Some(if there {
            chosen(icon_control(id, data, name, Command::Episode(step), cx), id)
        } else {
            disabled(id, data, name).debug_selector(|| id.to_owned())
        })
    };
    let (fullscreen_icon, fullscreen) = fullscreen_face(window);
    let muted = view.muted();
    let mute_icon = if muted || volume == 0. {
        icon::VOLUME_OFF
    } else {
        icon::VOLUME
    };
    let mute = if muted { "Activar sonido" } else { "Silenciar" };
    // El botón se llama por lo que hace al verlo y dice cuánto suena a un lector de pantalla.
    let level = format!(
        "Volumen, {:.0} %{}",
        100. * volume,
        if muted { ", silenciado" } else { "" }
    );
    // Sin el aviso de GPUI, que sale junto al puntero y taparía la barra.
    let speaker = theme::pointer(square("player-mute", glyph(mute_icon, theme::text())))
        .role(Role::Button)
        .aria_label(level)
        .on_hover(cx.listener(|view, over: &bool, _, cx| {
            view.mute_hint = *over;
            cx.notify();
        }));
    let speaker = chosen(control(speaker, MUTE, Command::Mute, cx), MUTE);
    // Su hueco está siempre: nada de la banda se mueve al aparecer.
    let bar = div().w(px(84.)).flex_none().ml_2();
    let bar = if view.volume_shown() {
        bar.child(div().when(muted, |bar| bar.opacity(0.4)).child(slider(
            Slider::Volume,
            volume,
            true,
            view.chosen == Some(MUTE),
            cx,
        )))
        .with_animation(
            "player-volume-fade",
            Animation::new(Duration::from_millis(120)),
            |bar, shown| bar.opacity(shown),
        )
        .into_any_element()
    } else {
        bar.h(px(28.)).into_any_element()
    };

    let body = div()
        .w_full()
        .relative()
        .bg(theme::video_glass())
        .px_6()
        .pt_3()
        .pb_2()
        .flex()
        .flex_col()
        .debug_selector(|| "player-band".to_owned())
        .child(measured(view.upnext.band.clone()))
        .child(
            div()
                .flex()
                .justify_between()
                .child(clock(position))
                .children(chosen_name(view, window, cx))
                .child(clock(duration)),
        )
        // La línea llega a los bordes del texto; el aire para arrastrarla queda por fuera.
        .child(div().mx(rems(-0.5)).child(slider(
            Slider::Progress,
            progress,
            duration.is_some() && view.can_seek(),
            view.chosen.is_none() && crate::input::ring_now(cx) == crate::input::Ring::Thick,
            cx,
        )))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_2()
                // Los dos lados miden igual para que la pausa quede en el centro.
                .child(
                    div().flex_1().flex().child(
                        // Icono y barra son una sola zona, sin huecos para el puntero.
                        div()
                            .id("player-volume-control")
                            .flex()
                            .items_center()
                            .on_hover(cx.listener(|view, over: &bool, _, cx| {
                                view.point_volume(*over, cx);
                            }))
                            .child(speaker.ml(rems(-0.85)))
                            .child(bar),
                    ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .children(step(
                            "player-previous",
                            icon::PREVIOUS,
                            "Episodio anterior",
                            Step::Previous,
                            cx,
                        ))
                        .child(jump(
                            "player-back-10",
                            icon::ROTATE_CCW,
                            "Retroceder 10 s",
                            -10.,
                            cx,
                        ))
                        .child(chosen(pause, PAUSE))
                        .child(jump(
                            "player-forward-10",
                            icon::ROTATE_CW,
                            "Avanzar 10 s",
                            10.,
                            cx,
                        ))
                        .children(step(
                            "player-next",
                            icon::NEXT,
                            "Episodio siguiente",
                            Step::Next,
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .justify_end()
                        .items_center()
                        .gap_2()
                        .when(Monitor::offered(cx) && view.status().is_none(), |row| {
                            let name = "Monitor de recursos";
                            let open = Monitor::open(cx);
                            let focus = view.monitor_focus.clone();
                            let tint = if open { theme::ivory() } else { theme::text() };
                            let face = icon_button("player-monitor", icon::GAUGE, name, None, tint)
                                .aria_toggled(if open { Toggled::True } else { Toggled::False })
                                .when(open, |face| face.bg(theme::surface_2()));
                            let button = control(face, "player-monitor", Command::Monitor, cx)
                                .track_focus(&view.monitor_focus)
                                .child(hint_while(
                                    move |window, _| focus.is_focused(window),
                                    name.into(),
                                    None,
                                ));
                            let shown = crate::input::ring_now(cx);
                            let button = crate::input::focus_ring(button, shown);
                            row.child(chosen(button, "player-monitor"))
                        })
                        .when(view.has_tracks(), |row| {
                            let name = "Audio y subtítulos";
                            let focus = view.tracks_focus.clone();
                            let button = icon_control(
                                "player-tracks",
                                icon::CAPTIONS,
                                name,
                                Command::Tracks,
                                cx,
                            )
                            .track_focus(&view.tracks_focus)
                            .child(hint_while(
                                move |window, _| focus.is_focused(window),
                                name.into(),
                                None,
                            ));
                            let shown = crate::input::ring_now(cx);
                            let button = crate::input::focus_ring(button, shown);
                            row.child(chosen(button, "player-tracks"))
                        })
                        .child(chosen(
                            icon_control(
                                "player-fullscreen",
                                fullscreen_icon,
                                fullscreen,
                                Command::Fullscreen,
                                cx,
                            )
                            .mr(rems(-0.8)),
                            "player-fullscreen",
                        )),
                ),
        )
        // Encima de toda la banda: no tapa ni la barra de volumen ni la de progreso.
        .when(view.mute_hint, |band| {
            band.child(
                div()
                    .absolute()
                    .bottom(relative(1.))
                    .left_6()
                    .mb_1()
                    .debug_selector(|| "player-mute-hint".to_owned())
                    .child(hint(mute.into())),
            )
        });
    // El panel de pistas va sobre la banda en el mismo contenedor: sigue su altura si la banda
    // se parte en filas. Cada capa diferida cuelga directamente de un padre sin diferir, para
    // que el foco del diálogo siga dentro del reproductor.
    div()
        .absolute()
        .bottom_0()
        .left_0()
        .w_full()
        .flex()
        .flex_col()
        .when(view.tracks.open, |dock| {
            dock.child(super::tracks::tracks_panel(view, window, cx))
        })
        .child(deferred(body.occlude()))
}

/// Deja en `height` lo que mide la banda, que puede partirse en filas: el aviso del siguiente
/// episodio va encima.
fn measured(height: Rc<Cell<Pixels>>) -> impl IntoElement {
    canvas(
        move |bounds, window, cx| {
            if height.replace(bounds.size.height) != bounds.size.height {
                window.defer(cx, |window, _| window.refresh());
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn disabled(id: &'static str, data: &'static [u8], name: &'static str) -> Stateful<Div> {
    named(square(id, glyph(data, theme::text_disabled())), name, None)
}

fn clock(secs: Option<f64>) -> String {
    let Some(secs) = secs else {
        return "—".into();
    };
    let total = secs.max(0.) as u64;
    if total >= 3600 {
        format!("{}:{:02}:{:02}", total / 3600, total / 60 % 60, total % 60)
    } else {
        format!("{:02}:{:02}", total / 60, total % 60)
    }
}

fn slider(
    slider: Slider,
    value: f64,
    enabled: bool,
    chosen: bool,
    cx: &mut Context<PlayerView>,
) -> Stateful<Div> {
    let value = relative(value.clamp(0., 1.) as f32);
    // Elegida con el mando, la línea se engrosa y su punto crece (CA-121.6).
    let (line, dot) = if chosen {
        (px(6.), px(20.))
    } else {
        (px(4.), px(12.))
    };
    let id = match slider {
        Slider::Progress => "player-progress",
        Slider::Volume => "player-volume",
    };
    let track = div()
        .id(id)
        .debug_selector(|| id.to_string())
        .w_full()
        .h(px(28.))
        .relative()
        .rounded_md()
        .flex()
        .items_center()
        .px_2()
        .child(
            div()
                .w_full()
                .h(line)
                .relative()
                .rounded_full()
                .bg(theme::text_secondary())
                .child(div().w(value).h_full().rounded_full().bg(theme::accent()))
                .child(
                    div()
                        .absolute()
                        .left(value)
                        .top((line - dot) / 2.)
                        .ml(-dot / 2.)
                        .size(dot)
                        .rounded_full()
                        .bg(theme::text()),
                ),
        );
    if !enabled {
        return track;
    }
    let bounds = Rc::new(Cell::new(None));
    let probe = bounds.clone();
    theme::pointer(track)
        .child(
            canvas(move |rect, _, _| probe.set(Some(rect)), |_, (), _, _| {})
                .absolute()
                .top_0()
                .left_2()
                .right_2()
                .h_full(),
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |view, event: &gpui::MouseDownEvent, _, cx| {
                if let Some(bounds) = bounds.get() {
                    view.start_drag(slider, bounds, event.position.x, cx);
                }
            }),
        )
}
