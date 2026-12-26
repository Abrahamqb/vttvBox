use super::*;
use crate::app::AppRoot;
use crate::compose::StoreServices;
use crate::player::{
    controls,
    view::tests::{Call, FakePlayer},
};
use crate::screens::library::{ActiveLibrary, LibrarySession};
use application::{
    AddonStore, ConnectionMonitor, FoundSubtitle, Intro, IntroFinder, LinkProbe, ManageAddons,
    ManageProfiles, ManageProgress, MetadataProvider, PlaybackInfo, PlaybackState, SavedTitle,
    SpeedSample, StreamError, StreamProvider, StreamTarget, SubtitleFinder, Track,
};
use domain::{Addon, Episode, Profile, ProfileId, Stream, StreamSource, Subtitle, TitleDetails};
use gpui::{Modifiers, TestAppContext, VisualTestContext, size};
use infra_store::SqliteStore;
use std::{path::Path, time::Duration};

struct Sources;

impl LinkProbe for Sources {
    fn sample(&self, _: &str) -> Result<SpeedSample, MetadataError> {
        Err(MetadataError::Unauthorized)
    }
}

impl MetadataProvider for Sources {
    fn list(&self, _: TitleKind) -> Result<Vec<Title>, MetadataError> {
        Ok(Vec::new())
    }

    fn poster(&self, _: &str) -> Result<Vec<u8>, MetadataError> {
        Err(MetadataError::Unauthorized)
    }

    fn imdb_id(&self, _: TitleKind, _: u64) -> Result<Option<String>, MetadataError> {
        Ok(Some("tt0000001".into()))
    }

    fn details(&self, _: TitleKind, _: u64) -> Result<TitleDetails, MetadataError> {
        Err(MetadataError::Unauthorized)
    }

    fn episodes(&self, _: u64, _: u16) -> Result<Vec<Episode>, MetadataError> {
        Ok(Vec::new())
    }
}

/// Todo tiene intro, salvo un vídeo de más de 1000 s, con el que el servicio falla.
#[derive(Default)]
struct Intros(std::sync::Mutex<Vec<(StreamTarget, f64)>>);

impl IntroFinder for Intros {
    fn find(&self, target: &StreamTarget, duration: f64) -> Result<Vec<Intro>, MetadataError> {
        self.0.lock().unwrap().push((target.clone(), duration));
        if duration > 1000. {
            return Err(MetadataError::Unavailable("estado HTTP 500".into()));
        }
        Ok(vec![Intro {
            start_secs: 0.,
            end_secs: 30.,
        }])
    }
}

impl StreamProvider for Sources {
    fn streams(
        &self,
        _: &Addon,
        _: &StreamTarget,
        _: Duration,
    ) -> Result<Vec<Stream>, StreamError> {
        let plain = Stream {
            addon: "Addon de prueba".into(),
            name: "MP4".into(),
            description: String::new(),
            source: StreamSource::Url("https://example.invalid/fixture.mp4".into()),
            size_bytes: None,
            binge_group: None,
            subtitles: Vec::new(),
        };
        let subtitled = Stream {
            subtitles: vec![spanish()],
            ..plain.clone()
        };
        Ok(vec![plain, subtitled])
    }

    fn subtitle(&self, _: &Subtitle, _: Duration) -> Result<String, StreamError> {
        Ok(String::new())
    }

    fn subtitles(
        &self,
        _: &Addon,
        _: &StreamTarget,
        _: Duration,
    ) -> Result<Vec<FoundSubtitle>, StreamError> {
        Ok(Vec::new())
    }
}

fn spanish() -> Subtitle {
    Subtitle {
        url: "https://example.invalid/1".into(),
        lang: "spa".into(),
    }
}

impl SubtitleFinder for Sources {
    fn find(&self, _: &StreamTarget, _: Duration) -> Result<Vec<FoundSubtitle>, StreamError> {
        Ok(vec![FoundSubtitle {
            file_name: String::new(),
            subtitle: spanish(),
        }])
    }
}

