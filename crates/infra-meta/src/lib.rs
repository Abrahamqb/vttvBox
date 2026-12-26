//! Adaptador de TMDB (AD-07) para el puerto `MetadataProvider`.
//!
//! La clave nunca se registra ni aparece en los errores: los errores de red se
//! reducen con `without_url()` porque la URL puede llevar la clave v3.

mod browse;
mod details;
mod http;
mod images;
mod introdb;
pub use introdb::IntroDbClient;
mod search;

use application::{MetadataError, MetadataProvider};
use domain::{Episode, Title, TitleDetails, TitleKind};
use reqwest::{blocking::Client, redirect::Policy};
use std::time::Duration;

/// Dirección de la API de TMDB.
pub const API_BASE: &str = "https://api.themoviedb.org/3";
/// Dirección de los pósters de TMDB.
pub const IMAGE_BASE: &str = "https://image.tmdb.org/t/p/w342";
/// Variable de entorno con la clave de TMDB.
pub const KEY_VAR: &str = "TMDB_API_KEY";
/// Cambia el servidor de imágenes, para observar la medición de la conexión contra un
/// servidor local de ancho de banda limitado (AD-25, AD-29). Sin definir, el de TMDB.
pub const IMAGE_BASE_VAR: &str = "TMDB_IMAGE_BASE";
/// Espera máxima de cada petición.
const TIMEOUT: Duration = Duration::from_secs(10);

/// Error al configurar el adaptador.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// No hay clave de TMDB.
    #[error(
        "falta la clave de TMDB: define la variable de entorno TMDB_API_KEY (o ponla en un archivo .env) y vuelve a abrir la aplicación"
    )]
    MissingKey,
    /// No se pudo crear el cliente HTTP. Lleva el motivo.
    #[error("no se pudo crear el cliente HTTP: {0}")]
    Client(String),
}

/// Sin `Debug` a propósito: contiene la clave.
enum Auth {
    /// Clave v3, enviada como parámetro `api_key`.
    Query(String),
    /// Token de lectura v4 (JWT), enviado como `Authorization: Bearer`.
    Bearer(String),
}

/// Adaptador de TMDB: catálogo, fichas, búsqueda e imágenes.
pub struct TmdbClient {
    /// Cliente HTTP compartido.
    http: Client,
    /// Dirección de la API.
    api_base: String,
    /// Dirección de los pósters.
    image_base: String,
    /// Base común de las imágenes de TMDB, sin el segmento de tamaño.
    image_root: String,
    /// Clave o token.
    auth: Auth,
}

impl TmdbClient {
    /// Comprueba con TMDB que la clave vale.
    ///
    /// # Errors
    ///
    /// [`MetadataError::Unauthorized`] si no vale, y los demás [`MetadataError`] si no se pudo
    /// comprobar.
    pub fn validate(&self) -> Result<(), MetadataError> {
        #[derive(serde::Deserialize)]
        struct Validation {
            success: bool,
        }
        let response: Validation = self.api_get("authentication", &[])?;
        if response.success {
            Ok(())
        } else {
            Err(MetadataError::Unauthorized)
        }
    }

    /// Usa la clave de `TMDB_API_KEY` (AD-18) o, sin ella, la integrada al compilar (AD-168).
    ///
    /// # Errors
    ///
    /// [`ConfigError::MissingKey`] si no hay ninguna de las dos y [`ConfigError::Client`] si
    /// no se puede crear el cliente HTTP.
    pub fn from_env() -> Result<Self, ConfigError> {
        let key = std::env::var(KEY_VAR)
            .ok()
            .filter(|key| !key.trim().is_empty())
            .or_else(|| option_env!("VTTVBOX_TMDB_KEY").map(str::to_owned))
            .unwrap_or_default();
        let image_base = std::env::var(IMAGE_BASE_VAR)
            .ok()
            .filter(|base| !base.trim().is_empty())
            .unwrap_or_else(|| IMAGE_BASE.to_owned());
        Self::new(API_BASE, &image_base, &key)
    }

    /// Crea el cliente. Un `key` que empieza por `eyJ` se usa como token v4 y cualquier otro, como
    /// clave v3.
    ///
    /// # Errors
    ///
    /// [`ConfigError::MissingKey`] si `key` está vacía y [`ConfigError::Client`] si no se puede
    /// crear el cliente HTTP.
    pub fn new(api_base: &str, image_base: &str, key: &str) -> Result<Self, ConfigError> {
        let key = key.trim();
        if key.is_empty() {
            return Err(ConfigError::MissingKey);
        }
        let auth = if key.starts_with("eyJ") {
            Auth::Bearer(key.to_owned())
        } else {
            Auth::Query(key.to_owned())
        };
        let http = Client::builder()
            // TMDB no redirige.
            .redirect(Policy::none())
            .timeout(TIMEOUT)
            .build()
            .map_err(|e| ConfigError::Client(e.without_url().to_string()))?;
        let image_base = image_base.trim_end_matches('/').to_owned();
        let image_root = image_base
            .rsplit_once('/')
            .map_or(image_base.as_str(), |(root, _)| root)
            .to_owned();
        Ok(Self {
            http,
            api_base: api_base.trim_end_matches('/').to_owned(),
            image_base,
            image_root,
            auth,
        })
    }
}

impl MetadataProvider for TmdbClient {
    fn list(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError> {
        self.popular(kind)
    }

    fn poster(&self, poster: &str) -> Result<Vec<u8>, MetadataError> {
        self.poster_bytes(poster)
    }

    fn imdb_id(&self, kind: TitleKind, tmdb_id: u64) -> Result<Option<String>, MetadataError> {
        self.imdb_id_for(kind, tmdb_id)
    }

    fn details(&self, kind: TitleKind, id: u64) -> Result<TitleDetails, MetadataError> {
        self.title_details(kind, id)
    }

    fn episodes(&self, series_id: u64, season: u16) -> Result<Vec<Episode>, MetadataError> {
        self.season_episodes(series_id, season)
    }
}

/// Segmento de la API de TMDB para cada tipo de título.
const fn kind_path(kind: TitleKind) -> &'static str {
    match kind {
        TitleKind::Movie => "movie",
        TitleKind::Series => "tv",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_key_is_rejected() {
        assert!(matches!(
            TmdbClient::new(API_BASE, IMAGE_BASE, "  "),
            Err(ConfigError::MissingKey)
        ));
    }
}
