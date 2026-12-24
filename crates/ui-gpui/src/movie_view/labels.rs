//! Cómo se dice el audio y los subtítulos de una fuente (HU-62, AD-103).

use application::ReadSource;
use domain::Language;

/// Un dato de la fila: como se ve, abreviado, y como lo oye un lector de pantalla.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Label {
    /// Texto que se ve.
    pub(crate) text: String,
    /// Texto que lee un lector de pantalla.
    pub(crate) spoken: String,
    /// Es un doblaje: lleva el micrófono.
    pub(crate) dubbed: bool,
}

/// El audio de una fuente. Con varios manda `wanted`, la pestaña o el idioma del perfil. Sin
/// saber el `original` del título no se afirma que esté doblada (CA-62.3). `None` si no se sabe
/// de ningún audio.
pub(crate) fn audio(
    found: &[Language],
    wanted: Option<Language>,
    original: Option<Language>,
) -> Option<Label> {
    let is_dub = |language| original.is_some_and(|original| original.distance(&[language]) >= 3);
    let mut named = named(found);
    sort(&mut named, wanted);
    let Some(&first) = named.first() else {
        return (!found.is_empty()).then(|| Label {
            text: "Otro idioma".into(),
            spoken: "audio en otro idioma".into(),
            dubbed: false,
        });
    };
    let dubbed = is_dub(first);
    // Los demás de la misma clase: con el original a la vista, los doblajes no se cuentan.
    let others = named[1..]
        .iter()
        .filter(|&&other| original.is_none() || is_dub(other) == dubbed)
        .count();
    let (plus, more) = more(others);
    let (code, spoken) = (code(first), spoken(first));
    Some(if dubbed {
        Label {
            text: format!("Doblada {code}{plus}"),
            spoken: format!("doblada al {spoken}{more}"),
            dubbed,
        }
    } else {
        Label {
            text: format!("{code}{plus}"),
            spoken: format!("audio {spoken}{more}"),
            dubbed,
        }
    })
}

/// Los subtítulos completos de una fuente. `video` es lo comprobado en el archivo, que vale más
/// que su texto (CA-62.4); los subtítulos externos del addon cuentan siempre. `None` si no se
/// sabe de ninguno: nunca se dice «sin subtítulos» (CA-62.5). `wanted` es el idioma de
/// subtítulos del perfil, no el del audio.
pub(crate) fn subtitles(
    video: Option<&[Language]>,
    source: &ReadSource,
    wanted: Option<Language>,
) -> Option<Label> {
    let stream = &source.stream;
    let claimed = match video {
        // No trae ninguno: lo que diga el texto no vale.
        Some([]) => Vec::new(),
        Some(found) if found.iter().any(|language| language.name().is_some()) => found.to_vec(),
        // No se sabe el de los que trae, o no se miraron.
        _ => source.subtitles.clone(),
    };
    let any = video.is_some_and(|found| !found.is_empty())
        || !claimed.is_empty()
        || !stream.subtitles.is_empty();
    if !any {
        return None;
    }
    let external = stream
        .subtitles
        .iter()
        .filter_map(|subtitle| Language::of_track(Some(&subtitle.lang), None));
    let mut found = named(&claimed.into_iter().chain(external).collect::<Vec<_>>());
    sort(&mut found, wanted);
    let (text, spoken) = match found.first() {
        Some(&first) => {
            let (plus, more) = more(found.len() - 1);
            (
                format!("Sub. {}{plus}", code(first)),
                format!("subtítulos en {}{more}", spoken(first)),
            )
        }
        None => ("Sub.".into(), "subtítulos".into()),
    };
    Some(Label {
        text,
        spoken,
        dubbed: false,
    })
}

/// Los que tienen nombre, sin repetir y sin el español sin precisar si ya se sabe cuál es.
fn named(found: &[Language]) -> Vec<Language> {
    let precise =
        found.contains(&Language::SpanishLatam) || found.contains(&Language::SpanishSpain);
    let mut named = Vec::new();
    for &language in found {
        if language.name().is_some()
            && !(precise && language == Language::Spanish)
            && !named.contains(&language)
        {
            named.push(language);
        }
    }
    named
}

/// Primero el que mejor sirve a `wanted` y, sin eso, el español.
fn sort(found: &mut [Language], wanted: Option<Language>) {
    found.sort_by_key(|&language| {
        let wanted = wanted.map_or(0, |wanted| wanted.distance(&[language]));
        (wanted, Language::Spanish.distance(&[language]))
    });
}

/// El código que se ve en la fila (CA-66.10).
fn code(language: Language) -> String {
    match language {
        Language::SpanishLatam => "ES-MX".into(),
        Language::SpanishSpain => "ES-ES".into(),
        other => other.code().to_uppercase(),
    }
}

/// El idioma entero, para una frase o el nombre accesible.
pub(crate) fn spoken(language: Language) -> String {
    match language {
        Language::SpanishLatam => "español latino".into(),
        Language::SpanishSpain => "español de España".into(),
        other => other.name().unwrap_or("otro idioma").to_lowercase(),
    }
}