fn services() -> (
    Services,
    Arc<FakePlayer>,
    ManageProgress,
    Profile,
    ProfileId,
) {
    let store = Arc::new(SqliteStore::open(Path::new(":memory:")).unwrap());
    let profiles = ManageProfiles::new(store.clone());
    let profile = profiles.create("Ana").unwrap();
    let other = profiles.create("Luis").unwrap().id;
    // Ya contestaron la pregunta del idioma.
    let settings = ManageSettings::new(store.clone());
    for id in [profile.id, other] {
        settings.set_source_prefs(id, Default::default()).unwrap();
    }
    store
        .save(&Addon {
            name: "Addon de prueba".into(),
            manifest_url: "https://example.invalid/manifest.json".into(),
            version: Some("1.0.0".into()),
            resources: Vec::new(),
            types: Vec::new(),
        })
        .unwrap();
    let progress = ManageProgress::new(store.clone());
    let player = Arc::new(FakePlayer::default());
    let sources = Arc::new(Sources);
    let streams = ListStreams::new(
        sources.clone(),
        store.clone(),
        sources.clone(),
        Arc::new(ConnectionMonitor::new(sources)),
    )
    .with_fallback_subtitles(Arc::new(Sources));
    let services = Services {
        catalog: Err("sin catálogo".into()),
        discover: Err("sin catálogo".into()),
        search: Err("sin búsqueda".into()),
        store: Ok(StoreServices {
            setup: None,
            collections: application::ManageCollections::new(store.clone()),
            addons: ManageAddons::new(Arc::new(infra_addons::StremioAddons), store.clone()),
            profiles,
            progress: progress.clone(),
            languages: store.clone(),
            settings,
            storage: None,
            streams: Ok(streams),
        }),
        player: Ok(player.clone()),
        torrents: Err("sin motor".into()),
    };
    (services, player, progress, profile, other)
}

