//! Peticiones con reintentos, límite de tamaño y errores del puerto.

use super::{Auth, TmdbClient};
use application::MetadataError;
use reqwest::blocking::RequestBuilder;
use reqwest::{StatusCode, Url, header::RETRY_AFTER};
use serde::de::DeserializeOwned;
use std::io::Read;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Idioma de nombres y sinopsis (AD-16).
const LANGUAGE: &str = "es-ES";
const MAX_BODY: u64 = 2 * 1024 * 1024;
const ATTEMPTS: u32 = 3;
const FIRST_BACKOFF: Duration = Duration::from_millis(250);
/// Espera que se guarda si el servicio pide parar sin decir cuánto, y el máximo que se le hace caso.
const DEFAULT_PAUSE: u64 = 60;
const LONGEST_PAUSE: u64 = 60 * 60;

/// Hasta cuándo un servicio ha pedido que no se le pregunte.
#[derive(Default)]
pub(super) struct Pause(Mutex<Option<Instant>>);

impl Pause {
    fn until(&self) -> std::sync::MutexGuard<'_, Option<Instant>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Fallo de una petición. Separa la falta de conexión, que la búsqueda explica aparte.
pub(super) enum RequestError {
    /// No hay conexión. Lleva el motivo.
    Offline(String),
    /// El servicio no tiene lo que se pide (404 o 410). Lleva el estado.
    NotFound(u16),
    /// Cualquier otro fallo.
    Metadata(MetadataError),
}

impl From<RequestError> for MetadataError {
    fn from(error: RequestError) -> Self {
        match error {
            RequestError::Offline(reason) => Self::Offline(reason),
            RequestError::NotFound(status) => Self::Unavailable(format!("estado HTTP {status}")),
            RequestError::Metadata(error) => error,
        }
    }
}

impl TmdbClient {
    /// Pide `path` a la API de TMDB y lee la respuesta como `T`.
    pub(super) fn api_get<T: DeserializeOwned>(
        &self,
        path: &str,
        params: &[(&str, &str)],
    ) -> Result<T, MetadataError> {
        self.api_get_with_connection(path, params)
            .map_err(Into::into)
    }

