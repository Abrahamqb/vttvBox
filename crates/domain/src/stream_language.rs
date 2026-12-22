//! Idiomas de audio y de subtítulos que declara el texto de un stream (HU-64, AD-105, HU-62). Ante
//! la duda no se declara ninguno: los subtítulos y las palabras del título no son audio.

use crate::{Language, Stream, is_forced};

impl Stream {
    /// Idiomas de audio que declara el nombre o la descripción, sin repetir y en el orden en que
    /// aparecen; vacío si no se saben.
    pub fn languages(&self) -> Vec<Language> {
        self.declared().0
    }

    /// Idiomas de los subtítulos completos que declara el texto (HU-62); vacío si no se saben.
    pub fn subtitle_languages(&self) -> Vec<Language> {
        self.declared().1
    }

    /// Los de audio y los de subtítulos.
    fn declared(&self) -> (Vec<Language>, Vec<Language>) {
        let (mut audio, mut subtitles) = (Vec::new(), Vec::new());
        for line in self.name.lines().chain(self.description.lines()) {
            let mut tokens = tokens(line);
            drop_title_words(&mut tokens);
            for language in drop_subtitles(&mut tokens) {
                add(&mut subtitles, language);
            }
            for token in tokens {
                if let Token::Word(language) | Token::Flag(language) = token {
                    add(&mut audio, language);
                }
            }
        }
        (precise(audio), precise(subtitles))
    }
}

fn add(found: &mut Vec<Language>, language: Language) {
    if !found.contains(&language) {
        found.push(language);
    }
}

/// Un latino o castellano concreto ya dice de qué español se trata.
fn precise(mut found: Vec<Language>) -> Vec<Language> {
    if found.contains(&Language::SpanishLatam) || found.contains(&Language::SpanishSpain) {
        found.retain(|&language| language != Language::Spanish);
    }
    found
}

impl Language {
    /// Si el nombre de una pista no dice nada más que este idioma: «Latino» en una pista latina.
    pub fn is_all_of(self, title: &str) -> bool {
        let spanish = |language| {
            matches!(
                language,
                Language::SpanishLatam | Language::SpanishSpain | Language::Spanish
            )
        };
        title
            .split(|c: char| !c.is_alphanumeric())
            .filter(|word| !word.is_empty())
            .all(|word| {
                let lower = word.to_lowercase();
                let named = language(word, &lower);
                named == Some(self)
                    || spanish(self)
                        && (named == Some(Language::Spanish)
                            || SPANISH_REGIONS.contains(&lower.as_str()))
            })
    }
}

/// Palabras que solo precisan de qué español se trata.
const SPANISH_REGIONS: [&str; 9] = [
    "de",
    "españa",
    "spain",
    "european",
    "latin",
    "latam",
    "lat",
    "latinoamérica",
    "latinoamericano",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Token {
    /// Idioma escrito con letras.
    Word(Language),
    /// Idioma de una bandera: cuenta aunque vaya antes del año.
    Flag(Language),
    /// Marca de subtítulos.
    Subtitles,
    /// Abreviatura sin mayúsculas («Eng»): solo dice algo junto a una marca de subtítulos.
    Short(Language),
    /// «VOSE»: versión original subtitulada en español.
    Vose,
    /// Los subtítulos de los que se habla son forzados.
    Forced,
    /// «Audio» o «doblaje»: cierra lo que abrió una marca de subtítulos.
    Audio,
    /// Separador de segmento.
    Break,
    /// Año o SxxEyy: lo anterior de la línea es el título.
    Mark,
    Other,
}

fn tokens(line: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        if c.is_alphanumeric() {
            let (word, tail) = split_word(rest);
            let (token, tail) = read_word(word, tail);
            tokens.push(token);
            rest = tail;
            continue;
        }
        rest = &rest[c.len_utf8()..];
        if matches!(c, '|' | '·' | '•') {
            tokens.push(Token::Break);
        } else if let Some(first) = indicator(c)
            && let Some(next) = rest.chars().next()
            && let Some(second) = indicator(next)
        {
            tokens.push(Token::Flag(country(first, second)));
            rest = &rest[next.len_utf8()..];
        }
    }
    tokens
}

fn split_word(text: &str) -> (&str, &str) {
    let end = text
        .find(|c: char| !c.is_alphanumeric())
        .unwrap_or(text.len());
    text.split_at(end)
}

