//! Lo que un addon declara solo dentro del texto de un stream: semillas, tamaño, resolución y el
//! nombre de la versión. Es texto de un tercero: se lee con tolerancia y ante cualquier rareza queda sin dato (AD-76).

use crate::Stream;

impl Stream {
    /// Semillas que declara el nombre o la descripción; `None` si no lo dicen.
    pub fn seeders(&self) -> Option<u32> {
        seeders(&self.name).or_else(|| seeders(&self.description))
    }

    /// Líneas de la imagen (2160, 1080…) que declara el texto; 0 si no lo dice.
    pub fn resolution(&self) -> u16 {
        resolution(&self.name).max(resolution(&self.description))
    }

    /// Tamaño en bytes: el declarado o, si no, la cifra que el texto marca como tamaño.
    pub fn size(&self) -> Option<u64> {
        self.size_bytes
            .or_else(|| size(&self.description))
            .or_else(|| size(&self.name))
    }

    /// Nombre de la versión en una línea: la primera de la descripción (o del nombre) que dice
    /// algo más que el addon, la resolución, las semillas y el tamaño, que ya se ven aparte.
    /// Si ninguna lo dice, el nombre tal cual; vacío solo si el stream no trae texto.
    pub fn version_name(&self) -> String {
        let known = Known {
            addon: self
                .addon
                .split_whitespace()
                .map(str::to_lowercase)
                .collect(),
            seeders: self.seeders().is_some(),
            size: self.size().is_some(),
            resolution: self.resolution(),
        };
        // Algunos addons lo rotulan, y no en la primera línea.
        let labelled = self.description.lines().filter_map(|line| {
            let (label, name) = line.split_once(':')?;
            label.trim().eq_ignore_ascii_case("name").then_some(name)
        });
        labelled
            .chain(self.description.lines())
            .chain(self.name.lines())
            .map(|line| known.strip(line))
            .find(|line| line.chars().any(char::is_alphabetic))
            .unwrap_or_else(|| {
                let text = match self.name.trim() {
                    "" => &self.description,
                    name => name,
                };
                text.split_whitespace().collect::<Vec<_>>().join(" ")
            })
    }
}

/// Lo que la fila ya enseña por separado y por tanto sobra en el nombre.
struct Known {
    addon: Vec<String>,
    seeders: bool,
    size: bool,
    resolution: u16,
}

impl Known {
    /// Quita palabras sueltas enteras; un nombre de archivo, que no lleva espacios, queda intacto.
    fn strip(&self, line: &str) -> String {
        let mut words: Vec<&str> = line
            .split(|c: char| c.is_whitespace() || decorative(c))
            .filter(|word| !word.is_empty())
            .collect();
        if !self.addon.is_empty() {
            let mut at = 0;
            while at + self.addon.len() <= words.len() {
                let here = &words[at..at + self.addon.len()];
                if here
                    .iter()
                    .zip(&self.addon)
                    .all(|(word, part)| word.to_lowercase() == *part)
                {
                    words.drain(at..at + self.addon.len());
                } else {
                    at += 1;
                }
            }
        }
        let mut kept: Vec<&str> = Vec::new();
        let marked = line.trim_start().starts_with(['👤', '👥', '🌱']);
        let mut i = 0;
        while i < words.len() {
            let word = words[i];
            let next = words.get(i + 1).copied().unwrap_or_default();
            match self.repeated(word, next, marked && i == 0) {
                0 => {
                    kept.push(word);
                    i += 1;
                }
                skip => i += skip,
            }
        }
        // Los separadores que quedan colgando en las puntas no dicen nada.
        let edge = |word: &&str| !word.chars().any(char::is_alphanumeric);
        let start = kept.iter().position(|w| !edge(w)).unwrap_or(kept.len());
        let end = kept.iter().rposition(|w| !edge(w)).map_or(start, |i| i + 1);
        kept[start..end].join(" ")
    }

    /// Cuántas palabras desde `word` repiten un dato de la fila; `marked` si la cifra venía tras
    /// el icono de semillas.
    fn repeated(&self, word: &str, next: &str, marked: bool) -> usize {
        let lower = word.to_lowercase();
        let label = lower.trim_end_matches([':', '=']);
        let size = self.size;
        let seeds = self.seeders;
        let pair = (size && bytes(word, next).is_some())
            || (seeds && is_seed_label(label) && is_count(next))
            || (seeds && is_count(word) && is_seed_label(&next.to_lowercase()));
        let single = (size && (matches!(label, "size" | "tamaño") || bytes(word, "").is_some()))
            || (seeds && marked && is_count(word))
            || (self.resolution != 0
                && resolution(word) == self.resolution
                && word.chars().all(char::is_alphanumeric));
        if single { 1 } else { usize::from(pair) * 2 }
    }
}

/// Emojis e iconos con que los addons marcan sus datos.
fn decorative(c: char) -> bool {
    matches!(c, '\u{2300}'..='\u{2bff}' | '\u{fe00}'..='\u{fe0f}' | '\u{1f000}'..='\u{1faff}' | '\u{200d}')
}

