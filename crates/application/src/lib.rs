//! Casos de uso y puertos. No conoce ninguna implementación concreta.
#![forbid(unsafe_code)]

mod addons;
mod link;
mod player;
mod profiles;
mod settings;
mod streams;
mod torrents;

pub use addons::{ADDON_WARNING, AddonError, AddonSource, AddonStore, ManageAddons};
use domain::{Episode, Season, Title, TitleKind};
pub use link::{
    ConnectionMonitor, LinkProbe, MIN_SAMPLE_BYTES, SAMPLE_BYTES, SLOW_AT_OR_BELOW_MBPS,
    SpeedSample,
};
pub use player::{
    AudioInfo, ExternalSubtitle, MediaSource, PlaybackInfo, PlaybackState, Player, PlayerError,
    Track, VideoFrame,
};
pub use profiles::{ManageProfiles, ProfileError, ProfileStore};
pub use settings::{DisplayMode, ManageSettings, SettingsError, SettingsStore};
use std::sync::Arc;
pub use streams::{
    AddonStreams, Connection, ListStreams, StreamError, StreamProvider, StreamTarget, StreamsError,
    StreamsReport,
};
pub use torrents::{TORRENT_WARNING, TorrentEngine, TorrentError, Torrents};

/// Error de un proveedor de metadatos, sin detalles del proveedor concreto.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MetadataError {
    #[error("el proveedor de metadatos rechazó la clave de acceso")]
    Unauthorized,
    #[error("no se pudo contactar al proveedor de metadatos: {0}")]
    Unavailable(String),
    #[error("respuesta inválida del proveedor de metadatos: {0}")]
    InvalidResponse(String),
}

/// Puerto de metadatos de películas y series (AD-07).
pub trait MetadataProvider: Send + Sync {
    /// Títulos que llenan la lista de `kind`.
    fn list(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError>;
    /// Bytes de la imagen de un póster, a partir de `Title::poster`.
    fn poster(&self, poster: &str) -> Result<Vec<u8>, MetadataError>;
    /// Identificador de IMDb del título `kind` con `tmdb_id`, que es el que entienden los
    /// addons (AD-23, AD-32). `None` si el proveedor no lo tiene.
    fn imdb_id(&self, kind: TitleKind, tmdb_id: u64) -> Result<Option<String>, MetadataError>;
    /// Temporadas de la serie `series_id`, en el orden del proveedor (AD-32).
    fn seasons(&self, series_id: u64) -> Result<Vec<Season>, MetadataError>;
    /// Episodios de la temporada `season` de la serie `series_id` (AD-32).
    fn episodes(&self, series_id: u64, season: u16) -> Result<Vec<Episode>, MetadataError>;
}

/// Las dos listas que muestra la interfaz al abrirse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Catalog {
    pub movies: Vec<Title>,
    pub series: Vec<Title>,
}

/// Caso de uso de HU-01: obtener las listas de películas y de series.
#[derive(Clone)]
pub struct BrowseCatalog {
    provider: Arc<dyn MetadataProvider>,
}

impl BrowseCatalog {
    pub fn new(provider: Arc<dyn MetadataProvider>) -> Self {
        Self { provider }
    }

    /// Carga ambas listas. Descarta los títulos sin póster, nombre o sinopsis, porque
    /// cada elemento debe mostrar las tres cosas (CA-01.2, AD-17).
    pub fn load(&self) -> Result<Catalog, MetadataError> {
        Ok(Catalog {
            movies: self.list(TitleKind::Movie)?,
            series: self.list(TitleKind::Series)?,
        })
    }

    pub fn poster(&self, poster: &str) -> Result<Vec<u8>, MetadataError> {
        self.provider.poster(poster)
    }

    /// Temporadas de una serie para elegir (CA-06.1, AD-32): sin las que aún no tienen
    /// episodios y con los especiales (temporada 0) al final.
    pub fn seasons(&self, series: &Title) -> Result<Vec<Season>, MetadataError> {
        let mut seasons = self.provider.seasons(series.id)?;
        seasons.retain(|s| s.episode_count > 0);
        seasons.sort_by_key(|s| (s.number == 0, s.number));
        Ok(seasons)
    }

