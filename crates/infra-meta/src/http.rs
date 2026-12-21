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

impl TmdbClient {
    pub(super) fn api_get<T: DeserializeOwned>(
        &self,
        path: &str,
        params: &[(&str, &str)],
    ) -> Result<T, MetadataError> {
        let mut url = Url::parse(&format!("{}/{path}", self.api_base))
            .map_err(|_| MetadataError::Unavailable("dirección de la API inválida".into()))?;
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
            MetadataError::InvalidResponse(format!(
                "JSON inválido en la línea {}, columna {}",
                error.line(),
                error.column()
            ))
        })
    }

    pub(super) fn get_with_retries(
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
