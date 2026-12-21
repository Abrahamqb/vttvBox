use super::TmdbClient;
use application::{LinkProbe, MetadataError, SAMPLE_BYTES, SpeedSample};
use std::io::Read;
use std::time::Instant;

/// Tamaños de las imágenes de una ficha: foto de fondo, retrato del reparto y miniatura de
/// episodio.
pub(super) const BACKDROP_SIZE: &str = "w1280";
pub(super) const PORTRAIT_SIZE: &str = "w185";
pub(super) const STILL_SIZE: &str = "w300";

impl TmdbClient {
    pub(super) fn sized_image_url(&self, path: Option<String>, size: &str) -> Option<String> {
        path.filter(|path| is_image_path(path))
            .map(|path| format!("{}/{size}{path}", self.image_root))
    }

    pub(super) fn poster_bytes(&self, poster: &str) -> Result<Vec<u8>, MetadataError> {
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
        self.get_with_retries(|| self.http.get(&url))
            .map_err(Into::into)
    }
}

impl LinkProbe for TmdbClient {
    /// Lee hasta `SAMPLE_BYTES` del póster en tamaño `original` y mide cuánto tarda desde
    /// que llegan las cabeceras. Sin reintentos: repetir la descarga falsearía la medida.
    /// Si la lectura se corta, se devuelve lo leído hasta ahí (una caída es parte de la medida).
    fn sample(&self, poster: &str) -> Result<SpeedSample, MetadataError> {
        let path = poster
            .strip_prefix(&self.image_base)
            .filter(|p| is_image_path(p))
            .ok_or_else(|| {
                MetadataError::InvalidResponse("dirección de póster no reconocida".into())
            })?;
        let response = self
            .http
            .get(format!("{}/original{path}", self.image_root))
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

    proptest! {
        #[test]
        fn poster_path_never_panics(s in ".*") {
            let _ = is_image_path(&s);
        }
    }
}
