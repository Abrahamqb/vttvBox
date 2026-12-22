//! Idioma de audio que un addon declara en el texto de un stream (HU-58, AD-99). Es texto de un
//! tercero: lo que no se reconoce queda sin dato, nunca se supone.

use crate::{Stream, stream_text::resolution};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Language {
    LatinSpanish,
    Spanish,
    English,
    Japanese,
    French,
    Italian,
    German,
    Portuguese,
    Korean,
    Chinese,
    Russian,
    Hindi,
}

impl Language {
    pub const ALL: [Self; 12] = [
        Self::LatinSpanish,
        Self::Spanish,
        Self::English,
        Self::Japanese,
        Self::French,
        Self::Italian,
        Self::German,
        Self::Portuguese,
        Self::Korean,
        Self::Chinese,
        Self::Russian,
        Self::Hindi,
    ];

    /// El código que se guarda: ISO 639-1, con la región en el español latino.
    pub const fn code(self) -> &'static str {
        match self {
            Self::LatinSpanish => "es-mx",
            Self::Spanish => "es",
            Self::English => "en",
            Self::Japanese => "ja",
            Self::French => "fr",
            Self::Italian => "it",
            Self::German => "de",
            Self::Portuguese => "pt",
            Self::Korean => "ko",
            Self::Chinese => "zh",
            Self::Russian => "ru",
            Self::Hindi => "hi",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|lang| lang.code() == code)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::LatinSpanish => "Español latino",
            Self::Spanish => "Español",
            Self::English => "Inglés",
            Self::Japanese => "Japonés",
            Self::French => "Francés",
            Self::Italian => "Italiano",
            Self::German => "Alemán",
            Self::Portuguese => "Portugués",
            Self::Korean => "Coreano",
            Self::Chinese => "Chino",
            Self::Russian => "Ruso",
            Self::Hindi => "Hindi",
        }
    }

    /// La otra variante del español: se entiende, así que va detrás de la elegida.
    pub const fn sibling(self) -> Option<Self> {
        match self {
            Self::LatinSpanish => Some(Self::Spanish),
            Self::Spanish => Some(Self::LatinSpanish),
            _ => None,
        }
    }

    /// Cuánto se acerca una pista de audio a este idioma, por su código y su título: 0 es la
    /// mejor y `None` que no lo es. El código `spa` no dice la variante; el título suele decirla.
    pub fn track_rank(self, code: Option<&str>, title: Option<&str>) -> Option<u8> {
        let code = code.unwrap_or_default().to_lowercase();
        let (primary, region) = code.split_once(['-', '_']).unwrap_or((&code, ""));
        let title = title.unwrap_or_default().to_lowercase();
        let title: Vec<_> = words(&title).into_iter().map(|(_, word)| word).collect();
        let says = |wanted: &[&str]| title.iter().any(|word| wanted.contains(word));
        // Los comentarios y la audiodescripción no son el doblaje.
        if says(&[
            "commentary",
            "comentario",
            "comentarios",
            "descriptive",
            "description",
            "audiodescripción",
            "audiodescripcion",
        ]) {
            return None;
        }
        let named = || title.iter().find_map(|word| mark(word).or(named(word)));
        let spoken = from_iso(primary).or_else(|| mark(primary)).or_else(named)?;
        if !matches!(spoken, Self::Spanish | Self::LatinSpanish) {
            return (spoken == self).then_some(0);
        }
        let latin = spoken == Self::LatinSpanish
            || !matches!(region, "" | "es")
            || says(&[
                "latino",
                "latin",
                "latinoamérica",
                "latinoamerica",
                "lat",
                "mx",
                "méxico",
                "mexico",
            ]);
        let european = region == "es" || says(&["castellano", "españa", "spain", "european"]);
        let (wanted, other) = match self {
            Self::LatinSpanish => (latin, european),
            Self::Spanish => (european, latin),
            _ => return None,
        };
        Some(if wanted {
            0
        } else if other {
            2
        } else {
            1
        })
    }
}

/// Códigos ISO 639 con que los medios marcan sus pistas.
fn from_iso(code: &str) -> Option<Language> {
    Some(match code {
        "es" | "spa" => Language::Spanish,
        "en" | "eng" => Language::English,
        "ja" | "jpn" => Language::Japanese,
        "fr" | "fre" | "fra" => Language::French,
        "it" | "ita" => Language::Italian,
        "de" | "ger" | "deu" => Language::German,
        "pt" | "por" => Language::Portuguese,
        "ko" | "kor" => Language::Korean,
        "zh" | "chi" | "zho" => Language::Chinese,
        "ru" | "rus" => Language::Russian,
        "hi" | "hin" => Language::Hindi,
        _ => return None,
    })
}

