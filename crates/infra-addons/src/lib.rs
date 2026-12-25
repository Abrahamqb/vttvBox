//! Adaptador del protocolo de addons sobre `stremio-core` (AD-12, AD-22).
//!
//! Solo usa `AddonHTTPTransport` con un `Env` propio: nada de `Ctx` ni de `Profile`,
//! cuyo perfil por defecto ya trae los addons oficiales de Stremio (CA-02.1).
//! Las direcciones de addons pueden llevar credenciales, así que nunca se registran
//! ni aparecen en los errores (`without_url()`).
//!
//! Los streams se piden con una petición propia y un tipo serde mínimo, no con
//! `AddonTransport::resource()`: esa función referencia `CINEMETA_URL` y enlazaría la
//! dirección de Cinemeta en el binario (AD-22, AD-23).

mod catalogs;

use application::{
    AddonError, AddonSource, FoundSubtitle, StreamError, StreamProvider, StreamTarget,
    SubtitleFinder,
};
use domain::{Addon, Stream, StreamSource, Subtitle, TorrentFile, is_known_non_media};
use futures::future;
use http::Request;
use reqwest::blocking::{Client, RequestBuilder, Response};
use reqwest::header::{CONTENT_TYPE, RANGE, USER_AGENT};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::future::Future;
use std::io::Read;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use stremio_core::addon_transport::{AddonHTTPTransport, AddonTransport};
use stremio_core::models::ctx::Ctx;
use stremio_core::models::streaming_server::StreamingServer;
use stremio_core::runtime::{
    ConditionalSend, Env, EnvError, EnvFuture, EnvFutureExt, TryEnvFuture,
};
use stremio_core::types::remote_config::ClientInfo;
use url::Url;

/// Espera máxima total al manifiesto de un addon, reintentos incluidos (RNF-04.1,
/// conexión estable). La de los streams la fija quien llama (`Connection::addon_wait`).
const BUDGET: Duration = Duration::from_secs(10);
/// Motivo de un agotamiento de la espera; `stream_error` lo reconoce por este texto.
const TIMED_OUT: &str = "el addon no respondió a tiempo";
/// Tamaño máximo de una respuesta, en bytes.
const MAX_BODY: u64 = 1024 * 1024;
/// Intentos de cada petición, contando el primero.
const ATTEMPTS: u32 = 3;
/// Espera antes del primer reintento.
const FIRST_BACKOFF: Duration = Duration::from_millis(250);
/// Subtítulos que se aceptan por stream: un addon no puede llenar la interfaz ni a mpv (AD-28).
const MAX_SUBTITLES: usize = 30;
/// Trackers que se aceptan por torrent (AD-34).
const MAX_TRACKERS: usize = 20;

/// Cliente del protocolo de addons para el puerto `AddonSource`.
pub struct StremioAddons;

impl AddonSource for StremioAddons {
    fn fetch(&self, manifest_url: &str) -> Result<Addon, AddonError> {
        let url = parse_manifest_url(manifest_url)?;
        let transport = AddonHTTPTransport::<HttpEnv>::new(url.clone());
        let manifest = futures::executor::block_on(transport.manifest()).map_err(env_error)?;
        let name = manifest.name.trim();
        if name.is_empty() {
            return Err(AddonError::NotAnAddon(
                "el manifiesto no tiene nombre".into(),
            ));
        }
        Ok(Addon {
            manifest_url: url.into(),
            name: name.to_owned(),
            version: Some(manifest.version.to_string()),
            resources: manifest
                .resources
                .iter()
                .map(|resource| resource.name().to_owned())
                .collect(),
            types: manifest.types,
        })
    }
}

