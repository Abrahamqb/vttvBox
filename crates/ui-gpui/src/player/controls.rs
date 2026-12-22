use super::view::PlayerView;
use crate::input::actions::Activate;
use crate::theme;
use crate::widgets::button::{icon_button, icon_text_button, named, square};
use crate::widgets::icon::{self, glyph};
use application::PlaybackState;
use gpui::{
    ClickEvent, Context, Div, FontWeight, KeyBinding, MouseButton, SharedString, Stateful, Window,
    accesskit::Role, actions, canvas, deferred, div, prelude::*, px, relative, rems,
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
        .py_2()
        .flex()
        .flex_col()
        .gap_2()
        .child(
            div()
                .flex()
                .items_center()
                .gap_4()
                .child(icon_control(
                    "player-back",
                    icon::ARROW_LEFT,
                    "Volver",
                    Command::Back,
                    cx,
                ))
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
    let (pause_icon, pause_label) = match view.info.state {
        PlaybackState::Ended => (icon::ROTATE_CCW, "Ver de nuevo"),
        PlaybackState::Paused => (icon::PLAY, "Reanudar"),
        _ => (icon::PAUSE, "Pausar"),
    };
    let fill = theme::selection_fill();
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
            control(theme::pointer(face), id, Command::Seek(seconds), cx)
        } else {
            face
        }
    };
    let (fullscreen_icon, fullscreen) = if window.is_fullscreen() {
        (icon::MINIMIZE, "Salir de pantalla completa")
    } else {
        (icon::MAXIMIZE, "Pantalla completa")
    };
    let muted = view.muted();
    let (mute_icon, mute) = if muted {
        (icon::VOLUME_OFF, "Activar sonido")
    } else {
        (icon::VOLUME, "Silenciar")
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
                        .child(icon_control(
                            "player-mute",
                            mute_icon,
                            mute,
                            Command::Mute,
                            cx,
                        ))
                        .child(
                            div()
                                .w(px(84.))
                                .when(muted, |bar| bar.opacity(0.4))
                                .child(slider(Slider::Volume, volume, true, cx)),
                        )
                        // El hueco se conserva para que nada se mueva al silenciar.
                        .child(div().w(rems(3.)).text_sm().children((!muted).then(|| {
                            div()
                                .debug_selector(|| "player-volume-percent".to_owned())
                                .child(format!("{:.0} %", 100. * volume))
                        }))),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(jump(
                            "player-back-10",
                            icon::ROTATE_CCW,
                            "Retroceder 10 s",
                            -10.,
                            cx,
                        ))
                        .child(pause)
                        .child(jump(
                            "player-forward-10",
                            icon::ROTATE_CW,
                            "Avanzar 10 s",
                            10.,
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .when(view.has_tracks(), |row| {
                            let button = icon_text_button(
                                "player-tracks",
                                icon::CAPTIONS,
                                "Audio y subtítulos",
                                theme::surface_2(),
                                theme::text(),
                            )
                            .role(Role::Button)
                            .aria_label("Audio y subtítulos")
                            .h(rems(2.75));
                            let shown = crate::input::ring_visible(cx);
                            let button = control(button, "player-tracks", Command::Tracks, cx)
                                .track_focus(&view.tracks_focus);
                            row.child(crate::input::focus_ring(button, shown))
                        })
                        .child(icon_control(
                            "player-fullscreen",
                            fullscreen_icon,
                            fullscreen,
                            Command::Fullscreen,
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