impl Stream {
    /// Idiomas de audio que declaran el nombre y la descripción, sin repetir; vacío si no lo dicen.
    pub fn languages(&self) -> Vec<Language> {
        let mut found: Vec<_> = self
            .name
            .lines()
            .chain(self.description.lines())
            .flat_map(line_languages)
            .collect();
        found.sort_unstable();
        found.dedup();
        found
    }

    /// Si la fuente sirve para quien busca `lang`. «Multiaudio» y «multidub» no dicen qué
    /// idiomas traen, así que valen para cualquiera (AD-99).
    pub fn speaks(&self, lang: Language) -> bool {
        self.languages().contains(&lang) || many_dubs(&self.name) || many_dubs(&self.description)
    }
}

/// Banderas, códigos y palabras de doblaje: valen en cualquier parte del texto.
fn mark(word: &str) -> Option<Language> {
    Some(match word {
        "castellano" | "español" | "spa" | "esp" | "🇪🇸" => Language::Spanish,
        // «mx» sale también de «es-mx». La lista la dio el usuario (AD-99).
        "latino" | "lat" | "mx" | "cinecalidad" | "🇲🇽" | "🇦🇷" | "🇨🇴" | "🇨🇱" | "🇵🇪" => {
            Language::LatinSpanish
        }
        "eng" | "🇬🇧" | "🇺🇸" | "🇦🇺" => Language::English,
        "jpn" | "jap" | "🇯🇵" => Language::Japanese,
        "fre" | "truefrench" | "vff" | "vfq" | "vfi" | "🇫🇷" => Language::French,
        "ita" | "🇮🇹" => Language::Italian,
        "ger" | "deu" | "🇩🇪" | "🇦🇹" => Language::German,
        "ptbr" | "dublado" | "🇵🇹" | "🇧🇷" => Language::Portuguese,
        "kor" | "🇰🇷" => Language::Korean,
        "chs" | "cht" | "🇨🇳" | "🇹🇼" | "🇭🇰" => Language::Chinese,
        "rus" | "🇷🇺" => Language::Russian,
        "hin" | "🇮🇳" => Language::Hindi,
        _ => return None,
    })
}

fn many_dubs(text: &str) -> bool {
    let text = text.to_lowercase();
    let words = words(&text);
    words.iter().enumerate().any(|(i, (_, word))| match *word {
        "multiaudio" | "multidub" | "multidubs" => true,
        "multi" => matches!(words.get(i + 1), Some((_, "audio" | "dub" | "dubs"))),
        _ => false,
    })
}

/// Un código con su región, como «en-US» o «pt_BR».
fn locale(code: &str, region: &str) -> Option<Language> {
    Some(match (code, region) {
        ("es", "es") => Language::Spanish,
        ("es", "mx" | "419" | "la" | "ar" | "co" | "cl" | "pe" | "us") => Language::LatinSpanish,
        ("en", "us" | "gb" | "uk" | "au" | "ca") => Language::English,
        ("ja", "jp") => Language::Japanese,
        ("fr", "fr" | "ca" | "be") => Language::French,
        ("it", "it") => Language::Italian,
        ("de", "de" | "at" | "ch") => Language::German,
        ("pt", "br" | "pt") => Language::Portuguese,
        ("ko", "kr") => Language::Korean,
        ("zh", "cn" | "tw" | "hk") => Language::Chinese,
        ("ru", "ru") => Language::Russian,
        ("hi", "in") => Language::Hindi,
        _ => return None,
    })
}

/// Nombres de idioma y códigos que también salen en títulos («The Italian Job»).
fn named(word: &str) -> Option<Language> {
    Some(match word {
        "spanish" | "espanol" => Language::Spanish,
        "english" | "inglés" | "ingles" => Language::English,
        "japanese" | "japonés" | "japones" | "jp" => Language::Japanese,
        "french" | "francés" | "frances" | "fra" | "vf" => Language::French,
        "italian" | "italiano" => Language::Italian,
        "german" | "alemán" | "aleman" | "deutsch" => Language::German,
        "portuguese" | "portugués" | "portugues" | "português" => Language::Portuguese,
        "korean" | "coreano" | "kr" => Language::Korean,
        "chinese" | "chino" | "mandarin" | "cn" => Language::Chinese,
        "russian" | "ruso" => Language::Russian,
        "hindi" => Language::Hindi,
        _ => return None,
    })
}