/// Acepta solo `http(s)://…/manifest.json`, la forma que `stremio-core` necesita
/// después para pedir recursos al addon.
fn parse_manifest_url(input: &str) -> Result<Url, AddonError> {
    let invalid = |why: &str| AddonError::InvalidAddress(why.into());
    let url = Url::parse(input.trim()).map_err(|_| invalid("la dirección no es válida"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(invalid("la dirección debe empezar por http:// o https://"));
    }
    if !url.path().ends_with("/manifest.json") {
        return Err(invalid("la dirección debe terminar en /manifest.json"));
    }
    Ok(url)
}

/// Traduce un fallo al pedir un manifiesto.
fn env_error(error: EnvError) -> AddonError {
    match error {
        EnvError::Fetch(reason) => AddonError::Unavailable(reason),
        EnvError::Serde(_) => {
            AddonError::NotAnAddon("la respuesta no es un manifiesto válido".into())
        }
        other => AddonError::NotAnAddon(other.message()),
    }
}

impl StreamProvider for StremioAddons {
    fn streams(
        &self,
        addon: &Addon,
        target: &StreamTarget,
        wait: Duration,
    ) -> Result<Vec<Stream>, StreamError> {
        let url = resource_url(&addon.manifest_url, "stream", target)
            .map_err(|why| StreamError::InvalidResponse(why.into()))?;
        let request = Request::get(url.as_str())
            .body(())
            .map_err(|_| StreamError::InvalidResponse("dirección no válida".into()))?;
        let body = get_with_retries(&request, wait).map_err(stream_error)?;
        parse_streams(&body, &addon.name)
    }

    fn subtitle(&self, subtitle: &Subtitle, wait: Duration) -> Result<String, StreamError> {
        if !is_http(&subtitle.url) {
            return Err(StreamError::InvalidResponse("dirección no válida".into()));
        }
        let request = Request::get(subtitle.url.as_str())
            .body(())
            .map_err(|_| StreamError::InvalidResponse("dirección no válida".into()))?;
        let body = get_with_retries(&request, wait).map_err(stream_error)?;
        decode_subtitle(&body)
    }

    fn subtitles(
        &self,
        addon: &Addon,
        target: &StreamTarget,
        wait: Duration,
    ) -> Result<Vec<FoundSubtitle>, StreamError> {
        find_subtitles(&addon.manifest_url, target, wait)
    }

    fn answers(&self, url: &str, wait: Duration) -> Result<(), StreamError> {
        if !is_http(url) {
            return Err(StreamError::InvalidResponse("dirección no válida".into()));
        }
        retry_within(wait, Instant::now, std::thread::sleep, |remaining| {
            first_bytes(url, remaining)
        })
        .map_err(stream_error)
    }
}

/// Servicio público de subtítulos que se usa de respaldo (HU-41, AD-74). Habla el protocolo de
/// addons, pero no es un addon instalado: no aparece en Configuración ni ofrece streams.
const OPENSUBTITLES_V3: &str = "https://opensubtitles-v3.strem.io/manifest.json";

/// Servicio de subtítulos de respaldo, con una dirección fija (AD-74).
pub struct FallbackSubtitles {
    /// Dirección de su manifiesto.
    manifest_url: String,
}

impl Default for FallbackSubtitles {
    fn default() -> Self {
        Self::at(OPENSUBTITLES_V3)
    }
}

impl FallbackSubtitles {
    /// Servicio en otra dirección, para las pruebas.
    pub fn at(manifest_url: &str) -> Self {
        Self {
            manifest_url: manifest_url.into(),
        }
    }
}

impl SubtitleFinder for FallbackSubtitles {
    fn find(
        &self,
        target: &StreamTarget,
        wait: Duration,
    ) -> Result<Vec<FoundSubtitle>, StreamError> {
        find_subtitles(&self.manifest_url, target, wait)
    }
}

/// Pide a un manifiesto los subtítulos de `target`, sin pasar de `wait` en total.
fn find_subtitles(
    manifest_url: &str,
    target: &StreamTarget,
    wait: Duration,
) -> Result<Vec<FoundSubtitle>, StreamError> {
    let url = resource_url(manifest_url, "subtitles", target)
        .map_err(|why| StreamError::InvalidResponse(why.into()))?;
    let request = Request::get(url.as_str())
        .body(())
        .map_err(|_| StreamError::InvalidResponse("dirección no válida".into()))?;
    let body = get_with_retries(&request, wait).map_err(stream_error)?;
    let body: SubtitlesBody = serde_json::from_slice(&body)
        .map_err(|_| StreamError::InvalidResponse("no es una respuesta de subtítulos".into()))?;
    Ok(body
        .subtitles
        .into_iter()
        .filter_map(|raw| {
            // El protocolo no define dónde va el nombre del archivo; estos son los dos que se usan.
            let name = |key| raw.get(key).and_then(|name| name.as_str());
            let file_name = name("subtitleFileName").or_else(|| name("title"));
            Some(FoundSubtitle {
                file_name: file_name.unwrap_or_default().to_owned(),
                subtitle: parse_subtitle(raw)?,
            })
        })
        .collect())
}

/// Respuesta al recurso `subtitles`.
#[derive(Deserialize)]
struct SubtitlesBody {
    /// Los elementos se leen uno a uno, para que uno mal formado no descarte a los demás.
    subtitles: Vec<serde_json::Value>,
}

/// `None` si está mal formado o no es http(s): mpv abre también `file://` o `edl://`.
fn parse_subtitle(raw: serde_json::Value) -> Option<Subtitle> {
    let raw: RawSubtitle = serde_json::from_value(raw).ok()?;
    is_http(&raw.url).then(|| Subtitle {
        url: raw.url,
        lang: raw.lang.unwrap_or_default().trim().to_owned(),
    })
}

/// Traduce un fallo al pedir streams o subtítulos.
fn stream_error(error: EnvError) -> StreamError {
    match error {
        EnvError::Fetch(reason) if reason == TIMED_OUT => StreamError::TimedOut,
        other => StreamError::Unavailable(other.message()),
    }
}

/// Texto de un archivo de subtítulos: UTF-8 (sin marca BOM) o, si no lo es, Latin-1, que es
/// como llegan muchos `.srt` en español. Sin NUL, porque mpv recibe el texto como cadena C.
// shortcut: solo UTF-8 y Latin-1; otras codificaciones salen con caracteres cambiados. Detectar
// la codificación cuando haya un caso real.
fn decode_subtitle(bytes: &[u8]) -> Result<String, StreamError> {
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let text = match std::str::from_utf8(bytes) {
        Ok(text) => text.to_owned(),
        Err(_) => bytes.iter().map(|&b| char::from(b)).collect(),
    };
    let text = text.replace('\0', "");
    if text.trim().is_empty() {
        return Err(StreamError::InvalidResponse(
            "el archivo de subtítulos está vacío".into(),
        ));
    }
    Ok(text)
}

/// Con el recurso `stream`, `…/manifest.json` pasa a `…/stream/movie/<id>.json` o, para un episodio, a
/// `…/stream/series/<id>:<temporada>:<episodio>.json` (AD-32), conservando lo que haya antes
/// del manifiesto en la ruta (algunos addons llevan ahí su configuración).
fn resource_url(
    manifest_url: &str,
    resource: &str,
    target: &StreamTarget,
) -> Result<Url, &'static str> {
    let (kind, id) = match target {
        StreamTarget::Movie { imdb_id } => ("movie", imdb_id.clone()),
        StreamTarget::Episode {
            imdb_id,
            season,
            episode,
        } => ("series", format!("{imdb_id}:{season}:{episode}")),
    };
    let mut url =
        parse_manifest_url(manifest_url).map_err(|_| "la dirección del addon no es válida")?;
    url.path_segments_mut()
        .map_err(|_| "la dirección del addon no es válida")?
        .pop()
        .extend([resource, kind, &format!("{id}.json")]);
    Ok(url)
}