/// Letra de un indicador regional; dos seguidas son la bandera de un país.
fn indicator(c: char) -> Option<u8> {
    let letter = u32::from(c).checked_sub(0x1f1e6)?;
    (letter < 26).then(|| b'A' + letter as u8)
}

/// Idioma de un código ISO 639-1 fijo del analizador.
fn iso(code: &str) -> Language {
    Language::of_track(Some(code), None).unwrap_or(Language::OTHER)
}

fn country(first: u8, second: u8) -> Language {
    match &[first, second] {
        b"MX" => Language::SpanishLatam,
        b"ES" => Language::Spanish,
        b"GB" | b"US" => Language::English,
        b"JP" => Language::Japanese,
        b"KR" => iso("ko"),
        b"FR" => iso("fr"),
        b"IT" => iso("it"),
        b"DE" => iso("de"),
        b"BR" | b"PT" => iso("pt"),
        b"RU" => iso("ru"),
        b"IN" => iso("hi"),
        b"CN" => iso("zh"),
        _ => Language::OTHER,
    }
}

/// Qué es `word`; los compuestos consumen también parte de `tail`.
fn read_word<'a>(word: &str, tail: &'a str) -> (Token, &'a str) {
    let lower = word.to_lowercase();
    if let Some((language, tail)) = compound(&lower, tail) {
        return (Token::Word(language), tail);
    }
    let token = match lower.as_str() {
        "sub" | "subs" | "subbed" | "subtitle" | "subtitles" | "subtítulo" | "subtitulo"
        | "subtítulos" | "subtitulos" | "subtitulado" | "subtitulada" | "subtitulados" => {
            Token::Subtitles
        }
        "audio" | "doblaje" => Token::Audio,
        "vose" => Token::Vose,
        _ if is_forced(&lower) => Token::Forced,
        _ if is_mark(&lower) => Token::Mark,
        _ => match language(word, &lower) {
            Some(language) => Token::Word(language),
            None => abbreviation(&word.to_uppercase()).map_or(Token::Other, Token::Short),
        },
    };
    (token, tail)
}

/// «es-419», «en-GB», «latin spanish», «español de España».
fn compound<'a>(lower: &str, tail: &'a str) -> Option<(Language, &'a str)> {
    match lower {
        "es" | "en" => {
            let (region, tail) = split_word(tail.strip_prefix('-')?);
            let language = match (lower, region.to_lowercase().as_str()) {
                ("es", "419" | "mx") => Language::SpanishLatam,
                ("es", "es") => Language::SpanishSpain,
                ("en", "us" | "gb") => Language::English,
                _ => return None,
            };
            Some((language, tail))
        }
        "latin" => {
            let (next, tail) = next_word(tail);
            (next == "spanish").then_some((Language::SpanishLatam, tail))
        }
        "español" | "espanol" => {
            let (de, tail) = next_word(tail);
            let (country, tail) = next_word(tail);
            (de == "de" && matches!(country.as_str(), "españa" | "espana"))
                .then_some((Language::SpanishSpain, tail))
        }
        _ => None,
    }
}

/// La siguiente palabra, en minúsculas, si solo la separan espacios, puntos o guiones.
fn next_word(text: &str) -> (String, &str) {
    let (word, tail) =
        split_word(text.trim_start_matches(|c: char| c.is_whitespace() || ".-_".contains(c)));
    (word.to_lowercase(), tail)
}

/// Las abreviaturas, solo en mayúsculas; «ES», «IT», «EN» y «DE» sueltos dicen demasiadas cosas.
fn abbreviation(word: &str) -> Option<Language> {
    match word {
        "LAT" => Some(Language::SpanishLatam),
        "CAST" => Some(Language::SpanishSpain),
        "ESP" | "SPA" => Some(Language::Spanish),
        "ENG" => Some(Language::English),
        "ITA" => Some(iso("it")),
        "FRE" => Some(iso("fr")),
        "GER" => Some(iso("de")),
        "RUS" => Some(iso("ru")),
        _ => None,
    }
}

fn language(word: &str, lower: &str) -> Option<Language> {
    abbreviation(word).or(match lower {
        "latino" => Some(Language::SpanishLatam),
        "castellano" | "castilian" => Some(Language::SpanishSpain),
        "español" | "espanol" | "spanish" => Some(Language::Spanish),
        "inglés" | "ingles" | "english" => Some(Language::English),
        "french" | "truefrench" | "francés" | "frances" => Some(iso("fr")),
        "german" | "alemán" | "aleman" => Some(iso("de")),
        "italian" | "italiano" => Some(iso("it")),
        "russian" | "ruso" => Some(iso("ru")),
        "portuguese" | "portugués" | "portugues" => Some(iso("pt")),
        "hindi" => Some(iso("hi")),
        "japanese" | "japonés" | "japones" => Some(Language::Japanese),
        "korean" | "coreano" => Some(iso("ko")),
        "chinese" | "chino" => Some(iso("zh")),
        _ => None,
    })
}

