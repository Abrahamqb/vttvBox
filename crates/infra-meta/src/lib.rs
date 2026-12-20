//! Adaptador de TMDB (AD-07) para el puerto `MetadataProvider`.
//!
//! La clave nunca se registra ni aparece en los errores: los errores de red se
//! reducen con `without_url()` porque la URL puede llevar la clave v3.

use application::{LinkProbe, MetadataError, MetadataProvider, SAMPLE_BYTES, SpeedSample};
use domain::{Episode, Season, Title, TitleKind};
use reqwest::StatusCode;
use reqwest::blocking::{Client, RequestBuilder};
use serde::Deserialize;
use serde::de::DeserializeOwned;
use std::io::Read;
use std::time::{Duration, Instant};

pub const API_BASE: &str = "https://api.themoviedb.org/3";
pub const IMAGE_BASE: &str = "https://image.tmdb.org/t/p/w342";
pub const KEY_VAR: &str = "TMDB_API_KEY";
/// Cambia el servidor de imágenes, para observar la medición de la conexión contra un
/// servidor local de ancho de banda limitado (AD-25, AD-29). Sin definir, el de TMDB.
pub const IMAGE_BASE_VAR: &str = "TMDB_IMAGE_BASE";
/// Idioma de nombres y sinopsis (AD-16).
const LANGUAGE: &str = "es-ES";
const TIMEOUT: Duration = Duration::from_secs(10);
const MAX_BODY: u64 = 2 * 1024 * 1024;
const ATTEMPTS: u32 = 3;
const FIRST_BACKOFF: Duration = Duration::from_millis(250);

/// Error al configurar el adaptador.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error(
        "falta la clave de TMDB: define la variable de entorno TMDB_API_KEY (o ponla en un archivo .env) y vuelve a abrir la aplicación"
    )]
    MissingKey,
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

pub struct TmdbClient {
    http: Client,
    api_base: String,
    image_base: String,
    /// Mismo servidor y ruta con el tamaño `original`, que da pósters de más de 1 MiB (AD-25).
    original_base: String,
    auth: Auth,
}