fn is_subtitle_mark(word: &str) -> bool {
    matches!(
        word,
        "💬" | "sub"
            | "subs"
            | "subbed"
            | "subtitle"
            | "subtitles"
            | "subtítulos"
            | "subtitulos"
            | "subtitulado"
            | "subtitulada"
    )
}

/// El año, la resolución o «S01E02»: detrás ya no hay título.
fn ends_title(word: &str) -> bool {
    let year = word.len() == 4
        && (word.starts_with("19") || word.starts_with("20"))
        && word.bytes().all(|b| b.is_ascii_digit());
    let episode = word.strip_prefix('s').is_some_and(|rest| {
        rest.starts_with(|c: char| c.is_ascii_digit())
            && rest.bytes().all(|b| b.is_ascii_digit() || b == b'e')
    });
    year || episode || resolution(word) != 0
}

fn line_languages(line: &str) -> Vec<Language> {
    let line = line.to_lowercase();
    let words = words(&line);
    // Sin año ni calidad en la línea no hay título que esquivar.
    let title_end = words.iter().position(|(_, word)| ends_title(word));
    let mut found = Vec::new();
    let mut in_subtitles = false;
    let mut previous = false;
    for (i, &(gap, word)) in words.iter().enumerate() {
        let apart = gap.contains(['[', ']', '(', ')', '|']);
        in_subtitles &= !apart;
        // «YTS.MX» es la firma de un grupo, no un idioma.
        let before = i.checked_sub(1).map_or("", |i| words[i].1);
        let signature = word == "mx" && before == "yts";
        let language = Some(())
            .filter(|()| matches!(gap, "-" | "_"))
            .and_then(|()| locale(before, word))
            .or_else(|| mark(word).filter(|_| !signature))
            .or_else(|| named(word).filter(|_| title_end.is_none_or(|end| i > end)));
        if is_subtitle_mark(word) {
            in_subtitles = true;
            // «Spanish subs»: el idioma de delante es el de los subtítulos, salvo que detrás
            // vengan otros («ITA ENG SUB ITA»).
            let more = words.get(i + 1).is_some_and(|(gap, next)| {
                !gap.contains(['[', ']', '(', ')', '|']) && mark(next).or(named(next)).is_some()
            });
            if previous && !more && !apart && !gap.contains(['+', ',', '/', '&']) {
                found.pop();
            }
            previous = false;
        } else if let Some(language) = language {
            if !in_subtitles {
                found.push(language);
            }
            previous = !in_subtitles;
        } else {
            in_subtitles = false;
            previous = false;
        }
    }
    found
}

