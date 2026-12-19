//! Pruebas de contrato del adaptador de addons contra un addon falso en 127.0.0.1.
//! El cliente es bloqueante, así que se usa dentro de `spawn_blocking`.
#![allow(clippy::unwrap_used)] // archivo de pruebas: unwrap es la aserción.

use application::{AddonError, AddonSource};
use domain::Addon;
use infra_addons::StremioAddons;
use serde_json::json;
use std::time::{Duration, Instant};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const MANIFEST: &str = "/secreto-del-usuario/manifest.json";

fn manifest(name: &str) -> serde_json::Value {
    json!({
        "id": "org.vttvbox.prueba",
        "version": "1.0.0",
        "name": name,
        "description": "Addon falso para pruebas",
        "resources": ["stream"],
        "types": ["movie"],
        "catalogs": []
    })
}

async fn fetch(url: String) -> Result<Addon, AddonError> {
    tokio::task::spawn_blocking(move || StremioAddons.fetch(&url))
        .await
        .unwrap()
}

async fn serve(response: ResponseTemplate, calls: u64) -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(MANIFEST))
        .respond_with(response)
        .expect(calls)
        .mount(&server)
        .await;
    server
}

#[tokio::test(flavor = "multi_thread")]
async fn valid_manifest_gives_the_addon_name() {
    let server = serve(
        ResponseTemplate::new(200).set_body_json(manifest(" Addon de prueba ")),
        1,
    )
    .await;
    let url = format!("{}{MANIFEST}", server.uri());
    let addon = fetch(url.clone()).await.unwrap();
    assert_eq!(
        addon,
        Addon {
            manifest_url: url,
            name: "Addon de prueba".into()
        }
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_web_page_is_not_an_addon() {
    let page = ResponseTemplate::new(200).set_body_string("<html><body>hola</body></html>");
    let server = serve(page, 1).await;
    let result = fetch(format!("{}{MANIFEST}", server.uri())).await;
    assert!(
        matches!(result, Err(AddonError::NotAnAddon(_))),
        "{result:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn json_that_is_not_a_manifest_is_not_an_addon() {
    let server = serve(
        ResponseTemplate::new(200).set_body_json(json!({"hola": 1})),
        1,
    )
    .await;
    let result = fetch(format!("{}{MANIFEST}", server.uri())).await;
    assert!(
        matches!(result, Err(AddonError::NotAnAddon(_))),
        "{result:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn manifest_without_name_is_rejected() {
    let server = serve(ResponseTemplate::new(200).set_body_json(manifest("  ")), 1).await;
    let result = fetch(format!("{}{MANIFEST}", server.uri())).await;
    assert!(
        matches!(result, Err(AddonError::NotAnAddon(_))),
        "{result:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn not_found_is_not_retried() {
    let server = serve(ResponseTemplate::new(404), 1).await;
    let result = fetch(format!("{}{MANIFEST}", server.uri())).await;
    assert!(
        matches!(result, Err(AddonError::NotAnAddon(_))),
        "{result:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn server_errors_are_retried_three_times() {
    let server = serve(ResponseTemplate::new(503), 3).await;
    let result = fetch(format!("{}{MANIFEST}", server.uri())).await;
    assert!(
        matches!(result, Err(AddonError::Unavailable(_))),
        "{result:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_transient_error_then_success_adds_the_addon() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(MANIFEST))
        .respond_with(ResponseTemplate::new(500))
        .up_to_n_times(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(MANIFEST))
        .respond_with(ResponseTemplate::new(200).set_body_json(manifest("Tras reintento")))
        .mount(&server)
        .await;
    let addon = fetch(format!("{}{MANIFEST}", server.uri())).await.unwrap();
    assert_eq!(addon.name, "Tras reintento");
}

#[tokio::test(flavor = "multi_thread")]
async fn oversized_response_is_rejected() {
    let body = "x".repeat(1024 * 1024 + 1);
    let server = serve(ResponseTemplate::new(200).set_body_string(body), 1).await;
    let result = fetch(format!("{}{MANIFEST}", server.uri())).await;
    assert!(
        matches!(result, Err(AddonError::NotAnAddon(_))),
        "{result:?}"
    );
}

/// RNF-04.1: con un addon que no responde, la espera total no pasa de 10 s (+1 s).
#[tokio::test(flavor = "multi_thread")]
async fn a_silent_addon_is_abandoned_after_ten_seconds() {
    let slow = ResponseTemplate::new(200)
        .set_body_json(manifest("Lento"))
        .set_delay(Duration::from_secs(30));
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path(MANIFEST))
        .respond_with(slow)
        .mount(&server)
        .await;
    let start = Instant::now();
    let result = fetch(format!("{}{MANIFEST}", server.uri())).await;
    let elapsed = start.elapsed();
    assert!(
        matches!(result, Err(AddonError::Unavailable(_))),
        "{result:?}"
    );
    assert!(elapsed < Duration::from_secs(11), "{elapsed:?}");
    assert!(elapsed >= Duration::from_secs(9), "{elapsed:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn network_errors_do_not_reveal_the_address() {
    // Puerto cerrado: un servidor que se arrancó y se apagó.
    let uri = {
        let server = MockServer::start().await;
        server.uri()
    };
    let result = fetch(format!("{uri}{MANIFEST}")).await;
    let message = result.unwrap_err().to_string();
    assert!(!message.contains("secreto-del-usuario"), "{message}");
}