/// Respuesta al recurso `stream`.
#[derive(Deserialize)]
struct StreamsBody {
    /// Los elementos se leen uno a uno, para que uno mal formado no descarte a los demás.
    streams: Option<Vec<serde_json::Value>>,
}

/// Forma mínima de un stream del protocolo: una `url` http(s) o un torrent (`infoHash`, con
/// `fileIdx` y `sources` opcionales, AD-34). Los demás (YouTube, enlaces externos) no se ofrecen.
#[derive(Deserialize)]
struct RawStream {
    /// Dirección directa, si no es un torrent.
    url: Option<String>,
    /// Hash del torrent, si lo es.
    #[serde(rename = "infoHash")]
    info_hash: Option<String>,
    /// Archivo del torrent que hay que reproducir.
    #[serde(rename = "fileIdx")]
    file_idx: Option<u32>,
    /// `tracker:<dirección>` o `dht:<hash>`; un elemento mal formado se descarta solo.
    #[serde(default)]
    sources: Vec<serde_json::Value>,
    /// Nombre que le da el addon.
    name: Option<String>,
    /// Descripción libre, que algunos addons mandan como `title`.
    #[serde(alias = "title")]
    description: Option<String>,
    /// Indicaciones para el reproductor: tamaño, nombre del archivo y grupo de episodios.
    #[serde(rename = "behaviorHints")]
    behavior_hints: Option<serde_json::Value>,
    /// Subtítulos del propio stream (AD-28). Un elemento mal formado se descarta solo.
    #[serde(default)]
    subtitles: Vec<serde_json::Value>,
}

