//! Lo que un addon declara solo dentro del texto de un stream: semillas y resolución. Es texto
//! de un tercero: se lee con tolerancia y ante cualquier rareza queda sin dato (AD-76).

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

fn resolution(text: &str) -> u16 {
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

    proptest! {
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
        fn a_marked_count_is_read_exactly(count in any::<u32>(), tail in "( .*)?") {
            prop_assert_eq!(seeders(&format!("👤 {count}{tail}")), Some(count));
        }
    }
}
