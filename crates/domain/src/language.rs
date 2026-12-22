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
    fn every_code_round_trips() {
        for language in [SpanishLatam, SpanishSpain, Spanish, English, Other] {
            assert_eq!(Language::from_code(language.code()), Some(language));
        }
        assert_eq!(Language::from_code("fr"), None);
    }
}
