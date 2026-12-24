//! Listas, géneros y exploración del catálogo de TMDB.

use super::details::{is_imdb_id, is_tmdb_id, synthetic_id};
use super::{TmdbClient, images::is_image_path, kind_path};
use application::{CatalogEntry, CatalogPage, CatalogProvider, Genre, MetadataError};
use domain::{Language, Title, TitleKind};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::num::NonZeroU16;

/// La API acepta páginas 1 a 500 aunque anuncie más resultados.
const MAX_PAGE: u16 = 500;

/// TMDB deja sin traducir algunos géneros de series aunque se le pida español.
pub(crate) fn spanish(genre: String) -> String {
    let name = match genre.as_str() {
        "Action & Adventure" => "Acción y aventura",
        "Kids" => "Infantil",
        "News" => "Noticias",
        "Sci-Fi & Fantasy" => "Ciencia ficción y fantasía",
        "Soap" => "Telenovela",
        "Talk" => "Entrevistas",
        "War & Politics" => "Guerra y política",
        _ => return genre,
    };
    name.into()
}

impl CatalogProvider for TmdbClient {
    fn genres(&self, kind: TitleKind) -> Result<Vec<Genre>, MetadataError> {
        let list: GenreList = self.api_get(&format!("genre/{}/list", kind_path(kind)), &[])?;
        Ok(list
            .genres
            .into_iter()
            .map(|genre| Genre {
                id: genre.id,
                name: spanish(genre.name),
            })
            .collect())
    }

    fn discover(
        &self,
        kind: TitleKind,
        genre_id: Option<u32>,
        page: NonZeroU16,
    ) -> Result<CatalogPage, MetadataError> {
        if page.get() > MAX_PAGE {
            return Ok(CatalogPage {
                entries: Vec::new(),
                next_page: None,
            });
        }
        match kind {
            TitleKind::Movie => self.discover_page::<MovieItem>(kind, genre_id, page),
            TitleKind::Series => self.discover_page::<ShowItem>(kind, genre_id, page),
        }
    }

    fn identify(
        &self,
        _: TitleKind,
        imdb_id: &str,
        tmdb_id: Option<u64>,
    ) -> Result<Option<u64>, MetadataError> {
        let from_imdb = || is_imdb_id(imdb_id).then(|| synthetic_id(imdb_id));
        Ok(tmdb_id.filter(|&id| is_tmdb_id(id)).or_else(from_imdb))
    }
}

