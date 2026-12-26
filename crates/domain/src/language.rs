//! Idioma de audio de un perfil, de una fuente o de una pista (HU-64, AD-105).

use crate::stream_language::language;

/// Idioma de un audio o de unos subtítulos. Separa las variantes del español porque la aplicación
/// las ofrece por separado.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Language {
    /// Español latino.
    SpanishLatam,
    /// Español de España.
    SpanishSpain,
    /// Español sin precisar cuál.
    Spanish,
    /// Inglés.
    English,
    /// Japonés.
    Japanese,
    /// Otro, con su código ISO 639-2/T (o el de dos letras, si no está en `KNOWN`);
    /// [`Language::OTHER`] si no se sabe cuál.
    Other([u8; 3]),
}

/// Otros idiomas con nombre: ISO 639-1, 639-2/T, 639-2/B y nombre.
// shortcut: los más habituales como idioma original; el resto se compara por su código tal cual
// y se muestra como «Otro idioma». Añadir filas cuando haga falta.
const KNOWN: [(&str, &str, &str, &str); 52] = [
    ("ar", "ara", "ara", "Árabe"),
    ("bg", "bul", "bul", "Búlgaro"),
    ("bn", "ben", "ben", "Bengalí"),
    ("ca", "cat", "cat", "Catalán"),
    ("cs", "ces", "cze", "Checo"),
    ("da", "dan", "dan", "Danés"),
    ("de", "deu", "ger", "Alemán"),
    ("el", "ell", "gre", "Griego"),
    ("et", "est", "est", "Estonio"),
    ("eu", "eus", "baq", "Euskera"),
    ("fa", "fas", "per", "Persa"),
    ("fi", "fin", "fin", "Finés"),
    ("fr", "fra", "fre", "Francés"),
    ("gl", "glg", "glg", "Gallego"),
    ("he", "heb", "heb", "Hebreo"),
    ("hi", "hin", "hin", "Hindi"),
    ("hr", "hrv", "hrv", "Croata"),
    ("hu", "hun", "hun", "Húngaro"),
    ("id", "ind", "ind", "Indonesio"),
    ("is", "isl", "ice", "Islandés"),
    ("it", "ita", "ita", "Italiano"),
    ("ko", "kor", "kor", "Coreano"),
    ("lt", "lit", "lit", "Lituano"),
    ("lv", "lav", "lav", "Letón"),
    ("ms", "msa", "may", "Malayo"),
    ("nl", "nld", "dut", "Neerlandés"),
    ("no", "nor", "nor", "Noruego"),
    ("pl", "pol", "pol", "Polaco"),
    ("pt", "por", "por", "Portugués"),
    ("ro", "ron", "rum", "Rumano"),
    ("ru", "rus", "rus", "Ruso"),
    ("sk", "slk", "slo", "Eslovaco"),
    ("sr", "srp", "srp", "Serbio"),
    ("sv", "swe", "swe", "Sueco"),
    ("ta", "tam", "tam", "Tamil"),
    ("te", "tel", "tel", "Telugu"),
    ("th", "tha", "tha", "Tailandés"),
    ("tr", "tur", "tur", "Turco"),
    ("uk", "ukr", "ukr", "Ucraniano"),
    ("zh", "zho", "chi", "Chino"),
    ("hy", "hye", "arm", "Armenio"),
    ("ka", "kat", "geo", "Georgiano"),
    ("kk", "kaz", "kaz", "Kazajo"),
    ("kn", "kan", "kan", "Canarés"),
    ("mk", "mkd", "mac", "Macedonio"),
    ("ml", "mal", "mal", "Malayalam"),
    ("mr", "mar", "mar", "Maratí"),
    ("sq", "sqi", "alb", "Albanés"),
    ("sw", "swa", "swa", "Suajili"),
    ("tl", "tgl", "tgl", "Tagalo"),
    ("ur", "urd", "urd", "Urdu"),
    ("vi", "vie", "vie", "Vietnamita"),
];

/// Códigos que usan algunos proveedores y no son de la norma.
const ALIASES: [(&str, &str); 6] = [
    ("cn", "zh"),
    ("yue", "zh"),
    ("cmn", "zh"),
    ("pob", "pt"),
    ("nb", "no"),
    ("nn", "no"),
];

