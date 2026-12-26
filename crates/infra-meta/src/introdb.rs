//! Tiempos de las intros en TheIntroDB (AD-145). Solo salen el identificador de IMDb, la
//! temporada, el episodio y la duración.

use crate::{
    ConfigError,
    details::is_imdb_id,
    http::{Pause, RequestError, get_politely},
};
use application::{Intro, IntroFinder, MetadataError as Error, StreamTarget};
use reqwest::{Url, blocking::Client};
use serde::Deserialize;
use std::time::Duration;

#[cfg(test)]
mod tests;

const MEDIA: &str = "https://api.theintrodb.org/v4/media";
/// Nombre genérico, sin datos de la persona ni del proyecto.
const USER_AGENT: &str = "desktop-media-player/1.0";
/// Más tarde la intro ya suele haber pasado.
const TIMEOUT: Duration = Duration::from_secs(5);
/// Lo que puede durar una intro según el servicio, en milisegundos.
const LENGTH_MS: std::ops::RangeInclusive<u64> = 5_000..=300_000;

/// Adaptador de TheIntroDB, sin clave.
pub struct IntroDbClient {
    http: Client,
    media: String,
    pause: Pause,
}

#[derive(Deserialize)]
struct Media {
    #[serde(default)]
    intro: Vec<Segment>,
}

#[derive(Deserialize)]
struct Segment {
    /// `None` es el principio del vídeo.
    start_ms: Option<u64>,
    end_ms: Option<u64>,
}

impl Segment {
    fn intro(self) -> Option<Intro> {
        let (start, end) = (self.start_ms.unwrap_or(0), self.end_ms?);
        LENGTH_MS.contains(&end.checked_sub(start)?).then(|| Intro {
            start_secs: Duration::from_millis(start).as_secs_f64(),
            end_secs: Duration::from_millis(end).as_secs_f64(),
        })
    }
}

impl IntroDbClient {
    /// Crea el cliente. No envía ningún dato de la persona.
    ///
    /// # Errors
    ///
    /// [`ConfigError::Client`] si no se puede crear el cliente HTTP.
    pub fn new() -> Result<Self, ConfigError> {
        let http = Client::builder()
            .timeout(TIMEOUT)
            .user_agent(USER_AGENT)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| ConfigError::Client(e.without_url().to_string()))?;
        Ok(Self {
            http,
            media: MEDIA.into(),
            pause: Pause::default(),
        })
    }
}

impl IntroFinder for IntroDbClient {
    fn find(&self, target: &StreamTarget, duration_secs: f64) -> Result<Vec<Intro>, Error> {
        let invalid = || Error::InvalidResponse("datos de TheIntroDB inválidos".into());
        let (imdb_id, episode) = match target {
            StreamTarget::Movie { imdb_id } => (imdb_id, None),
            StreamTarget::Episode {
                imdb_id,
                season,
                episode,
            } => (imdb_id, Some((season, episode))),
        };
        if !is_imdb_id(imdb_id) {
            return Ok(Vec::new());
        }
        let mut url = Url::parse(&self.media).map_err(|_| invalid())?;
        url.query_pairs_mut()
            .append_pair("imdb_id", imdb_id)
            .append_pair("duration_ms", &format!("{:.0}", duration_secs * 1000.));
        if let Some((season, episode)) = episode {
            url.query_pairs_mut()
                .append_pair("season", &season.to_string())
                .append_pair("episode", &episode.to_string());
        }
        let body = match get_politely(&self.pause, || self.http.get(url.clone())) {
            // Nadie ha enviado los tiempos de este título.
            Err(RequestError::NotFound(_)) => return Ok(Vec::new()),
            body => body?,
        };
        let media: Media = serde_json::from_slice(&body).map_err(|_| invalid())?;
        Ok(media.intro.into_iter().filter_map(Segment::intro).collect())
    }
}
