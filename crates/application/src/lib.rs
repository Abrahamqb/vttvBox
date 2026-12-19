//! Casos de uso y puertos. No conoce ninguna implementación concreta.
#![forbid(unsafe_code)]

mod addons;
mod link;
mod player;
mod streams;

pub use addons::{ADDON_WARNING, AddonError, AddonSource, AddonStore, ManageAddons};
use domain::{Title, TitleKind};
pub use link::{
    ConnectionMonitor, LinkProbe, MIN_SAMPLE_BYTES, SAMPLE_BYTES, SLOW_AT_OR_BELOW_MBPS,
    SpeedSample,
};
pub use player::{
    AudioInfo, ExternalSubtitle, PlaybackInfo, PlaybackState, Player, PlayerError, Track,
    VideoFrame,
};
use std::sync::Arc;
pub use streams::{
    AddonStreams, Connection, ListStreams, StreamError, StreamProvider, StreamsError, StreamsReport,
};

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
    /// Identificador de IMDb de la película con `tmdb_id`, que es el que entienden los
    /// addons (AD-23). `None` si el proveedor no lo tiene.
    fn imdb_id(&self, tmdb_id: u64) -> Result<Option<String>, MetadataError>;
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

    impl MetadataProvider for FakeProvider {
        fn list(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError> {
            self.result
                .clone()
                .map(|ts| ts.into_iter().map(|t| Title { kind, ..t }).collect())
        }

        fn poster(&self, poster: &str) -> Result<Vec<u8>, MetadataError> {
            Ok(poster.as_bytes().to_vec())
        }

        fn imdb_id(&self, _tmdb_id: u64) -> Result<Option<String>, MetadataError> {
            Ok(None)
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
    fn poster_delegates_to_provider() {
        assert_eq!(service(Ok(vec![])).poster("abc").unwrap(), b"abc");
    }
}
