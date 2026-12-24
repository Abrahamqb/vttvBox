//! Descarga de imágenes, solo de servidores conocidos, y medida de la velocidad.

use super::TmdbClient;
use application::{LinkProbe, MetadataError, SAMPLE_BYTES, SpeedSample};
use reqwest::{Url, blocking::Client, header::RANGE, redirect::Policy};
use std::io::Read;
use std::time::{Duration, Instant};

/// Tamaños de las imágenes de una ficha: foto de fondo, retrato del reparto y miniatura de
/// episodio.
pub(super) const BACKDROP_SIZE: &str = "w1280";
/// Tamaño de las fotos del reparto.
pub(super) const PORTRAIT_SIZE: &str = "w185";
/// Tamaño de las miniaturas de episodio.
pub(super) const STILL_SIZE: &str = "w300";

/// Listas cerradas de Cinemeta (AD-81). Las miniaturas de `episodes.metahub.space` no están:
/// redirigen a las imágenes de TMDB.
const API_HOSTS: [&str; 3] = [
    "v3-cinemeta.strem.io",
    "cinemeta-catalogs.strem.io",
    "cinemeta-live.strem.io",
];
const IMAGE_HOSTS: [&str; 2] = ["images.metahub.space", "live.metahub.space"];
/// Wikidata y Commons (AD-83).
const WIKIMEDIA_API_HOSTS: [&str; 2] = ["query-next.wikidata.org", "commons.wikimedia.org"];
const WIKIMEDIA_IMAGE_HOSTS: [&str; 2] = ["thumb.wikimedia.org", "upload.wikimedia.org"];
const MAX_REDIRECTS: usize = 3;

fn listed(url: &Url, hosts: &[&str]) -> bool {
    url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port().is_none()
        && url.host_str().is_some_and(|host| hosts.contains(&host))
}

/// Si es una dirección admitida del servidor de portadas de Cinemeta.
pub(super) fn is_metahub_image(url: &str) -> bool {
    Url::parse(url).is_ok_and(|url| {
        listed(&url, &IMAGE_HOSTS) && url.query().is_none() && url.fragment().is_none()
    })
}

/// Si es una dirección admitida del servidor de fotos de Wikimedia.
pub(super) fn is_wikimedia_image(url: &str) -> bool {
    Url::parse(url).is_ok_and(|url| {
        listed(&url, &WIKIMEDIA_IMAGE_HOSTS) && url.query().is_none() && url.fragment().is_none()
    })
}

/// Un salto solo se sigue si no sale de la lista en la que empezó la petición.
fn follows(chain: &[Url], next: &Url) -> bool {
    chain.len() <= MAX_REDIRECTS
        && [
            &API_HOSTS[..],
            &IMAGE_HOSTS[..],
            &WIKIMEDIA_API_HOSTS[..],
            &WIKIMEDIA_IMAGE_HOSTS[..],
        ]
        .iter()
        .any(|hosts| chain.iter().chain([next]).all(|url| listed(url, hosts)))
}

/// Redirecciones que se siguen: solo las que llevan a servidores conocidos.
pub(super) fn closed_redirects() -> Policy {
    Policy::custom(|attempt| {
        if follows(attempt.previous(), attempt.url()) {
            attempt.follow()
        } else {
            attempt.stop()
        }
    })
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
        // Una portada guardada con Cinemeta sigue viéndose al pasar a TMDB (AD-81).
        if is_metahub_image(poster) {
            return crate::http::get_with_retries(|| self.http.get(poster)).map_err(Into::into);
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
        crate::http::get_with_retries(|| self.http.get(&url)).map_err(Into::into)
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
    fn redirects_stay_inside_the_closed_list_they_started_in() {
        let url = |text: &str| Url::parse(text).unwrap();
        let api = [url("https://v3-cinemeta.strem.io/catalog/movie/top.json")];
        let image = [url("https://images.metahub.space/poster/small/tt1/img")];
        assert!(follows(
            &api,
            &url("https://cinemeta-catalogs.strem.io/top.json")
        ));
        assert!(follows(
            &api,
            &url("https://cinemeta-live.strem.io/meta.json")
        ));
        assert!(follows(
            &image,
            &url("https://live.metahub.space/poster/small/tt1/img")
        ));
        for bad in [
            "http://cinemeta-catalogs.strem.io/top.json",
            "https://images.metahub.space/x",
            "https://user@cinemeta-live.strem.io/x",
            "https://cinemeta-live.strem.io:8443/x",
            "https://cinemeta-live.strem.io.example.com/x",
        ] {
            assert!(!follows(&api, &url(bad)), "{bad}");
        }
        assert!(!follows(
            &image,
            &url("https://image.tmdb.org/t/p/w780/a.jpg")
        ));
        let wiki = [url("https://commons.wikimedia.org/w/api.php")];
        assert!(follows(
            &wiki,
            &url("https://query-next.wikidata.org/sparql")
        ));
        assert!(!follows(&wiki, &url("https://thumb.wikimedia.org/a.jpg")));
        assert!(!follows(&api, &wiki[0]));
        let long = vec![api[0].clone(); MAX_REDIRECTS + 1];
        assert!(!follows(&long, &api[0]));
    }

    proptest! {
        #[test]
        fn poster_path_never_panics(s in ".*") {
            let _ = is_image_path(&s);
        }
    }
}
