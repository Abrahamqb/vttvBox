//! Pruebas de contrato contra un Wikidata y un Commons falsos.
#![allow(clippy::unwrap_used)] // archivo de pruebas: unwrap es la aserción.

use super::*;
use serde_json::json;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

/// El cliente real apuntando al servidor falso, con un plazo corto.
async fn call<T: Send + 'static>(
    server: &MockServer,
    run: impl FnOnce(&WikimediaClient) -> T + Send + 'static,
) -> T {
    let base = server.uri();
    tokio::task::spawn_blocking(move || {
        let mut client = WikimediaClient::new().unwrap();
        client.sparql = format!("{base}/sparql");
        client.commons = format!("{base}/api.php");
        client.http = Client::builder()
            .timeout(Duration::from_millis(300))
            .user_agent(USER_AGENT)
            .redirect(closed_redirects())
            .build()
            .unwrap();
        run(&client)
    })
    .await
    .unwrap()
}

fn row(id: u32, name: &str, image: Option<&str>) -> Value {
    let mut row = json!({
        "person": {"value": format!("http://www.wikidata.org/entity/Q{id}")},
        "personLabel": {"value": name},
        "links": {"value": id.to_string()},
    });
    if let Some(image) = image {
        row["image"] = json!({"value":
            format!("http://commons.wikimedia.org/wiki/Special:FilePath/{image}")});
    }
    row
}

#[tokio::test(flavor = "multi_thread")]
async fn the_cast_skips_broken_rows_and_unnamed_people_and_decodes_file_names() {
    let server = MockServer::start().await;
    Mock::given(path("/sparql"))
        .and(header("user-agent", USER_AGENT))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"results": {"bindings": [
                row(2, "Ana Actriz", Some("Z.jpg")),
                row(2, "Ana Actriz", Some("Ana%20%26%20Bel%C3%A9n%2B1_a.jpg")),
                row(3, "Q123351", Some("x.jpg")),
                row(4, "Sin Foto", None),
                row(5, "Foto Rara", Some("a%7Cb.jpg")),
                {"personLabel": {"value": "Sin persona"}},
                7,
            ]}})),
        )
        .mount(&server)
        .await;

    let people = call(&server, |c| c.performers("tt0000001").unwrap()).await;

    let found: Vec<_> = people
        .iter()
        .map(|p| (p.name.as_str(), p.file.as_deref(), p.prominence))
        .collect();
    assert_eq!(
        found,
        [
            ("Ana Actriz", Some("Ana & Belén+1 a.jpg"), 2),
            ("Sin Foto", None, 4),
            ("Foto Rara", None, 5),
        ]
    );
    let request = &server.received_requests().await.unwrap()[0];
    let query = request
        .url
        .query_pairs()
        .find(|p| p.0 == "query")
        .unwrap()
        .1;
    assert!(query.contains("wdt:P345 \"tt0000001\""));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_identifier_that_is_not_imdb_is_never_sent() {
    let server = MockServer::start().await;
    let refused = call(&server, |c| c.performers("tt1\" } #").is_err()).await;
    assert!(refused);
    assert!(server.received_requests().await.unwrap().is_empty());
}

fn info(license: &str, url: &str, artist: &str) -> Value {
    json!([{
        "thumburl": "https://thumb.wikimedia.org/a/250px-a.jpg?utm_source=x",
        "descriptionurl": "https://commons.wikimedia.org/wiki/File:a.jpg",
        "extmetadata": {
            "LicenseShortName": {"value": license},
            "LicenseUrl": {"value": url},
            "Artist": {"value": artist},
        }
    }])
}

