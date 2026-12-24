use super::controls::{Command, TRACKS_DIALOG as TRACKS};
use super::view::PlayerView;
use crate::input::{self, Spot};
use crate::theme;
use crate::widgets::button::icon_button;
use crate::widgets::icon;
use crate::widgets::selectable::{marked, selectable};
use application::Track;
use domain::Language;
use gpui::{
    AnyElement, ClickEvent, Context, FontWeight, ScrollHandle, SharedString, Window, div,
    prelude::*, px,
};

#[derive(Default)]
pub(super) struct Tracks {
    pub(super) open: bool,
    pub(super) scroll: ScrollHandle,
}

impl Tracks {
    pub(super) fn reset(&mut self) {
        self.scroll = ScrollHandle::new();
    }
}

/// Pistas de audio y de subtítulos del medio en reproducción (HU-04, HU-05).
pub(super) fn tracks_panel(
    view: &PlayerView,
    window: &Window,
    cx: &mut Context<PlayerView>,
) -> AnyElement {
    let heading = |text: &'static str| div().font_weight(FontWeight::BOLD).child(text);
    let note = |text: &str| {
        div()
            .text_sm()
            .text_color(theme::text_secondary())
            .child(SharedString::from(text.to_owned()))
            .into_any_element()
    };
    let audio = &view.info.audio_tracks;
    let audio_labels = track_labels(audio);
    let scroll = view.tracks.scroll.clone();
    // El foco empieza en la pista que suena, como en las demás listas para elegir.
    let current = audio.iter().position(|track| track.selected).unwrap_or(0);
    // Cada fila es hijo de la lista: tras el título «Audio» (0) vienen las de audio.
    let mut audio_rows: Vec<AnyElement> = audio
        .iter()
        .enumerate()
        .map(|(n, track)| {
            let id = track.id;
            let spot = Spot::new(format!("player/audio/{id}"))
                .in_dialog(TRACKS)
                .in_list(&scroll, 1 + n);
            input::clickable(
                marked(
                    ("audio", id as usize),
                    audio_labels[n].clone(),
                    track.selected,
                    false,
                ),
                if n == current { spot.initial() } else { spot },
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
    let labels = track_labels(subtitles);
    let none_selected = subtitles.iter().all(|t| !t.selected);
    let mut subtitle_rows: Vec<AnyElement> = Vec::new();
    if subtitles.is_empty() {
        subtitle_rows.push(note("Sin subtítulos."));
    } else {
        // Tras las filas de audio, el espacio y el título «Subtítulos».
        let first = audio_rows.len() + 3;
        subtitle_rows.push(
            input::clickable(
                marked("sub-off", "Desactivados".into(), none_selected, false),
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
                marked(
                    ("sub", id as usize),
                    labels[n].clone(),
                    track.selected,
                    false,
                ),
                Spot::new(format!("player/sub/{id}"))
                    .in_dialog(TRACKS)
                    .in_list(&scroll, first + 1 + n),
                cx,
                move |view, _: &ClickEvent, _, cx| view.pick_subtitle(Some(id), cx),
            )
            .into_any_element()
        }));
    }
    // Última acción, separada de las pistas y solo si la fuente no trae el idioma.
    let other = view.lacks_language.then(|| {
        // Tras las filas de audio y de subtítulos, sus dos títulos, su hueco y este.
        let at = audio_rows.len() + subtitle_rows.len() + 4;
        input::clickable(
            selectable("player-other-source", "Elegir otra fuente".into(), false)
                .debug_selector(|| "player-other-source".into())
                .role(gpui::accesskit::Role::Button)
                .aria_label("Elegir otra fuente"),
            Spot::new("player/tracks/other")
                .in_dialog(TRACKS)
                .in_list(&scroll, at),
            cx,
            |view, _: &ClickEvent, _, cx| view.choose_source(cx),
        )
    });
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
        .children(subtitle_rows)
        .children(
            other
                .is_some()
                .then(|| div().flex_shrink_0().h(px(1.)).my_2().bg(theme::border())),
        )
        .children(other);
    let close_spot = Spot::new("player/tracks/close").in_dialog(TRACKS);
    let close = input::clickable(
        icon_button(
            "player-close-tracks",
            icon::CLOSE,
            "Cerrar",
            // Sin su nombre al enfocarlo: bajo la X parecía un segundo botón de cerrar.
            None,
            theme::text(),
        ),
        if audio.is_empty() {
            close_spot.initial()
        } else {
            close_spot
        },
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
            .rounded(px(12.))
            .border_1()
            .border_color(theme::border())
            .bg(theme::glass_panel())
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child("Audio y subtítulos")
                    .child(close),
            )
            .child(rows),
        cx,
    )
}

