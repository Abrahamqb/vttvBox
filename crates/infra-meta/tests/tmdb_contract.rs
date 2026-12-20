//! Pruebas de contrato del adaptador de TMDB contra un servidor falso.
//! El cliente es bloqueante, así que se crea, usa y descarta dentro de `spawn_blocking`.
#![allow(clippy::unwrap_used)] // archivo de pruebas: unwrap es la aserción.

use application::{LinkProbe, MetadataError, MetadataProvider, SAMPLE_BYTES, SpeedSample};
use domain::{Title, TitleKind};
use infra_meta::TmdbClient;
use serde_json::json;
use wiremock::matchers::{header, method, path, query_param, query_param_is_missing};
use wiremock::{Mock, MockServer, ResponseTemplate};

const V3_KEY: &str = "clave-v3-falsa";
const V4_TOKEN: &str = "eyJhbGciOiJIUzI1NiJ9.token.firma";

fn image_base(server: &MockServer) -> String {
    format!("{}/t/p/w342", server.uri())
}

async fn blocking<T: Send + 'static>(
    api_base: String,
    image_base: String,
    key: &'static str,
    call: impl FnOnce(&TmdbClient) -> T + Send + 'static,
) -> T {
    tokio::task::spawn_blocking(move || {
        let client = TmdbClient::new(&api_base, &image_base, key).unwrap();
        call(&client)
    })
    .await
    .unwrap()
}

async fn list(
    server: &MockServer,
    key: &'static str,
    kind: TitleKind,
) -> Result<Vec<Title>, MetadataError> {
    blocking(server.uri(), image_base(server), key, move |c| c.list(kind)).await
}