    /// Episodios de una temporada, por número. Un episodio sin nombre se llama
    /// "Episodio <n>" (AD-32).
    pub fn episodes(&self, series: &Title, season: u16) -> Result<Vec<Episode>, MetadataError> {
        let mut episodes = self.provider.episodes(series.id, season)?;
        for episode in &mut episodes {
            let name = episode.name.trim();
            episode.name = if name.is_empty() {
                format!("Episodio {}", episode.number)
            } else {
                name.to_owned()
            };
        }
        episodes.sort_by_key(|e| e.number);
        Ok(episodes)
    }

    fn list(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError> {
        let mut titles = self.provider.list(kind)?;
        titles.retain(|t| {
            t.poster.is_some() && !t.name.trim().is_empty() && !t.synopsis.trim().is_empty()
        });
        Ok(titles)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeProvider {
        result: Result<Vec<Title>, MetadataError>,
    }

    fn season(number: u16, episode_count: u16) -> Season {
        Season {
            number,
            name: format!("T{number}"),
            episode_count,
        }
    }

    fn episode(number: u16, name: &str) -> Episode {
        Episode {
            season: 1,
            number,
            name: name.into(),
        }
    }

    impl MetadataProvider for FakeProvider {
        fn list(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError> {
            self.result
                .clone()
                .map(|ts| ts.into_iter().map(|t| Title { kind, ..t }).collect())
        }

        fn poster(&self, poster: &str) -> Result<Vec<u8>, MetadataError> {
            Ok(poster.as_bytes().to_vec())
        }

        fn imdb_id(&self, _: TitleKind, _: u64) -> Result<Option<String>, MetadataError> {
            Ok(None)
        }

        fn seasons(&self, _: u64) -> Result<Vec<Season>, MetadataError> {
            Ok(vec![
                season(0, 3),
                season(2, 8),
                season(1, 10),
                season(3, 0),
            ])
        }

        fn episodes(&self, _: u64, _: u16) -> Result<Vec<Episode>, MetadataError> {
            Ok(vec![episode(2, " Segundo "), episode(1, "  ")])
        }
    }

    fn title(name: &str, synopsis: &str, poster: Option<&str>) -> Title {
        Title {
            id: 1,
            kind: TitleKind::Movie,
            name: name.into(),
            year: Some(2024),
            synopsis: synopsis.into(),
            poster: poster.map(Into::into),
        }
    }

    fn service(result: Result<Vec<Title>, MetadataError>) -> BrowseCatalog {
        BrowseCatalog::new(Arc::new(FakeProvider { result }))
    }

    #[test]
    fn load_returns_both_lists_with_their_kind() {
        let catalog = service(Ok(vec![title("A", "sinopsis", Some("p"))]))
            .load()
            .unwrap();
        assert_eq!(catalog.movies.len(), 1);
        assert_eq!(catalog.movies[0].kind, TitleKind::Movie);
        assert_eq!(catalog.series.len(), 1);
        assert_eq!(catalog.series[0].kind, TitleKind::Series);
    }

    #[test]
    fn load_drops_titles_without_poster_or_synopsis() {
        let catalog = service(Ok(vec![
            title("completo", "sinopsis", Some("p")),
            title("sin póster", "sinopsis", None),
            title("sin sinopsis", "  ", Some("p")),
        ]))
        .load()
        .unwrap();
        let names: Vec<_> = catalog.movies.iter().map(|t| t.name.as_str()).collect();
        assert_eq!(names, ["completo"]);
    }

    #[test]
    fn load_propagates_provider_error() {
        let err = service(Err(MetadataError::Unauthorized))
            .load()
            .unwrap_err();
        assert_eq!(err, MetadataError::Unauthorized);
    }

    #[test]
    fn seasons_without_episodes_are_hidden_and_specials_go_last() {
        let series = Title {
            kind: TitleKind::Series,
            ..title("S", "s", Some("p"))
        };
        let numbers: Vec<_> = service(Ok(vec![]))
            .seasons(&series)
            .unwrap()
            .iter()
            .map(|s| s.number)
            .collect();
        assert_eq!(numbers, [1, 2, 0]);
    }

    #[test]
    fn episodes_are_sorted_and_unnamed_ones_get_a_name() {
        let series = title("S", "s", Some("p"));
        let episodes = service(Ok(vec![])).episodes(&series, 1).unwrap();
        let names: Vec<_> = episodes
            .iter()
            .map(|e| (e.number, e.name.as_str()))
            .collect();
        assert_eq!(names, [(1, "Episodio 1"), (2, "Segundo")]);
    }

    #[test]
    fn poster_delegates_to_provider() {
        assert_eq!(service(Ok(vec![])).poster("abc").unwrap(), b"abc");
    }
}