impl Language {
    /// Audios que se ofrecen en un perfil, además del original y de ninguno.
    pub const AUDIO_CHOICES: [Self; 4] = [
        Self::SpanishLatam,
        Self::SpanishSpain,
        Self::English,
        Self::Japanese,
    ];
    /// Los que además admite el audio de un perfil, para «Más idiomas» (CA-66.8).
    pub const MORE_AUDIO_CHOICES: [Self; 8] = [
        Self::Other(*b"fra"),
        Self::Other(*b"ita"),
        Self::Other(*b"deu"),
        Self::Other(*b"por"),
        Self::Other(*b"kor"),
        Self::Other(*b"zho"),
        Self::Other(*b"rus"),
        Self::Other(*b"hin"),
    ];
    /// Subtítulos que se ofrecen en un perfil.
    pub const SUBTITLE_CHOICES: [Self; 3] = [Self::SpanishLatam, Self::SpanishSpain, Self::English];

    /// Si el audio de un perfil puede ser este. «Español» no se ofrece: llega de la versión
    /// publicada (AD-108).
    pub fn is_audio_choice(self) -> bool {
        self == Self::Spanish
            || Self::AUDIO_CHOICES.contains(&self)
            || Self::MORE_AUDIO_CHOICES.contains(&self)
    }

    /// Un idioma que no se sabe cuál es: no coincide con ninguno, ni consigo mismo.
    pub const OTHER: Self = Self::Other(*b"und");

    /// El de un código ISO que no es español, inglés ni japonés.
    fn other(code: &str) -> Self {
        let code = ALIASES
            .iter()
            .find(|(alias, _)| *alias == code)
            .map_or(code, |(_, code)| code);
        if let Some((_, terminology, ..)) = KNOWN
            .iter()
            .find(|(one, t, b, _)| [*one, *t, *b].contains(&code))
        {
            return Self::Other(packed(terminology));
        }
        if (2..=3).contains(&code.len()) && code.bytes().all(|b| b.is_ascii_lowercase()) {
            Self::Other(packed(code))
        } else {
            Self::OTHER
        }
    }

    /// El idioma original que declara un proveedor de metadatos (CA-60.2): dos letras ISO
    /// 639-1 («xx» es sin idioma). `None` con cualquier otra cosa.
    pub fn of_original(code: &str) -> Option<Self> {
        (code.len() == 2 && code != "xx" && code.bytes().all(|b| b.is_ascii_lowercase()))
            .then(|| Self::of_track(Some(code), None))
            .flatten()
            // Sin fila en `KNOWN`, dos letras no coinciden con las tres de una pista y se
            // avisaría de que falta un idioma que sí está.
            .filter(|language| language.name().is_some())
    }

    /// Las dos variantes del español, que se eligen por separado (AD-111).
    pub const SPANISH_VARIANTS: [Self; 2] = [Self::SpanishLatam, Self::SpanishSpain];

