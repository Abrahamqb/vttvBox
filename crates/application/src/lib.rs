//! Casos de uso y puertos. No conoce ninguna implementación concreta.
#![forbid(unsafe_code)]

mod addons;
mod browse;
mod library;
mod link;
mod player;
mod profiles;
mod progress;
mod settings;
mod streams;
mod torrents;

pub use addons::{ADDON_WARNING, AddonError, AddonSource, AddonStore, ManageAddons};
pub use browse::{
    BrowseCatalog, Catalog, CatalogEntry, CatalogPage, CatalogProvider, DiscoverCatalog, Genre,
    Home,
};
use domain::{Episode, Season, Title, TitleKind};
pub use library::{LibraryError, LibraryList, LibraryStore, ManageLibrary, SavedTitle};
pub use link::{
    ConnectionMonitor, LinkProbe, MIN_SAMPLE_BYTES, SAMPLE_BYTES, SLOW_AT_OR_BELOW_MBPS,
    SpeedSample,
};
pub use player::{
    AudioInfo, ExternalSubtitle, MediaSource, PlaybackInfo, PlaybackState, Player, PlayerError,
    Track, VideoFrame,
};
pub use profiles::{ManageProfiles, ProfileError, ProfileStore};
pub use progress::{ManageProgress, ProgressEntry, ProgressError, ProgressStore};
pub use settings::{DisplayMode, ManageSettings, SettingsError, SettingsStore};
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