impl TmdbClient {
    /// Listas de populares de TMDB, primera página (AD-16).
    pub(super) fn popular(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError> {
        match kind {
            TitleKind::Movie => self.popular_of::<MovieItem>(kind, "movie/popular"),
            TitleKind::Series => self.popular_of::<ShowItem>(kind, "tv/popular"),
        }
    }

    fn popular_of<T: DeserializeOwned + Into<Item>>(
        &self,
        kind: TitleKind,
        path: &str,
    ) -> Result<Vec<Title>, MetadataError> {
        let list: Results<T> = self.api_get(path, &[])?;
        Ok(list
            .results
            .into_iter()
            .map(|i| self.title(kind, i.into()))
            .collect())
    }

    fn discover_page<T: DeserializeOwned + Into<Item>>(
        &self,
        kind: TitleKind,
        genre_id: Option<u32>,
        page: NonZeroU16,
    ) -> Result<CatalogPage, MetadataError> {
        let page_param = page.to_string();
        let genre_param = genre_id.map(|id| id.to_string());
        let mut params = vec![
            ("page", page_param.as_str()),
            ("sort_by", "popularity.desc"),
            ("include_adult", "false"),
        ];
        if let Some(genre) = genre_param.as_deref() {
            params.push(("with_genres", genre));
        }
        let response: DiscoverPage<T> =
            self.api_get(&format!("discover/{}", kind_path(kind)), &params)?;
        if response.page != page {
            return Err(MetadataError::InvalidResponse(
                "TMDB devolvió una página distinta de la solicitada".into(),
            ));
        }
        let entries = response
            .results
            .into_iter()
            .map(|item| {
                let item: Item = item.into();
                let primary_genre_id = item.genre_ids.as_ref().and_then(|ids| ids.first().copied());
                CatalogEntry {
                    title: self.title(kind, item),
                    primary_genre_id,
                }
            })
            .collect();
        let last_page = response.total_pages.min(u32::from(MAX_PAGE));
        let next_page = page
            .checked_add(1)
            .filter(|next| u32::from(next.get()) <= last_page);
        Ok(CatalogPage { entries, next_page })
    }

    /// Convierte un elemento de una lista de TMDB en título del catálogo.
    pub(super) fn title(&self, kind: TitleKind, item: Item) -> Title {
        Title {
            id: item.id,
            kind,
            name: item.name.trim().to_owned(),
            year: item.date.as_deref().and_then(parse_year),
            synopsis: item.overview.unwrap_or_default().trim().to_owned(),
            poster: item
                .poster_path
                .filter(|p| is_image_path(p))
                .map(|p| format!("{}{p}", self.image_base)),
            original_language: item
                .original_language
                .as_deref()
                .and_then(Language::of_original),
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
struct GenreList {
    genres: Vec<GenreItem>,
}

#[derive(Deserialize)]
struct GenreItem {
    id: u32,
    name: String,
}

/// Lista de resultados de TMDB.
#[derive(Deserialize)]
pub(super) struct Results<T> {
    /// Los elementos de la página.
    pub(super) results: Vec<T>,
}

#[derive(Deserialize)]
struct DiscoverPage<T> {
    page: NonZeroU16,
    total_pages: u32,
    results: Vec<T>,
}

/// Película de una lista, que se lee como [`Item`].
#[derive(Deserialize)]
pub(super) struct MovieItem {
    id: u64,
    original_language: Option<String>,
    title: String,
    release_date: Option<String>,
    overview: Option<String>,
    poster_path: Option<String>,
    genre_ids: Option<Vec<u32>>,
}

/// Serie de una lista, que se lee como [`Item`].
#[derive(Deserialize)]
pub(super) struct ShowItem {
    id: u64,
    original_language: Option<String>,
    name: String,
    first_air_date: Option<String>,
    overview: Option<String>,
    poster_path: Option<String>,
    genre_ids: Option<Vec<u32>>,
}

/// Forma común de película y serie antes de pasar al dominio.
pub(super) struct Item {
    id: u64,
    original_language: Option<String>,
    name: String,
    date: Option<String>,
    overview: Option<String>,
    poster_path: Option<String>,
    genre_ids: Option<Vec<u32>>,
}

impl From<MovieItem> for Item {
    fn from(m: MovieItem) -> Self {
        Self {
            id: m.id,
            original_language: m.original_language,
            name: m.title,
            date: m.release_date,
            overview: m.overview,
            poster_path: m.poster_path,
            genre_ids: m.genre_ids,
        }
    }
}

impl From<ShowItem> for Item {
    fn from(s: ShowItem) -> Self {
        Self {
            id: s.id,
            original_language: s.original_language,
            name: s.name,
            date: s.first_air_date,
            overview: s.overview,
            poster_path: s.poster_path,
            genre_ids: s.genre_ids,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use reqwest::blocking::Client;
    use std::time::Duration;
    use wiremock::matchers::path;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test(flavor = "multi_thread")]
    async fn discover_times_out_and_stops_after_three_attempts() {
        let server = MockServer::start().await;
        Mock::given(path("/discover/movie"))
            .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(2)))
            .expect(3)
            .mount(&server)
            .await;
        let uri = server.uri();
        let error = tokio::task::spawn_blocking(move || {
            let mut client = TmdbClient::new(&uri, &uri, "clave-falsa").unwrap();
            client.http = Client::builder()
                .timeout(Duration::from_millis(300))
                .build()
                .unwrap();
            client
                .discover(TitleKind::Movie, None, NonZeroU16::MIN)
                .unwrap_err()
        })
        .await
        .unwrap();
        assert!(matches!(error, MetadataError::Unavailable(_)));
        assert!(!error.to_string().contains("clave-falsa"));
    }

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
