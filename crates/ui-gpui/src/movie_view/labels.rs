//! Cómo se dice que una fuente está doblada o subtitulada (HU-62, AD-103).

use domain::{Language, Stream};

/// Un dato de la fila: entero, abreviado para cuando no quepa, y como lo oye un lector de
/// pantalla.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Label {
    pub(crate) text: String,
    pub(crate) short: String,
    pub(crate) spoken: String,
}

/// El audio de una fuente de un título cuyo idioma original es `original`. `None` si no se sabe
/// el original o el nombre de ningún idioma: la fila lo dice como sin este dato (CA-62.3).
pub(crate) fn audio(
    found: &[Language],
    wanted: Option<Language>,
    original: Option<Language>,
) -> Option<Label> {
    let original = original?;
    let named = named(found.to_vec());
    let dubbed: Vec<_> = named
        .iter()
        .copied()
        .filter(|&language| original.distance(&[language]) >= 3)
        .collect();
    if dubbed.is_empty() {
        let (name, short, spoken, plus, more) = best(named, wanted)?;
        return Some(Label {
            text: format!("{name}{plus}"),
            short: format!("{short}{plus}"),
            spoken: format!("audio {spoken}{more}"),
        });
    }
    let (name, short, spoken, plus, more) = best(dubbed, wanted)?;
    Some(Label {
        text: format!("Doblada · {name}{plus}"),
        short: format!("Dob. {short}{plus}"),
        spoken: format!("doblada al {spoken}{more}"),
    })
}

