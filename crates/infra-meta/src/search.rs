//! Búsqueda de títulos en TMDB.

use super::{
    TmdbClient,
    browse::{Item, MovieItem, Results, ShowItem},
    http::RequestError,
    kind_path,
};
use application::{SearchError, SearchFilter, SearchProvider};
use domain::{Title, TitleKind};
use serde::{Deserialize, de::DeserializeOwned};

impl From<RequestError> for SearchError {
    fn from(error: RequestError) -> Self {
        match error {
            RequestError::Offline(_) => Self::Offline,
            RequestError::Metadata(error) => Self::Provider(error),
        }
    }
}

impl SearchProvider for TmdbClient {
    fn search(&self, query: &str, filter: SearchFilter) -> Result<Vec<Title>, SearchError> {
        let params = [("query", query), ("include_adult", "false")];
        match filter {
            SearchFilter::All => {
                let page: Results<MultiItem> =
                    self.api_get_with_connection("search/multi", &params)?;
                Ok(page
                    .results
                    .into_iter()
                    .filter_map(|item| match item {
                        MultiItem::Movie(movie) => Some(self.title(TitleKind::Movie, movie.into())),
                        MultiItem::Tv(show) => Some(self.title(TitleKind::Series, show.into())),
                        MultiItem::Other => None,
                    })
                    .collect())
            }
            SearchFilter::Movies => self.search_kind::<MovieItem>(TitleKind::Movie, &params),
            SearchFilter::Series => self.search_kind::<ShowItem>(TitleKind::Series, &params),
        }
    }
}

impl TmdbClient {
    fn search_kind<T: DeserializeOwned + Into<Item>>(
        &self,
        kind: TitleKind,
        params: &[(&str, &str)],
    ) -> Result<Vec<Title>, SearchError> {
        let page: Results<T> =
            self.api_get_with_connection(&format!("search/{}", kind_path(kind)), params)?;
        Ok(page
            .results
            .into_iter()
            .map(|item| self.title(kind, item.into()))
            .collect())
    }
}

#[derive(Deserialize)]
#[serde(tag = "media_type", rename_all = "snake_case")]
enum MultiItem {
    Movie(MovieItem),
    Tv(ShowItem),
    #[serde(other)]
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;
    use application::MetadataError;
    use reqwest::blocking::Client;
    use std::time::Duration;
    use wiremock::matchers::{path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test(flavor = "multi_thread")]
    async fn search_reports_service_unavailable_after_timing_out_three_times() {
        let server = MockServer::start().await;
        Mock::given(path("/search/multi"))
            .and(query_param("query", "Ejemplo"))
            .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(2)))
            .expect(3)
            .mount(&server)
            .await;
        let uri = server.uri();
        let result = tokio::task::spawn_blocking(move || {
            let mut client = TmdbClient::new(&uri, &uri, "clave-falsa").unwrap();
            client.http = Client::builder()
                .timeout(Duration::from_millis(300))
                .build()
                .unwrap();
            client.search("Ejemplo", SearchFilter::All)
        })
        .await
        .unwrap();
        assert!(matches!(
            result,
            Err(SearchError::Provider(MetadataError::Unavailable(_)))
        ));
    }
}
