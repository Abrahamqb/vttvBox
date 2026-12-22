//! Pruebas de contrato del adaptador de Cinemeta contra un servidor falso.
#![allow(clippy::unwrap_used)] // archivo de pruebas: unwrap es la aserción.

use super::*;
use application::{MetadataSource, SettingsError};
use serde_json::{Value, json};
use std::sync::Mutex;
use std::time::Duration;
use wiremock::matchers::{path, path_regex};
use wiremock::{Mock, MockServer, ResponseTemplate};

#[derive(Default)]
struct Index {
    ids: Mutex<Vec<(TitleKind, u64, String)>>,
    saved: Vec<(TitleKind, u64, &'static str)>,
}

impl MetadataStore for Index {
    fn source(&self) -> Result<MetadataSource, SettingsError> {
        Ok(MetadataSource::Cinemeta)
    }
    fn select(&self, _: MetadataSource) -> Result<(), SettingsError> {
        Ok(())
    }
    fn lookup(&self, kind: TitleKind, id: u64) -> Result<Option<String>, SettingsError> {
        let ids = self.ids.lock().unwrap();
        let found = ids.iter().find(|row| row.0 == kind && row.1 == id);
        Ok(found.map(|row| row.2.clone()))
    }
    fn id_for(&self, kind: TitleKind, imdb: &str) -> Result<Option<u64>, SettingsError> {
        let ids = self.ids.lock().unwrap();
        let found = ids.iter().find(|row| row.0 == kind && row.2 == imdb);
        Ok(found.map(|row| row.1))
    }
    fn saved_name(&self, kind: TitleKind, id: u64) -> Result<Option<String>, SettingsError> {
        let found = self.saved.iter().find(|row| row.0 == kind && row.1 == id);
        Ok(found.map(|row| row.2.to_owned()))
    }
    fn saved_by_poster(&self, _: &str) -> Result<Option<(TitleKind, u64)>, SettingsError> {
        Ok(None)
    }
    fn remember(&self, kind: TitleKind, id: u64, imdb: &str) -> Result<bool, SettingsError> {
        let mut ids = self.ids.lock().unwrap();
        match ids
            .iter()
            .find(|row| row.0 == kind && (row.1 == id || row.2 == imdb))
        {
            Some(row) => Ok(row.1 == id && row.2 == imdb),
            None => {
                ids.push((kind, id, imdb.to_owned()));
                Ok(true)
            }
        }
    }
}

async fn serve(server: &MockServer, route: &str, body: Value) {
    Mock::given(path(route))
        .respond_with(ResponseTemplate::new(200).set_body_json(body))
        .mount(server)
        .await;
}

async fn server() -> MockServer {
    let server = MockServer::start().await;
    let catalog = |kind: &str| {
        json!({"id": "top", "type": kind, "extra": [
            {"name": "genre", "options": ["Action", "Drama"]}, {"name": "search"}, {"name": "skip"}
        ]})
    };
    serve(
        &server,
        "/manifest.json",
        json!({"id": "com.linvo.cinemeta", "resources": ["catalog", "meta", "addon_catalog"],
               "catalogs": [catalog("movie"), catalog("series")]}),
    )
    .await;
    server
}

async fn call<T: Send + 'static>(
    server: &MockServer,
    index: Arc<Index>,
    run: impl FnOnce(&CinemetaClient) -> T + Send + 'static,
) -> T {
    let base = server.uri();
    tokio::task::spawn_blocking(move || {
        let mut client = CinemetaClient::new(index).unwrap();
        client.base = base;
        client.http = Client::builder()
            .timeout(Duration::from_millis(300))
            .build()
            .unwrap();
        run(&client)
    })
    .await
    .unwrap()
}

fn card(imdb: &str, name: &str, tmdb: Option<u64>) -> Value {
    json!({"id": imdb, "imdb_id": imdb, "type": "movie", "name": name, "moviedb_id": tmdb,
           "releaseInfo": "1972", "description": "Sinopsis", "genres": ["Drama"],
           "poster": format!("https://images.metahub.space/poster/small/{imdb}/img")})
}