/// Cuántos idiomas más hay, para la fila y en frase.
fn more(others: usize) -> (String, String) {
    match others {
        0 => (String::new(), String::new()),
        1 => (" +1".into(), " y 1 idioma más".into()),
        others => (format!(" +{others}"), format!(" y {others} idiomas más")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Language::{English as En, Japanese as Ja, Spanish as Es};
    use Language::{SpanishLatam as Lat, SpanishSpain as Cast};
    use domain::{Stream, StreamSource, Subtitle};

    fn stream(text: &str, external: &[&str]) -> ReadSource {
        let stream = Stream {
            addon: "Fuente".into(),
            name: String::new(),
            description: text.into(),
            size_bytes: None,
            binge_group: None,
            source: StreamSource::Url(String::new()),
            subtitles: external
                .iter()
                .map(|lang| Subtitle {
                    lang: (*lang).into(),
                    url: String::new(),
                })
                .collect(),
        };
        ReadSource::new((0, 0), &stream)
    }

    #[test]
    fn the_tab_or_the_profile_picks_the_audio_and_only_then_it_is_compared() {
        let fr = Language::of_original("fr").unwrap();
        for (original, found, wanted, expected, dubbed) in [
            (Some(En), vec![En], Some(Lat), Some("EN"), false),
            (Some(En), vec![Lat], Some(Lat), Some("Doblada ES-MX"), true),
            // Con varios audios manda la pestaña: en Inglés es el original, no un doblaje.
            (Some(En), vec![En, Lat], Some(En), Some("EN"), false),
            (
                Some(En),
                vec![En, Lat],
                Some(Lat),
                Some("Doblada ES-MX"),
                true,
            ),
            (Some(En), vec![En, Lat], None, Some("Doblada ES-MX"), true),
            (
                Some(En),
                vec![Cast, fr, Lat],
                Some(Lat),
                Some("Doblada ES-MX +2"),
                true,
            ),
            (
                Some(En),
                vec![fr, Cast],
                None,
                Some("Doblada ES-ES +1"),
                true,
            ),
            (Some(En), vec![Es, Lat], None, Some("Doblada ES-MX"), true),
            (Some(Ja), vec![Ja], Some(Lat), Some("JA"), false),
            (Some(Ja), vec![En, Ja], Some(Lat), Some("Doblada EN"), true),
            (Some(Ja), vec![Language::OTHER, Ja], None, Some("JA"), false),
            (Some(Es), vec![Lat], Some(Lat), Some("ES-MX"), false),
            (
                Some(Es),
                vec![Lat, Cast],
                Some(Cast),
                Some("ES-ES +1"),
                false,
            ),
            (Some(Es), vec![Es, En], None, Some("ES"), false),
            (Some(En), vec![fr], Some(Lat), Some("Doblada FR"), true),
            (
                Some(En),
                vec![Language::OTHER],
                None,
                Some("Otro idioma"),
                false,
            ),
            (Some(En), vec![], Some(Lat), None, false),
            // Sin saber el original no se dice que esté doblada.
            (None, vec![Lat], Some(Lat), Some("ES-MX"), false),
            (None, vec![En, Lat], None, Some("ES-MX +1"), false),
        ] {
            let label = audio(&found, wanted, original);
            assert_eq!(
                label
                    .as_ref()
                    .map(|label| (label.text.as_str(), label.dubbed)),
                expected.map(|text| (text, dubbed)),
                "{original:?} {found:?} {wanted:?}"
            );
        }
    }

    #[test]
    fn subtitles_say_one_language_and_how_many_more() {
        let some = |languages: &'static [Language]| Some(languages);
        for (video, text, external, wanted, expected) in [
            (None, "", &[][..], Some(Lat), None),
            (some(&[]), "", &[], None, None),
            (some(&[Es]), "", &[], None, Some("Sub. ES")),
            (some(&[En, Es]), "", &[], None, Some("Sub. ES +1")),
            (some(&[En, Es]), "", &[], Some(En), Some("Sub. EN +1")),
            (some(&[En, Lat]), "", &[], Some(Cast), Some("Sub. ES-MX +1")),
            (some(&[Language::OTHER]), "", &[], None, Some("Sub.")),
            (None, "Sub Español", &[], None, Some("Sub. ES")),
            (None, "VOSE", &[], None, Some("Sub. ES")),
            (some(&[]), "Sub Español", &[], None, None),
            (some(&[En]), "Sub Español", &[], None, Some("Sub. EN")),
            (
                some(&[Language::OTHER]),
                "Sub Español",
                &[],
                None,
                Some("Sub. ES"),
            ),
            (some(&[]), "", &["spa"], None, Some("Sub. ES")),
            (
                None,
                "Subs: Latino",
                &["spa", "eng"],
                None,
                Some("Sub. ES-MX +1"),
            ),
            (None, "", &["", "und"], None, Some("Sub.")),
        ] {
            let label = subtitles(video, &stream(text, external), wanted);
            assert_eq!(
                label.as_ref().map(|label| label.text.as_str()),
                expected,
                "{video:?} {text:?} {external:?} {wanted:?}"
            );
        }
    }

    #[test]
    fn the_spoken_form_says_the_language_in_full() {
        let spoken = |label: Option<Label>| label.unwrap().spoken;
        assert_eq!(
            spoken(audio(&[Lat], Some(Lat), Some(En))),
            "doblada al español latino"
        );
        assert_eq!(
            spoken(audio(&[Cast, Lat], Some(Cast), Some(En))),
            "doblada al español de España y 1 idioma más"
        );
        assert_eq!(spoken(audio(&[En], None, Some(En))), "audio inglés");
        assert_eq!(
            spoken(subtitles(Some(&[Es, En, Ja]), &stream("", &[]), None)),
            "subtítulos en español y 2 idiomas más"
        );
    }
}