fn is_seed_label(word: &str) -> bool {
    matches!(word, "seeders" | "seeder" | "seeds" | "seed" | "semillas")
}

fn is_count(word: &str) -> bool {
    number(word).is_some_and(|(_, len)| len == word.len())
}

/// «2.1GB» en `word`, o «2.1» en `word` y «GB» en `next`.
fn bytes(word: &str, next: &str) -> Option<u64> {
    let digits = word
        .find(|c: char| !(c.is_ascii_digit() || c == '.' || c == ','))
        .unwrap_or(word.len());
    let (figure, unit) = word.split_at(digits);
    let unit = if unit.is_empty() { next } else { unit };
    let power = match unit.to_ascii_uppercase().as_str() {
        "KB" | "KIB" => 1,
        "MB" | "MIB" => 2,
        "GB" | "GIB" => 3,
        "TB" | "TIB" => 4,
        _ => return None,
    };
    let value: f64 = figure.replace(',', ".").parse().ok()?;
    Some((value * 1000f64.powi(power)) as u64)
}

/// Solo vale una cifra marcada como tamaño: «💾 2.1 GB», «Size: 4 GB».
fn size(text: &str) -> Option<u64> {
    let text = text.to_lowercase();
    ["💾", "size", "tamaño"].into_iter().find_map(|mark| {
        text.match_indices(mark).find_map(|(at, mark)| {
            let rest = &text[at + mark.len()..];
            let rest = rest.trim_start_matches(|c: char| {
                c.is_whitespace() || matches!(c, ':' | '=' | '\u{fe0f}')
            });
            let mut words = rest.split_whitespace();
            let word = words.next()?;
            bytes(word, words.next().unwrap_or_default())
        })
    })
}

/// Solo vale una cifra marcada como semillas: el tamaño, el año o la calidad no lo están.
fn seeders(text: &str) -> Option<u32> {
    let text = text.to_lowercase();
    // Icono de persona o brote, y la cifra: «👤 45».
    let icon = ['👤', '👥', '🌱'].into_iter().find_map(|mark| {
        text.match_indices(mark).find_map(|(at, mark)| {
            let rest = &text[at + mark.len()..];
            let rest =
                rest.trim_start_matches(|c: char| c.is_whitespace() || c == ':' || c == '\u{fe0f}');
            number(rest).map(|(value, _)| value)
        })
    });
    // «Seeders: 45», «Seeds=45».
    let labelled = || {
        ["seeders", "seeder", "seeds", "seed", "semillas"]
            .into_iter()
            .find_map(|word| {
                text.match_indices(word).find_map(|(at, word)| {
                    if text[..at].ends_with(char::is_alphanumeric) {
                        return None;
                    }
                    let rest = text[at + word.len()..].trim_start();
                    let rest = rest.strip_prefix([':', '='])?;
                    number(rest.trim_start()).map(|(value, _)| value)
                })
            })
    };
    // «45 seeders».
    let counted = || {
        ["seeders", "semillas"].into_iter().find_map(|word| {
            text.match_indices(word).find_map(|(at, _)| {
                let before = text[..at].trim_end();
                let head =
                    before.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ',');
                let tail = before[head.len()..].trim_start_matches(['.', ',']);
                // «S01 seeders» o «5.1 seeders» no son un recuento: la cifra va entera y suelta.
                if head.ends_with(char::is_alphanumeric) {
                    return None;
                }
                number(tail)
                    .filter(|&(_, len)| len == tail.len())
                    .map(|(value, _)| value)
            })
        })
    };
    icon.or_else(labelled).or_else(counted)
}

/// Cifra al principio de `text`, con separador de millares opcional, y cuánto ocupa; una enorme
/// se queda en el tope.
fn number(text: &str) -> Option<(u32, usize)> {
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let first = digits(text);
    if first == 0 {
        return None;
    }
    let mut value = text[..first].to_owned();
    let mut rest = &text[first..];
    while let Some(group) = rest.strip_prefix([',', '.']) {
        if digits(group) != 3 {
            break;
        }
        value.push_str(&group[..3]);
        rest = &group[3..];
    }
    Some((value.parse().unwrap_or(u32::MAX), text.len() - rest.len()))
}

