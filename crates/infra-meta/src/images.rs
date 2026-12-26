//! Descarga de imágenes, solo de servidores conocidos, y medida de la velocidad.

use super::{TmdbClient, details::is_imdb_id};
use application::{LinkProbe, MetadataError, SAMPLE_BYTES, SpeedSample};
use reqwest::{blocking::Client, header::RANGE};
use std::io::Read;
use std::time::{Duration, Instant};

/// Tamaños de las imágenes de una ficha: foto de fondo, retrato del reparto y miniatura de
/// episodio.
pub(super) const BACKDROP_SIZE: &str = "w1280";
/// Tamaño de las fotos del reparto.
pub(super) const PORTRAIT_SIZE: &str = "w185";
/// Tamaño de las miniaturas de episodio.
pub(super) const STILL_SIZE: &str = "w300";

/// IMDb de una portada que no trae la dirección de TMDB: la de un catálogo de addon (`imdb:tt…`) o
/// una guardada con la dirección del proveedor anterior (AD-168).
fn imdb_poster(poster: &str) -> Option<&str> {
    let id = match poster.strip_prefix("imdb:") {
        Some(id) => id,
        None => {
            let (_, path) = poster.split_once(".metahub.space/poster/")?;
            path.split('/').nth(1)?
        }
    };
    is_imdb_id(id).then_some(id)
}

impl TmdbClient {
    /// Dirección de una imagen de TMDB en el tamaño `size`; `None` si `path` no tiene la forma
    /// esperada.
    pub(super) fn sized_image_url(&self, path: Option<String>, size: &str) -> Option<String> {
        path.filter(|path| is_image_path(path))
            .map(|path| format!("{}/{size}{path}", self.image_root))
    }

    /// Descarga una imagen. Rechaza las que no son de un servidor conocido y nunca envía la clave.
    pub(super) fn poster_bytes(&self, poster: &str) -> Result<Vec<u8>, MetadataError> {
        if let Some(imdb) = imdb_poster(poster) {
            let path = self.poster_path(imdb)?;
            let url = format!("{}{path}", self.image_base);
            return crate::http::get_image(|| self.http.get(&url));
        }
        // Solo se descargan imágenes del servidor de TMDB, y sin enviarle la clave.
        // Los pósters usan `image_base`; las imágenes de la ficha, sus tamaños (AD-70).
        let sizes = [BACKDROP_SIZE, PORTRAIT_SIZE, STILL_SIZE]
            .map(|size| format!("{}/{size}", self.image_root));
        let path = std::iter::once(&self.image_base)
            .chain(&sizes)
            .find_map(|base| poster.strip_prefix(base.as_str()))
            .filter(|p| is_image_path(p))
            .ok_or_else(|| {
                MetadataError::InvalidResponse("dirección de póster no reconocida".into())
            })?;
        let url = format!("{}{path}", &poster[..poster.len() - path.len()]);
        crate::http::get_image(|| self.http.get(&url))
    }
}

/// Descargas de una medición: la primera se queda en el arranque lento de TCP (con 1 MiB, una
/// décima parte de la velocidad real) y las siguientes reutilizan la conexión ya abierta.
const SAMPLE_ROUNDS: u32 = 3;
/// Pasado este tiempo no se repite: en una conexión lenta la primera descarga ya la mide.
const SAMPLE_BUDGET: Duration = Duration::from_secs(1);

impl LinkProbe for TmdbClient {
    /// Lee hasta `SAMPLE_BYTES` del póster en tamaño `original`, varias veces, y devuelve la
    /// descarga más rápida. Cada una se mide desde que llegan las cabeceras. Un fallo no se
    /// reintenta; si ya había una medida, vale esa.
    fn sample(&self, poster: &str) -> Result<SpeedSample, MetadataError> {
        let path = poster
            .strip_prefix(&self.image_base)
            .filter(|p| is_image_path(p))
            .ok_or_else(|| {
                MetadataError::InvalidResponse("dirección de póster no reconocida".into())
            })?;
        fastest_sample(&self.http, &format!("{}/original{path}", self.image_root))
    }
}

/// La muestra más rápida de varias descargas de `url`, con un tope de tiempo (AD-25).
pub(super) fn fastest_sample(http: &Client, url: &str) -> Result<SpeedSample, MetadataError> {
    let started = Instant::now();
    let mut best = download_sample(http, url)?;
    for _ in 1..SAMPLE_ROUNDS {
        if started.elapsed() > SAMPLE_BUDGET {
            break;
        }
        let Ok(sample) = download_sample(http, url) else {
            break;
        };
        if sample.mbps() > best.mbps() {
            best = sample;
        }
    }
    Ok(best)
}

/// Se pide solo el primer `SAMPLE_BYTES`: leída entera, la respuesta deja la conexión
/// abierta para la siguiente. Si la lectura se corta, se devuelve lo leído hasta ahí (una
/// caída es parte de la medida).
fn download_sample(http: &Client, url: &str) -> Result<SpeedSample, MetadataError> {
    let response = http
        .get(url)
        .header(RANGE, format!("bytes=0-{}", SAMPLE_BYTES - 1))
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

/// Ruta de imagen de TMDB, como `/abc123.jpg`.
pub(super) fn is_image_path(path: &str) -> bool {
    path.strip_prefix('/').is_some_and(|rest| {
        !matches!(rest, "" | "." | "..")
            && rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn poster_paths_are_validated() {
        assert!(is_image_path("/abc_1-2.jpg"));
        assert!(!is_image_path("abc.jpg"));
        assert!(!is_image_path("/"));
        assert!(!is_image_path("/."));
        assert!(!is_image_path("/.."));
        assert!(!is_image_path("/../x.jpg/"));
        assert!(!is_image_path("/a?b=c"));
    }

    #[test]
    fn covers_without_a_tmdb_address_are_known_by_their_imdb_id() {
        for poster in [
            "imdb:tt0133093",
            "https://images.metahub.space/poster/small/tt0133093/img",
            "https://live.metahub.space/poster/medium/tt0133093/img",
        ] {
            assert_eq!(imdb_poster(poster), Some("tt0133093"), "{poster}");
        }
        for poster in [
            "imdb:tt1/../x",
            "imdb:",
            "https://images.metahub.space/poster/small",
            "https://image.tmdb.org/t/p/w342/a.jpg",
        ] {
            assert_eq!(imdb_poster(poster), None, "{poster}");
        }
    }

    proptest! {
        #[test]
        fn poster_path_never_panics(s in ".*") {
            let _ = is_image_path(&s);
        }
    }
}