/// Año (19xx o 20xx) o SxxEyy.
fn is_mark(lower: &str) -> bool {
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let year =
        lower.len() == 4 && (lower.starts_with("19") || lower.starts_with("20")) && digits(lower);
    let episode = lower
        .strip_prefix('s')
        .and_then(|rest| rest.split_once('e'))
        .is_some_and(|(season, episode)| digits(season) && digits(episode));
    year || episode
}

fn drop_title_words(tokens: &mut [Token]) {
    let Some(mark) = tokens.iter().position(|&token| token == Token::Mark) else {
        return;
    };
    for token in &mut tokens[..mark] {
        if matches!(token, Token::Word(_)) {
            *token = Token::Other;
        }
    }
}

/// Quita los idiomas de los subtítulos y los devuelve: los que siguen a la marca y, si no la
/// sigue ninguno, los que la preceden sin nada en medio. Los forzados se quitan sin devolverlos.
fn drop_subtitles(tokens: &mut [Token]) -> Vec<Language> {
    let named = |token: &Token| match *token {
        Token::Word(language) | Token::Flag(language) | Token::Short(language) => Some(language),
        _ => None,
    };
    let ends = |token: &Token| matches!(token, Token::Break | Token::Audio);
    let mut found = Vec::new();
    for at in 0..tokens.len() {
        if tokens[at] == Token::Vose {
            found.push(Language::Spanish);
        }
        if tokens[at] != Token::Subtitles {
            continue;
        }
        let (before, after) = tokens.split_at_mut(at);
        let forced = before
            .iter()
            .rev()
            .take_while(|t| !ends(t))
            .any(|&t| t == Token::Forced)
            || after[1..]
                .iter()
                .take_while(|t| !ends(t))
                .any(|&t| t == Token::Forced);
        let mut marked = Vec::new();
        // Una abreviatura sin mayúsculas nunca cambia lo que se entiende del audio.
        let mut followed = false;
        for token in after[1..].iter_mut().take_while(|token| !ends(token)) {
            if let Some(language) = named(token) {
                followed |= !matches!(token, Token::Short(_));
                *token = Token::Other;
                marked.push(language);
            }
        }
        if !followed {
            let report = marked.is_empty();
            let mut short = false;
            for token in before.iter_mut().rev() {
                let Some(language) = named(token) else { break };
                if matches!(token, Token::Short(_)) {
                    short = true;
                } else if short {
                    break;
                }
                *token = Token::Other;
                if report {
                    marked.push(language);
                }
            }
            if report {
                marked.reverse();
            }
        }
        if !forced {
            found.extend(marked);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use crate::Language::{self, *};
    use crate::{Stream, StreamSource};

    fn stream(name: &str, description: &str) -> Stream {
        Stream {
            addon: "Fuente".into(),
            name: name.into(),
            description: description.into(),
            size_bytes: None,
            source: StreamSource::Url(String::new()),
            subtitles: vec![],
        }
    }

    fn languages(name: &str, description: &str) -> Vec<Language> {
        stream(name, description).languages()
    }

    #[test]
    fn the_subtitle_languages_are_read_from_the_text() {
        for (text, expected) in [
            ("Sub Español", vec![Spanish]),
            ("Subs: Latino", vec![SpanishLatam]),
            ("VOSE", vec![Spanish]),
            ("Subtitulado al español", vec![Spanish]),
            ("Eng Spa Subs", vec![English, Spanish]),
            ("Latino Eng Subs", vec![English]),
            ("Castellano Sub Eng", vec![English]),
            ("ENG SPA SUBS", vec![English, Spanish]),
            ("Inglés · Sub Español Latino", vec![SpanishLatam]),
            ("Sub: Español | Audio: Inglés", vec![Spanish]),
            ("Latino + Sub Inglés", vec![English]),
            ("Sub 🇪🇸", vec![Spanish]),
            ("MultiSub", vec![]),
            ("ESub", vec![]),
            ("Subs", vec![]),
            ("Audio Latino", vec![]),
            ("Eng Spa", vec![]),
            ("Castellano · Subs forzados", vec![]),
            ("Castellano Subs forzados", vec![]),
            ("Forced Subs: Eng", vec![]),
            ("The Spanish Lighthouse 1923 Subs", vec![]),
        ] {
            assert_eq!(stream("", text).subtitle_languages(), expected, "{text:?}");
        }
    }

    #[test]
    fn the_audio_languages_are_read_from_the_text() {
        for (text, expected) in [
            ("Audio Latino", vec![SpanishLatam]),
            ("Castellano · 720p", vec![SpanishSpain]),
            ("Español Latino", vec![SpanishLatam]),
            ("Español de España", vec![SpanishSpain]),
            ("SPANISH.1080p.WEB-DL", vec![Spanish]),
            ("La Casa del Faro 2020 SPA", vec![Spanish]),
            ("es-419", vec![SpanishLatam]),
            ("es-MX · en-GB", vec![SpanishLatam, English]),
            ("es-ES", vec![SpanishSpain]),
            ("Latin Spanish", vec![SpanishLatam]),
            ("Castilian", vec![SpanishSpain]),
            ("🇲🇽 1080p", vec![SpanishLatam]),
            ("🇪🇸 1080p", vec![Spanish]),
            ("🇬🇧 / 🇲🇽", vec![English, SpanishLatam]),
            ("Dual Audio / 🇲🇽", vec![SpanishLatam]),
            ("Castellano\n🇪🇸", vec![SpanishSpain]),
            ("🇪🇸 Castellano", vec![SpanishSpain]),
            ("Latino + Sub Inglés", vec![SpanishLatam]),
            ("Inglés · Sub Español Latino", vec![English]),
            ("Sub: Español | Audio: Inglés", vec![English]),
            ("Subs Español Audio Latino", vec![SpanishLatam]),
            ("Castellano · Subs forzados", vec![SpanishSpain]),
            ("Eng Spa Subs", vec![]),
            ("Latino Eng Subs", vec![SpanishLatam]),
            ("Castellano Sub Eng", vec![]),
            ("ENG SPA SUBS", vec![]),
            ("Inglés Español Subs", vec![]),
            ("Subtitulado al español", vec![]),
            ("Subtítulos: Español", vec![]),
            ("Subtitle: Spanish", vec![]),
            ("Subtitulada en español", vec![]),
            ("Sub 🇪🇸", vec![]),
            ("VOSE 1080p", vec![]),
            ("ESub MultiSub", vec![]),
            ("VOSI VOS VOSTFR", vec![]),
            ("The Spanish Lighthouse 1923", vec![]),
            ("The Spanish Lighthouse 1923 LATINO", vec![SpanishLatam]),
            ("The English Lighthouse S01E02 Latino", vec![SpanishLatam]),
            ("🇲🇽 El Farero 2019", vec![SpanishLatam]),
            ("El Farero 2019 DTS-ES", vec![]),
            ("ES IT EN DE lat eng", vec![]),
            ("Full Cast Commentary", vec![]),
            ("[LAT] 720p", vec![SpanishLatam]),
            ("Dual Audio 1080p", vec![]),
            ("MULTi 2160p", vec![]),
            ("Dual Latino-Inglés", vec![SpanishLatam, English]),
            ("🇫🇷", vec![Other(*b"fra")]),
            ("TRUEFRENCH ITA", vec![Other(*b"fra"), Other(*b"ita")]),
            ("🇯🇵 / 🇰🇷", vec![Japanese, Other(*b"kor")]),
            (
                "🇮🇹 🇩🇪 🇧🇷",
                vec![Other(*b"ita"), Other(*b"deu"), Other(*b"por")],
            ),
            (
                "🇵🇹 🇷🇺 🇮🇳 🇨🇳",
                vec![
                    Other(*b"por"),
                    Other(*b"rus"),
                    Other(*b"hin"),
                    Other(*b"zho"),
                ],
            ),
            ("🇸🇪 🇨🇭", vec![Language::OTHER]),
            ("Japanese Coreano", vec![Japanese, Other(*b"kor")]),
            ("\u{1f1f2} suelto", vec![]),
        ] {
            assert_eq!(languages("", text), expected, "{text:?}");
        }
    }

    #[test]
    fn the_name_and_the_description_are_read_together() {
        assert_eq!(
            languages("Fuente Castellano", "👤 4 💾 1 GB\n🇪🇸"),
            [SpanishSpain]
        );
    }
}