/// Líneas verticales de la mayor resolución que menciona `text` (1080 para «1080p» o «FHD»), o 0 si
/// no menciona ninguna.
pub(crate) fn resolution(text: &str) -> u16 {
    text.split(|c: char| !c.is_alphanumeric())
        .filter_map(|word| match word.to_ascii_lowercase().as_str() {
            "8k" | "4320p" => Some(4320),
            "4k" | "uhd" | "2160p" => Some(2160),
            "1440p" => Some(1440),
            "fhd" | "1080p" | "1080i" => Some(1080),
            "720p" => Some(720),
            "576p" => Some(576),
            "480p" => Some(480),
            "360p" => Some(360),
            _ => None,
        })
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn the_seeders_are_read_from_the_usual_marks() {
        for (text, seeders_) in [
            ("Película 2019 1080p\n👤 45 💾 2.1 GB ⚙️ origen", 45),
            ("👥12", 12),
            ("🌱 1,234", 1234),
            ("Size: 4 GB | Seeders: 7 | 2160p", 7),
            ("seeds=0", 0),
            ("Semillas: 3", 3),
            ("1.500 seeders", 1500),
            ("👤 99999999999999999999", u32::MAX),
        ] {
            assert_eq!(seeders(text), Some(seeders_), "{text}");
        }
    }

    #[test]
    fn a_size_a_year_or_a_quality_is_not_a_seeder_count() {
        for text in [
            "Bad Seeds 2019 1080p 2.1 GB",
            "Seed 2019",
            "S01E02 seeders",
            "Audio 5.1 seeders",
            "👤 Anónimo · 4 GB",
            "Proseed: 4",
            "",
        ] {
            assert_eq!(seeders(text), None, "{text}");
        }
    }

    #[test]
    fn the_resolution_is_the_highest_one_named() {
        assert_eq!(resolution("4K HDR"), 2160);
        assert_eq!(resolution("WEB-DL.1080p (desde 2160p)"), 2160);
        assert_eq!(resolution("720P"), 720);
        assert_eq!(resolution("2160 MB 1080 peers"), 0);
    }

    fn stream(addon: &str, name: &str, description: &str) -> Stream {
        Stream {
            addon: addon.into(),
            name: name.into(),
            description: description.into(),
            size_bytes: None,
            binge_group: None,
            source: crate::StreamSource::Url(String::new()),
            subtitles: vec![],
        }
    }

    #[test]
    fn the_version_name_does_not_repeat_what_the_row_already_shows() {
        for (name, description, version) in [
            (
                "Fuente\n4k",
                "Película.2019.2160p.WEB-DL.mkv\n👤 45 💾 2.1 GB ⚙️ origen",
                "Película.2019.2160p.WEB-DL.mkv",
            ),
            (
                "Fuente\n1080p",
                "Película 2019 1080p HDR\n👤 45 💾 2.1 GB",
                "Película 2019 HDR",
            ),
            ("Fuente 720p", "👤 45 💾 2.1 GB ⚙️ origen", "origen"),
            ("Fuente 720p", "👤 45 💾 2.1 GB", "Fuente 720p"),
            ("Calidad alta", "", "Calidad alta"),
            (
                "",
                "Seeders: 7 | Size: 4 GB | Corte del director",
                "Corte del director",
            ),
            ("Versión 2", "", "Versión 2"),
            (
                "Fuente (720p)",
                "Quality: Unknown\nName: Película.2019.mkv\nSize: 143 MB",
                "Película.2019.mkv",
            ),
            ("", "", ""),
        ] {
            assert_eq!(
                stream("Fuente", name, description).version_name(),
                version,
                "{name:?} {description:?}"
            );
        }
    }

    #[test]
    fn a_size_is_read_only_when_it_is_marked_as_one() {
        assert_eq!(size("👤 45 💾 2.1 GB ⚙️ origen"), Some(2_100_000_000));
        assert_eq!(size("Size: 700MB"), Some(700_000_000));
        assert_eq!(size("Película de 4 GB"), None);
        assert_eq!(size("💾 mucho"), None);
    }

    proptest! {
        #[test]
        fn any_stream_text_gives_a_one_line_name_without_panicking(
            addon in ".*", name in ".*", description in ".*",
        ) {
            let stream = stream(&addon, &name, &description);
            prop_assert!(!stream.version_name().contains('\n'));
            let _ = stream.size();
            let _ = stream.languages();
        }

        #[test]
        fn any_text_is_read_without_panicking(text in ".*") {
            let _ = (seeders(&text), resolution(&text));
        }

        #[test]
        fn marks_surrounded_by_any_text_never_panic(
            head in ".*",
            mark in prop::sample::select(vec!["👤", "Seeders:", "seeders", "🌱\u{fe0f}"]),
            tail in "[0-9., ]{0,30}.*",
        ) {
            let _ = seeders(&format!("{head}{mark}{tail}"));
        }

        #[test]
        fn language_marks_surrounded_by_any_text_never_panic(
            head in ".*",
            marks in prop::collection::vec(
                prop::sample::select(vec![
                    "🇲🇽", "\u{1f1ea}", "Sub:", "audio", "|", "2019", "es-", "latin ", "español de ",
                ]),
                0..6,
            ),
            tail in ".*",
        ) {
            let text = format!("{head}{}{tail}", marks.concat());
            let _ = stream("", "", &text).languages();
        }

        #[test]
        fn a_marked_count_is_read_exactly(count in any::<u32>(), tail in "( .*)?") {
            prop_assert_eq!(seeders(&format!("👤 {count}{tail}")), Some(count));
        }
    }
}
