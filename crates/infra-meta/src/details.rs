use super::{
    TmdbClient,
    browse::{Item, MovieItem, ShowItem},
    kind_path,
};
use crate::images::{BACKDROP_SIZE, PORTRAIT_SIZE, STILL_SIZE};
use application::MetadataError;
use domain::{CastMember, Episode, Season, TitleDetails, TitleKind};
use serde::Deserialize;
use serde::de::DeserializeOwned;

impl TmdbClient {
    pub(super) fn title_details(
        &self,
        kind: TitleKind,
        id: u64,
    ) -> Result<TitleDetails, MetadataError> {
        match kind {
            TitleKind::Movie => self.load_details::<MovieItem>(kind, id),
            TitleKind::Series => self.load_details::<ShowItem>(kind, id),
        }
    }

    fn load_details<T: DeserializeOwned + Into<Item>>(
        &self,
        kind: TitleKind,
        id: u64,
    ) -> Result<TitleDetails, MetadataError> {
        let details: Details<T> = self.api_get(
            &format!("{}/{id}", kind_path(kind)),
            &[("append_to_response", "credits,recommendations")],
        )?;
        let credits = details.credits.unwrap_or_default();
        let runtime_minutes = match kind {
            TitleKind::Movie => details.runtime.filter(|&minutes| minutes > 0),
            TitleKind::Series => details
                .episode_run_time
                .unwrap_or_default()
                .into_iter()
                .flatten()
                .find(|&minutes| minutes > 0),
        };
        Ok(TitleDetails {
            title: self.title(kind, details.item.into()),
            backdrop: self.sized_image_url(details.backdrop_path, BACKDROP_SIZE),
            genres: details
                .genres
                .unwrap_or_default()
                .into_iter()
                .filter_map(|genre| nonblank(genre.name))
                .collect(),
            runtime_minutes,
            directors: credits
                .crew
                .unwrap_or_default()
                .into_iter()
                .filter(|person| person.job.as_deref() == Some("Director"))
                .filter_map(|person| nonblank(person.name))
                .collect(),
            cast: credits
                .cast
                .unwrap_or_default()
                .into_iter()
                .filter_map(|person| {
                    Some(CastMember {
                        name: nonblank(person.name)?,
                        character: nonblank(person.character),
                        portrait: self.sized_image_url(person.profile_path, PORTRAIT_SIZE),
                    })
                })
                .collect(),
            recommendations: details
                .recommendations
                .and_then(|page| page.results)
                .unwrap_or_default()
                .into_iter()
                .map(|item| self.title(kind, item.into()))
                .collect(),
            season_count: details.number_of_seasons,
            seasons: details.season_list.into_seasons(),
        })
    }

    /// `movie/{id}/external_ids` o `tv/{id}/external_ids` de TMDB (AD-23, AD-32).
    pub(super) fn imdb_id_for(
        &self,
        kind: TitleKind,
        tmdb_id: u64,
    ) -> Result<Option<String>, MetadataError> {
        let ids: ExternalIds =
            self.api_get(&format!("{}/{tmdb_id}/external_ids", kind_path(kind)), &[])?;
        match ids.imdb_id.map(|id| id.trim().to_owned()) {
            None => Ok(None),
            Some(id) if id.is_empty() => Ok(None),
            Some(id) if is_imdb_id(&id) => Ok(Some(id)),
            Some(_) => Err(MetadataError::InvalidResponse(
                "identificador de IMDb con forma inesperada".into(),
            )),
        }
    }

    /// `tv/{id}/season/{n}` de TMDB (AD-32).
    pub(super) fn season_episodes(
        &self,
        series_id: u64,
        season: u16,
    ) -> Result<Vec<Episode>, MetadataError> {
        let details: SeasonDetails =
            self.api_get(&format!("tv/{series_id}/season/{season}"), &[])?;
        Ok(details
            .episodes
            .unwrap_or_default()
            .into_iter()
            .map(|e| Episode {
                season,
                number: e.episode_number,
                name: e.name.unwrap_or_default().trim().to_owned(),
                runtime_minutes: e.runtime.filter(|&minutes| minutes > 0),
                thumbnail: self.sized_image_url(e.still_path, STILL_SIZE),
                aired: has_aired(e.air_date.as_deref()),
            })
            .collect())
    }
}