#[tokio::test(flavor = "multi_thread")]
async fn only_photos_that_can_be_credited_are_returned_in_the_asked_order() {
    let server = MockServer::start().await;
    let by = "http://creativecommons.org/licenses/by/4.0";
    let mut elsewhere = info("CC BY 4.0", by, "A");
    elsewhere[0]["thumburl"] = json!("https://example.com/a.jpg");
    Mock::given(method("GET"))
        .and(path("/api.php"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"query": {
            "normalized": [{"from": "File:a_b.jpg", "to": "File:a b.jpg"}],
            "pages": [
                {"title": "File:sin autor.jpg", "imageinfo": info("CC BY 4.0", by, "  ")},
                {"title": "File:sin licencia.jpg", "imageinfo": info("", by, "A")},
                {"title": "File:sin enlace.jpg", "imageinfo": info("CC BY 4.0", "", "A")},
                {"title": "File:enlace ajeno.jpg",
                 "imageinfo": info("CC BY 4.0", "https://example.com/l", "A")},
                {"title": "File:ajena.jpg", "imageinfo": elsewhere},
                {"title": "File:no existe.jpg", "missing": true},
                {"title": "File:publica.jpg", "imageinfo": info("Public domain", "", "")},
                {"title": "File:a b.jpg", "imageinfo": info("CC BY 4.0", by,
                    "<bdi><a href=\"x\">Elena &amp; Co</a></bdi>\n<span>(foto)</span>")},
            ]
        }})))
        .mount(&server)
        .await;
    let files = [
        "a_b.jpg",
        "sin autor.jpg",
        "sin licencia.jpg",
        "sin enlace.jpg",
        "enlace ajeno.jpg",
        "ajena.jpg",
        "no existe.jpg",
        "publica.jpg",
        "nunca devuelta.jpg",
    ]
    .map(String::from);

    let portraits = call(&server, move |c| c.portraits(&files).unwrap()).await;

    let shown: Vec<_> = portraits.iter().map(Option::is_some).collect();
    assert_eq!(
        shown,
        [true, false, false, false, false, false, false, true, false]
    );
    let first = portraits[0].as_ref().unwrap();
    assert_eq!(first.url, "https://thumb.wikimedia.org/a/250px-a.jpg");
    assert_eq!(first.credit.author, "Elena & Co (foto)");
    assert_eq!(
        first.credit.license_url,
        "https://creativecommons.org/licenses/by/4.0"
    );
    let public = &portraits[7].as_ref().unwrap().credit;
    assert_eq!(public.author, "Autor no indicado");
    assert_eq!(public.license_url, public.source_url);
}

#[tokio::test(flavor = "multi_thread")]
async fn empty_broken_and_foreign_answers_do_not_give_people() {
    for (response, ok) in [
        (
            ResponseTemplate::new(200).set_body_json(json!({"results": {"bindings": []}})),
            true,
        ),
        (ResponseTemplate::new(200).set_body_string("<html>"), false),
        (
            ResponseTemplate::new(302).insert_header("location", "https://example.com/x"),
            false,
        ),
        (
            ResponseTemplate::new(200).set_delay(Duration::from_secs(2)),
            false,
        ),
    ] {
        let server = MockServer::start().await;
        Mock::given(path("/sparql"))
            .respond_with(response)
            .mount(&server)
            .await;
        let people = call(&server, |c| c.performers("tt0000001")).await;
        assert_eq!(people.is_ok_and(|p| p.is_empty()), ok);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_request_to_wait_is_obeyed_without_insisting() {
    for response in [
        ResponseTemplate::new(429),
        ResponseTemplate::new(429).insert_header("retry-after", "120"),
        ResponseTemplate::new(503).insert_header("retry-after", "120"),
    ] {
        let server = MockServer::start().await;
        Mock::given(path("/sparql"))
            .respond_with(response)
            .expect(1)
            .mount(&server)
            .await;
        call(&server, |c| {
            assert!(c.performers("tt0000001").is_err());
            // Ni la consulta siguiente ni las de Commons salen mientras dure.
            assert!(c.performers("tt0000002").is_err());
            assert!(c.portraits(&["a.jpg".into()]).is_err());
        })
        .await;
        assert_eq!(server.received_requests().await.unwrap().len(), 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_photo_outside_the_closed_list_is_never_requested() {
    let server = MockServer::start().await;
    let outside = format!("{}/a.jpg", server.uri());
    assert!(call(&server, move |c| c.photo(&outside).is_err()).await);
    assert!(server.received_requests().await.unwrap().is_empty());
}