#[tokio::test(flavor = "multi_thread")]
async fn movies_come_from_popular_with_v3_key_and_language() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/movie/popular"))
        .and(query_param("api_key", V3_KEY))
        .and(query_param("language", "es-ES"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "page": 1,
            "results": [
                {"id": 1, "title": " Película ", "release_date": "2024-03-01",
                 "overview": "Sinopsis.", "poster_path": "/p1.jpg", "popularity": 9.5},
                {"id": 2, "title": "Sin fecha", "release_date": "",
                 "overview": null, "poster_path": null}
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let titles = list(&server, V3_KEY, TitleKind::Movie).await.unwrap();

    assert_eq!(
        titles[0],
        Title {
            id: 1,
            kind: TitleKind::Movie,
            name: "Película".into(),
            year: Some(2024),
            synopsis: "Sinopsis.".into(),
            poster: Some(format!("{}/p1.jpg", image_base(&server))),
        }
    );
    assert_eq!(titles[1].year, None);
    assert_eq!(titles[1].synopsis, "");
    assert_eq!(titles[1].poster, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn series_come_from_tv_popular_with_v4_bearer_token() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/tv/popular"))
        .and(header(
            "authorization",
            format!("Bearer {V4_TOKEN}").as_str(),
        ))
        .and(query_param_is_missing("api_key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "results": [{"id": 5, "name": "Serie", "first_air_date": "2019-09-20",
                         "overview": "Trama.", "poster_path": "/s.jpg"}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let titles = list(&server, V4_TOKEN, TitleKind::Series).await.unwrap();

    assert_eq!(titles.len(), 1);
    assert_eq!(titles[0].kind, TitleKind::Series);
    assert_eq!(titles[0].id, 5);
    assert_eq!(titles[0].name, "Serie");
    assert_eq!(titles[0].year, Some(2019));
}

#[tokio::test(flavor = "multi_thread")]
async fn unauthorized_is_reported_without_retrying() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(401))
        .expect(1)
        .mount(&server)
        .await;

    let err = list(&server, V3_KEY, TitleKind::Movie).await.unwrap_err();
    assert_eq!(err, MetadataError::Unauthorized);
}

#[tokio::test(flavor = "multi_thread")]
async fn server_errors_are_retried_until_success() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(503))
        .up_to_n_times(2)
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"results": []})))
        .expect(1)
        .mount(&server)
        .await;

    assert_eq!(
        list(&server, V3_KEY, TitleKind::Movie).await.unwrap(),
        vec![]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn persistent_server_errors_give_up_after_three_attempts() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(500))
        .expect(3)
        .mount(&server)
        .await;

    let err = list(&server, V3_KEY, TitleKind::Movie).await.unwrap_err();
    assert!(matches!(err, MetadataError::Unavailable(_)), "{err:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn malformed_json_is_rejected() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"results": [{"title": 5}]})))
        .mount(&server)
        .await;

    let err = list(&server, V3_KEY, TitleKind::Movie).await.unwrap_err();
    assert!(matches!(err, MetadataError::InvalidResponse(_)), "{err:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn oversized_response_is_rejected() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![b' '; 2 * 1024 * 1024 + 1]))
        .mount(&server)
        .await;

    let err = list(&server, V3_KEY, TitleKind::Movie).await.unwrap_err();
    assert!(matches!(err, MetadataError::InvalidResponse(_)), "{err:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn network_errors_do_not_leak_the_key() {
    // Puerto 9 (discard): nadie escucha, la conexión se rechaza.
    let err = blocking(
        "http://127.0.0.1:9".into(),
        "http://127.0.0.1:9/t/p/w342".into(),
        V3_KEY,
        |c| c.list(TitleKind::Movie),
    )
    .await
    .unwrap_err();
    assert!(matches!(err, MetadataError::Unavailable(_)), "{err:?}");
    assert!(!err.to_string().contains(V3_KEY), "{err}");
    assert!(!format!("{err:?}").contains(V3_KEY), "{err:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn poster_is_downloaded_from_image_base_without_credentials() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/t/p/w342/p1.jpg"))
        .and(query_param_is_missing("api_key"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"jpeg".to_vec()))
        .expect(1)
        .mount(&server)
        .await;

    let url = format!("{}/p1.jpg", image_base(&server));
    let bytes = blocking(server.uri(), image_base(&server), V4_TOKEN, move |c| {
        c.poster(&url)
    })
    .await
    .unwrap();

    assert_eq!(bytes, b"jpeg");
    let requests = server.received_requests().await.unwrap();
    assert!(requests[0].headers.get("authorization").is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn poster_from_another_host_is_refused() {
    let server = MockServer::start().await;
    let err = blocking(server.uri(), image_base(&server), V3_KEY, |c| {
        c.poster("https://otro.example/p1.jpg")
    })
    .await
    .unwrap_err();
    assert!(matches!(err, MetadataError::InvalidResponse(_)), "{err:?}");
}

async fn imdb_id(
    server: &MockServer,
    body: serde_json::Value,
) -> Result<Option<String>, MetadataError> {
    Mock::given(method("GET"))
        .and(path("/movie/42/external_ids"))
        .and(query_param("api_key", V3_KEY))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
    blocking(server.uri(), image_base(server), V3_KEY, |c| {
        c.imdb_id(TitleKind::Movie, 42)
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn the_imdb_id_of_a_series_comes_from_tv_external_ids() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/tv/7/external_ids"))
        .and(query_param("api_key", V3_KEY))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"imdb_id": "tt0903747"})))
        .expect(1)
        .mount(&server)
        .await;
    let id = blocking(server.uri(), image_base(&server), V3_KEY, |c| {
        c.imdb_id(TitleKind::Series, 7)
    })
    .await;
    assert_eq!(id.unwrap(), Some("tt0903747".to_owned()));
}

#[tokio::test(flavor = "multi_thread")]
async fn seasons_come_from_tv_details() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/tv/7"))
        .and(query_param("language", "es-ES"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 7, "name": "Serie",
            "seasons": [
                {"season_number": 0, "name": "Especiales", "episode_count": 2},
                {"season_number": 1, "name": " Temporada 1 ", "episode_count": 7},
                {"season_number": 2, "name": null, "episode_count": null}
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;
    let seasons = blocking(server.uri(), image_base(&server), V3_KEY, |c| c.seasons(7))
        .await
        .unwrap();
    let got: Vec<_> = seasons
        .iter()
        .map(|s| (s.number, s.name.as_str(), s.episode_count))
        .collect();
    assert_eq!(
        got,
        [(0, "Especiales", 2), (1, "Temporada 1", 7), (2, "", 0)]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_come_from_the_season_and_keep_its_number() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/tv/7/season/2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "season_number": 2,
            "episodes": [
                {"episode_number": 1, "name": " Piloto ", "air_date": "2008-01-20"},
                {"episode_number": 2, "name": null}
            ]
        })))
        .expect(1)
        .mount(&server)
        .await;
    let episodes = blocking(server.uri(), image_base(&server), V3_KEY, |c| {
        c.episodes(7, 2)
    })
    .await
    .unwrap();
    let got: Vec<_> = episodes
        .iter()
        .map(|e| (e.season, e.number, e.name.as_str()))
        .collect();
    assert_eq!(got, [(2, 1, "Piloto"), (2, 2, "")]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_season_response_with_junk_is_invalid() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/tv/7/season/1"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>"))
        .mount(&server)
        .await;
    let err = blocking(server.uri(), image_base(&server), V3_KEY, |c| {
        c.episodes(7, 1)
    })
    .await
    .unwrap_err();
    assert!(matches!(err, MetadataError::InvalidResponse(_)), "{err:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn imdb_id_comes_from_external_ids() {
    let server = MockServer::start().await;
    let id = imdb_id(
        &server,
        json!({"id": 42, "imdb_id": "tt0111161", "tvdb_id": null}),
    )
    .await;
    assert_eq!(id.unwrap(), Some("tt0111161".to_owned()));
}

