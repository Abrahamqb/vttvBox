//! Proveedor de metadatos elegido y equivalencias entre identificadores (HU-46).

use crate::SettingsError;
use domain::TitleKind;

/// Proveedor de metadatos que usa la aplicación.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MetadataSource {
    /// Cinemeta, el inicial: no necesita clave (AD-81).
    #[default]
    Cinemeta,
    /// TMDB, con la clave del usuario.
    Tmdb,
}

/// Preferencia del dispositivo e índice de equivalencias. Nunca recibe credenciales.
pub trait MetadataStore: Send + Sync {
    /// Proveedor elegido, o el inicial si no se ha elegido ninguno.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn source(&self) -> Result<MetadataSource, SettingsError>;
    /// Guarda el proveedor elegido.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn select(&self, source: MetadataSource) -> Result<(), SettingsError>;
    /// Identificador de IMDb del título `id`.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn lookup(&self, kind: TitleKind, id: u64) -> Result<Option<String>, SettingsError>;
    /// Identidad que ya se le dio al título `imdb`.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn id_for(&self, kind: TitleKind, imdb: &str) -> Result<Option<u64>, SettingsError>;
    /// Nombre con el que algún perfil guardó el título (biblioteca, colecciones o progreso).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn saved_name(&self, kind: TitleKind, id: u64) -> Result<Option<String>, SettingsError>;
    /// Título guardado con esa dirección de portada.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn saved_by_poster(&self, poster: &str) -> Result<Option<(TitleKind, u64)>, SettingsError>;
    /// No sustituye una relación conocida por una contradictoria.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn remember(&self, kind: TitleKind, id: u64, imdb: &str) -> Result<bool, SettingsError>;
}
