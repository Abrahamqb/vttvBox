use crate::SettingsError;
use domain::TitleKind;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MetadataSource {
    #[default]
    Cinemeta,
    Tmdb,
}

/// Preferencia del dispositivo e índice de equivalencias. Nunca recibe credenciales.
pub trait MetadataStore: Send + Sync {
    fn source(&self) -> Result<MetadataSource, SettingsError>;
    fn select(&self, source: MetadataSource) -> Result<(), SettingsError>;
    /// Identificador de IMDb del título `id`.
    fn lookup(&self, kind: TitleKind, id: u64) -> Result<Option<String>, SettingsError>;
    /// Identidad que ya se le dio al título `imdb`.
    fn id_for(&self, kind: TitleKind, imdb: &str) -> Result<Option<u64>, SettingsError>;
    /// Nombre con el que algún perfil guardó el título (biblioteca, colecciones o progreso).
    fn saved_name(&self, kind: TitleKind, id: u64) -> Result<Option<String>, SettingsError>;
    /// Título guardado con esa dirección de portada.
    fn saved_by_poster(&self, poster: &str) -> Result<Option<(TitleKind, u64)>, SettingsError>;
    /// No sustituye una relación conocida por una contradictoria.
    fn remember(&self, kind: TitleKind, id: u64, imdb: &str) -> Result<bool, SettingsError>;
}
