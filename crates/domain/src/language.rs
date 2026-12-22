//! Idioma de audio de un perfil, de una fuente o de una pista (HU-58, AD-99).

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Language {
    /// Español latino.
    SpanishLatam,
    /// Español de España.
    SpanishSpain,
    /// Español sin precisar cuál.
    Spanish,
    English,
    /// Se sabe que es otro; no hace falta saber cuál.
    Other,
}

impl Language {
    /// Los que se ofrecen en un perfil.
    pub const CHOICES: [Self; 3] = [Self::SpanishLatam, Self::SpanishSpain, Self::English];

    /// Código con que se guarda.
    pub fn code(self) -> &'static str {
        match self {
            Self::SpanishLatam => "es-419",
            Self::SpanishSpain => "es-ES",
            Self::Spanish => "es",
            Self::English => "en",
            Self::Other => "other",
        }
    }

    /// Lo contrario de `code`; `None` con cualquier otro texto.
    pub fn from_code(code: &str) -> Option<Self> {
        [
            Self::SpanishLatam,
            Self::SpanishSpain,
            Self::Spanish,
            Self::English,
            Self::Other,
        ]
        .into_iter()
        .find(|language| language.code() == code)
    }

    /// Lo cerca que queda `found` de este idioma: 0 es el mismo, 1 español sin precisar, 2 la
    /// otra variante del español y 3 ninguno. Vale el mejor de la lista; vacía es 3.
    pub fn distance(self, found: &[Self]) -> u8 {
        let spanish = |language| {
            matches!(
                language,
                Self::SpanishLatam | Self::SpanishSpain | Self::Spanish
            )
        };
        found
            .iter()
            .map(|&other| match other {
                _ if other == self => 0,
                _ if !spanish(self) || !spanish(other) => 3,
                Self::Spanish => 1,
                _ => 2,
            })
            .min()
            .unwrap_or(3)
    }

    /// Idioma de una pista de audio según su código y su nombre; `None` si no se sabe. El
    /// nombre solo precisa un español o una pista sin código.
    pub fn of_track(lang: Option<&str>, title: Option<&str>) -> Option<Self> {
        let code = lang.unwrap_or_default().trim().to_lowercase();
        let mut parts = code.split(['-', '_']);
        let tagged = match parts.next().unwrap_or_default() {
            "" | "und" | "mis" | "mul" | "zxx" => None,
            "es" | "spa" | "esp" => Some(match parts.next() {
                Some("es") => Self::SpanishSpain,
                Some(region) if AMERICAN_SPANISH.contains(&region) => Self::SpanishLatam,
                _ => Self::Spanish,
            }),
            "en" | "eng" => return Some(Self::English),
            _ => return Some(Self::Other),
        };
        let title = title.unwrap_or_default();
        // «latin» también vale como comienzo: «Latinoamérica», «Latinoamericano».
        if has_word(title, &["lat", "latam"]) || words(title).any(|w| w.starts_with("latin")) {
            Some(Self::SpanishLatam)
        } else if has_word(
            title,
            &["castellano", "castilian", "españa", "spain", "european"],
        ) {
            Some(Self::SpanishSpain)
        } else {
            tagged
        }
    }
}

/// Regiones de `es-XX` que cuentan como español latino.
const AMERICAN_SPANISH: [&str; 21] = [
    "419", "ar", "bo", "cl", "co", "cr", "cu", "do", "ec", "gt", "hn", "mx", "ni", "pa", "pe",
    "pr", "py", "sv", "us", "uy", "ve",
];

/// Si el nombre de una pista dice que son comentarios o una audiodescripción.
pub fn is_commentary(title: &str) -> bool {
    has_word(
        title,
        &[
            "commentary",
            "comentario",
            "comentarios",
            "descriptive",
            "audiodescripción",
            "audiodescripcion",
        ],
    )
}

/// Palabras enteras, sin distinguir mayúsculas: «Platinum» no es «latin».
fn has_word(text: &str, words: &[&str]) -> bool {
    self::words(text).any(|word| words.contains(&word.as_str()))
}

fn words(text: &str) -> impl Iterator<Item = String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .map(str::to_owned)
        .collect::<Vec<_>>()
        .into_iter()
}

#[cfg(test)]
mod tests {
    use super::Language::{self, *};

    #[test]
    fn the_same_language_wins_then_unspecified_spanish_then_the_other_variant() {
        for (wanted, found, distance) in [
            (SpanishLatam, vec![English, SpanishLatam], 0),
            (SpanishLatam, vec![SpanishSpain, Spanish], 1),
            (SpanishLatam, vec![SpanishSpain], 2),
            (SpanishSpain, vec![SpanishLatam], 2),
            (SpanishLatam, vec![English, Other], 3),
            (English, vec![Spanish], 3),
            (English, vec![], 3),
        ] {
            assert_eq!(wanted.distance(&found), distance, "{wanted:?} {found:?}");
        }
    }

    #[test]
    fn a_track_is_read_from_its_code_and_its_name() {
        for (lang, title, expected) in [
            (Some("spa"), Some("Latino"), Some(SpanishLatam)),
            (Some("spa"), Some("Español (LAT)"), Some(SpanishLatam)),
            (None, Some("Audio LATAM 5.1"), Some(SpanishLatam)),
            (Some("es"), Some("Latin American"), Some(SpanishLatam)),
            (
                Some("spa"),
                Some("Español (Latinoamérica)"),
                Some(SpanishLatam),
            ),
            (Some("spa"), Some("Latinoamericano"), Some(SpanishLatam)),
            (Some("spa"), Some("Castellano"), Some(SpanishSpain)),
            (Some("spa"), Some("European Spanish"), Some(SpanishSpain)),
            (None, Some("ESPAÑA"), Some(SpanishSpain)),
            (Some("es-419"), None, Some(SpanishLatam)),
            (Some("es-MX"), None, Some(SpanishLatam)),
            (Some("ES_ar"), None, Some(SpanishLatam)),
            (Some("es-ES"), None, Some(SpanishSpain)),
            (Some("es"), None, Some(Spanish)),
            (Some("spa"), Some("Platinum flat mix"), Some(Spanish)),
            (Some("esp"), None, Some(Spanish)),
            (Some("eng"), Some("Latino"), Some(English)),
            (Some("en-GB"), None, Some(English)),
            (Some("fre"), Some("European"), Some(Other)),
            (Some("und"), None, None),
            (Some("mis"), None, None),
            (Some("mul"), None, None),
            (Some("zxx"), None, None),
            (Some(" "), Some("Surround"), None),
            (None, None, None),
        ] {
            assert_eq!(
                Language::of_track(lang, title),
                expected,
                "{lang:?} {title:?}"
            );
        }
    }

    #[test]
    fn commentary_is_told_by_the_name() {
        for title in [
            "Director's Commentary",
            "Comentarios",
            "Descriptive",
            "AUDIODESCRIPCIÓN",
        ] {
            assert!(super::is_commentary(title), "{title}");
        }
        assert!(!super::is_commentary("Castellano 5.1"));
    }

    proptest::proptest! {
        #[test]
        fn any_track_text_is_read_without_panicking(lang in ".*", title in ".*") {
            Language::of_track(Some(&lang), Some(&title));
            super::is_commentary(&title);
        }
    }

    #[test]
    fn every_code_round_trips() {
        for language in [SpanishLatam, SpanishSpain, Spanish, English, Other] {
            assert_eq!(Language::from_code(language.code()), Some(language));
        }
        assert_eq!(Language::from_code("fr"), None);
    }
}
