//! Pruebas de contrato contra un TheIntroDB falso.
#![allow(clippy::unwrap_used)] // archivo de pruebas: unwrap es la aserción.

use super::*;
use serde_json::{Value, json};
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn find(server: &MockServer, target: StreamTarget) -> Result<Vec<Intro>, Error> {
    let media = format!("{}/v4/media", server.uri());
    tokio::task::spawn_blocking(move || {
        let mut client = IntroDbClient::new().unwrap();
        client.media = media;
        client.http = Client::builder()
            .timeout(Duration::from_millis(300))
            .build()
            .unwrap();
        client.find(&target, 2880.5)
    })
    .await
    .unwrap()
}

async fn answers(reply: ResponseTemplate) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/v4/media"))
        .respond_with(reply)
        .mount(&server)
        .await;
    server
}

fn json_reply(body: Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

fn movie() -> StreamTarget {
    StreamTarget::Movie {
        imdb_id: "tt0000001".into(),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_episode_is_asked_with_its_numbers_and_its_length() {
    let server = MockServer::start().await;
    Mock::given(path("/v4/media"))
        .and(query_param("imdb_id", "tt0000001"))
        .and(query_param("season", "1"))
        .and(query_param("episode", "2"))
        .and(query_param("duration_ms", "2880500"))
        .respond_with(json_reply(json!({
            "tvdb_id": 1, "type": "tv", "season": 1, "episode": 2,
            "intro": [{"start_ms": 314499, "end_ms": 331126}],
            "credits": [{"start_ms": 2848809, "end_ms": null}],
        })))
        .expect(1)
        .mount(&server)
        .await;
    let target = StreamTarget::Episode {
        imdb_id: "tt0000001".into(),
        season: 1,
        episode: 2,
    };
    let expected = Intro {
        start_secs: 314.499,
        end_secs: 331.126,
    };
    assert_eq!(find(&server, target).await, Ok(vec![expected]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_movie_goes_without_numbers_and_impossible_intros_are_dropped() {
    let server = answers(json_reply(json!({"type": "movie", "intro": [
        {"start_ms": null, "end_ms": 40000},
        {"start_ms": null, "end_ms": 0},
        {"start_ms": 1000, "end_ms": null},
        {"start_ms": 90000, "end_ms": 60000},
        {"start_ms": 0, "end_ms": 3600000},
    ]})))
    .await;
    let expected = Intro {
        start_secs: 0.,
        end_secs: 40.,
    };
    assert_eq!(find(&server, movie()).await, Ok(vec![expected]));
    let request = &server.received_requests().await.unwrap()[0];
    let names: Vec<_> = request.url.query_pairs().map(|(name, _)| name).collect();
    assert_eq!(names, ["imdb_id", "duration_ms"]);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unknown_title_or_one_without_intro_is_not_an_error() {
    let missing = ResponseTemplate::new(404).set_body_json(json!({"code": "no_submissions"}));
    for reply in [missing, json_reply(json!({"type": "movie"}))] {
        let server = answers(reply).await;
        assert_eq!(find(&server, movie()).await, Ok(Vec::new()));
        assert_eq!(server.received_requests().await.unwrap().len(), 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn failures_are_errors_that_do_not_say_what_was_asked() {
    for reply in [
        ResponseTemplate::new(500),
        ResponseTemplate::new(429),
        ResponseTemplate::new(200).set_body_string("<html>"),
        json_reply(json!({"intro": []})).set_delay(Duration::from_secs(1)),
    ] {
        let server = answers(reply).await;
        let error = find(&server, movie()).await.unwrap_err().to_string();
        assert!(
            !error.contains("tt0000001") && !error.contains("http://"),
            "{error}"
        );
    }
}

/// Solo para observar el servicio real: `cargo test -p infra-meta -- --ignored theintrodb`.
#[test]
#[ignore = "usa la red"]
fn theintrodb_answers_for_a_movie_and_an_episode() {
    let client = IntroDbClient::new().unwrap();
    let episode = StreamTarget::Episode {
        imdb_id: "tt0903747".into(),
        season: 1,
        episode: 2,
    };
    let movie = StreamTarget::Movie {
        imdb_id: "tt0133093".into(),
    };
    for (target, duration) in [(episode, 2900.), (movie, 8178.)] {
        assert!(!client.find(&target, duration).unwrap().is_empty());
    }
}