/// Lo que se lee de `behaviorHints` sobre el archivo.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawVideoHints {
    /// Tamaño del vídeo en bytes.
    video_size: Option<u64>,
}

/// Subtítulo de un stream: `{"id": …, "url": …, "lang": "spa"}`.
#[derive(Deserialize)]
struct RawSubtitle {
    /// Dirección del archivo.
    url: String,
    /// Idioma que declara, si lo declara.
    lang: Option<String>,
}

/// Si la dirección o el nombre que declara el addon (`behaviorHints.filename`) son de un
/// archivo que no es multimedia (HU-40). En un torrent decide el motor, que ve sus archivos.
fn is_non_media_url(raw: &RawStream) -> bool {
    let named = raw
        .behavior_hints
        .as_ref()
        .and_then(|hints| hints.get("filename")?.as_str())
        .is_some_and(|name| is_known_non_media(name.trim()));
    let path = raw
        .url
        .as_deref()
        .and_then(|url| Url::parse(url).ok())
        .is_some_and(|url| is_known_non_media(url.path()));
    named || path
}

/// Si la dirección es `http` o `https`.
fn is_http(url: &str) -> bool {
    Url::parse(url).is_ok_and(|u| matches!(u.scheme(), "http" | "https"))
}

/// Hash de torrent v1 en hexadecimal (40 caracteres), que se pasa a minúscula.
fn info_hash(hash: &str) -> Option<String> {
    let hash = hash.trim();
    (hash.len() == 40 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
        .then(|| hash.to_ascii_lowercase())
}

/// De dónde se lee el stream: la `url` si es http(s); si no trae `url`, el torrent.
fn source(raw: &RawStream) -> Option<StreamSource> {
    if let Some(url) = &raw.url {
        // La dirección llega de un tercero y mpv abre también `file://` o `edl://`.
        return (is_http(url) && !is_non_media_url(raw)).then(|| StreamSource::Url(url.clone()));
    }
    let info_hash = info_hash(raw.info_hash.as_deref()?)?;
    let trackers = raw
        .sources
        .iter()
        .filter_map(|v| v.as_str()?.strip_prefix("tracker:"))
        .filter(|t| Url::parse(t).is_ok_and(|u| matches!(u.scheme(), "udp" | "http" | "https")))
        .take(MAX_TRACKERS)
        .map(str::to_owned)
        .collect();
    Some(StreamSource::Torrent(TorrentFile {
        info_hash,
        file_index: raw.file_idx,
        trackers,
    }))
}

/// Lee una respuesta de streams y descarta los que no se pueden reproducir. `addon` es el nombre
/// con que se marcan.
fn parse_streams(body: &[u8], addon: &str) -> Result<Vec<Stream>, StreamError> {
    let body: StreamsBody = serde_json::from_slice(body)
        .map_err(|_| StreamError::InvalidResponse("no es una respuesta de streams".into()))?;
    Ok(body
        .streams
        .unwrap_or_default()
        .into_iter()
        .filter_map(|value| serde_json::from_value::<RawStream>(value).ok())
        .filter_map(|raw| source(&raw).map(|source| (raw, source)))
        .map(|(raw, source)| Stream {
            addon: addon.to_owned(),
            name: raw.name.unwrap_or_default().trim().to_owned(),
            description: raw.description.unwrap_or_default().trim().to_owned(),
            binge_group: raw
                .behavior_hints
                .as_ref()
                .and_then(|hints| hints.get("bingeGroup")?.as_str())
                .filter(|group| !group.is_empty())
                .map(str::to_owned),
            size_bytes: raw
                .behavior_hints
                .and_then(|hints| serde_json::from_value::<RawVideoHints>(hints).ok())
                .and_then(|hints| hints.video_size)
                .filter(|size| *size > 0),
            source,
            subtitles: raw
                .subtitles
                .into_iter()
                .filter_map(parse_subtitle)
                .take(MAX_SUBTITLES)
                .collect(),
        })
        .collect())
}

/// `Env` mínimo: solo `fetch` hace trabajo real, que es lo único que usa el transporte.
struct HttpEnv;

/// Cliente HTTP que comparten todas las peticiones.
fn client() -> Result<&'static Client, EnvError> {
    static CLIENT: OnceLock<Result<Client, String>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            Client::builder()
                .build()
                .map_err(|e| e.without_url().to_string())
        })
        .as_ref()
        .map_err(|e| EnvError::Fetch(e.clone()))
}