#[tokio::test(flavor = "multi_thread")]
async fn a_broken_card_or_a_foreign_cover_does_not_spoil_the_page() {
    let server = server().await;
    let mut foreign = card("tt0000002", "Ajena", Some(2));
    foreign["poster"] = json!("https://example.com/a.jpg");
    serve(
        &server,
        "/catalog/movie/top.json",
        json!({"metas": [
            card("tt0068646", "El padrino", Some(238)),
            {"id": 7, "name": ["no"]},
            card("no-imdb", "Mala", Some(3)),
            foreign,
        ]}),
    )
    .await;
    let index = Arc::new(Index::default());
    let page = call(&server, index, |c| {
        c.discover(TitleKind::Movie, None, NonZeroU16::MIN).unwrap()
    })
    .await;
    let titles: Vec<_> = page.entries.iter().map(|e| &e.title).collect();
    assert_eq!(titles.len(), 2);
    assert_eq!(
        (titles[0].id, titles[0].year, page.next_page),
        (238, Some(1972), None)
    );
    assert_eq!(page.entries[0].primary_genre_id, Some(2));
    assert_eq!(titles[1].poster, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn search_learns_the_tmdb_identity_from_the_sheet_or_derives_one_from_imdb() {
    let server = server().await;
    Mock::given(path_regex("^/catalog/movie/top/search="))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"metas": [
            card("tt0068646", "El padrino", None),
            card("tt0000009", "Sin TMDB", None),
        ]})))
        .mount(&server)
        .await;
    serve(
        &server,
        "/meta/movie/tt0068646.json",
        json!({"meta": card("tt0068646", "El padrino", Some(238))}),
    )
    .await;
    serve(
        &server,
        "/meta/movie/tt0000009.json",
        json!({"meta": card("tt0000009", "Sin TMDB", None)}),
    )
    .await;
    let index = Arc::new(Index::default());
    let (ids, imdb) = call(&server, index, |c| {
        let search = || c.search("el padrino", SearchFilter::Movies).unwrap();
        let ids: Vec<u64> = search().iter().map(|t| t.id).collect();
        assert_eq!(ids, search().iter().map(|t| t.id).collect::<Vec<_>>());
        (ids.clone(), c.imdb_id(TitleKind::Movie, ids[1]).unwrap())
    })
    .await;
    assert_eq!(ids[0], 238);
    assert!(!is_tmdb_id(ids[1]));
    assert_eq!(imdb.as_deref(), Some("tt0000009"));
    let requests = server.received_requests().await.unwrap();
    let sheets = requests
        .iter()
        .filter(|r| r.url.path().starts_with("/meta/"))
        .count();
    assert_eq!(sheets, 2, "cada ficha se consulta una sola vez");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_title_saved_with_tmdb_is_recognised_by_its_name_and_identity() {
    let server = server().await;
    Mock::given(path_regex("^/catalog/movie/top/search="))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"metas": [
            card("tt0000001", "Otra", None),
            card("tt0068646", "The Godfather", None),
        ]})))
        .mount(&server)
        .await;
    for (imdb, tmdb) in [("tt0000001", 1), ("tt0068646", 238)] {
        serve(
            &server,
            &format!("/meta/movie/{imdb}.json"),
            json!({"meta": card(imdb, "Ficha", Some(tmdb))}),
        )
        .await;
    }
    let index = Arc::new(Index {
        saved: vec![(TitleKind::Movie, 238, "El padrino")],
        ..Index::default()
    });
    let (saved, unknown) = call(&server, index, |c| {
        (
            c.details(TitleKind::Movie, 238).unwrap(),
            c.imdb_id(TitleKind::Movie, 999).unwrap(),
        )
    })
    .await;
    assert_eq!(saved.title.id, 238);
    assert_eq!(unknown, None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_sparse_series_sheet_has_seasons_and_episodes_without_thumbnails() {
    let server = server().await;
    serve(
        &server,
        "/meta/series/tt0903747.json",
        json!({"meta": {"id": "tt0903747", "type": "series", "name": "Breaking Bad",
            "runtime": 49, "cast": null, "videos": null}}),
    )
    .await;
    serve(
        &server,
        "/meta/series/tt0000005.json",
        json!({"meta": {"id": "tt0000005", "type": "series", "name": "Otra", "runtime": "49 min",
        "cast": ["Alguien"], "videos": [
            {"id": "tt0000005:0:1", "season": 0, "episode": 1},
            {"id": "tt0000005:1:1", "season": 1, "number": 1, "released": "2008-01-21T05:00:00Z",
             "thumbnail": "https://episodes.metahub.space/tt0000005/1/1/w780.jpg"},
            {"season": "uno", "episode": 2},
            {"id": "tt9999999:1:3", "season": 1, "episode": 3},
        ]}}),
    )
    .await;
    let index = Arc::new(Index::default());
    index.remember(TitleKind::Series, 5, "tt0000005").unwrap();
    index
        .remember(TitleKind::Series, 1396, "tt0903747")
        .unwrap();
    let (broken, sheet, first) = call(&server, index, |c| {
        (
            c.details(TitleKind::Series, 1396),
            c.details(TitleKind::Series, 5).unwrap(),
            c.episodes(5, 1).unwrap(),
        )
    })
    .await;
    // Un campo con un tipo inesperado es un error tranquilo, no un pánico.
    assert!(matches!(broken, Err(Error::InvalidResponse(_))));
    assert_eq!(sheet.runtime_minutes, Some(49));
    assert_eq!(sheet.seasons[0].name, "Especiales");
    assert_eq!(sheet.season_count, Some(1));
    assert!(sheet.recommendations.is_empty() && sheet.cast[0].portrait.is_none());
    assert_eq!(first.len(), 1);
    assert!(first[0].aired && first[0].thumbnail.is_none());
}

#[tokio::test(flavor = "multi_thread")]
async fn oversized_failing_slow_and_mistyped_answers_are_errors() {
    for (response, attempts) in [
        (
            ResponseTemplate::new(200).set_body_bytes(vec![b' '; 3 * 1024 * 1024]),
            1,
        ),
        (ResponseTemplate::new(503), 3),
        (
            ResponseTemplate::new(200).set_delay(Duration::from_secs(2)),
            3,
        ),
        (
            ResponseTemplate::new(200).set_body_json(json!({"metas": "no"})),
            1,
        ),
        (
            ResponseTemplate::new(302).insert_header("location", "https://example.com/x"),
            1,
        ),
    ] {
        let server = server().await;
        Mock::given(path("/catalog/movie/top.json"))
            .respond_with(response)
            .expect(attempts)
            .mount(&server)
            .await;
        let index = Arc::new(Index::default());
        let result = call(&server, index, |c| {
            // La política real: no sigue un salto fuera de la lista.
            let http = Client::builder()
                .timeout(Duration::from_millis(300))
                .redirect(closed_redirects())
                .build()
                .unwrap();
            let client = CinemetaClient {
                http,
                base: c.base.clone(),
                manifest: OnceLock::new(),
                ids: c.ids.clone(),
            };
            client.list(TitleKind::Movie)
        })
        .await;
        assert!(result.is_err(), "{result:?}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cover_outside_the_closed_list_is_never_requested() {
    let server = server().await;
    let outside = format!("{}/a.jpg", server.uri());
    let index = Arc::new(Index::default());
    let result = call(&server, index, move |c| c.poster(&outside)).await;
    assert!(result.is_err());
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn genres_are_shown_in_spanish_and_asked_for_in_english() {
    let server = server().await;
    let mut sheet = card("tt0068646", "Jack O&apos;Connell", Some(238));
    sheet["genres"] = json!(["Action", "Nuevo género"]);
    sheet["description"] = json!("&quot;Uno&quot; &amp;lt; &#39;dos&#39; & tres &gt; &raro;");
    sheet["cast"] = json!(["Jack O&apos;Connell"]);
    sheet["director"] = json!(["A &amp; B"]);
    serve(
        &server,
        "/catalog/movie/top/genre=Action.json",
        json!({"metas": [sheet.clone()]}),
    )
    .await;
    serve(
        &server,
        "/meta/movie/tt0068646.json",
        json!({"meta": sheet}),
    )
    .await;
    let index = Arc::new(Index::default());
    let (genres, page, details) = call(&server, index, |c| {
        let genres = c.genres(TitleKind::Movie).unwrap();
        let page = c
            .discover(TitleKind::Movie, Some(genres[0].id), NonZeroU16::MIN)
            .unwrap();
        (genres, page, c.details(TitleKind::Movie, 238).unwrap())
    })
    .await;
    let names: Vec<_> = genres.iter().map(|g| (g.id, g.name.as_str())).collect();
    assert_eq!(names, [(1, "Acción"), (2, "Drama")]);
    assert_eq!(page.entries[0].primary_genre_id, Some(1));
    assert_eq!(details.genres, ["Acción", "Nuevo género"]);
    assert_eq!(details.title.name, "Jack O'Connell");
    assert_eq!(details.title.synopsis, "\"Uno\" &lt; 'dos' & tres > &raro;");
    assert_eq!(details.cast[0].name, "Jack O'Connell");
    assert_eq!(details.directors, ["A & B"]);
}