    /// Como `api_get`, pero distingue la falta de conexión.
    pub(super) fn api_get_with_connection<T: DeserializeOwned>(
        &self,
        path: &str,
        params: &[(&str, &str)],
    ) -> Result<T, RequestError> {
        let mut url = Url::parse(&format!("{}/{path}", self.api_base)).map_err(|_| {
            RequestError::Metadata(MetadataError::Unavailable(
                "dirección de la API inválida".into(),
            ))
        })?;
        url.query_pairs_mut()
            .append_pair("language", LANGUAGE)
            .extend_pairs(params);
        if let Auth::Query(key) = &self.auth {
            url.query_pairs_mut().append_pair("api_key", key);
        }
        let body = get_with_retries(|| match &self.auth {
            Auth::Bearer(token) => self.http.get(url.clone()).bearer_auth(token),
            Auth::Query(_) => self.http.get(url.clone()),
        })?;
        // Serde puede incluir en el error el valor recibido, que viene de un tercero.
        serde_json::from_slice(&body).map_err(|error| {
            RequestError::Metadata(MetadataError::InvalidResponse(format!(
                "JSON inválido en la línea {}, columna {}",
                error.line(),
                error.column()
            )))
        })
    }
}
/// Hace una petición con reintentos y límite de tamaño, y devuelve el cuerpo.
pub(super) fn get_with_retries(
    request: impl Fn() -> RequestBuilder,
) -> Result<Vec<u8>, RequestError> {
    retrying(None, request)
}

/// Como `get_with_retries`, para una imagen: si no existe lo dice aparte, para no dejar su hueco.
pub(super) fn get_image(request: impl Fn() -> RequestBuilder) -> Result<Vec<u8>, MetadataError> {
    get_with_retries(request).map_err(|error| match error {
        RequestError::NotFound(_) => MetadataError::NotFound,
        error => error.into(),
    })
}

/// Como `get_with_retries`, para servicios que piden esperar (AD-83): ante un 429, o un 503
/// con `Retry-After`, no insiste ni vuelve a preguntar hasta que pase el plazo.
pub(super) fn get_politely(
    pause: &Pause,
    request: impl Fn() -> RequestBuilder,
) -> Result<Vec<u8>, RequestError> {
    if pause.until().is_some_and(|until| Instant::now() < until) {
        return Err(RequestError::Metadata(MetadataError::Unavailable(
            "el servicio pidió esperar".into(),
        )));
    }
    retrying(Some(pause), request)
}

fn retrying(
    pause: Option<&Pause>,
    request: impl Fn() -> RequestBuilder,
) -> Result<Vec<u8>, RequestError> {
    let mut attempt = 1;
    let mut backoff = FIRST_BACKOFF;
    loop {
        let started = Instant::now();
        match send(request(), pause) {
            Err((error, true)) if attempt < ATTEMPTS => {
                let ms = started.elapsed().as_millis();
                let error = MetadataError::from(error);
                // Solo el servidor: la dirección completa puede llevar la clave de TMDB.
                let request = request().build().ok();
                let host = request.as_ref().and_then(|r| r.url().host_str());
                tracing::warn!(attempt, host, ms, %error, "fallo transitorio de metadatos; se reintenta");
                std::thread::sleep(backoff);
                attempt += 1;
                backoff *= 2;
            }
            result => return result.map_err(|(error, _)| error),
        }
    }
}

/// Envía una petición y lee el cuerpo con límite de tamaño.
/// El `bool` del error indica si vale la pena reintentar.
fn send(request: RequestBuilder, pause: Option<&Pause>) -> Result<Vec<u8>, (RequestError, bool)> {
    let response = request.send().map_err(|e| {
        let offline = e.is_connect();
        let retry = offline || e.is_timeout() || e.is_request();
        let reason = if e.is_timeout() {
            "se agotó el plazo".to_owned()
        } else {
            e.without_url().to_string()
        };
        let error = if offline {
            RequestError::Offline(reason)
        } else {
            RequestError::Metadata(MetadataError::Unavailable(reason))
        };
        // Solo se reintenta lo recuperable; un error de construcción o redirección no cambia.
        (error, retry)
    })?;
    let status = response.status();
    if status == StatusCode::UNAUTHORIZED {
        return Err((RequestError::Metadata(MetadataError::Unauthorized), false));
    }
    if matches!(status, StatusCode::NOT_FOUND | StatusCode::GONE) {
        return Err((RequestError::NotFound(status.as_u16()), false));
    }
    if !status.is_success() {
        let mut retry = status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS;
        let wait = response
            .headers()
            .get(RETRY_AFTER)
            .and_then(|value| value.to_str().ok()?.trim().parse::<u64>().ok());
        if let Some(pause) = pause
            && (status == StatusCode::TOO_MANY_REQUESTS
                || status == StatusCode::SERVICE_UNAVAILABLE && wait.is_some())
        {
            let wait = wait.unwrap_or(DEFAULT_PAUSE).min(LONGEST_PAUSE);
            *pause.until() = Some(Instant::now() + Duration::from_secs(wait));
            retry = false;
        }
        return Err((
            RequestError::Metadata(MetadataError::Unavailable(format!(
                "estado HTTP {}",
                status.as_u16()
            ))),
            retry,
        ));
    }
    let too_big = || {
        (
            RequestError::Metadata(MetadataError::InvalidResponse(
                "la respuesta supera el límite de tamaño".into(),
            )),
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
                RequestError::Metadata(MetadataError::Unavailable(
                    "se interrumpió la lectura de la respuesta".into(),
                )),
                true,
            )
        })?;
    if body.len() as u64 > MAX_BODY {
        return Err(too_big());
    }
    Ok(body)
}
