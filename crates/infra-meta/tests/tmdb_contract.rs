//! Pruebas de contrato del adaptador de TMDB contra un servidor falso.
//! El cliente es bloqueante, así que se crea, usa y descarta dentro de `spawn_blocking`.
#![allow(clippy::unwrap_used)] // archivo de pruebas: unwrap es la aserción.

use application::{
    CatalogPage, CatalogProvider, LinkProbe, MetadataError, MetadataProvider, SAMPLE_BYTES,
    SearchError, SearchFilter, SearchProvider, SpeedSample,
};
use domain::{CastMember, Title, TitleDetails, TitleKind};
use infra_meta::TmdbClient;
use serde_json::json;
use std::num::NonZeroU16;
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

async fn discover_movies(server: &MockServer) -> Result<CatalogPage, MetadataError> {
    blocking(server.uri(), image_base(server), V3_KEY, |c| {
        c.discover(TitleKind::Movie, Some(28), NonZeroU16::MIN)
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn movie_and_tv_genres_come_from_their_localized_lists() {
    let server = MockServer::start().await;
    // TMDB deja en inglés algunos géneros de series aunque se le pida español.
    for (kind, segment, id, sent, name) in [
        (TitleKind::Movie, "movie", 28, "Acción", "Acción"),
        (
            TitleKind::Series,
            "tv",
            10759,
            "Action & Adventure",
            "Acción y aventura",
        ),
    ] {
        Mock::given(method("GET"))
            .and(path(format!("/genre/{segment}/list")))
            .and(query_param("language", "es-ES"))
            .and(query_param("api_key", V3_KEY))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "genres": [{"id": id, "name": sent}]
            })))
            .expect(1)
            .mount(&server)
            .await;
        let genres = blocking(server.uri(), image_base(&server), V3_KEY, move |c| {
            c.genres(kind)
        })
        .await
        .unwrap();
        assert_eq!(genres.len(), 1);
        assert_eq!((genres[0].id, genres[0].name.as_str()), (id, name));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn discovers_movies_in_popularity_order_with_genre_and_continuation() {
    let server = MockServer::start().await;
    for (page, results) in [
        (
            1,
            json!([
                {"id": 31, "title": "Primera", "release_date": "2024-05-07", "genre_ids": [12, 28],
                 "overview": "Trama.", "poster_path": "/p.jpg"},
                {"id": 8, "title": "Segunda", "genre_ids": [28, 12]}
            ]),
        ),
        (
            2,
            json!([{"id": 17, "title": "Tercera", "genre_ids": [28]}]),
        ),
    ] {
        Mock::given(method("GET"))
            .and(path("/discover/movie"))
            .and(query_param("language", "es-ES"))
            .and(query_param("api_key", V3_KEY))
            .and(query_param("page", page.to_string()))
            .and(query_param("sort_by", "popularity.desc"))
            .and(query_param("with_genres", "28"))
            .and(query_param("include_adult", "false"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "page": page, "total_pages": 2, "results": results
            })))
            .expect(1)
            .mount(&server)
            .await;
    }
    let first = discover_movies(&server).await.unwrap();
    assert_eq!(
        first
            .entries
            .iter()
            .map(|entry| entry.title.id)
            .collect::<Vec<_>>(),
        [31, 8]
    );
    assert_eq!(first.entries[0].primary_genre_id, Some(12));
    assert_eq!(first.entries[0].title.year, Some(2024));
    let next = first.next_page.unwrap();
    let second = blocking(server.uri(), image_base(&server), V3_KEY, move |c| {
        c.discover(TitleKind::Movie, Some(28), next)
    })
    .await
    .unwrap();
    assert_eq!(second.entries[0].title.id, 17);
    assert_eq!(second.next_page, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn tv_discover_omits_unselected_genre_and_stops_at_the_api_limit() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/discover/tv"))
        .and(query_param("page", "500"))
        .and(query_param("sort_by", "popularity.desc"))
        .and(query_param_is_missing("with_genres"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "page": 500, "total_pages": 2048, "results": [{"id": 3, "name": "Serie"}]
        })))
        .expect(1)
        .mount(&server)
        .await;
    let page = blocking(server.uri(), image_base(&server), V3_KEY, |c| {
        c.discover(TitleKind::Series, None, NonZeroU16::new(500).unwrap())
    })
    .await
    .unwrap();
    assert_eq!(page.entries[0].title.kind, TitleKind::Series);
    assert_eq!(page.entries[0].title.name, "Serie");
    assert_eq!(page.entries[0].title.poster, None);
    assert_eq!(page.entries[0].primary_genre_id, None);
    assert_eq!(page.next_page, None);
    let beyond_limit = blocking(server.uri(), image_base(&server), V3_KEY, |c| {
        c.discover(TitleKind::Series, None, NonZeroU16::new(501).unwrap())
    })
    .await
    .unwrap();
    assert!(beyond_limit.entries.is_empty());
    assert_eq!(beyond_limit.next_page, None);
    assert_eq!(server.received_requests().await.unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn discover_rejects_missing_fields_or_a_mismatched_page() {
    for body in [
        json!({"page": 1, "results": []}),
        json!({"page": 2, "total_pages": 2, "results": []}),
        json!({"page": 1, "total_pages": 1, "results": [{"id": 7}]}),
    ] {
        let server = MockServer::start().await;
        Mock::given(path("/discover/movie"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .expect(1)
            .mount(&server)
            .await;
        assert!(matches!(
            discover_movies(&server).await,
            Err(MetadataError::InvalidResponse(_))
        ));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn discover_retries_rate_limits_and_rejects_oversized_bodies() {
    let server = MockServer::start().await;
    Mock::given(path("/discover/movie"))
        .respond_with(ResponseTemplate::new(429))
        .up_to_n_times(2)
        .expect(2)
        .mount(&server)
        .await;
    Mock::given(path("/discover/movie"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![b' '; 2 * 1024 * 1024 + 1]))
        .expect(1)
        .mount(&server)
        .await;
    let error = discover_movies(&server).await.unwrap_err();
    assert!(error.to_string().contains("límite de tamaño"));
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
                 "overview": "Sinopsis.", "poster_path": "/p1.jpg", "popularity": 9.5,
                 "original_language": "ja"},
                {"id": 2, "title": "Sin fecha", "release_date": "", "original_language": "xx",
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
            original_language: Some(domain::Language::Japanese),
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
    // Un código que no dice ningún idioma no llega.
    assert_eq!(titles[1].original_language, None);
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
    assert!(matches!(err, MetadataError::Offline(_)), "{err:?}");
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

/// CA-123.3 y CA-123.4: la portada que solo se conoce por el IMDb sale de TMDB, y al servidor de
/// imágenes no le llega la clave.
#[tokio::test(flavor = "multi_thread")]
async fn a_cover_known_only_by_its_imdb_id_comes_from_tmdb() {
    let server = MockServer::start().await;
    for (id, movies, shows) in [
        (
            "tt0000001",
            json!([{"id": 1, "poster_path": "/p1.jpg"}]),
            json!([]),
        ),
        (
            "tt0000002",
            json!([]),
            json!([{"id": 2, "poster_path": "/p1.jpg"}]),
        ),
        (
            "tt0000003",
            json!([{"id": 3, "poster_path": null}]),
            json!([]),
        ),
    ] {
        Mock::given(path(format!("/find/{id}")))
            .and(query_param("external_source", "imdb_id"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(json!({"movie_results": movies, "tv_results": shows})),
            )
            .mount(&server)
            .await;
    }
    Mock::given(path("/t/p/w342/p1.jpg"))
        .and(query_param_is_missing("api_key"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"jpeg".to_vec()))
        .expect(2)
        .mount(&server)
        .await;
    for (poster, expected) in [
        ("imdb:tt0000001", Ok(b"jpeg".to_vec())),
        (
            "https://images.metahub.space/poster/small/tt0000002/img",
            Ok(b"jpeg".to_vec()),
        ),
        ("imdb:tt0000003", Err(MetadataError::NotFound)),
    ] {
        let found = blocking(server.uri(), image_base(&server), V3_KEY, move |c| {
            c.poster(poster)
        })
        .await;
        assert_eq!(found, expected, "{poster}");
    }
}

/// Regresión de HU-16 y HU-20: las imágenes de la ficha (fondo, retrato y miniatura) van en
/// sus propios tamaños, no en el de los pósters.
#[tokio::test(flavor = "multi_thread")]
async fn sheet_images_are_downloaded_in_their_own_sizes() {
    let server = MockServer::start().await;
    for size in ["w1280", "w185", "w300"] {
        let file = format!("/t/p/{size}/b1.jpg");
        Mock::given(method("GET"))
            .and(path(file.as_str()))
            .and(query_param_is_missing("api_key"))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(b"jpeg".to_vec()))
            .expect(1)
            .mount(&server)
            .await;

        let url = format!("{}{file}", server.uri());
        let bytes = blocking(server.uri(), image_base(&server), V4_TOKEN, move |c| {
            c.poster(&url)
        })
        .await
        .unwrap();

        assert_eq!(bytes, b"jpeg", "{size}");
    }
}

/// CA-47.2: solo un 404 o 410 dice que la portada no existe; un 500 puede pasar.
#[tokio::test(flavor = "multi_thread")]
async fn a_poster_that_does_not_exist_is_told_apart_from_a_failure() {
    for (status, gone) in [(404, true), (410, true), (500, false)] {
        let server = MockServer::start().await;
        Mock::given(path("/t/p/w342/p1.jpg"))
            .respond_with(ResponseTemplate::new(status))
            .mount(&server)
            .await;
        let url = format!("{}/p1.jpg", image_base(&server));
        let error = blocking(server.uri(), image_base(&server), V3_KEY, move |c| {
            c.poster(&url)
        })
        .await
        .unwrap_err();
        assert_eq!(
            error == MetadataError::NotFound,
            gone,
            "{status}: {error:?}"
        );
    }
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
async fn movie_details_include_credits_and_recommendations_in_one_request() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/movie/42"))
        .and(query_param("language", "es-ES"))
        .and(query_param("append_to_response", "credits,recommendations"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 42, "title": " Película ", "release_date": "2024-03-01",
            "original_language": "ko",
            "overview": " Sinopsis ", "poster_path": "/poster.jpg",
            "backdrop_path": "/fondo.jpg", "runtime": 98, "genres": [{"id": 18, "name": "Drama"}],
            "credits": {
                "cast": [{"name": " Intérprete ", "character": " Papel ", "profile_path": "/foto.jpg"}],
                "crew": [{"name": "Dirección", "job": "Director"}, {"name": "Guion", "job": "Writer"}]
            },
            "recommendations": {
                "results": [{"id": 9, "title": "Similar", "release_date": "2020-01-01",
                             "poster_path": "/similar.jpg", "overview": "Otra sinopsis"}]
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    let details = details(&server, TitleKind::Movie).await.unwrap();
    let images = format!("{}/t/p", server.uri());
    assert_eq!(
        details,
        TitleDetails {
            title: Title {
                original_language: Some(domain::Language::Other(*b"kor")),
                id: 42,
                kind: TitleKind::Movie,
                name: "Película".into(),
                year: Some(2024),
                synopsis: "Sinopsis".into(),
                poster: Some(format!("{images}/w342/poster.jpg")),
            },
            backdrop: Some(format!("{images}/w1280/fondo.jpg")),
            genres: vec!["Drama".into()],
            runtime_minutes: Some(98),
            directors: vec!["Dirección".into()],
            cast: vec![CastMember {
                name: "Intérprete".into(),
                character: Some("Papel".into()),
                portrait: Some(format!("{images}/w185/foto.jpg")),
            }],
            recommendations: vec![Title {
                original_language: None,
                id: 9,
                kind: TitleKind::Movie,
                name: "Similar".into(),
                year: Some(2020),
                synopsis: "Otra sinopsis".into(),
                poster: Some(format!("{images}/w342/similar.jpg")),
            }],
            season_count: None,
            seasons: vec![],
        }
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn series_details_use_tv_names_and_include_seasons() {
    let server = MockServer::start().await;
    Mock::given(path("/tv/42"))
        .and(query_param("append_to_response", "credits,recommendations"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 42, "name": "Serie", "first_air_date": "2024-03-01",
            "episode_run_time": [0, null, 45, 50], "number_of_seasons": 2,
            "seasons": [{"season_number": 1, "name": "Temporada 1", "episode_count": 8}],
            "credits": {"cast": [{"name": "Intérprete", "character": null, "profile_path": null}]},
            "recommendations": {"results": [{"id": 4, "name": "Otra serie", "first_air_date": "2020-02-02"}]}
        })))
        .expect(1)
        .mount(&server)
        .await;

    let details = details(&server, TitleKind::Series).await.unwrap();
    assert_eq!(details.title.name, "Serie");
    assert_eq!(details.title.year, Some(2024));
    assert_eq!(details.runtime_minutes, Some(45));
    assert_eq!(details.season_count, Some(2));
    assert_eq!(details.seasons[0].number, 1);
    assert_eq!(details.seasons[0].name, "Temporada 1");
    assert_eq!(details.seasons[0].episode_count, 8);
    assert_eq!(
        details.cast,
        [CastMember {
            name: "Intérprete".into(),
            character: None,
            portrait: None,
        }]
    );
    assert_eq!(details.recommendations[0].kind, TitleKind::Series);
    assert_eq!(details.recommendations[0].name, "Otra serie");
    assert_eq!(details.recommendations[0].year, Some(2020));
}

async fn details(server: &MockServer, kind: TitleKind) -> Result<TitleDetails, MetadataError> {
    blocking(server.uri(), image_base(server), V3_KEY, move |c| {
        c.details(kind, 42)
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn missing_and_null_detail_sections_are_empty() {
    for body in [
        json!({"id": 42, "name": "Serie"}),
        json!({
            "id": 42, "name": "Serie", "backdrop_path": null, "episode_run_time": null,
            "genres": null, "credits": null, "recommendations": null, "seasons": null,
            "number_of_seasons": null
        }),
        json!({
            "id": 42, "name": "Serie", "backdrop_path": "/..", "episode_run_time": [],
            "genres": [{"name": null}], "credits": {"cast": null, "crew": null},
            "recommendations": {"results": null}, "seasons": []
        }),
    ] {
        let server = MockServer::start().await;
        Mock::given(path("/tv/42"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .expect(1)
            .mount(&server)
            .await;

        let details = details(&server, TitleKind::Series).await.unwrap();
        assert_eq!(details.backdrop, None);
        assert_eq!(details.runtime_minutes, None);
        assert_eq!(details.season_count, None);
        assert!(details.genres.is_empty());
        assert!(details.directors.is_empty());
        assert!(details.cast.is_empty());
        assert!(details.recommendations.is_empty());
        assert!(details.seasons.is_empty());
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn detail_requests_report_http_and_response_errors() {
    for (template, expected) in [
        (
            ResponseTemplate::new(404),
            MetadataError::Unavailable("estado HTTP 404".into()),
        ),
        (
            ResponseTemplate::new(200).set_body_bytes(vec![b' '; 2 * 1024 * 1024 + 1]),
            MetadataError::InvalidResponse("la respuesta supera el límite de tamaño".into()),
        ),
    ] {
        let server = MockServer::start().await;
        Mock::given(path("/movie/42"))
            .respond_with(template)
            .expect(1)
            .mount(&server)
            .await;
        assert_eq!(details(&server, TitleKind::Movie).await, Err(expected));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_detail_section_with_the_wrong_type_is_invalid() {
    let server = MockServer::start().await;
    Mock::given(path("/movie/42"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": 42, "title": "Película", "credits": {"cast": "no es una lista"}
        })))
        .mount(&server)
        .await;
    let error = details(&server, TitleKind::Movie).await.unwrap_err();
    assert!(matches!(error, MetadataError::InvalidResponse(_)));
    assert!(!error.to_string().contains("no es una lista"));
}

#[tokio::test(flavor = "multi_thread")]
async fn episodes_come_from_the_season_and_keep_its_number() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/tv/7/season/2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "season_number": 2,
            "episodes": [
                {"episode_number": 1, "name": " Piloto ", "air_date": "2008-01-20",
                 "runtime": 45, "still_path": "/miniatura.jpg"},
                {"episode_number": 2, "name": null, "runtime": null, "still_path": null},
                {"episode_number": 3, "air_date": "2999-01-01"},
                {"episode_number": 4, "air_date": "pronto"}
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
    assert_eq!(got, [(2, 1, "Piloto"), (2, 2, ""), (2, 3, ""), (2, 4, "")]);
    // Solo cuenta como emitido el que tiene una fecha pasada y bien formada.
    let aired: Vec<_> = episodes.iter().map(|e| e.aired).collect();
    assert_eq!(aired, [true, false, false, false]);
    let thumbnail = format!("{}/t/p/w300/miniatura.jpg", server.uri());
    assert_eq!(episodes[0].runtime_minutes, Some(45));
    assert_eq!(episodes[0].thumbnail.as_deref(), Some(thumbnail.as_str()));
    assert_eq!(episodes[1].runtime_minutes, None);
    assert_eq!(episodes[1].thumbnail, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn missing_and_null_episode_lists_are_empty() {
    for body in [json!({}), json!({"episodes": null})] {
        let server = MockServer::start().await;
        Mock::given(path("/tv/7/season/2"))
            .respond_with(ResponseTemplate::new(200).set_body_json(body))
            .expect(1)
            .mount(&server)
            .await;
        let episodes = blocking(server.uri(), image_base(&server), V3_KEY, |c| {
            c.episodes(7, 2)
        })
        .await
        .unwrap();
        assert!(episodes.is_empty());
    }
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
    // Una descarga para abrir la conexión y otras dos, en la misma, para medir su velocidad.
    Mock::given(method("GET"))
        .and(path("/t/p/original/p1.jpg"))
        .and(query_param_is_missing("api_key"))
        .and(header("range", "bytes=0-1048575"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![7u8; 3 * 1024 * 1024]))
        .expect(3)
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

#[test]
#[ignore = "requiere TMDB_API_KEY y acceso a TMDB"]
fn real_tmdb_details() {
    let client = TmdbClient::from_env().unwrap();
    for id in [11, 13, 550] {
        let details = client.details(TitleKind::Movie, id).unwrap();
        assert_eq!(details.title.id, id);
        assert!(!details.title.name.is_empty());
        assert!(details.title.year.is_some());
        assert!(details.backdrop.is_some());
        assert!(details.runtime_minutes.is_some());
        assert!(!details.genres.is_empty());
        assert!(!details.directors.is_empty());
        assert!(!details.cast.is_empty());
        assert!(!details.recommendations.is_empty());
    }

    let series = client.details(TitleKind::Series, 1396).unwrap();
    assert!(series.backdrop.is_some());
    assert!(series.season_count.is_some());
    assert!(!series.cast.is_empty());
    assert!(!series.recommendations.is_empty());
    assert!(series.seasons.iter().any(|season| season.number == 1));
    let episodes = client.episodes(series.title.id, 1).unwrap();
    assert!(episodes.len() >= 3);
    for (episode, number) in episodes.iter().zip(1..=3) {
        assert_eq!(episode.number, number);
        assert!(!episode.name.is_empty());
        assert!(episode.runtime_minutes.is_some());
        assert!(episode.thumbnail.is_some());
    }
}

async fn search(
    server: &MockServer,
    query: &'static str,
    filter: SearchFilter,
) -> Result<Vec<Title>, SearchError> {
    blocking(server.uri(), image_base(server), V3_KEY, move |c| {
        c.search(query, filter)
    })
    .await
}

#[tokio::test(flavor = "multi_thread")]
async fn search_selects_endpoints_and_encodes_the_query_without_profile_parameters() {
    let server = MockServer::start().await;
    let query = "Café & acción";
    let movie = json!({
        "id": 42, "title": "Película", "media_type": "movie",
        "release_date": "2024-01-20", "poster_path": "/p1.jpg"
    });
    let series = json!({
        "id": 42, "name": "Serie", "media_type": "tv",
        "first_air_date": "2021-08-30", "poster_path": "/p2.jpg"
    });
    for (filter, endpoint, results, types) in [
        (
            SearchFilter::All,
            "/search/multi",
            json!([series, {"media_type": "person", "name": "Persona"}, movie]),
            vec![TitleKind::Series, TitleKind::Movie],
        ),
        (
            SearchFilter::Movies,
            "/search/movie",
            json!([movie]),
            vec![TitleKind::Movie],
        ),
        (
            SearchFilter::Series,
            "/search/tv",
            json!([series]),
            vec![TitleKind::Series],
        ),
    ] {
        Mock::given(method("GET"))
            .and(path(endpoint))
            .and(query_param("query", query))
            .and(query_param("language", "es-ES"))
            .and(query_param("include_adult", "false"))
            .and(query_param("api_key", V3_KEY))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({"results": results})))
            .expect(1)
            .mount(&server)
            .await;
        let titles = search(&server, query, filter).await.unwrap();
        assert_eq!(
            titles.iter().map(|title| title.kind).collect::<Vec<_>>(),
            types
        );
        for title in titles {
            let (name, year, poster) = match title.kind {
                TitleKind::Movie => ("Película", 2024, "p1.jpg"),
                TitleKind::Series => ("Serie", 2021, "p2.jpg"),
            };
            assert_eq!(title.id, 42);
            assert_eq!(title.name, name);
            assert_eq!(title.year, Some(year));
            assert_eq!(
                title.poster,
                Some(format!("{}/{poster}", image_base(&server)))
            );
        }
    }
    let requests = server.received_requests().await.unwrap();
    assert_eq!(requests.len(), 3);
    for request in requests {
        let raw_query = request.url.query().unwrap();
        assert!(raw_query.contains("query=Caf%C3%A9+%26+acci%C3%B3n"));
        assert_eq!(request.url.query_pairs().count(), 4);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn search_returns_an_empty_list_without_matches() {
    let server = MockServer::start().await;
    Mock::given(path("/search/multi"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"results": []})))
        .expect(1)
        .mount(&server)
        .await;
    assert!(
        search(&server, "Sin coincidencias", SearchFilter::All)
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn search_reports_http_errors_and_oversized_bodies_as_provider_errors() {
    let server = MockServer::start().await;
    for (query, response, attempts, error) in [
        (
            "Servicio no disponible",
            ResponseTemplate::new(503),
            3,
            MetadataError::Unavailable("estado HTTP 503".into()),
        ),
        (
            "Respuesta demasiado grande",
            ResponseTemplate::new(200).set_body_bytes(vec![b' '; 2 * 1024 * 1024 + 1]),
            1,
            MetadataError::InvalidResponse("la respuesta supera el límite de tamaño".into()),
        ),
    ] {
        Mock::given(path("/search/multi"))
            .and(query_param("query", query))
            .respond_with(response)
            .expect(attempts)
            .mount(&server)
            .await;
        assert_eq!(
            search(&server, query, SearchFilter::All).await,
            Err(SearchError::Provider(error))
        );
    }
}

#[test]
#[ignore = "requiere TMDB_API_KEY y acceso a TMDB"]
fn real_tmdb_search() {
    let client = TmdbClient::from_env().unwrap();
    for (query, filter, kind, id) in [
        ("Amélie", SearchFilter::All, TitleKind::Movie, 194),
        ("Amélie", SearchFilter::Movies, TitleKind::Movie, 194),
        (
            "Breaking Bad",
            SearchFilter::Series,
            TitleKind::Series,
            1396,
        ),
    ] {
        let titles = client.search(query, filter).unwrap();
        let title = titles
            .iter()
            .find(|title| (title.kind, title.id) == (kind, id))
            .unwrap();
        assert!(!title.name.is_empty());
        assert!(title.year.is_some());
        assert!(title.poster.is_some());
    }
}