impl TmdbClient {
    /// Lee la clave de `TMDB_API_KEY` (AD-18).
    pub fn from_env() -> Result<Self, ConfigError> {
        let key = std::env::var(KEY_VAR).unwrap_or_default();
        let image_base = std::env::var(IMAGE_BASE_VAR)
            .ok()
            .filter(|base| !base.trim().is_empty())
            .unwrap_or_else(|| IMAGE_BASE.to_owned());
        Self::new(API_BASE, &image_base, &key)
    }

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
            .timeout(TIMEOUT)
            .build()
            .map_err(|e| ConfigError::Client(e.without_url().to_string()))?;
        let image_base = image_base.trim_end_matches('/').to_owned();
        // `…/t/p/w342` pasa a `…/t/p/original`: se cambia el último segmento, que es el tamaño.
        let original_base = image_base.rsplit_once('/').map_or_else(
            || image_base.clone(),
            |(root, _)| format!("{root}/original"),
        );
        Ok(Self {
            http,
            api_base: api_base.trim_end_matches('/').to_owned(),
            image_base,
            original_base,
            auth,
        })
    }

    fn api_get<T: DeserializeOwned>(&self, path: &str) -> Result<T, MetadataError> {
        let mut url = format!("{}/{path}?language={LANGUAGE}", self.api_base);
        if let Auth::Query(key) = &self.auth {
            url.push_str("&api_key=");
            url.push_str(key);
        }
        let body = self.get_with_retries(|| match &self.auth {
            Auth::Bearer(token) => self.http.get(&url).bearer_auth(token),
            Auth::Query(_) => self.http.get(&url),
        })?;
        serde_json::from_slice(&body).map_err(|e| MetadataError::InvalidResponse(e.to_string()))
    }

    fn get_with_retries(
        &self,
        request: impl Fn() -> RequestBuilder,
    ) -> Result<Vec<u8>, MetadataError> {
        let mut attempt = 1;
        let mut backoff = FIRST_BACKOFF;
        loop {
            match send(request()) {
                Err((reason, true)) if attempt < ATTEMPTS => {
                    tracing::warn!(attempt, %reason, "fallo transitorio en TMDB; se reintenta");
                    std::thread::sleep(backoff);
                    attempt += 1;
                    backoff *= 2;
                }
                result => return result.map_err(|(error, _)| error),
            }
        }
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

impl MetadataProvider for TmdbClient {
    /// Listas de populares de TMDB, primera página (AD-16).
    fn list(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError> {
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

    fn poster(&self, poster: &str) -> Result<Vec<u8>, MetadataError> {
        // Solo se descargan imágenes del servidor de TMDB, y sin enviarle la clave.
        let path = poster
            .strip_prefix(&self.image_base)
            .filter(|p| is_poster_path(p))
            .ok_or_else(|| {
                MetadataError::InvalidResponse("dirección de póster no reconocida".into())
            })?;
        let url = format!("{}{path}", self.image_base);
        self.get_with_retries(|| self.http.get(&url))
    }

    /// `movie/{id}/external_ids` o `tv/{id}/external_ids` de TMDB (AD-23, AD-32).
    fn imdb_id(&self, kind: TitleKind, tmdb_id: u64) -> Result<Option<String>, MetadataError> {
        let ids: ExternalIds =
            self.api_get(&format!("{}/{tmdb_id}/external_ids", kind_path(kind)))?;
        match ids.imdb_id.map(|id| id.trim().to_owned()) {
            None => Ok(None),
            Some(id) if id.is_empty() => Ok(None),
            Some(id) if is_imdb_id(&id) => Ok(Some(id)),
            Some(_) => Err(MetadataError::InvalidResponse(
                "identificador de IMDb con forma inesperada".into(),
            )),
        }
    }

    /// `tv/{id}` de TMDB, que lista las temporadas (AD-32).
    fn seasons(&self, series_id: u64) -> Result<Vec<Season>, MetadataError> {
        let show: ShowDetails = self.api_get(&format!("tv/{series_id}"))?;
        Ok(show
            .seasons
            .into_iter()
            .map(|s| Season {
                number: s.season_number,
                name: s.name.unwrap_or_default().trim().to_owned(),
                episode_count: s.episode_count.unwrap_or_default(),
            })
            .collect())
    }

    /// `tv/{id}/season/{n}` de TMDB (AD-32).
    fn episodes(&self, series_id: u64, season: u16) -> Result<Vec<Episode>, MetadataError> {
        let details: SeasonDetails = self.api_get(&format!("tv/{series_id}/season/{season}"))?;
        Ok(details
            .episodes
            .into_iter()
            .map(|e| Episode {
                season,
                number: e.episode_number,
                name: e.name.unwrap_or_default().trim().to_owned(),
            })
            .collect())
    }
}

/// Segmento de la API de TMDB para cada tipo de título.
const fn kind_path(kind: TitleKind) -> &'static str {
    match kind {
        TitleKind::Movie => "movie",
        TitleKind::Series => "tv",
    }
}

#[derive(Deserialize)]
struct ShowDetails {
    #[serde(default)]
    seasons: Vec<SeasonItem>,
}

#[derive(Deserialize)]
struct SeasonItem {
    season_number: u16,
    name: Option<String>,
    episode_count: Option<u16>,
}

#[derive(Deserialize)]
struct SeasonDetails {
    #[serde(default)]
    episodes: Vec<EpisodeItem>,
}

#[derive(Deserialize)]
struct EpisodeItem {
    episode_number: u16,
    name: Option<String>,
}

impl LinkProbe for TmdbClient {
    /// Lee hasta `SAMPLE_BYTES` del póster en tamaño `original` y mide cuánto tarda desde
    /// que llegan las cabeceras. Sin reintentos: repetir la descarga falsearía la medida.
    /// Si la lectura se corta, se devuelve lo leído hasta ahí (una caída es parte de la medida).
    fn sample(&self, poster: &str) -> Result<SpeedSample, MetadataError> {
        let path = poster
            .strip_prefix(&self.image_base)
            .filter(|p| is_poster_path(p))
            .ok_or_else(|| {
                MetadataError::InvalidResponse("dirección de póster no reconocida".into())
            })?;
        let response = self
            .http
            .get(format!("{}{path}", self.original_base))
            .send()
            .map_err(|e| MetadataError::Unavailable(e.without_url().to_string()))?;
        if !response.status().is_success() {
            return Err(MetadataError::Unavailable(format!(
                "estado HTTP {}",
                response.status().as_u16()
            )));
        }
        let started = Instant::now();
        let mut body = response.take(SAMPLE_BYTES);
        let mut chunk = [0u8; 16 * 1024];
        let mut bytes = 0u64;
        while let Ok(n @ 1..) = body.read(&mut chunk) {
            bytes += n as u64;
        }
        Ok(SpeedSample {
            bytes,
            elapsed: started.elapsed(),
        })
    }
}

/// Identificador de IMDb de título, como `tt0111161`. Va dentro de una ruta de addon,
/// así que se valida antes de usarlo.
fn is_imdb_id(id: &str) -> bool {
    id.strip_prefix("tt")
        .is_some_and(|n| (7..=10).contains(&n.len()) && n.bytes().all(|b| b.is_ascii_digit()))
}

#[derive(Deserialize)]
struct ExternalIds {
    imdb_id: Option<String>,
}

/// Envía una petición y lee el cuerpo con límite de tamaño.
/// El `bool` del error indica si vale la pena reintentar.
fn send(request: RequestBuilder) -> Result<Vec<u8>, (MetadataError, bool)> {
    let response = request.send().map_err(|e| {
        (
            MetadataError::Unavailable(e.without_url().to_string()),
            true,
        )
    })?;
    let status = response.status();
    if status == StatusCode::UNAUTHORIZED {
        return Err((MetadataError::Unauthorized, false));
    }
    if !status.is_success() {
        let retry = status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS;
        return Err((
            MetadataError::Unavailable(format!("estado HTTP {}", status.as_u16())),
            retry,
        ));
    }
    let too_big = || {
        (
            MetadataError::InvalidResponse("la respuesta supera el límite de tamaño".into()),
            false,
        )
    };
    if response.content_length().is_some_and(|n| n > MAX_BODY) {
        return Err(too_big());
    }
    let mut body = Vec::new();
    response
        .take(MAX_BODY + 1)
        .read_to_end(&mut body)
        .map_err(|_| {
            (
                MetadataError::Unavailable("se interrumpió la lectura de la respuesta".into()),
                true,
            )
        })?;
    if body.len() as u64 > MAX_BODY {
        return Err(too_big());
    }
    Ok(body)
}

/// Año de una fecha `AAAA-MM-DD` de TMDB. Vacía o mal formada: sin año.
fn parse_year(date: &str) -> Option<u16> {
    let year = date.split('-').next()?;
    if year.len() != 4 {
        return None;
    }
    year.parse().ok()
}

/// Ruta de póster de TMDB, como `/abc123.jpg`.
fn is_poster_path(path: &str) -> bool {
    path.strip_prefix('/').is_some_and(|rest| {
        !rest.is_empty()
            && rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    })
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

    #[test]
    fn poster_paths_are_validated() {
        assert!(is_poster_path("/abc_1-2.jpg"));
        assert!(!is_poster_path("abc.jpg"));
        assert!(!is_poster_path("/"));
        assert!(!is_poster_path("/../x.jpg/"));
        assert!(!is_poster_path("/a?b=c"));
    }

    #[test]
    fn imdb_ids_are_validated() {
        assert!(is_imdb_id("tt0111161"));
        assert!(is_imdb_id("tt12345678"));
        for bad in [
            "",
            "tt",
            "tt12",
            "0111161",
            "tt01111a1",
            "tt0111161/x",
            "nm0000001",
        ] {
            assert!(!is_imdb_id(bad), "{bad}");
        }
    }

    #[test]
    fn empty_key_is_rejected() {
        assert!(matches!(
            TmdbClient::new(API_BASE, IMAGE_BASE, "  "),
            Err(ConfigError::MissingKey)
        ));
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

        #[test]
        fn imdb_id_never_panics(s in ".*") {
            let _ = is_imdb_id(&s);
        }

        #[test]
        fn poster_path_never_panics(s in ".*") {
            let _ = is_poster_path(&s);
        }
    }
}