/// Un intento. El `bool` del error indica si vale la pena reintentar.
fn attempt(request: &Request<()>, timeout: Duration) -> Result<Vec<u8>, (EnvError, bool)> {
    let client = client().map_err(|e| (e, false))?;
    let response = send(client.get(request.uri().to_string()).timeout(timeout))?;
    read_body(response)
}

/// Pide el principio de un vídeo y lee solo su primer trozo (HU-122).
fn first_bytes(url: &str, timeout: Duration) -> Result<(), (EnvError, bool)> {
    let client = client().map_err(|e| (e, false))?;
    let request = client
        .get(url)
        .header(RANGE, "bytes=0-65535")
        // La del reproductor: hay servidores que rechazan una petición sin ella.
        .header(USER_AGENT, "libmpv")
        .timeout(timeout);
    let mut response = send(request)?;
    let kind = response.headers().get(CONTENT_TYPE);
    if kind.is_some_and(|kind| kind.as_bytes().starts_with(b"text/html")) {
        let reason = "respondió una página web en lugar de un vídeo";
        return Err((EnvError::Other(reason.into()), false));
    }
    match response.read(&mut [0; 1024]) {
        Ok(1..) => Ok(()),
        Ok(0) => Err((EnvError::Other("la respuesta está vacía".into()), false)),
        Err(_) => Err((
            EnvError::Fetch("se interrumpió la lectura de la respuesta".into()),
            true,
        )),
    }
}

/// Envía `request` y exige una respuesta correcta.
fn send(request: RequestBuilder) -> Result<Response, (EnvError, bool)> {
    let response = request.send().map_err(|e| {
        let reason = if e.is_timeout() {
            TIMED_OUT.to_owned()
        } else {
            e.without_url().to_string()
        };
        (EnvError::Fetch(reason), true)
    })?;
    let status = response.status();
    if !status.is_success() {
        let reason = format!("estado HTTP {}", status.as_u16());
        return if status.is_server_error() || status.as_u16() == 429 {
            Err((EnvError::Fetch(reason), true))
        } else {
            Err((EnvError::Other(reason), false))
        };
    }
    Ok(response)
}

/// El cuerpo de una respuesta, con su límite de tamaño.
fn read_body(response: Response) -> Result<Vec<u8>, (EnvError, bool)> {
    let too_big = || {
        (
            EnvError::Other("la respuesta supera el límite de tamaño".into()),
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
                EnvError::Fetch("se interrumpió la lectura de la respuesta".into()),
                true,
            )
        })?;
    if body.len() as u64 > MAX_BODY {
        return Err(too_big());
    }
    Ok(body)
}

/// GET con límite de tamaño y reintentos con backoff, dentro de `budget` en total.
fn get_with_retries(request: &Request<()>, budget: Duration) -> Result<Vec<u8>, EnvError> {
    retry_within(budget, Instant::now, std::thread::sleep, |remaining| {
        attempt(request, remaining)
    })
}

/// Los reintentos, con el reloj aparte para probar el presupuesto sin esperar.
fn retry_within<T>(
    budget: Duration,
    now: impl Fn() -> Instant,
    sleep: impl Fn(Duration),
    mut attempt: impl FnMut(Duration) -> Result<T, (EnvError, bool)>,
) -> Result<T, EnvError> {
    let deadline = now() + budget;
    let mut backoff = FIRST_BACKOFF;
    for n in 1.. {
        let remaining = deadline.saturating_duration_since(now());
        if remaining.is_zero() {
            break;
        }
        match attempt(remaining) {
            // Solo se espera si después del backoff aún queda presupuesto.
            Err((reason, true))
                if n < ATTEMPTS && deadline.saturating_duration_since(now()) > backoff =>
            {
                tracing::warn!(attempt = n, %reason, "fallo transitorio en un addon; se reintenta");
                sleep(backoff);
                backoff *= 2;
            }
            result => return result.map_err(|(error, _)| error),
        }
    }
    Err(EnvError::Fetch(TIMED_OUT.into()))
}

