use super::{Auth, TmdbClient};
use application::MetadataError;
use reqwest::blocking::RequestBuilder;
use reqwest::{StatusCode, Url};
use serde::de::DeserializeOwned;
use std::io::Read;
use std::time::Duration;

/// Idioma de nombres y sinopsis (AD-16).
const LANGUAGE: &str = "es-ES";
const MAX_BODY: u64 = 2 * 1024 * 1024;
const ATTEMPTS: u32 = 3;
const FIRST_BACKOFF: Duration = Duration::from_millis(250);

pub(super) enum RequestError {
    Offline(String),
    Metadata(MetadataError),
}

impl From<RequestError> for MetadataError {
    fn from(error: RequestError) -> Self {
        match error {
            RequestError::Offline(reason) => Self::Offline(reason),
            RequestError::Metadata(error) => error,
        }
    }
}

impl TmdbClient {
    pub(super) fn api_get<T: DeserializeOwned>(
        &self,
        path: &str,
        params: &[(&str, &str)],
    ) -> Result<T, MetadataError> {
        self.api_get_with_connection(path, params)
            .map_err(Into::into)
    }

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
        let body = self.get_with_retries(|| match &self.auth {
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

    pub(super) fn get_with_retries(
        &self,
        request: impl Fn() -> RequestBuilder,
    ) -> Result<Vec<u8>, RequestError> {
        let mut attempt = 1;
        let mut backoff = FIRST_BACKOFF;
        loop {
            match send(request()) {
                Err((_, true)) if attempt < ATTEMPTS => {
                    tracing::warn!(attempt, "fallo transitorio en TMDB; se reintenta");
                    std::thread::sleep(backoff);
                    attempt += 1;
                    backoff *= 2;
                }
                result => return result.map_err(|(error, _)| error),
            }
        }
    }
}

/// Envía una petición y lee el cuerpo con límite de tamaño.
/// El `bool` del error indica si vale la pena reintentar.
fn send(request: RequestBuilder) -> Result<Vec<u8>, (RequestError, bool)> {
    let response = request.send().map_err(|e| {
        let offline = e.is_connect();
        let retry = offline || e.is_timeout() || e.is_request();
        let reason = e.without_url().to_string();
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
    if !status.is_success() {
        let retry = status.is_server_error() || status == StatusCode::TOO_MANY_REQUESTS;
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