/// Los subtítulos completos de una fuente. `video` es lo comprobado en el archivo, que vale más
/// que su texto (CA-62.4); los subtítulos externos del addon cuentan siempre. `None` si no se
/// sabe de ninguno: nunca se dice «sin subtítulos» (CA-62.5). `wanted` es el idioma de
/// subtítulos del perfil, no el del audio.
pub(crate) fn subtitles(
    video: Option<&[Language]>,
    stream: &Stream,
    wanted: Option<Language>,
) -> Option<Label> {
    let claimed = match video {
        // No trae ninguno: lo que diga el texto no vale.
        Some([]) => Vec::new(),
        Some(found) if found.iter().any(|language| language.name().is_some()) => found.to_vec(),
        // No se sabe el de los que trae, o no se miraron.
        _ => stream.subtitle_languages(),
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
    let found = named(claimed.into_iter().chain(external).collect());
    Some(match best(found, wanted) {
        Some((name, short, spoken, plus, more)) => Label {
            text: format!("Subtitulada · {name}{plus}"),
            short: format!("Sub. {short}{plus}"),
            spoken: format!("subtitulada en {spoken}{more}"),
        },
        None => Label {
            text: "Subtitulada".into(),
            short: "Subtitulada".into(),
            spoken: "subtitulada".into(),
        },
    })
}

/// Los que tienen nombre, sin repetir y sin el español sin precisar si ya se sabe cuál es.
fn named(found: Vec<Language>) -> Vec<Language> {
    let precise =
        found.contains(&Language::SpanishLatam) || found.contains(&Language::SpanishSpain);
    let mut named = Vec::new();
    for language in found {
        if language.name().is_some()
            && !(precise && language == Language::Spanish)
            && !named.contains(&language)
        {
            named.push(language);
        }
    }
    named
}

/// El que mejor sirve a `wanted` y, sin eso, el español: su nombre, abreviado y en frase, y
/// cuántos más hay.
fn best(
    mut found: Vec<Language>,
    wanted: Option<Language>,
) -> Option<(&'static str, &'static str, String, String, String)> {
    found.sort_by_key(|&language| {
        let wanted = wanted.map_or(0, |wanted| wanted.distance(&[language]));
        (wanted, Language::Spanish.distance(&[language]))
    });
    let first = *found.first()?;
    let name = first.name()?;
    let short = match first {
        Language::SpanishSpain => "Cast.",
        _ => name,
    };
    let (plus, more) = match found.len() - 1 {
        0 => (String::new(), String::new()),
        1 => (" +1".into(), " y 1 idioma más".into()),
        others => (format!(" +{others}"), format!(" y {others} idiomas más")),
    };
    Some((name, short, name.to_lowercase(), plus, more))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Language::{English as En, Japanese as Ja, Spanish as Es};
    use Language::{SpanishLatam as Lat, SpanishSpain as Cast};
    use domain::{StreamSource, Subtitle};

    fn stream(text: &str, external: &[&str]) -> Stream {
        Stream {
            addon: "Fuente".into(),
            name: String::new(),
            description: text.into(),
            size_bytes: None,
            source: StreamSource::Url(String::new()),
            subtitles: external
                .iter()
                .map(|lang| Subtitle {
                    lang: (*lang).into(),
                    url: String::new(),
                })
                .collect(),
        }
    }

    #[test]
    fn dubbed_is_audio_that_is_not_the_original() {
        let fr = Language::of_original("fr").unwrap();
        for (original, found, wanted, expected) in [
            (Some(En), vec![En], Some(Lat), Some("Inglés")),
            (Some(En), vec![Lat], Some(Lat), Some("Doblada · Latino")),
            (Some(En), vec![En, Lat], Some(Lat), Some("Doblada · Latino")),
            (Some(En), vec![En, Lat], Some(En), Some("Doblada · Latino")),
            (
                Some(En),
                vec![Cast, fr, Lat],
                Some(Lat),
                Some("Doblada · Latino +2"),
            ),
            (
                Some(En),
                vec![fr, Cast],
                None,
                Some("Doblada · Castellano +1"),
            ),
            (Some(En), vec![Es, Lat], None, Some("Doblada · Latino")),
            (Some(Ja), vec![Ja], Some(Lat), Some("Japonés")),
            (Some(Ja), vec![En, Ja], Some(Lat), Some("Doblada · Inglés")),
            (Some(Ja), vec![Language::OTHER, Ja], None, Some("Japonés")),
            (Some(Es), vec![Lat], Some(Lat), Some("Latino")),
            (Some(Es), vec![Lat, Cast], Some(Cast), Some("Castellano +1")),
            (Some(Es), vec![Es, En], None, Some("Doblada · Inglés")),
            (Some(En), vec![Language::OTHER], None, None),
            (Some(En), vec![], Some(Lat), None),
            (None, vec![Lat], Some(Lat), None),
            (None, vec![En, Lat], None, None),
        ] {
            let label = audio(&found, wanted, original);
            assert_eq!(
                label.as_ref().map(|label| label.text.as_str()),
                expected,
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
            (some(&[Es]), "", &[], None, Some("Subtitulada · Español")),
            (
                some(&[En, Es]),
                "",
                &[],
                None,
                Some("Subtitulada · Español +1"),
            ),
            (
                some(&[En, Es]),
                "",
                &[],
                Some(En),
                Some("Subtitulada · Inglés +1"),
            ),
            (
                some(&[En, Lat]),
                "",
                &[],
                Some(Cast),
                Some("Subtitulada · Latino +1"),
            ),
            (some(&[Language::OTHER]), "", &[], None, Some("Subtitulada")),
            (
                None,
                "Sub Español",
                &[],
                None,
                Some("Subtitulada · Español"),
            ),
            (None, "VOSE", &[], None, Some("Subtitulada · Español")),
            (some(&[]), "Sub Español", &[], None, None),
            (
                some(&[En]),
                "Sub Español",
                &[],
                None,
                Some("Subtitulada · Inglés"),
            ),
            (
                some(&[Language::OTHER]),
                "Sub Español",
                &[],
                None,
                Some("Subtitulada · Español"),
            ),
            (some(&[]), "", &["spa"], None, Some("Subtitulada · Español")),
            (
                None,
                "Subs: Latino",
                &["spa", "eng"],
                None,
                Some("Subtitulada · Latino +1"),
            ),
            (None, "", &["", "und"], None, Some("Subtitulada")),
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
    fn the_short_and_spoken_forms_say_the_same() {
        let label = |text: &str, short: &str, spoken: &str| Label {
            text: text.into(),
            short: short.into(),
            spoken: spoken.into(),
        };
        assert_eq!(
            audio(&[Cast, Lat], Some(Cast), Some(En)),
            Some(label(
                "Doblada · Castellano +1",
                "Dob. Cast. +1",
                "doblada al castellano y 1 idioma más",
            ))
        );
        assert_eq!(
            audio(&[En], None, Some(En)),
            Some(label("Inglés", "Inglés", "audio inglés"))
        );
        assert_eq!(
            subtitles(Some(&[Es, En, Ja]), &stream("", &[]), None),
            Some(label(
                "Subtitulada · Español +2",
                "Sub. Español +2",
                "subtitulada en español y 2 idiomas más",
            ))
        );
    }
}