    /// Nombre en español; `None` si no se conoce.
    pub fn name(self) -> Option<&'static str> {
        match self {
            Self::SpanishLatam => Some("Español (Latino)"),
            Self::SpanishSpain => Some("Español (España)"),
            Self::Spanish => Some("Español"),
            Self::English => Some("Inglés"),
            Self::Japanese => Some("Japonés"),
            Self::Other(code) => KNOWN
                .iter()
                .find(|(_, terminology, ..)| packed(terminology) == code)
                .map(|(.., name)| *name),
        }
    }

    /// Los códigos con que puede venir un idioma de `Other`, separados por comas; vacío si no
    /// se sabe cuál es.
    pub fn iso_codes(self) -> String {
        let Self::Other(code) = self else {
            return String::new();
        };
        if let Some((one, t, b, _)) = KNOWN.iter().find(|(_, t, ..)| packed(t) == code) {
            return format!("{one},{t},{b}");
        }
        if self == Self::OTHER {
            return String::new();
        }
        String::from_utf8_lossy(&code)
            .trim_end_matches('\0')
            .to_owned()
    }

    /// Código con que se guarda. «other» si es un idioma sin nombre.
    pub fn code(self) -> &'static str {
        match self {
            Self::SpanishLatam => "es-419",
            Self::SpanishSpain => "es-ES",
            Self::Spanish => "es",
            Self::English => "en",
            Self::Japanese => "ja",
            Self::Other(code) => KNOWN
                .iter()
                .find(|(_, terminology, ..)| packed(terminology) == code)
                .map_or("other", |(one, ..)| one),
        }
    }

    /// Lo contrario de `code`; `None` con cualquier otro texto.
    pub fn from_code(code: &str) -> Option<Self> {
        [
            Self::SpanishLatam,
            Self::SpanishSpain,
            Self::Spanish,
            Self::English,
            Self::Japanese,
            Self::OTHER,
        ]
        .into_iter()
        .chain(
            KNOWN
                .iter()
                .map(|(_, terminology, ..)| Self::Other(packed(terminology))),
        )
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
                _ if other == self && self != Self::OTHER => 0,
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
            // En ISO es el latín, pero en un video es un doblaje latino mal etiquetado (AD-99).
            "lat" | "spl" => Some(Self::SpanishLatam),
            "spn" => Some(Self::SpanishSpain),
            "es" | "spa" | "esp" => Some(match parts.next() {
                Some("es") => Self::SpanishSpain,
                Some(region) if AMERICAN_SPANISH.contains(&region) => Self::SpanishLatam,
                _ => Self::Spanish,
            }),
            "en" | "eng" => return Some(Self::English),
            "ja" | "jpn" => return Some(Self::Japanese),
            other => return Some(Self::other(other)),
        };
        let title = title.unwrap_or_default();
        // «latin» también vale como comienzo: «Latinoamérica», «Latinoamericano».
        if has_word(title, &["lat", "latam", "mx", "méxico", "mexico"])
            || words(title).any(|w| w.starts_with("latin"))
        {
            Some(Self::SpanishLatam)
        } else if has_word(
            title,
            &["castellano", "castilian", "españa", "spain", "european"],
        ) {
            Some(Self::SpanishSpain)
        } else {
            // Sin código, el nombre puede decir el idioma.
            tagged.or_else(|| {
                title
                    .split(|c: char| !c.is_alphanumeric())
                    .find_map(|word| language(word, &word.to_lowercase()))
            })
        }
    }
}

/// Los tres bytes de un código de dos o tres letras.
fn packed(code: &str) -> [u8; 3] {
    let mut packed = [0; 3];
    for (to, from) in packed.iter_mut().zip(code.bytes()) {
        *to = from;
    }
    packed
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
            "description",
            "audiodescripción",
            "audiodescripcion",
        ],
    )
}

/// Si el nombre de una pista de subtítulos dice que son forzados: solo lo que no está en el
/// idioma del audio, como carteles.
pub fn is_forced(title: &str) -> bool {
    has_word(
        title,
        &[
            "forced", "forzado", "forzados", "forzada", "forzadas", "signs", "carteles",
        ],
    )
}