/// Los textos de una lista: los que coinciden se numeran, para poder distinguirlos.
fn track_labels(tracks: &[Track]) -> Vec<String> {
    let labels: Vec<_> = tracks.iter().map(track_label).collect();
    (labels.iter().enumerate())
        .map(|(n, label)| {
            let same = |labels: &[String]| labels.iter().filter(|other| *other == label).count();
            match same(&labels) {
                1 => label.clone(),
                _ => format!("{label} ({})", same(&labels[..=n])),
            }
        })
        .collect()
}

/// Texto de una pista: su idioma en español y su título, si dice algo más. Un código que no se
/// conoce se muestra tal cual. Los subtítulos de un addon llegan sin título; los del respaldo
/// llevan su origen (AD-74).
fn track_label(track: &Track) -> String {
    let title = track.title.as_deref();
    let language = Language::of_track(track.lang.as_deref(), title);
    let name = language.and_then(Language::name);
    let base = match (name, language) {
        (Some(name), Some(language)) => match title.filter(|title| !language.is_all_of(title)) {
            Some(title) => format!("{name} · {title}"),
            None => name.to_owned(),
        },
        _ => match (title, &track.lang) {
            (Some(title), Some(lang)) => format!("{title} ({lang})"),
            (Some(only), None) => only.to_owned(),
            (None, Some(only)) => only.clone(),
            (None, None) => format!("Pista {}", track.id),
        },
    };
    if track.external && title.is_none() {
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
            forced: false,
            hearing_impaired: false,
            visual_impaired: false,
        }
    }

    #[test]
    fn track_labels_name_the_language_in_spanish_without_repeating_it() {
        for (lang, title, external, expected) in [
            (Some("eng"), None, false, "Inglés"),
            (Some("spa"), Some("Español"), false, "Español"),
            (Some("spa"), Some("Latino"), false, "Español (Latino)"),
            (
                Some("spa"),
                Some("Español (LAT)"),
                false,
                "Español (Latino)",
            ),
            (Some("spa"), Some("Castellano"), false, "Español (España)"),
            (
                Some("es-ES"),
                Some("Español de España"),
                false,
                "Español (España)",
            ),
            (None, Some("Latino"), false, "Español (Latino)"),
            (Some("fre"), Some("French"), false, "Francés"),
            (Some("eng"), Some("SDH"), false, "Inglés · SDH"),
            (
                Some("spa"),
                Some("Latino 5.1"),
                false,
                "Español (Latino) · Latino 5.1",
            ),
            (
                Some("es-419"),
                Some("OpenSubtitles"),
                true,
                "Español (Latino) · OpenSubtitles",
            ),
            (Some("fra"), None, true, "Francés · del addon"),
            (Some("tlh"), None, false, "tlh"),
            (Some("tlh"), Some("Klingon"), false, "Klingon (tlh)"),
            (Some("und"), None, false, "und"),
            (None, Some("Surround"), false, "Surround"),
            (None, None, false, "Pista 3"),
        ] {
            assert_eq!(track_label(&track(3, lang, title, external)), expected);
        }
    }

    #[test]
    fn tracks_with_the_same_text_are_numbered() {
        let latin = |id| track(id, Some("es-419"), Some("OpenSubtitles"), true);
        let english = track(2, Some("eng"), None, false);
        assert_eq!(
            track_labels(&[latin(1), english, latin(3)]),
            [
                "Español (Latino) · OpenSubtitles (1)",
                "Inglés",
                "Español (Latino) · OpenSubtitles (2)",
            ]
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