#[derive(Deserialize)]
struct Details<T> {
    #[serde(flatten)]
    item: T,
    backdrop_path: Option<String>,
    genres: Option<Vec<GenreName>>,
    runtime: Option<u16>,
    episode_run_time: Option<Vec<Option<u16>>>,
    credits: Option<Credits>,
    recommendations: Option<Recommendations<T>>,
    number_of_seasons: Option<u16>,
    #[serde(flatten)]
    season_list: SeasonList,
}

#[derive(Deserialize)]
struct GenreName {
    name: Option<String>,
}

#[derive(Default, Deserialize)]
struct Credits {
    cast: Option<Vec<CastItem>>,
    crew: Option<Vec<CrewItem>>,
}

#[derive(Deserialize)]
struct CastItem {
    name: Option<String>,
    character: Option<String>,
    profile_path: Option<String>,
}

#[derive(Deserialize)]
struct CrewItem {
    name: Option<String>,
    job: Option<String>,
}

#[derive(Deserialize)]
struct Recommendations<T> {
    results: Option<Vec<T>>,
}

#[derive(Deserialize)]
struct SeasonList {
    seasons: Option<Vec<SeasonItem>>,
}

impl SeasonList {
    fn into_seasons(self) -> Vec<Season> {
        self.seasons
            .unwrap_or_default()
            .into_iter()
            .map(|s| Season {
                number: s.season_number,
                name: s.name.unwrap_or_default().trim().to_owned(),
                episode_count: s.episode_count.unwrap_or_default(),
            })
            .collect()
    }
}

#[derive(Deserialize)]
struct SeasonItem {
    season_number: u16,
    name: Option<String>,
    episode_count: Option<u16>,
}

#[derive(Deserialize)]
struct SeasonDetails {
    episodes: Option<Vec<EpisodeItem>>,
}

#[derive(Deserialize)]
struct EpisodeItem {
    episode_number: u16,
    name: Option<String>,
    runtime: Option<u16>,
    still_path: Option<String>,
    air_date: Option<String>,
}

/// Fecha `AAAA-MM-DD` de hoy (UTC) o anterior; vacía o con otra forma no cuenta.
fn has_aired(date: Option<&str>) -> bool {
    date.and_then(|date| chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").ok())
        .is_some_and(|date| date <= chrono::Utc::now().date_naive())
}

fn nonblank(value: Option<String>) -> Option<String> {
    value
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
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

#[cfg(test)]
mod tests {
    use super::*;
    use application::MetadataProvider;
    use proptest::prelude::*;
    use reqwest::blocking::Client;
    use std::time::Duration;
    use wiremock::matchers::path;
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test(flavor = "multi_thread")]
    async fn detail_timeout_stops_after_three_attempts() {
        let server = MockServer::start().await;
        Mock::given(path("/movie/42"))
            .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(2)))
            .expect(3)
            .mount(&server)
            .await;
        let uri = server.uri();
        let error = tokio::task::spawn_blocking(move || {
            let mut client = TmdbClient::new(&uri, &uri, "clave-falsa").unwrap();
            client.http = Client::builder()
                .timeout(Duration::from_millis(300))
                .build()
                .unwrap();
            client.details(TitleKind::Movie, 42).unwrap_err()
        })
        .await
        .unwrap();
        assert!(matches!(error, MetadataError::Unavailable(_)));
        assert!(!error.to_string().contains("clave-falsa"));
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

    proptest! {
        #[test]
        fn imdb_id_never_panics(s in ".*") {
            let _ = is_imdb_id(&s);
        }
    }
}