/// Si el nombre de una pista de subtítulos dice que son para personas sordas (SDH o CC).
pub fn is_sdh(title: &str) -> bool {
    has_word(title, &["sdh", "cc", "sordos", "hearing"])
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

    const FRENCH: Language = Other(*b"fra");

    #[test]
    fn the_same_language_wins_then_unspecified_spanish_then_the_other_variant() {
        for (wanted, found, distance) in [
            (SpanishLatam, vec![English, SpanishLatam], 0),
            (SpanishLatam, vec![SpanishSpain, Spanish], 1),
            (SpanishLatam, vec![SpanishSpain], 2),
            (SpanishSpain, vec![SpanishLatam], 2),
            (SpanishLatam, vec![English, Language::OTHER], 3),
            (English, vec![Spanish], 3),
            (English, vec![], 3),
            (FRENCH, vec![FRENCH], 0),
            (FRENCH, vec![Language::OTHER, Japanese], 3),
            (Language::OTHER, vec![Language::OTHER], 3),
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
            (Some("fre"), Some("European"), Some(FRENCH)),
            (Some("fra"), None, Some(FRENCH)),
            (Some("fr-CA"), None, Some(FRENCH)),
            (Some("ger"), None, Some(Other(*b"deu"))),
            (Some("de"), None, Some(Other(*b"deu"))),
            (Some("ko"), None, Some(Other(*b"kor"))),
            (Some("pob"), None, Some(Other(*b"por"))),
            (Some("pt-BR"), None, Some(Other(*b"por"))),
            (Some("jpn"), None, Some(Japanese)),
            (Some("ja"), None, Some(Japanese)),
            (Some("spl"), None, Some(SpanishLatam)),
            (Some("spn"), None, Some(SpanishSpain)),
            (Some("lat"), None, Some(SpanishLatam)),
            (Some("spa"), Some("Latino 5.1"), Some(SpanishLatam)),
            (Some("spa"), Some("Español (MX)"), Some(SpanishLatam)),
            (
                Some("spa"),
                Some("Spanish (Latin America)"),
                Some(SpanishLatam),
            ),
            (None, Some("Español Latino"), Some(SpanishLatam)),
            (None, Some("English 5.1"), Some(English)),
            (None, Some("Japonés"), Some(Japanese)),
            (Some("und"), Some("French"), Some(FRENCH)),
            (Some("eng"), Some("Original"), Some(English)),
            (Some("tlh"), None, Some(Other(*b"tlh"))),
            (Some("klingon"), None, Some(Language::OTHER)),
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
            "Audio Description",
            "AUDIODESCRIPCIÓN",
        ] {
            assert!(super::is_commentary(title), "{title}");
        }
        assert!(!super::is_commentary("Castellano 5.1"));
    }

    #[test]
    fn forced_and_sdh_subtitles_are_told_by_the_name() {
        for title in ["Forced", "Español (forzados)", "Signs & Songs", "Carteles"] {
            assert!(super::is_forced(title), "{title}");
        }
        for title in ["SDH", "English [CC]", "Para sordos", "Hearing-impaired"] {
            assert!(super::is_sdh(title), "{title}");
        }
        for title in ["Español", "Completos", "Accents"] {
            assert!(!super::is_forced(title) && !super::is_sdh(title), "{title}");
        }
    }

    proptest::proptest! {
        #[test]
        fn any_track_text_is_read_without_panicking(lang in ".*", title in ".*") {
            Language::of_track(Some(&lang), Some(&title));
            super::is_commentary(&title);
        }
    }

    #[test]
    fn known_languages_have_a_spanish_name_and_their_equivalent_codes() {
        for (code, name, codes) in [
            ("fr", Some("Francés"), "fr,fra,fre"),
            ("zh", Some("Chino"), "zh,zho,chi"),
            ("cn", Some("Chino"), "zh,zho,chi"),
            ("tlh", None, "tlh"),
        ] {
            let language = Language::of_track(Some(code), None).unwrap();
            assert_eq!(language.name(), name, "{code}");
            assert_eq!(language.iso_codes(), codes, "{code}");
        }
        assert_eq!(
            (Language::OTHER.name(), Language::OTHER.iso_codes()),
            (None, String::new())
        );
    }

    #[test]
    fn the_original_language_of_a_provider_is_validated() {
        assert_eq!(Language::of_original("en"), Some(English));
        assert_eq!(Language::of_original("es"), Some(Spanish));
        assert_eq!(Language::of_original("ja"), Some(Japanese));
        assert_eq!(Language::of_original("ko"), Some(Other(*b"kor")));
        assert_eq!(
            Language::of_original("vi"),
            Language::of_track(Some("vie"), None)
        );
        for bad in ["", "xx", "eng", "EN", "e1", "es-419", "zz"] {
            assert_eq!(Language::of_original(bad), None, "{bad}");
        }
    }

    #[test]
    fn every_code_round_trips() {
        for language in [
            SpanishLatam,
            SpanishSpain,
            Spanish,
            English,
            Japanese,
            Language::OTHER,
            FRENCH,
            Other(*b"deu"),
            Other(*b"zho"),
        ] {
            assert_eq!(Language::from_code(language.code()), Some(language));
        }
        assert_eq!(FRENCH.code(), "fr");
        assert_eq!(Language::from_code("xx"), None);
    }
}