impl Env for HttpEnv {
    fn fetch<
        IN: Serialize + ConditionalSend + 'static,
        OUT: DeserializeOwned + ConditionalSend + 'static,
    >(
        request: Request<IN>,
    ) -> TryEnvFuture<OUT> {
        // El transporte de addons solo hace GET sin cuerpo.
        let (parts, _) = request.into_parts();
        let request = Request::from_parts(parts, ());
        let result = get_with_retries(&request, BUDGET).and_then(|body| {
            serde_json::from_slice(&body).map_err(|e| EnvError::Serde(e.to_string()))
        });
        future::ready(result).boxed_env()
    }

    // shortcut: sin `Ctx` nada usa el almacenamiento de stremio-core; si HU-03 o
    // siguientes lo necesitan, se implementa sobre `infra-store`.
    fn get_storage<T: DeserializeOwned + ConditionalSend + 'static>(
        _key: &str,
    ) -> TryEnvFuture<Option<T>> {
        future::err(EnvError::StorageUnavailable).boxed_env()
    }

    fn set_storage<T: Serialize>(_key: &str, _value: Option<&T>) -> TryEnvFuture<()> {
        future::err(EnvError::StorageUnavailable).boxed_env()
    }

    fn exec_concurrent<F: Future<Output = ()> + ConditionalSend + 'static>(future: F) {
        futures::executor::block_on(future);
    }

    fn exec_sequential<F: Future<Output = ()> + ConditionalSend + 'static>(future: F) {
        futures::executor::block_on(future);
    }

    fn now() -> chrono::DateTime<chrono::Utc> {
        chrono::Utc::now()
    }

    // Sin analítica: la aplicación no envía datos de uso a nadie.
    fn flush_analytics() -> EnvFuture<'static, ()> {
        future::ready(()).boxed_env()
    }

    fn client_info() -> ClientInfo {
        ClientInfo {
            platform: std::env::consts::OS.into(),
            ..ClientInfo::default()
        }
    }

    fn analytics_context(
        _ctx: &Ctx,
        _streaming_server: &StreamingServer,
        _path: &str,
    ) -> serde_json::Value {
        serde_json::Value::Null
    }

    // Los mensajes de stremio-core pueden incluir direcciones de addons: no se registran.
    #[cfg(debug_assertions)]
    fn log(_message: String) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_url_must_be_http_and_end_in_manifest_json() {
        assert!(parse_manifest_url(" http://127.0.0.1:1/a/manifest.json ").is_ok());
        assert!(parse_manifest_url("https://127.0.0.1/manifest.json").is_ok());
        for bad in [
            "",
            "no es una dirección",
            "ftp://127.0.0.1/manifest.json",
            "http://127.0.0.1/",
            "http://127.0.0.1/stremio/v1",
            "file:///C:/manifest.json",
        ] {
            assert!(
                matches!(parse_manifest_url(bad), Err(AddonError::InvalidAddress(_))),
                "{bad}"
            );
        }
    }

    fn movie(id: &str) -> StreamTarget {
        StreamTarget::Movie { imdb_id: id.into() }
    }

    #[test]
    fn stream_url_keeps_the_path_before_the_manifest() {
        let url = resource_url(
            "http://127.0.0.1:1/secreto/manifest.json",
            "stream",
            &movie("tt0111161"),
        )
        .unwrap();
        assert_eq!(
            url.as_str(),
            "http://127.0.0.1:1/secreto/stream/movie/tt0111161.json"
        );
        let url =
            resource_url("http://127.0.0.1:1/manifest.json", "stream", &movie("tt1")).unwrap();
        assert_eq!(url.path(), "/stream/movie/tt1.json");
    }

    #[test]
    fn an_episode_uses_the_series_type_and_the_protocol_episode_id() {
        let episode = StreamTarget::Episode {
            imdb_id: "tt0903747".into(),
            season: 1,
            episode: 2,
        };
        let url = resource_url("http://127.0.0.1:1/cfg/manifest.json", "stream", &episode).unwrap();
        assert_eq!(url.path(), "/cfg/stream/series/tt0903747:1:2.json");
    }

    #[test]
    fn stream_url_cannot_be_redirected_by_the_id() {
        let url = resource_url(
            "http://127.0.0.1:1/manifest.json",
            "stream",
            &movie("../../x?y#z"),
        )
        .unwrap();
        assert_eq!(url.host_str(), Some("127.0.0.1"));
        assert!(url.query().is_none() && url.fragment().is_none(), "{url}");
        assert!(url.path().starts_with("/stream/movie/"), "{url}");
        assert_eq!(url.path_segments().map(Iterator::count), Some(3));
    }

    fn url_of(stream: &Stream) -> &str {
        match &stream.source {
            StreamSource::Url(url) => url,
            StreamSource::Torrent(_) => "torrent",
        }
    }

    #[test]
    fn only_http_streams_with_a_url_are_kept() {
        let body = serde_json::json!({"streams": [
            {"url": "http://127.0.0.1:1/a.m3u8", "name": " HLS ", "title": "Calidad alta", "behaviorHints": {"videoSize": 123456}},
            {"url": "https://127.0.0.1:1/b.mp4", "description": "otra", "behaviorHints": {"videoSize": "mal declarado", "bingeGroup": "x|1080p"}},
            {"url": "file:///C:/secreto.mkv"},
            {"url": "edl://x"},
            {"ytId": "xyz"},
            {"url": 5},
            "no es un objeto"
        ]});
        let streams = parse_streams(body.to_string().as_bytes(), "Prueba").unwrap();
        let urls: Vec<_> = streams.iter().map(url_of).collect();
        assert_eq!(
            urls,
            ["http://127.0.0.1:1/a.m3u8", "https://127.0.0.1:1/b.mp4"]
        );
        assert_eq!(streams[0].name, "HLS");
        assert_eq!(streams[0].description, "Calidad alta");
        assert_eq!(streams[0].size_bytes, Some(123456));
        assert_eq!(streams[1].size_bytes, None);
        assert_eq!(streams[0].binge_group, None);
        assert_eq!(streams[1].binge_group.as_deref(), Some("x|1080p"));
        assert_eq!(streams[1].addon, "Prueba");
    }

    #[test]
    fn urls_of_programs_and_archives_are_discarded() {
        let named = |name| serde_json::json!({"filename": name});
        let body = serde_json::json!({"streams": [
            {"url": "http://127.0.0.1:1/setup.exe"},
            {"url": "http://127.0.0.1:1/Video.mkv.EXE?x=a.mkv"},
            {"url": "http://127.0.0.1:1/datos.bin"},
            {"url": "http://127.0.0.1:1/play/1", "behaviorHints": named("video.zip")},
            {"url": "http://127.0.0.1:1/play/2", "behaviorHints": named("video.mkv")},
            {"url": "http://127.0.0.1:1/play/3?name=a.exe"},
            {"url": "http://127.0.0.1:1/Video.2024"}
        ]});
        let streams = parse_streams(body.to_string().as_bytes(), "A").unwrap();
        let urls: Vec<_> = streams.iter().map(url_of).collect();
        assert_eq!(
            urls,
            [
                "http://127.0.0.1:1/play/2",
                "http://127.0.0.1:1/play/3?name=a.exe",
                "http://127.0.0.1:1/Video.2024"
            ]
        );
    }

    #[test]
    fn torrent_streams_keep_hash_file_and_valid_trackers() {
        let hash = "A".repeat(40);
        let body = serde_json::json!({"streams": [
            {"infoHash": hash, "fileIdx": 2, "name": "T", "sources": [
                "tracker:udp://tracker.example:1337/announce",
                "tracker:file:///C:/x",
                "dht:aaaa",
                5
            ]},
            {"infoHash": "corto"},
            {"infoHash": "g".repeat(40)},
            {"url": "file:///C:/x.mkv", "infoHash": "b".repeat(40)}
        ]});
        let streams = parse_streams(body.to_string().as_bytes(), "A").unwrap();
        assert_eq!(streams.len(), 1);
        assert_eq!(
            streams[0].source,
            StreamSource::Torrent(TorrentFile {
                info_hash: "a".repeat(40),
                file_index: Some(2),
                trackers: vec!["udp://tracker.example:1337/announce".into()],
            })
        );
    }

    #[test]
    fn subtitles_of_a_stream_keep_only_http_ones_and_a_limited_number() {
        let many: Vec<_> = (0..MAX_SUBTITLES + 5)
            .map(|i| serde_json::json!({"url": format!("http://127.0.0.1:1/{i}.srt")}))
            .collect();
        let body = serde_json::json!({"streams": [
            {"url": "http://127.0.0.1:1/a.mp4", "subtitles": [
                {"id": "1", "url": "http://127.0.0.1:1/es.srt", "lang": " spa "},
                {"url": "https://127.0.0.1:1/en.srt"},
                {"url": "file:///C:/secreto.srt", "lang": "eng"},
                {"lang": "fra"},
                "no es un objeto"
            ]},
            {"url": "http://127.0.0.1:1/b.mp4"},
            {"url": "http://127.0.0.1:1/c.mp4", "subtitles": many},
            {"url": "http://127.0.0.1:1/d.mp4", "subtitles": "no es una lista"}
        ]});
        let streams = parse_streams(body.to_string().as_bytes(), "A").unwrap();
        let langs: Vec<_> = streams[0]
            .subtitles
            .iter()
            .map(|s| (&*s.url, &*s.lang))
            .collect();
        assert_eq!(
            langs,
            [
                ("http://127.0.0.1:1/es.srt", "spa"),
                ("https://127.0.0.1:1/en.srt", "")
            ]
        );
        assert!(streams[1].subtitles.is_empty());
        assert_eq!(streams[2].subtitles.len(), MAX_SUBTITLES);
    }

    #[test]
    fn attempts_and_backoffs_never_exceed_the_budget() {
        use std::cell::Cell;
        // Cada intento dura `cost`, o lo que quede si es más.
        let run = |cost: Duration| {
            let start = Instant::now();
            let clock = Cell::new(start);
            let mut waits = Vec::new();
            let result: Result<(), _> = retry_within(
                BUDGET,
                || clock.get(),
                |pause| clock.set(clock.get() + pause),
                |remaining| {
                    waits.push(remaining);
                    clock.set(clock.get() + cost.min(remaining));
                    Err((EnvError::Fetch(TIMED_OUT.into()), true))
                },
            );
            assert!(result.is_err());
            (waits, clock.get() - start)
        };
        // Un addon mudo agota el presupuesto en el primer intento (RNF-04.1).
        assert_eq!(run(Duration::from_secs(30)), (vec![BUDGET], BUDGET));
        // Con fallos rápidos hay tres intentos y cada uno solo recibe lo que queda.
        let (waits, total) = run(Duration::from_secs(4));
        assert_eq!(waits.len(), 3);
        assert_eq!(waits[1], BUDGET - Duration::from_secs(4) - FIRST_BACKOFF);
        assert!(total <= BUDGET, "{total:?}");
    }

    #[test]
    fn subtitle_text_is_utf8_or_latin1_without_bom_or_nul() {
        assert_eq!(decode_subtitle("\u{feff}ñ".as_bytes()).unwrap(), "ñ");
        assert_eq!(decode_subtitle(b"a\xF1o\0").unwrap(), "año");
        assert!(decode_subtitle(b" \n").is_err());
        assert!(decode_subtitle(b"").is_err());
    }

    #[test]
    fn a_response_without_streams_is_empty_and_junk_is_invalid() {
        assert!(parse_streams(b"{}", "A").unwrap().is_empty());
        assert!(
            parse_streams(br#"{"streams": null}"#, "A")
                .unwrap()
                .is_empty()
        );
        assert!(parse_streams(b"<html>", "A").is_err());
    }

    #[test]
    fn invalid_address_does_not_touch_the_network() {
        assert!(matches!(
            StremioAddons.fetch("http://127.0.0.1:1/"),
            Err(AddonError::InvalidAddress(_))
        ));
    }

    proptest::proptest! {
        /// Cualquier texto: nunca falla de forma inesperada, y lo aceptado siempre es
        /// http(s) con ruta terminada en /manifest.json.
        #[test]
        fn accepted_addresses_keep_the_manifest_shape(input in ".{0,80}") {
            if let Ok(url) = parse_manifest_url(&input) {
                proptest::prop_assert!(matches!(url.scheme(), "http" | "https"));
                proptest::prop_assert!(url.path().ends_with("/manifest.json"));
            }
        }

        #[test]
        fn any_loopback_manifest_path_is_accepted(segment in "[a-z0-9-]{1,20}") {
            let input = format!("http://127.0.0.1:8765/{segment}/manifest.json");
            proptest::prop_assert!(parse_manifest_url(&input).is_ok());
        }

        /// Cualquier texto: o no es un hash, o sale con 40 dígitos hexadecimales en minúscula.
        #[test]
        fn info_hashes_are_normalized_or_rejected(input in ".{0,50}") {
            if let Some(hash) = info_hash(&input) {
                proptest::prop_assert_eq!(hash.len(), 40);
                proptest::prop_assert!(hash.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
            }
        }
    }
}