#[tokio::test(flavor = "multi_thread")]
async fn missing_imdb_id_is_none() {
    for body in [
        json!({"id": 42, "imdb_id": null}),
        json!({"id": 42, "imdb_id": ""}),
        json!({"id": 42}),
    ] {
        let server = MockServer::start().await;
        assert_eq!(imdb_id(&server, body).await.unwrap(), None);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn imdb_id_with_an_unexpected_shape_is_rejected() {
    let server = MockServer::start().await;
    let err = imdb_id(&server, json!({"imdb_id": "../../etc"}))
        .await
        .unwrap_err();
    assert!(matches!(err, MetadataError::InvalidResponse(_)), "{err:?}");
}

async fn sample(server: &MockServer, poster: &'static str) -> Result<SpeedSample, MetadataError> {
    let poster = format!("{}{poster}", image_base(server));
    blocking(server.uri(), image_base(server), V3_KEY, move |c| {
        c.sample(&poster)
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn the_probe_reads_at_most_one_mebibyte_of_the_original_poster_without_credentials() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/t/p/original/p1.jpg"))
        .and(query_param_is_missing("api_key"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![7u8; 3 * 1024 * 1024]))
        .expect(1)
        .mount(&server)
        .await;
    let sample = sample(&server, "/p1.jpg").await.unwrap();
    assert_eq!(sample.bytes, SAMPLE_BYTES);
    assert!(sample.mbps().is_some());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_small_poster_gives_a_sample_without_enough_bytes_to_measure() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/t/p/original/p1.jpg"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![7u8; 100 * 1024]))
        .mount(&server)
        .await;
    let sample = sample(&server, "/p1.jpg").await.unwrap();
    assert_eq!(sample.bytes, 100 * 1024);
    assert_eq!(sample.mbps(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_probe_does_not_retry_and_refuses_foreign_posters() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/t/p/original/p1.jpg"))
        .respond_with(ResponseTemplate::new(503))
        .expect(1)
        .mount(&server)
        .await;
    assert!(matches!(
        sample(&server, "/p1.jpg").await,
        Err(MetadataError::Unavailable(_))
    ));
    let result = blocking(server.uri(), image_base(&server), V3_KEY, |c| {
        c.sample("https://otro.example/t/p/w342/p1.jpg")
    })
    .await;
    assert!(matches!(result, Err(MetadataError::InvalidResponse(_))));
}
