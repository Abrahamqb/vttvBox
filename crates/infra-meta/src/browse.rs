use super::{TmdbClient, images::is_poster_path};
use application::MetadataError;
use domain::{Title, TitleKind};
use serde::Deserialize;

impl TmdbClient {
    /// Listas de populares de TMDB, primera página (AD-16).
    pub(super) fn popular(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError> {
        let items: Vec<Item> = match kind {
            TitleKind::Movie => self
                .api_get::<Page<MovieItem>>("movie/popular")?
                .results
                .into_iter()
                .map(Into::into)
                .collect(),
            TitleKind::Series => self
                .api_get::<Page<ShowItem>>("tv/popular")?
                .results
                .into_iter()
                .map(Into::into)
                .collect(),
        };
        Ok(items.into_iter().map(|i| self.title(kind, i)).collect())
    }

    fn title(&self, kind: TitleKind, item: Item) -> Title {
        Title {
            id: item.id,
            kind,
            name: item.name.trim().to_owned(),
            year: item.date.as_deref().and_then(parse_year),
            synopsis: item.overview.unwrap_or_default().trim().to_owned(),
            poster: item
                .poster_path
                .filter(|p| is_poster_path(p))
                .map(|p| format!("{}{p}", self.image_base)),
        }
    }
}

/// Año de una fecha `AAAA-MM-DD` de TMDB. Vacía o mal formada: sin año.
fn parse_year(date: &str) -> Option<u16> {
    let year = date.split('-').next()?;
    if year.len() != 4 {
        return None;
    }
    year.parse().ok()
}

#[derive(Deserialize)]
struct Page<T> {
    results: Vec<T>,
}

#[derive(Deserialize)]
struct MovieItem {
    id: u64,
    title: String,
    release_date: Option<String>,
    overview: Option<String>,
    poster_path: Option<String>,
}

#[derive(Deserialize)]
struct ShowItem {
    id: u64,
    name: String,
    first_air_date: Option<String>,
    overview: Option<String>,
    poster_path: Option<String>,
}

/// Forma común de película y serie antes de pasar al dominio.
struct Item {
    id: u64,
    name: String,
    date: Option<String>,
    overview: Option<String>,
    poster_path: Option<String>,
}

impl From<MovieItem> for Item {
    fn from(m: MovieItem) -> Self {
        Self {
            id: m.id,
            name: m.title,
            date: m.release_date,
            overview: m.overview,
            poster_path: m.poster_path,
        }
    }
}

impl From<ShowItem> for Item {
    fn from(s: ShowItem) -> Self {
        Self {
            id: s.id,
            name: s.name,
            date: s.first_air_date,
            overview: s.overview,
            poster_path: s.poster_path,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn parse_year_reads_tmdb_dates() {
        assert_eq!(parse_year("2024-05-01"), Some(2024));
        assert_eq!(parse_year(""), None);
        assert_eq!(parse_year("24-05-01"), None);
        assert_eq!(parse_year("abcd-05-01"), None);
    }

    proptest! {
        #[test]
        fn parse_year_never_panics(s in ".*") {
            let _ = parse_year(&s);
        }

        #[test]
        fn parse_year_roundtrips(y in 1000u16..=9999, m in 1u8..=12, d in 1u8..=28) {
            prop_assert_eq!(parse_year(&format!("{y:04}-{m:02}-{d:02}")), Some(y));
        }
    }
}
