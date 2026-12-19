//! Adaptador del protocolo de addons sobre `stremio-core` (AD-12, AD-22).
//!
//! Solo usa `AddonHTTPTransport` con un `Env` propio: nada de `Ctx` ni de `Profile`,
//! cuyo perfil por defecto ya trae los addons oficiales de Stremio (CA-02.1).
//! Las direcciones de addons pueden llevar credenciales, así que nunca se registran
//! ni aparecen en los errores (`without_url()`).

use application::{AddonError, AddonSource};
use domain::Addon;
use futures::future;
use http::Request;
use reqwest::blocking::Client;
use serde::Serialize;
use serde::de::DeserializeOwned;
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

/// Espera máxima total a un addon, reintentos incluidos (RNF-04.1, conexión estable).
const BUDGET: Duration = Duration::from_secs(10);
const MAX_BODY: u64 = 1024 * 1024;
const ATTEMPTS: u32 = 3;
const FIRST_BACKOFF: Duration = Duration::from_millis(250);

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
        })
    }
}

/// Acepta solo `http(s)://…/manifest.json`, la forma que `stremio-core` necesita
/// después para pedir recursos al addon.
fn parse_manifest_url(input: &str) -> Result<Url, AddonError> {
    let invalid = |why: &str| AddonError::NotAnAddon(why.into());
    let url = Url::parse(input.trim()).map_err(|_| invalid("la dirección no es válida"))?;
    if !matches!(url.scheme(), "http" | "https") {
        return Err(invalid("la dirección debe empezar por http:// o https://"));
    }
    if !url.path().ends_with("/manifest.json") {
        return Err(invalid("la dirección debe terminar en /manifest.json"));
    }
    Ok(url)
}

fn env_error(error: EnvError) -> AddonError {
    match error {
        EnvError::Fetch(reason) => AddonError::Unavailable(reason),
        EnvError::Serde(_) => {
            AddonError::NotAnAddon("la respuesta no es un manifiesto válido".into())
        }
        other => AddonError::NotAnAddon(other.message()),
    }
}

/// `Env` mínimo: solo `fetch` hace trabajo real, que es lo único que usa el transporte.
struct HttpEnv;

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
    let response = client()
        .map_err(|e| (e, false))?
        .get(request.uri().to_string())
        .timeout(timeout)
        .send()
        .map_err(|e| (EnvError::Fetch(e.without_url().to_string()), true))?;
    let status = response.status();
    if !status.is_success() {
        let reason = format!("estado HTTP {}", status.as_u16());
        return if status.is_server_error() || status.as_u16() == 429 {
            Err((EnvError::Fetch(reason), true))
        } else {
            Err((EnvError::Other(reason), false))
        };
    }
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

/// GET con límite de tamaño y reintentos con backoff, dentro de `BUDGET` en total.
fn get_with_retries(request: &Request<()>) -> Result<Vec<u8>, EnvError> {
    let deadline = Instant::now() + BUDGET;
    let mut backoff = FIRST_BACKOFF;
    for n in 1.. {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        match attempt(request, remaining) {
            // Solo se espera si después del backoff aún queda presupuesto.
            Err((reason, true))
                if n < ATTEMPTS && deadline.saturating_duration_since(Instant::now()) > backoff =>
            {
                tracing::warn!(attempt = n, %reason, "fallo transitorio en un addon; se reintenta");
                std::thread::sleep(backoff);
                backoff *= 2;
            }
            result => return result.map_err(|(error, _)| error),
        }
    }
    Err(EnvError::Fetch("el addon no respondió a tiempo".into()))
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
        let result = get_with_retries(&request).and_then(|body| {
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
                matches!(parse_manifest_url(bad), Err(AddonError::NotAnAddon(_))),
                "{bad}"
            );
        }
    }

    #[test]
    fn invalid_address_does_not_touch_the_network() {
        assert!(matches!(
            StremioAddons.fetch("http://127.0.0.1:1/"),
            Err(AddonError::NotAnAddon(_))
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
    }
}