/// Palabras, banderas e iconos de audio y subtítulos, cada uno con lo que lo separa del anterior.
fn words(line: &str) -> Vec<(&str, &str)> {
    let flag = |c: char| ('\u{1f1e6}'..='\u{1f1ff}').contains(&c);
    let icon = |c: char| matches!(c, '💬' | '🔊' | '🎧' | '🗣');
    let mut words = Vec::new();
    let mut rest = line;
    while let Some(start) = rest.find(|c: char| c.is_alphanumeric() || flag(c) || icon(c)) {
        let (gap, from) = rest.split_at(start);
        let first = from.chars().next().unwrap_or_default();
        let len = if flag(first) {
            from.chars().take(2).take_while(|&c| flag(c)).count() * first.len_utf8()
        } else if icon(first) {
            first.len_utf8()
        } else {
            from.find(|c: char| !c.is_alphanumeric())
                .unwrap_or(from.len())
        };
        let (word, after) = from.split_at(len);
        words.push((gap, word));
        rest = after;
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;
    use Language::{English, French, Italian, Japanese, LatinSpanish, Portuguese, Spanish};
    use proptest::prelude::*;

    fn languages(name: &str, description: &str) -> Vec<Language> {
        Stream {
            addon: String::new(),
            name: name.into(),
            description: description.into(),
            size_bytes: None,
            source: crate::StreamSource::Url(String::new()),
            subtitles: vec![],
        }
        .languages()
    }

    #[test]
    fn the_declared_audio_languages_are_read() {
        for (text, expected) in [
            ("Película (2019) [1080p][Castellano]", vec![Spanish]),
            (
                "Movie.2019.1080p.Latino.ENG.mkv",
                vec![LatinSpanish, English],
            ),
            ("Película es-MX 1080p", vec![LatinSpanish]),
            ("Película 2019 [Cinecalidad]", vec![LatinSpanish]),
            ("🇲🇽 / 🇪🇸", vec![LatinSpanish, Spanish]),
            ("Movie 2019 Spanish English 720p", vec![Spanish, English]),
            (
                "👤 45 💾 2.1 GB\n🇬🇧 / 🇮🇹 / 🇪🇸",
                vec![Spanish, English, Italian],
            ),
            ("🇯🇵🇪🇸", vec![Spanish, Japanese]),
            ("Audio: Japonés", vec![Japanese]),
            ("Movie en-US ja_JP 1080p", vec![English, Japanese]),
            ("Filme pt-BR 1080p", vec![Portuguese]),
            ("Film 2019 VF 1080p", vec![French]),
            ("Película es-ES", vec![Spanish]),
            ("Serie S01E02 FRENCH 1080p", vec![French]),
        ] {
            assert_eq!(languages("", text), expected, "{text}");
        }
        assert_eq!(languages("Fuente 🇪🇸", "x ENG"), [Spanish, English]);
    }

    #[test]
    fn a_title_or_a_subtitle_is_not_an_audio_language() {
        for (text, expected) in [
            ("The.Italian.Job.2003.1080p.mkv", vec![]),
            ("Movie.2019.1080p.BluRay-[YTS.MX].mp4", vec![]),
            ("Movie 2019 MultiAudio", vec![]),
            ("The Italian Job 2003 1080p ENG", vec![English]),
            ("Movie 2019 1080p Spanish Subs", vec![]),
            ("Movie 2019 ITA ENG SUB ITA ENG", vec![English, Italian]),
            ("Movie 2019 JPN [Sub Esp][Eng]", vec![English, Japanese]),
            ("Movie 2019 Castellano + Subs", vec![Spanish]),
            ("🔊 🇯🇵 💬 🇪🇸 🇬🇧", vec![Japanese]),
            ("💬 🇪🇸 🔊 🇯🇵", vec![Japanese]),
            ("Movie 2019 1080p Dual", vec![]),
            ("Espera, latitud, engaño", vec![]),
            ("", vec![]),
        ] {
            assert_eq!(languages("", text), expected, "{text}");
        }
    }

    #[test]
    fn a_source_with_many_dubs_counts_for_every_language() {
        for text in ["2019 MultiAudio", "2019 multidub", "2019 Multi-Audio"] {
            let stream = Stream {
                addon: String::new(),
                name: text.into(),
                description: String::new(),
                size_bytes: None,
                source: crate::StreamSource::Url(String::new()),
                subtitles: vec![],
            };
            assert!(Language::ALL.iter().all(|&l| stream.speaks(l)), "{text}");
            assert!(stream.languages().is_empty(), "{text}");
        }
    }

    #[test]
    fn a_track_is_ranked_by_its_code_and_its_title() {
        for (code, title, latin, spanish) in [
            (Some("es-MX"), None, Some(0), Some(2)),
            (Some("es-419"), None, Some(0), Some(2)),
            (Some("spa"), Some("Latino 5.1"), Some(0), Some(2)),
            (
                Some("spa"),
                Some("Spanish (Latin America)"),
                Some(0),
                Some(2),
            ),
            (Some("lat"), None, Some(0), Some(2)),
            (None, Some("Español Latino"), Some(0), Some(2)),
            (Some("spa"), None, Some(1), Some(1)),
            (Some("spa"), Some("Castellano"), Some(2), Some(0)),
            (Some("es-ES"), None, Some(2), Some(0)),
            (Some("spa"), Some("Comentarios"), None, None),
            (Some("eng"), Some("Original"), None, None),
            (Some("und"), None, None, None),
            (None, None, None, None),
        ] {
            assert_eq!(
                LatinSpanish.track_rank(code, title),
                latin,
                "{code:?} {title:?}"
            );
            assert_eq!(
                Spanish.track_rank(code, title),
                spanish,
                "{code:?} {title:?}"
            );
        }
        assert_eq!(Japanese.track_rank(Some("jpn"), None), Some(0));
        assert_eq!(English.track_rank(Some("en-US"), None), Some(0));
        assert_eq!(
            English.track_rank(Some("eng"), Some("Director commentary")),
            None
        );
        assert_eq!(English.track_rank(Some("spa"), None), None);
    }

    #[test]
    fn every_language_comes_back_from_its_code() {
        for lang in Language::ALL {
            assert_eq!(Language::from_code(lang.code()), Some(lang));
        }
        assert_eq!(Language::from_code("xx"), None);
    }

    proptest! {
        #[test]
        fn any_text_is_read_without_panicking(
            head in ".*", marks in "[🇪🇸🇬💬🔊 a-z0-9\\[|]{0,30}", tail in ".*",
        ) {
            let _ = languages(&head, &format!("{marks}{tail}"));
            let _ = LatinSpanish.track_rank(Some(&head), Some(&tail));
        }
    }
}
