use super::{TmdbClient, kind_path};
use application::MetadataError;
use domain::{Episode, Season, TitleKind};
use serde::Deserialize;

impl TmdbClient {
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

    /// `tv/{id}` de TMDB, que lista las temporadas (AD-32).
    pub(super) fn series_seasons(&self, series_id: u64) -> Result<Vec<Season>, MetadataError> {
        let show: ShowDetails = self.api_get(&format!("tv/{series_id}"), &[])?;
        Ok(show
            .seasons
            .into_iter()
            .map(|s| Season {
                number: s.season_number,
                name: s.name.unwrap_or_default().trim().to_owned(),
                episode_count: s.episode_count.unwrap_or_default(),
            })
            .collect())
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
            .into_iter()
            .map(|e| Episode {
                season,
                number: e.episode_number,
                name: e.name.unwrap_or_default().trim().to_owned(),
            })
            .collect())
    }
}

#[derive(Deserialize)]
struct ShowDetails {
    #[serde(default)]
    seasons: Vec<SeasonItem>,
}

#[derive(Deserialize)]
struct SeasonItem {
    season_number: u16,
    name: Option<String>,
    episode_count: Option<u16>,
}

#[derive(Deserialize)]
struct SeasonDetails {
    #[serde(default)]
    episodes: Vec<EpisodeItem>,
}

#[derive(Deserialize)]
struct EpisodeItem {
    episode_number: u16,
    name: Option<String>,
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
    use proptest::prelude::*;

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
