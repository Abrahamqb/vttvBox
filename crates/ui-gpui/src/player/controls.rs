use super::view::PlayerView;
use crate::input::actions::Activate;
use crate::theme;
use crate::widgets::button::{button, plain_button};
use application::PlaybackState;
use gpui::{
    ClickEvent, Context, Div, FontWeight, KeyBinding, MouseButton, SharedString, Stateful, Window,
    actions, canvas, deferred, div, prelude::*, px, relative,
};
use std::{cell::Cell, rc::Rc};

pub(super) const CONTEXT: &str = "Player";
pub(super) const TRACKS_DIALOG: &str = "player/tracks";

actions!(playback, [Fullscreen, Mute, ChooseTracks]);

pub(crate) fn bindings() -> Vec<KeyBinding> {
    vec![
        KeyBinding::new("space", Activate, Some(CONTEXT)),
        KeyBinding::new("f", Fullscreen, Some(CONTEXT)),
        KeyBinding::new("m", Mute, Some(CONTEXT)),
        KeyBinding::new("t", ChooseTracks, Some(CONTEXT)),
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
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Slider {
    Progress,
    Volume,
}

fn control(
    id: &'static str,
    label: &'static str,
    command: Command,
    primary: bool,
    cx: &mut Context<PlayerView>,
) -> Stateful<Div> {
    let color = if primary {
        theme::selection_fill()
    } else {
        theme::surface_2()
    };
    button(id, label, color)
        .role(gpui::accesskit::Role::Button)
        .aria_label(label)
        .debug_selector(|| id.to_owned())
        .h(px(44.))
        .flex()
        .items_center()
        .justify_center()
        .on_click(cx.listener(move |view, _: &ClickEvent, window, cx| {
            view.perform(command, window, cx);
        }))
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
        .py_2()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .child(control("player-back", "‹ Volver", Command::Back, false, cx))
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
    let pause_label = match view.info.state {
        PlaybackState::Ended => "Ver de nuevo",
        PlaybackState::Paused => "Reanudar",
        _ => "Pausar",
    };
    let pause = match view.info.state {
        PlaybackState::Playing | PlaybackState::Paused | PlaybackState::Ended => {
            control("player-pause", pause_label, Command::Pause, true, cx)
        }
        _ => disabled("player-pause", pause_label),
    };
    let jump = |id, label, seconds, cx: &mut Context<PlayerView>| {
        if view.can_seek() {
            control(id, label, Command::Seek(seconds), false, cx)
        } else {
            disabled(id, label)
        }
    };
    let fullscreen = if window.is_fullscreen() {
        "Salir de pantalla completa"
    } else {
        "Pantalla completa"
    };
    let mute = if view.muted() {
        "Activar sonido"
    } else {
        "Silenciar"
    };

    let body = div()
        .w_full()
        .bg(theme::video_glass())
        .px_6()
        .py_3()
        .flex()
        .flex_col()
        .debug_selector(|| "player-band".to_owned())
        .child(
            div()
                .flex()
                .justify_between()
                .child(clock(position))
                .child(clock(duration)),
        )
        .child(slider(
            Slider::Progress,
            progress,
            duration.is_some() && view.can_seek(),
            cx,
        ))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(control("player-mute", mute, Command::Mute, false, cx))
                        .child(
                            div()
                                .w(px(84.))
                                .child(slider(Slider::Volume, volume, true, cx)),
                        )
                        .child(div().text_sm().child(format!("{:.0} %", 100. * volume))),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(jump("player-back-10", "−10 s", -10., cx))
                        .child(pause)
                        .child(jump("player-forward-10", "+10 s", 10., cx)),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(view.has_tracks(), |row| {
                            row.child(
                                control(
                                    "player-tracks",
                                    "Audio y subtítulos",
                                    Command::Tracks,
                                    false,
                                    cx,
                                )
                                .track_focus(&view.tracks_focus)
                                .focus(crate::input::ring),
                            )
                        })
                        .child(control(
                            "player-fullscreen",
                            fullscreen,
                            Command::Fullscreen,
                            false,
                            cx,
                        )),
                ),
        );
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

fn disabled(id: &'static str, label: &'static str) -> Stateful<Div> {
    plain_button(id, label, theme::surface_2())
        .h(px(44.))
        .flex()
        .items_center()
        .justify_center()
        .text_color(theme::text_disabled())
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
    cx: &mut Context<PlayerView>,
) -> Stateful<Div> {
    let value = relative(value.clamp(0., 1.) as f32);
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
                .h_1()
                .relative()
                .rounded_full()
                .bg(theme::text_secondary())
                .child(div().w(value).h_full().rounded_full().bg(theme::accent()))
                .child(
                    div()
                        .absolute()
                        .left(value)
                        .top(px(-4.))
                        .ml(px(-6.))
                        .size(px(12.))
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
                .left(px(8.))
                .right(px(8.))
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
