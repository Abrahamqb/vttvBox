use super::view::PlayerView;
use crate::addons_panel::{button, plain_button};
use crate::input::{self, Spot, actions::Activate};
use crate::theme;
use crate::widgets::selectable::selectable;
use application::{PlaybackState, Track};
use gpui::{
    AnyElement, ClickEvent, Context, Div, FontWeight, KeyBinding, MouseButton, ScrollHandle,
    SharedString, Stateful, Window, actions, canvas, deferred, div, prelude::*, px, relative,
};
use std::{cell::Cell, rc::Rc};

pub(super) const CONTEXT: &str = "Player";
pub(super) const TRACKS: &str = "player/tracks";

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

#[derive(Default)]
pub(super) struct Tracks {
    pub(super) open: bool,
    scroll: ScrollHandle,
}

impl Tracks {
    pub(super) fn reset(&mut self) {
        self.scroll = ScrollHandle::new();
    }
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
                            row.child(control(
                                "player-tracks",
                                "Pistas",
                                Command::Tracks,
                                false,
                                cx,
                            ))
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
            dock.child(tracks_panel(view, window, cx))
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

/// Pistas de audio y de subtítulos del medio en reproducción (HU-04, HU-05).
fn tracks_panel(view: &PlayerView, window: &Window, cx: &mut Context<PlayerView>) -> AnyElement {
    let heading = |text: &'static str| div().font_weight(FontWeight::BOLD).child(text);
    let note = |text: &str| {
        div()
            .text_sm()
            .text_color(theme::text_secondary())
            .child(SharedString::from(text.to_owned()))
            .into_any_element()
    };
    let audio = &view.info.audio_tracks;
    let scroll = view.tracks.scroll.clone();
    // Cada fila es hijo de la lista: tras el título «Audio» (0) vienen las de audio.
    let mut audio_rows: Vec<AnyElement> = audio
        .iter()
        .enumerate()
        .map(|(n, track)| {
            let id = track.id;
            input::clickable(
                track_button(("audio", id as usize), track),
                Spot::new(format!("player/audio/{id}"))
                    .in_dialog(TRACKS)
                    .in_list(&scroll, 1 + n),
                cx,
                move |view, _: &ClickEvent, _, cx| view.pick_audio(id, cx),
            )
            .into_any_element()
        })
        .collect();
    if audio.is_empty() {
        audio_rows.push(note("Sin pistas de audio."));
    } else if audio.len() == 1 {
        audio_rows.push(note("No hay otras pistas de audio."));
    }
    let subtitles = &view.info.subtitle_tracks;
    let none_selected = subtitles.iter().all(|t| !t.selected);
    let mut subtitle_rows: Vec<AnyElement> = Vec::new();
    if subtitles.is_empty() {
        subtitle_rows.push(note("Sin subtítulos."));
    } else {
        // Tras las filas de audio, el espacio y el título «Subtítulos».
        let first = audio_rows.len() + 3;
        subtitle_rows.push(
            input::clickable(
                selectable("sub-off", "Ocultar subtítulos".to_owned(), none_selected),
                Spot::new("player/sub/off")
                    .in_dialog(TRACKS)
                    .in_list(&scroll, first),
                cx,
                |view, _: &ClickEvent, _, cx| view.pick_subtitle(None, cx),
            )
            .into_any_element(),
        );
        subtitle_rows.extend(subtitles.iter().enumerate().map(|(n, track)| {
            let id = track.id;
            input::clickable(
                track_button(("sub", id as usize), track),
                Spot::new(format!("player/sub/{id}"))
                    .in_dialog(TRACKS)
                    .in_list(&scroll, first + 1 + n),
                cx,
                move |view, _: &ClickEvent, _, cx| view.pick_subtitle(Some(id), cx),
            )
            .into_any_element()
        }));
    }
    let rows = div()
        .id("tracks")
        .track_scroll(&scroll)
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap_1()
        .child(heading("Audio"))
        .children(audio_rows)
        .child(div().h(px(8.)))
        .child(heading("Subtítulos"))
        .children(subtitle_rows);
    let close = input::clickable(
        button("player-close-tracks", "Cerrar", theme::surface_2()),
        Spot::new("player/tracks/close").in_dialog(TRACKS).initial(),
        cx,
        |view, _, window, cx| view.perform(Command::Tracks, window, cx),
    );
    input::dialog(
        TRACKS,
        div()
            .self_end()
            .mr_6()
            .flex_shrink_0()
            .w(px(320.))
            .max_h(window.viewport_size().height * 0.6)
            .debug_selector(|| "player-tracks-panel".to_owned())
            .bg(theme::video_glass())
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child("Pistas")
                    .child(close),
            )
            .child(rows),
        cx,
    )
}

fn track_button(id: impl Into<gpui::ElementId>, track: &Track) -> gpui::Stateful<gpui::Div> {
    selectable(id, track_label(track), track.selected)
}

/// Texto de una pista: título e idioma si los hay, y si viene de un addon.
fn track_label(track: &Track) -> String {
    let base = match (&track.title, &track.lang) {
        (Some(title), Some(lang)) => format!("{title} ({lang})"),
        (Some(name), None) | (None, Some(name)) => name.clone(),
        (None, None) => format!("Pista {}", track.id),
    };
    if track.external {
        format!("{base} · del addon")
    } else {
        base
    }
}

/// Marca como elegida la pista `id` (ninguna con `None`) sin esperar al reproductor, para
/// que la lista responda al clic al instante; el reproductor confirma en su siguiente lectura.
pub(super) fn mark_selected(tracks: &mut [Track], id: Option<u32>) {
    for track in tracks {
        track.selected = Some(track.id) == id;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn track(id: u32, lang: Option<&str>, title: Option<&str>, external: bool) -> Track {
        Track {
            id,
            lang: lang.map(Into::into),
            title: title.map(Into::into),
            selected: false,
            external,
        }
    }

    #[test]
    fn track_labels_use_title_language_and_origin() {
        assert_eq!(
            track_label(&track(1, Some("spa"), Some("Español"), false)),
            "Español (spa)"
        );
        assert_eq!(track_label(&track(2, Some("eng"), None, false)), "eng");
        assert_eq!(track_label(&track(3, None, None, false)), "Pista 3");
        assert_eq!(
            track_label(&track(4, Some("fra"), None, true)),
            "fra · del addon"
        );
    }

    #[test]
    fn marking_a_track_selects_only_that_one_and_none_clears_all() {
        let mut tracks = vec![track(1, None, None, false), track(2, None, None, false)];
        mark_selected(&mut tracks, Some(2));
        assert_eq!(
            tracks.iter().map(|t| t.selected).collect::<Vec<_>>(),
            [false, true]
        );
        mark_selected(&mut tracks, None);
        assert!(tracks.iter().all(|t| !t.selected));
    }
}