fn open(
    cx: &mut TestAppContext,
) -> (
    Entity<CatalogView>,
    Arc<FakePlayer>,
    ManageProgress,
    ProfileId,
    ProfileId,
    &mut VisualTestContext,
) {
    let (services, player, progress, profile, other) = services();
    cx.update(|cx| {
        cx.bind_keys(input::actions::bindings());
        cx.bind_keys(controls::bindings());
    });
    let id = profile.id;
    let (catalog, cx) = cx.add_window_view(|_, cx| CatalogView::new(services, profile, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    (catalog, player, progress, id, other, cx)
}

fn click(key: &str, cx: &mut VisualTestContext) {
    let at = cx.update(|_, cx| input::center_for_test(key, cx));
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

fn visible(key: &str, cx: &mut VisualTestContext) -> bool {
    cx.update(|_, cx| input::is_painted_for_test(key, cx))
}

fn sample(player: &FakePlayer, state: PlaybackState, position: f64, duration: f64) {
    *player.info.lock().unwrap() = PlaybackInfo {
        state,
        position_secs: Some(position),
        duration_secs: Some(duration),
        ..PlaybackInfo::default()
    };
}

fn movie(id: u64) -> Title {
    Title {
        original_language: None,
        id,
        kind: TitleKind::Movie,
        name: format!("Película de prueba {id}"),
        synopsis: String::new(),
        year: None,
        poster: None,
    }
}

/// CA-101.2, CA-101.5 y CA-102.2: se pregunta una vez, un fallo no se nota y apagado no se pregunta.
#[gpui::test]
fn the_intro_is_asked_once_and_neither_a_failure_nor_the_switch_stops_the_video(
    cx: &mut TestAppContext,
) {
    let (mut services, player, _, profile, _) = services();
    let intros = Arc::new(Intros::default());
    let store = services.store.as_mut().unwrap();
    store.streams = store.streams.clone().map(|s| s.with_intros(intros.clone()));
    cx.update(|cx| {
        cx.bind_keys(input::actions::bindings());
        cx.bind_keys(controls::bindings());
    });
    let (catalog, cx) = cx.add_window_view(|_, cx| CatalogView::new(services, profile, cx));
    cx.simulate_resize(size(px(1100.), px(760.)));
    // Película (otra cada vez, para no retomar), duración, si está encendido, si sale el botón y cuántas veces se ha preguntado.
    for (id, duration, on, offered, asked) in [
        (1, 600., true, true, 1),
        (2, 6000., true, false, 2),
        (3, 600., false, false, 2),
    ] {
        cx.update(|_, cx| cx.set_global(SkipIntros(on)));
        let title = movie(id);
        cx.update(|window, cx| catalog.update(cx, |view, cx| view.open(title, window, cx)));
        cx.run_until_parked();
        click("movie/play", cx);
        click("sources/row/0-0", cx);
        let Some(Opened::Movie(opened)) = catalog.read_with(cx, |view, _| view.opened.clone())
        else {
            panic!("la ficha sigue abierta");
        };
        let playback = opened
            .read_with(cx, |movie, _| movie.playback().cloned())
            .unwrap();
        sample(&player, PlaybackState::Playing, 5., duration);
        crate::player::view::tests::frame(&playback, &player, cx);
        player.calls.lock().unwrap().clear();
        cx.executor().advance_clock(Duration::from_secs(1));
        cx.run_until_parked();
        assert_eq!(cx.debug_bounds("player-skip-intro").is_some(), offered);
        assert_eq!(intros.0.lock().unwrap().len(), asked);
        playback.read_with(cx, |view, _| {
            assert_eq!(view.info.state, PlaybackState::Playing);
            assert_eq!(view.status(), None);
        });
        let calls = player.calls.lock().unwrap();
        assert!(
            !calls
                .iter()
                .any(|call| matches!(call, Call::Pause(_) | Call::Seek(_) | Call::Stop))
        );
        drop(calls);
        catalog.update(cx, |view, cx| view.close(cx));
        cx.run_until_parked();
    }
    let imdb_id = "tt0000001".to_owned();
    assert_eq!(
        intros.0.lock().unwrap()[0],
        (StreamTarget::Movie { imdb_id }, 600.)
    );
}

/// HU-41: el respaldo espera a conocer las pistas del medio y solo actúa si no trae ninguna.
#[gpui::test]
fn fallback_subtitles_are_added_only_when_the_media_has_none(cx: &mut TestAppContext) {
    let (catalog, player, _, _, _, cx) = open(cx);
    let title = movie(1);
    cx.update(|window, cx| catalog.update(cx, |view, cx| view.open(title, window, cx)));
    cx.run_until_parked();
    let added = Call::AddSubtitle(Some("es".into()), Some("OpenSubtitles".into()));
    let count = |player: &FakePlayer| {
        let calls = player.calls.lock().unwrap();
        calls.iter().filter(|call| **call == added).count()
    };
    let wait = |cx: &mut VisualTestContext| {
        cx.executor().advance_clock(Duration::from_secs(2));
        cx.run_until_parked();
    };
    click("movie/play", cx);
    click("sources/row/0-0", cx);
    wait(cx);
    assert_eq!(count(&player), 0, "el medio aún no ha cargado");
    sample(&player, PlaybackState::Playing, 1., 600.);
    player.info.lock().unwrap().subtitle_tracks = vec![Track {
        id: 1,
        lang: None,
        title: None,
        selected: false,
        external: false,
        forced: false,
        hearing_impaired: false,
        visual_impaired: false,
    }];
    wait(cx);
    player.info.lock().unwrap().subtitle_tracks.clear();
    wait(cx);
    assert_eq!(count(&player), 0, "el medio ya traía subtítulos");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    click("sources/row/0-0", cx);
    sample(&player, PlaybackState::Playing, 1., 600.);
    wait(cx);
    wait(cx);
    assert_eq!(count(&player), 1);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    click("sources/row/0-1", cx);
    sample(&player, PlaybackState::Playing, 1., 600.);
    wait(cx);
    wait(cx);
    assert_eq!(count(&player), 1, "el addon ya traía subtítulos");
    let from_addon = Call::AddSubtitle(Some("spa".into()), None);
    assert!(player.calls.lock().unwrap().contains(&from_addon));
}

#[gpui::test]
fn exit_saves_latest_position_and_resume_waits_for_a_fresh_source(cx: &mut TestAppContext) {
    let (catalog, player, progress, profile, other, cx) = open(cx);
    click("shell/library", cx);
    assert!(!visible("continue/0", cx));
    assert!(cx.debug_bounds("continue-row").is_none());
    let title = movie(1);
    cx.update(|window, cx| catalog.update(cx, |view, cx| view.open(title, window, cx)));
    cx.run_until_parked();
    click("movie/play", cx);
    click("sources/row/0-0", cx);
    sample(&player, PlaybackState::Playing, 297., 600.);
    cx.executor().advance_clock(Duration::from_secs(5));
    assert_eq!(
        progress.continue_watching(profile).unwrap()[0].position_secs,
        297.
    );
    sample(&player, PlaybackState::Playing, 303., 600.);
    cx.simulate_keystrokes("escape escape escape");
    assert_eq!(
        progress.continue_watching(profile).unwrap()[0].position_secs,
        303.
    );
    assert!(progress.continue_watching(other).unwrap().is_empty());
    assert!(visible("continue/0", cx));
    assert!(cx.debug_bounds("progress-bar").is_some());

    // CA-79.1: la tarjeta retoma con la última fuente, sin ficha ni lista.
    player.calls.lock().unwrap().clear();
    click("continue/0", cx);
    assert!(player.calls.lock().unwrap().contains(&Call::Load));
    sample(&player, PlaybackState::Loading, 0., 600.);
    cx.executor().advance_clock(Duration::from_secs(1));
    assert!(!player.calls.lock().unwrap().contains(&Call::Seek(303.)));
    sample(&player, PlaybackState::Paused, 0.2, 600.);
    cx.executor().advance_clock(Duration::from_millis(200));
    assert!(player.calls.lock().unwrap().contains(&Call::Seek(303.)));
    cx.executor().advance_clock(Duration::from_secs(5));
    assert_eq!(
        progress.continue_watching(profile).unwrap()[0].position_secs,
        303.,
        "el guardado periódico espera a que el salto se refleje"
    );
    cx.simulate_keystrokes("escape");
    assert_eq!(
        progress.continue_watching(profile).unwrap()[0].position_secs,
        303.,
        "salir antes de que el salto se refleje conserva el avance"
    );

    assert!(visible("continue/0", cx), "CA-79.4: vuelve a donde estaba");

    // Desde la ficha, otra fuente también retoma donde iba.
    cx.update(|window, cx| catalog.update(cx, |view, cx| view.open(movie(1), window, cx)));
    cx.run_until_parked();
    let resume = catalog.read_with(cx, |view, cx| {
        view.opened_movie().unwrap().read(cx).resume_for_test()
    });
    assert_eq!(resume, Some(303.));
    click("movie/play", cx);
    player.calls.lock().unwrap().clear();
    click("sources/row/0-0", cx);
    sample(&player, PlaybackState::Paused, 0., 600.);
    cx.executor().advance_clock(Duration::from_secs(1));
    assert_eq!(
        player
            .calls
            .lock()
            .unwrap()
            .iter()
            .filter(|call| **call == Call::Seek(303.))
            .count(),
        1
    );
    sample(&player, PlaybackState::Paused, 305., 600.);
    drop(catalog);
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
    assert_eq!(
        progress.continue_watching(profile).unwrap()[0].position_secs,
        305.
    );
}

/// Regresión: saltar al 95 % y salir cargando lo guardaba como visto.
#[gpui::test]
fn a_position_still_waiting_for_data_is_not_saved(cx: &mut TestAppContext) {
    let (catalog, player, progress, profile, _, cx) = open(cx);
    let title = movie(1);
    cx.update(|window, cx| catalog.update(cx, |view, cx| view.open(title, window, cx)));
    cx.run_until_parked();
    click("movie/play", cx);
    click("sources/row/0-0", cx);
    sample(&player, PlaybackState::Playing, 100., 600.);
    cx.executor().advance_clock(Duration::from_secs(5));
    sample(&player, PlaybackState::Playing, 580., 600.);
    player.info.lock().unwrap().buffering = Some(0);
    cx.executor().advance_clock(Duration::from_secs(5));
    let saved = |progress: &ManageProgress| {
        let entry = &progress.continue_watching(profile).unwrap()[0];
        (entry.position_secs, entry.watched)
    };
    assert_eq!(saved(&progress), (100., false));
    cx.simulate_keystrokes("escape");
    assert_eq!(saved(&progress), (100., false), "tampoco al salir");
}

#[gpui::test]
fn switching_profile_releases_playback_and_saves_for_the_original_profile(cx: &mut TestAppContext) {
    let (services, player, progress, profile, other) = services();
    cx.update(|cx| cx.bind_keys(input::actions::bindings()));
    let (app, cx) = cx.add_window_view(|_, cx| {
        AppRoot::new(
            services,
            Err("sin biblioteca".into()),
            Arc::new(|| panic!("almacén abierto")),
            cx,
        )
    });
    cx.simulate_resize(size(px(1100.), px(760.)));
    click("profiles/tile/1", cx);

    cx.update(|window, cx| {
        let catalog = app.read(cx).catalog_for_test().unwrap().clone();
        catalog.update(cx, |view, cx| view.open(movie(1), window, cx));
    });
    cx.run_until_parked();
    click("movie/play", cx);
    click("sources/row/0-0", cx);
    sample(&player, PlaybackState::Playing, 123., 600.);
    cx.executor().advance_clock(Duration::from_millis(200));
    assert!(progress.continue_watching(profile.id).unwrap().is_empty());

    // Durante la reproducción no se dibuja el avatar. Se usa la misma acción del catálogo.
    cx.update(|_, cx| {
        let catalog = app.read(cx).catalog_for_test().unwrap().clone();
        catalog.update(cx, CatalogView::switch_profile);
    });
    cx.run_until_parked();
    click("profiles/tile/2", cx);
    app.read_with(cx, |app, cx| {
        assert_eq!(
            app.catalog_for_test().unwrap().read(cx).profile_name(),
            "Luis"
        );
    });
    assert_eq!(
        progress
            .continue_watching(profile.id)
            .unwrap()
            .first()
            .map(|entry| entry.position_secs),
        Some(123.)
    );
    assert!(progress.continue_watching(other).unwrap().is_empty());
}

#[gpui::test]
fn history_retains_watched_on_rewatch_and_both_tabs_confirm_removal(cx: &mut TestAppContext) {
    let (catalog, player, progress, profile, _, cx) = open(cx);
    click("shell/library", cx);
    click("library/history", cx);
    assert!(!visible("history/0", cx));
    assert!(cx.debug_bounds("history-empty").is_some());
    let title = movie(2);
    cx.update(|window, cx| catalog.update(cx, |view, cx| view.open(title, window, cx)));
    cx.run_until_parked();
    click("movie/play", cx);
    click("sources/row/0-0", cx);
    sample(&player, PlaybackState::Playing, 90., 100.);
    cx.executor().advance_clock(Duration::from_millis(200));
    assert!(progress.history(profile).unwrap()[0].watched);
    cx.simulate_keystrokes("escape escape escape");
    assert!(visible("history/0", cx));
    click("library/summary", cx);
    assert!(!visible("continue/0", cx));

    click("library/history", cx);
    click("history/0", cx);
    click("sources/row/0-0", cx);
    sample(&player, PlaybackState::Playing, 10., 100.);
    cx.simulate_keystrokes("escape");
    assert_eq!(progress.history(profile).unwrap()[0].position_secs, 10.);
    assert!(visible("history/0", cx));
    click("history/0/remove", cx);
    click("library/cancel", cx);
    assert!(visible("history/0", cx));
    click("history/0/remove", cx);
    click("library/confirm", cx);
    assert!(!visible("history/0", cx));
    assert!(progress.continue_watching(profile).unwrap().is_empty());

    progress
        .save(
            profile,
            &ProgressEntry {
                title: SavedTitle {
                    kind: TitleKind::Series,
                    id: 4,
                    name: "Serie de prueba".into(),
                    poster: Some("poster-4".into()),
                },
                season: Some(0),
                episode: Some(2),
                position_secs: 35.,
                duration_secs: Some(100.),
                updated_at_ms: 100,
                watched: false,
                source: None,
            },
        )
        .unwrap();
    catalog.update(cx, |view, _| {
        view.service = Some(BrowseCatalog::new(Arc::new(Sources)));
    });
    click("library/summary", cx);
    assert!(visible("continue/0", cx));
    assert!(
        catalog.read_with(cx, |view, _| view.art.contains_key(&(TitleKind::Series, 4))),
        "el Resumen pide la foto apaisada de cada tarjeta, no su póster"
    );
    assert!(
        cx.debug_bounds("remove-0-hidden").is_some(),
        "sin foco no se ve"
    );
    cx.update(|window, cx| input::focus_for_test("continue/0", window, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("remove-0-shown").is_some());
    cx.simulate_keystrokes("down");
    cx.update(|window, cx| assert!(input::is_focused("continue/0/remove", window, cx)));
    assert!(
        cx.debug_bounds("remove-0-shown").is_some(),
        "con su foco se ve"
    );
    click("continue/0/remove", cx);
    click("library/confirm", cx);
    assert!(!visible("continue/0", cx));
    assert!(progress.continue_watching(profile).unwrap().is_empty());
}

#[gpui::test]
fn home_shows_continue_watching_only_with_progress_and_play_opens_the_sources(
    cx: &mut TestAppContext,
) {
    let (catalog, player, _, _, _, cx) = open(cx);
    cx.run_until_parked();
    assert!(
        cx.debug_bounds("continue-row").is_none(),
        "CA-15.6 sin progreso"
    );
    assert!(!visible("home/play", cx), "sin destacado no hay Reproducir");

    let mut featured = movie(7);
    featured.year = Some(2024);
    catalog.update(cx, |view, cx| {
        view.state = State::Ready(Catalog {
            movies: Vec::new(),
            series: Vec::new(),
        });
        view.featured = vec![featured.clone(), movie(8)];
        cx.notify();
    });
    cx.run_until_parked();
    assert!(cx.debug_bounds("home-hero").is_some());
    assert!(visible("home/info", cx) && visible("home/dot/1", cx));
    click("add-to/open", cx);
    assert!(cx.update(|_, cx| input::has_dialog_for_test("add-to", cx)));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!cx.update(|_, cx| input::has_dialog_for_test("add-to", cx)));

    // La caja del título, que es la que recorta, deja sitio a los descendentes (1,215 em).
    for name in ["gjpqyÇ", "gjpqyÇ gjpqyÇ gjpqyÇ gjpqyÇ gjpqyÇ"] {
        catalog.update(cx, |view, cx| {
            view.featured[0].name = name.into();
            cx.notify();
        });
        cx.run_until_parked();
        let height = f32::from(cx.debug_bounds("home-title").unwrap().size.height);
        // Un título largo puede encogerse para caber sin recortarse (CA-57.2).
        let size = 16. * cx.update(|window, cx| super::home::hero_title_size(name, window, cx));
        let lines = ((height - size * 0.2) / (size * 1.1)).round();
        assert!(
            height >= size * (1.1 * (lines - 1.) + 1.215),
            "{name}: {height}"
        );
    }
    click("home/dot/1", cx);
    assert_eq!(catalog.read_with(cx, |view, _| view.featured_at), 1);
    click("home/dot/0", cx);

    click("home/play", cx);
    assert!(visible("sources/row/0-0", cx), "CA-15.2: abre las fuentes");
    click("sources/row/0-0", cx);
    sample(&player, PlaybackState::Playing, 120., 600.);
    cx.executor().advance_clock(Duration::from_secs(5));
    cx.simulate_keystrokes("escape escape escape");

    assert!(
        cx.debug_bounds("continue-row").is_some(),
        "con progreso aparece"
    );
    click("continue/0", cx);
    assert!(!visible("continue/0", cx) && !visible("sources/row/0-0", cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(visible("continue/0", cx), "Volver regresa a Inicio");
}

/// CA-25.13: abierta desde cualquier sitio, la ficha retoma; terminada, empieza de cero.
#[gpui::test]
fn the_sheet_resumes_wherever_it_was_opened_from(cx: &mut TestAppContext) {
    let (catalog, _, progress, profile, _, cx) = open(cx);
    for (id, position, expected) in [(1, 120., Some(120.)), (2, 570., None)] {
        progress
            .save(
                profile,
                &ProgressEntry {
                    title: (&movie(id)).into(),
                    season: None,
                    episode: None,
                    position_secs: position,
                    duration_secs: Some(600.),
                    updated_at_ms: 1,
                    watched: false,
                    source: None,
                },
            )
            .unwrap();
        cx.update(|window, cx| catalog.update(cx, |view, cx| view.open(movie(id), window, cx)));
        cx.run_until_parked();
        let resume = catalog.read_with(cx, |view, cx| {
            view.opened_movie().unwrap().read(cx).resume_for_test()
        });
        assert_eq!(resume, expected);
    }
}

#[gpui::test]
fn offline_home_shows_the_error_and_retry_recovers_without_closing_the_app(
    cx: &mut TestAppContext,
) {
    let (catalog, _, _, _, _, cx) = open(cx);
    catalog.update(cx, |view, cx| {
        view.service = Some(BrowseCatalog::new(Arc::new(Sources)));
        view.loaded(Err(MetadataError::Unavailable("sin conexión".into())), cx);
    });
    cx.run_until_parked();
    assert!(visible("home/retry", cx), "CA-15.8");
    assert!(visible("shell/library", cx), "la barra sigue funcionando");
    cx.update(|window, cx| assert!(input::is_focused("home/retry", window, cx)));

    click("home/retry", cx);

    assert!(!visible("home/retry", cx));
    assert!(catalog.read_with(cx, |view, _| matches!(view.state, State::Ready(_))));
}

/// CA-60.4: con subtítulos que no son del idioma pedido también se consulta el respaldo, no
/// cuando ya hay uno que sirve; lo que llega de una reproducción anterior no se añade.
#[gpui::test]
fn the_fallback_is_asked_when_no_subtitle_is_in_the_wanted_language(cx: &mut TestAppContext) {
    let (catalog, player, _, profile, _, cx) = open(cx);
    let wants = |language, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            cx.set_global(ActiveLibrary(Some(LibrarySession {
                profile,
                preferences: domain::Preferences {
                    audio: None,
                    subtitles: Some(language),
                },
                service: Err("sin listas".into()),
                collections: Err("sin colecciones".into()),
                catalog: None,
                settings: None,
            })));
        });
    };
    let found = Call::AddSubtitle(Some("es".into()), Some("OpenSubtitles".into()));
    let count = |player: &FakePlayer| {
        let calls = player.calls.lock().unwrap();
        calls.iter().filter(|call| **call == found).count()
    };
    let wait = |cx: &mut VisualTestContext| {
        for _ in 0..8 {
            cx.executor().advance_clock(Duration::from_millis(500));
            cx.run_until_parked();
        }
    };
    let english = Track {
        id: 1,
        lang: Some("eng".into()),
        title: None,
        selected: false,
        external: false,
        forced: false,
        hearing_impaired: false,
        visual_impaired: false,
    };
    let play = |row: &str, cx: &mut VisualTestContext| {
        click(row, cx);
        sample(&player, PlaybackState::Playing, 1., 600.);
        player.info.lock().unwrap().subtitle_tracks = vec![english.clone()];
    };

    wants(domain::Language::SpanishLatam, cx);
    let title = movie(1);
    cx.update(|window, cx| catalog.update(cx, |view, cx| view.open(title, window, cx)));
    cx.run_until_parked();
    click("movie/play", cx);
    // Se sale antes de que cargue: esa búsqueda ya no añade nada.
    click("sources/row/0-0", cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    play("sources/row/0-0", cx);
    wait(cx);
    assert_eq!(count(&player), 1, "había inglés y se pedía español");

    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    // El de este addon ya sirve: no hace falta.
    click("sources/row/0-1", cx);
    sample(&player, PlaybackState::Playing, 1., 600.);
    let spanish = Track {
        id: 2,
        lang: Some("spa".into()),
        external: true,
        ..english.clone()
    };
    player.info.lock().unwrap().subtitle_tracks = vec![spanish];
    wait(cx);
    assert_eq!(count(&player), 1, "el addon traía español");
    assert!(cx.debug_bounds("player-notice").is_none());

    // Se pide inglés y no hay en ninguna parte: se dice al acabar de buscar.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    wants(domain::Language::English, cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    click("movie/play", cx);
    click("sources/row/0-0", cx);
    sample(&player, PlaybackState::Playing, 1., 600.);
    wait(cx);
    assert_eq!(count(&player), 2);
    assert!(cx.debug_bounds("player-notice").is_some());
}

/// CA-79.2 y CA-79.3: una fuente que ya no está abre la lista; sin ninguna guardada, la ficha.
#[gpui::test]
fn without_its_last_source_a_card_opens_the_list_or_the_sheet(cx: &mut TestAppContext) {
    let (_, player, progress, profile, _, cx) = open(cx);
    for (id, source) in [(1, None), (2, Some("otra fuente".to_owned()))] {
        let entry = ProgressEntry {
            title: (&movie(id)).into(),
            season: None,
            episode: None,
            position_secs: 60.,
            duration_secs: Some(600.),
            updated_at_ms: id as i64,
            watched: false,
            source,
        };
        progress.save(profile, &entry).unwrap();
    }
    click("shell/library", cx);
    click("continue/0", cx);
    assert!(visible("sources/row/0-0", cx));
    assert!(
        player
            .calls
            .lock()
            .unwrap()
            .iter()
            .all(|call| *call != Call::Load)
    );
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|window, cx| assert!(input::is_focused("continue/0", window, cx)));

    click("continue/1", cx);
    assert!(!visible("sources/row/0-0", cx));
    cx.update(|window, cx| assert!(input::is_focused("movie/play", window, cx)));
}
