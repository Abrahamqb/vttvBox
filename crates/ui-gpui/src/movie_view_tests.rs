use super::*;
use crate::input::actions::GoBack;
use crate::player::view::tests::{Call, FakePlayer};
use crate::theme;
use crate::torrent_panel;
use crate::widgets::button::button;
use application::{
    AddonStreams, Connection, MediaSource, PlaybackState, StreamsReport, TorrentEngine,
    TorrentError,
};
use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};
use std::sync::atomic::{AtomicUsize, Ordering};

/// Cuenta las veces que se arranca el motor: solo el consentimiento puede hacerlo (AD-34).
#[derive(Default)]
struct TestEngine(Arc<AtomicUsize>, bool);

/// Un torrent que además trae programas.
struct TestMedia;

impl MediaSource for TestMedia {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Ok(0)
    }
    fn seek(&mut self, offset: u64) -> std::io::Result<u64> {
        Ok(offset)
    }
    fn size(&self) -> Option<u64> {
        None
    }
    fn canceller(&self) -> Box<dyn Fn() + Send + Sync> {
        Box::new(|| {})
    }
}

impl TorrentEngine for TestEngine {
    fn is_on(&self) -> bool {
        self.1
    }

    fn turn_on(&self) -> Result<(), TorrentError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    fn turn_off(&self) {}

    fn open(&self, _: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError> {
        if self.1 {
            return Ok(Box::new(TestMedia));
        }
        Err(TorrentError::Off)
    }
}

struct MoviePage {
    movie: Entity<MovieView>,
    consent_requested: bool,
    went_back: bool,
}

impl Render for MoviePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let movie = self.movie.read(cx);
        if let Some(playback) = movie.playback() {
            return div().size_full().child(playback.clone());
        }
        let torrents = movie.torrents.clone();
        let activate = input::clickable(
            button("activate", "Activar", theme::selection_fill()),
            Spot::new("page/activate"),
            cx,
            |page, _, _, _| page.consent_requested = true,
        );
        input::root(
            div()
                .size_full()
                .flex()
                .flex_col()
                .on_action(cx.listener(|page, _: &GoBack, window, cx| {
                    if input::top_dialog(cx) == Some(torrent_panel::DIALOG) {
                        let torrents = page.movie.read(cx).torrents.clone();
                        torrents.update(cx, TorrentPanel::reject);
                    } else {
                        page.movie.update(cx, |movie, cx| movie.back(window, cx));
                    }
                }))
                .child(activate)
                .child(torrents)
                .child(div().flex_1().min_h_0().child(self.movie.clone())),
            cx,
        )
    }
}

fn movie_page(
    cx: &mut TestAppContext,
) -> (Entity<MoviePage>, &mut VisualTestContext, Arc<FakePlayer>) {
    movie_page_with(cx, TestEngine::default())
}

fn movie_page_with(
    cx: &mut TestAppContext,
    engine: TestEngine,
) -> (Entity<MoviePage>, &mut VisualTestContext, Arc<FakePlayer>) {
    let player = Arc::new(FakePlayer::default());
    cx.update(|cx| {
        cx.bind_keys(input::actions::bindings());
        cx.bind_keys(crate::player::controls::bindings());
    });
    let (page, cx) = cx.add_window_view(|window, cx| {
        let watch = Watch::Movie(Title {
            id: 1,
            kind: domain::TitleKind::Movie,
            name: "Película de prueba".into(),
            year: Some(2026),
            synopsis: String::new(),
            poster: None,
        });
        let torrents = cx.new(|_| TorrentPanel::new(Ok(Torrents::new(Arc::new(engine)))));
        let movie = cx.new(|cx| {
            MovieView::new(
                watch,
                Err("sin fuentes".into()),
                Ok(player.clone()),
                torrents,
                window,
                cx,
            )
        });
        cx.subscribe(&movie, |page: &mut MoviePage, _, _: &Back, _| {
            page.went_back = true
        })
        .detach();
        MoviePage {
            movie,
            consent_requested: false,
            went_back: false,
        }
    });
    (page, cx, player)
}

fn update_sources(page: &Entity<MoviePage>, state: StreamsState, cx: &mut VisualTestContext) {
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, cx| {
        movie.streams = state;
        cx.notify();
    });
    cx.run_until_parked();
}

fn focus_is(key: &str, cx: &mut VisualTestContext) {
    cx.update(|window, cx| assert!(input::is_focused(key, window, cx), "foco esperado en {key}"));
}

fn click(key: &str, cx: &mut VisualTestContext) {
    let at = cx.update(|_, cx| input::center_for_test(key, cx));
    cx.simulate_click(at, Modifiers::default());
}

fn stream(source: StreamSource) -> Stream {
    Stream {
        addon: "Prueba".into(),
        name: "Fuente de prueba".into(),
        description: String::new(),
        size_bytes: None,
        source,
        subtitles: vec![],
    }
}

fn http() -> Stream {
    stream(StreamSource::Url("http://127.0.0.1/prueba.mp4".into()))
}

fn report(addons: Vec<AddonStreams>) -> StreamsState {
    StreamsState::Ready(
        StreamsReport {
            installed: addons.len(),
            addons,
            connection: Connection::Stable,
            mbps: None,
        }
        .into(),
    )
}

fn ready(streams: Vec<Stream>) -> StreamsState {
    report(vec![AddonStreams {
        addon: "Prueba".into(),
        result: Ok(streams),
    }])
}

/// Sin addons no vuelve a llegar nada: el foco va a «Ir a Addons» y no a la X.
#[gpui::test]
fn without_addons_the_focus_goes_to_the_way_to_add_one(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, StreamsState::Loading, cx);
    update_sources(&page, report(vec![]), cx);
    assert!(cx.debug_bounds("sources-empty").is_some());
    focus_is("sources/addons", cx);
}

#[gpui::test]
fn loading_empty_and_failed_render_inside_the_modal(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, StreamsState::Loading, cx);
    assert!(cx.debug_bounds("sources-loading").is_some());
    focus_is("sources/close", cx);
    click("page/activate", cx);
    page.read_with(cx, |page, cx| {
        assert!(!page.consent_requested);
        assert_eq!(page.movie.read(cx).torrents.read(cx).engine(), &Engine::Off);
    });
    update_sources(&page, ready(vec![]), cx);
    assert!(cx.debug_bounds("sources-unavailable").is_some());
    update_sources(
        &page,
        report(vec![AddonStreams {
            addon: "Prueba".into(),
            result: Err(StreamError::TimedOut),
        }]),
        cx,
    );
    // Un solo mensaje, sin recuadros por addon, y con Reintentar.
    assert!(cx.debug_bounds("sources-error").is_none());
    assert!(cx.debug_bounds("sources-silent").is_some());
    assert!(cx.debug_bounds("sources-unavailable").is_none());
    focus_is("sources/retry", cx);
    // Con una fuente de otro addon, el que falló no aparece.
    update_sources(
        &page,
        report(vec![
            AddonStreams {
                addon: "Caído".into(),
                result: Err(StreamError::Unavailable("estado HTTP 502".into())),
            },
            AddonStreams {
                addon: "Prueba".into(),
                result: Ok(vec![torrent_stream()]),
            },
        ]),
        cx,
    );
    assert!(cx.debug_bounds("sources-error").is_none());
    assert!(cx.debug_bounds("sources-silent").is_none());
    assert!(cx.debug_bounds("source-seeds-1-0").is_none());
    let mut seeded = torrent_stream();
    seeded.description = "👤 45".into();
    update_sources(&page, ready(vec![seeded]), cx);
    assert!(cx.debug_bounds("source-seeds-0-0").is_some());
    update_sources(&page, ready(vec![]), cx);
    click("sources/retry", cx);
    cx.run_until_parked();
    // La página de prueba no tiene servicio de fuentes: reintentar vuelve a pedirlas y lo dice.
    assert!(cx.debug_bounds("sources-error").is_some());
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    focus_is(sources::TRIGGER, cx);
}

#[gpui::test]
fn enter_while_loading_closes_without_requesting_consent(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    cx.simulate_keystrokes("enter");
    update_sources(&page, StreamsState::Loading, cx);
    cx.simulate_keystrokes("enter");
    focus_is(sources::TRIGGER, cx);
    assert!(player.calls.lock().unwrap().is_empty());
    page.read_with(cx, |page, cx| {
        assert_eq!(page.movie.read(cx).torrents.read(cx).engine(), &Engine::Off);
    });
}

#[gpui::test]
fn arrows_enter_and_replay_use_the_player_and_escape_restores_the_trigger(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    cx.simulate_keystrokes("enter");
    let mut declared = http();
    declared.size_bytes = Some(1000);
    declared.subtitles.push(Subtitle {
        url: "http://127.0.0.1/prueba.srt".into(),
        lang: "spa".into(),
    });
    update_sources(&page, ready(vec![http(), declared]), cx);
    focus_is("sources/row/0-0", cx);
    assert!(cx.debug_bounds("source-subtitles-0-0").is_none());
    assert!(cx.debug_bounds("source-size-0-0").is_none());
    assert!(cx.debug_bounds("source-subtitles-0-1").is_some());
    assert!(cx.debug_bounds("source-size-0-1").is_some());
    cx.simulate_keystrokes("down");
    focus_is("sources/row/0-1", cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(*player.calls.lock().unwrap(), [Call::Load]);
    page.read_with(cx, |page, cx| {
        assert!(page.movie.read(cx).playback().is_some())
    });

    player.info.lock().unwrap().state = PlaybackState::Ended;
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(200));
    cx.simulate_keystrokes("left right");
    let replay = cx.debug_bounds("player-pause").unwrap().center();
    cx.simulate_click(replay, Modifiers::default());
    assert_eq!(*player.calls.lock().unwrap(), [Call::Load, Call::Load]);
    let back = cx.debug_bounds("player-back").unwrap().center();
    cx.simulate_click(back, Modifiers::default());
    assert_eq!(
        *player.calls.lock().unwrap(),
        [Call::Load, Call::Load, Call::Stop]
    );
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(sources::DIALOG)));
    cx.simulate_keystrokes("escape");
    focus_is(sources::TRIGGER, cx);
    click("movie/back", cx);
    page.read_with(cx, |page, _| assert!(page.went_back));
}

#[gpui::test]
fn clicking_torrent_requests_consent_and_escape_restores_the_row(cx: &mut TestAppContext) {
    let turned_on = Arc::new(AtomicUsize::new(0));
    let (page, cx, player) = movie_page_with(cx, TestEngine(turned_on.clone(), false));
    click(sources::TRIGGER, cx);
    update_sources(
        &page,
        ready(vec![stream(StreamSource::Torrent(TorrentFile {
            info_hash: "a".repeat(40),
            file_index: None,
            trackers: vec![],
        }))]),
        cx,
    );
    click("sources/row/0-0", cx);
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(torrent_panel::DIALOG)));
    focus_is("torrents/reject", cx);
    assert!(cx.debug_bounds("sources-waiting").is_some());
    assert!(player.calls.lock().unwrap().is_empty());
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(sources::DIALOG)));
    focus_is("sources/row/0-0", cx);
    assert!(cx.debug_bounds("sources-waiting").is_none());
    cx.run_until_parked();
    assert_eq!(turned_on.load(Ordering::SeqCst), 0, "rechazado");
    click("sources/close", cx);
    focus_is(sources::TRIGGER, cx);
}

#[gpui::test]
fn activating_from_the_header_asks_for_the_same_consent(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(vec![torrent_stream()]), cx);
    click("sources/engine", cx);
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(torrent_panel::DIALOG)));
    cx.simulate_keystrokes("escape");
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(sources::DIALOG)));
    focus_is("sources/engine", cx);
}

#[gpui::test]
fn reopening_sources_starts_the_list_at_the_top(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    cx.simulate_keystrokes("enter");
    update_sources(&page, ready(vec![http(); 30]), cx);
    let scroll = page.read_with(cx, |page, cx| page.movie.read(cx).streams_scroll.clone());
    let offset = point(px(0.), -scroll.max_offset().y);
    assert!(offset.y < px(0.));
    scroll.set_offset(offset);
    cx.simulate_keystrokes("escape enter");
    update_sources(&page, ready(vec![http(); 30]), cx);
    page.read_with(cx, |page, cx| {
        assert_eq!(
            page.movie.read(cx).streams_scroll.offset(),
            point(px(0.), px(0.))
        );
    });
    focus_is("sources/row/0-0", cx);
}

#[gpui::test]
fn six_sources_fit_without_scrolling_at_1280_by_720(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    cx.simulate_resize(gpui::size(px(1280.), px(720.)));
    cx.simulate_keystrokes("enter");
    update_sources(&page, ready(vec![torrent_stream(); 9]), cx);
    let sixth = cx.debug_bounds("source-0-5").unwrap();
    let detail = cx.debug_bounds("sources-detail").unwrap();
    let panel = cx.debug_bounds("sources-panel").unwrap();
    assert_eq!(panel.size.width, px(520.));
    assert!(cx.debug_bounds("sources-engine-off").is_some());
    assert!(sixth.bottom() <= detail.top(), "{sixth:?} {detail:?}");
}

fn torrent_stream() -> Stream {
    stream(StreamSource::Torrent(TorrentFile {
        info_hash: "a".repeat(40),
        file_index: None,
        trackers: vec![],
    }))
}

fn described(text: &str) -> Stream {
    Stream {
        description: text.into(),
        ..torrent_stream()
    }
}

/// Filas pintadas, de arriba abajo.
fn rows(count: usize, cx: &mut VisualTestContext) -> Vec<usize> {
    const NAMES: [&str; 4] = ["source-0-0", "source-0-1", "source-0-2", "source-0-3"];
    let mut rows: Vec<_> = (0..count)
        .filter_map(|i| Some((f32::from(cx.debug_bounds(NAMES[i])?.top()), i)))
        .collect();
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    rows.into_iter().map(|(_, i)| i).collect()
}

/// El idioma preferente va arriba, y el filtro y el orden siguen al volver a abrir (HU-58).
#[gpui::test]
fn sources_follow_the_preferred_language_the_filter_and_the_seed_order(cx: &mut TestAppContext) {
    use domain::Language::{English, Japanese, Spanish};
    let (page, cx, player) = movie_page(cx);
    cx.update(|_, cx| languages::change(|prefs| prefs.preferred = Some(Spanish), cx));
    let streams = || {
        ready(vec![
            described("👤 90 ENG"),
            described("👤 3 ESP"),
            described("👤 7 ESP"),
            described("👤 40"),
        ])
    };
    cx.simulate_keystrokes("enter");
    update_sources(&page, streams(), cx);
    assert_eq!(rows(4, cx), [2, 1, 0, 3]);
    assert!(cx.debug_bounds("source-audio-0-0").is_some());
    assert!(cx.debug_bounds("source-audio-0-3").is_none());
    focus_is("sources/row/0-2", cx);

    // Con el teclado: el foco se queda en el control al reordenar.
    cx.update(|window, cx| input::focus_for_test("sources/seeds", window, cx));
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(rows(4, cx), [1, 2, 3, 0]);
    focus_is("sources/seeds", cx);

    cx.simulate_keystrokes("left enter");
    cx.run_until_parked();
    focus_is("sources/language/all", cx);
    click("sources/language/en", cx);
    click("sources/language/ja", cx);
    cx.update(|_, cx| assert_eq!(languages::prefs(cx).only, [English, Japanese]));
    // Esc cierra solo el filtro.
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(sources::DIALOG)));
    focus_is(sources::LANGUAGES, cx);
    assert_eq!(rows(4, cx), [0]);

    // Al reabrir sigue puesto; si no deja ninguna, lo dice y ofrece quitarlo.
    cx.simulate_keystrokes("escape");
    focus_is(sources::TRIGGER, cx);
    cx.simulate_keystrokes("enter");
    update_sources(&page, ready(vec![described("👤 3 ESP")]), cx);
    assert!(cx.debug_bounds("sources-filtered").is_some());
    assert!(cx.debug_bounds("sources-unavailable").is_none());
    focus_is("sources/every-language", cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(rows(1, cx), [0]);
    focus_is("sources/row/0-0", cx);
    cx.update(|_, cx| assert!(languages::prefs(cx).only.is_empty()));

    // Al reproducir se pide ese idioma antes de cargar (HU-59).
    update_sources(&page, ready(vec![http()]), cx);
    click("sources/row/0-0", cx);
    assert_eq!(
        *player.calls.lock().unwrap(),
        [Call::Prefer(Spanish), Call::Load]
    );
}

#[gpui::test]
fn accepting_the_consent_starts_the_chosen_torrent(cx: &mut TestAppContext) {
    let turned_on = Arc::new(AtomicUsize::new(0));
    let (page, cx, _) = movie_page_with(cx, TestEngine(turned_on.clone(), false));
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(vec![torrent_stream()]), cx);
    click("sources/row/0-0", cx);
    focus_is("torrents/reject", cx);
    page.read_with(cx, |page, cx| {
        assert!(page.movie.read(cx).playback().is_none())
    });
    // El doble del motor pasa a On al aceptar; abrir el archivo falla, pero la reproducción empieza.
    cx.run_until_parked();
    assert_eq!(turned_on.load(Ordering::SeqCst), 0, "antes de aceptar");
    click("torrents/accept", cx);
    cx.run_until_parked();
    assert_eq!(turned_on.load(Ordering::SeqCst), 1, "al aceptar");
    page.read_with(cx, |page, cx| {
        let movie = page.movie.read(cx);
        assert_eq!(movie.torrents.read(cx).engine(), &Engine::On);
        assert!(movie.playback().is_some());
        assert!(movie.waiting.is_none());
    });
    assert!(cx.debug_bounds("player-back").is_some());
}

#[gpui::test]
fn closing_the_dialog_drops_the_lookup_in_flight(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    cx.simulate_keystrokes("enter");
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, cx| {
        movie.streams = StreamsState::Loading;
        movie.lookup.push(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(1))
                .await;
            this.update(cx, |movie, _| movie.streams = ready(vec![http()]))
                .ok();
        }));
    });
    cx.simulate_keystrokes("escape");
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    movie.read_with(cx, |movie, _| {
        assert!(movie.lookup.is_empty());
        assert!(matches!(movie.streams, StreamsState::Loading));
        assert!(!movie.sources_open);
    });
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    focus_is(sources::TRIGGER, cx);
}

#[gpui::test]
fn a_double_enter_on_a_source_starts_one_playback(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    cx.simulate_keystrokes("enter");
    update_sources(&page, ready(vec![http()]), cx);
    cx.simulate_keystrokes("enter enter");
    assert_eq!(*player.calls.lock().unwrap(), [Call::Load]);
}

#[cfg(target_os = "windows")]
#[gpui::test]
fn gamepad_chooses_a_source_and_backs_out_of_the_player(cx: &mut TestAppContext) {
    use crate::input::gamepad::{Command as Pad, connect_for_test};
    let (page, cx, player) = movie_page(cx);
    let mut send = connect_for_test(cx);
    send(Pad::Activate, cx);
    update_sources(&page, ready(vec![http(), http()]), cx);
    focus_is("sources/row/0-0", cx);
    send(Pad::Down, cx);
    focus_is("sources/row/0-1", cx);
    send(Pad::Up, cx);
    send(Pad::Down, cx);
    send(Pad::Activate, cx);
    assert_eq!(*player.calls.lock().unwrap(), [Call::Load]);
    page.read_with(cx, |page, cx| {
        assert!(page.movie.read(cx).playback().is_some())
    });
    send(Pad::Back, cx);
    assert_eq!(*player.calls.lock().unwrap(), [Call::Load, Call::Stop]);
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), Some(sources::DIALOG)));
    send(Pad::Back, cx);
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    focus_is(sources::TRIGGER, cx);
}

/// Ficha con `cast` personas y `more` recomendaciones.
pub(crate) fn sample_details(cast: usize, more: u64) -> domain::TitleDetails {
    let title = |id: u64| Title {
        id,
        kind: domain::TitleKind::Movie,
        name: format!("Recomendada {id}"),
        year: Some(2020),
        synopsis: "Sinopsis".into(),
        poster: None,
    };
    domain::TitleDetails {
        title: title(1),
        backdrop: None,
        genres: vec!["Drama".into()],
        runtime_minutes: Some(112),
        directors: vec!["Ana Directora".into()],
        cast: (0..cast)
            .map(|i| domain::CastMember {
                name: format!("Actor {i}"),
                character: None,
                portrait: None,
            })
            .collect(),
        recommendations: (10..10 + more).map(title).collect(),
        season_count: None,
        seasons: Vec::new(),
    }
}

fn painted_section(selector: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.debug_bounds(selector).is_some()
}

#[gpui::test]
fn optional_sections_are_painted_only_when_they_have_content(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    cx.run_until_parked();
    assert!(!painted_section("movie-cast", cx));
    assert!(!painted_section("movie-more", cx));

    movie.update(cx, |movie, cx| {
        movie.set_details_for_test(sample_details(2, 0));
        cx.notify();
    });
    cx.run_until_parked();
    assert!(painted_section("movie-cast", cx));
    assert!(!painted_section("movie-more", cx));

    movie.update(cx, |movie, cx| {
        movie.set_details_for_test(sample_details(0, 2));
        cx.notify();
    });
    cx.run_until_parked();
    assert!(!painted_section("movie-cast", cx));
    assert!(painted_section("movie-more", cx));
}

#[gpui::test]
fn play_opens_the_sources_dialog_and_a_recommendation_asks_for_its_own_page(
    cx: &mut TestAppContext,
) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, cx| {
        movie.set_details_for_test(sample_details(1, 2));
        cx.notify();
    });
    let asked = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = asked.clone();
    cx.update(|_, cx| {
        cx.subscribe(&movie, move |_, OpenTitle(title): &OpenTitle, _| {
            log.lock().unwrap().push(title.id);
        })
        .detach();
    });
    cx.run_until_parked();

    // Las filas van bajo la foto: con las flechas la página baja hasta ellas y vuelve.
    cx.simulate_keystrokes("down right enter");
    assert_eq!(*asked.lock().unwrap(), vec![11]);

    cx.simulate_keystrokes("up");
    cx.run_until_parked();
    click(sources::TRIGGER, cx);
    assert!(movie.read_with(cx, |movie, _| movie.sources_open));
}

#[gpui::test]
fn a_long_synopsis_is_cut_and_read_more_shows_it_whole(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    cx.run_until_parked();
    let painted = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| input::is_painted_for_test("sheet/synopsis-more", cx))
    };
    let height =
        |cx: &mut VisualTestContext| cx.debug_bounds("sheet-synopsis").unwrap().size.height;
    let set = |text: String, cx: &mut VisualTestContext| {
        let movie = page.read_with(cx, |page, _| page.movie.clone());
        movie.update(cx, |movie, cx| {
            let Watch::Movie(title) = &mut movie.watch else {
                unreachable!()
            };
            title.synopsis = text;
            cx.notify();
        });
        cx.run_until_parked();
    };

    set("Una sinopsis corta.".into(), cx);
    assert!(!painted(cx), "si cabe no hay «Leer más»");

    set("palabra ".repeat(200), cx);
    assert!(painted(cx));
    let cut = height(cx);
    click("sheet/synopsis-more", cx);
    cx.run_until_parked();
    assert!(height(cx) > cut, "entera");
    click("sheet/synopsis-more", cx);
    cx.run_until_parked();
    assert_eq!(height(cx), cut);
}

#[path = "movie_view_lookup_tests.rs"]
mod lookup;

/// Proveedor de una ficha sin recomendaciones propias, como Cinemeta.
struct Sheet(usize);

impl application::MetadataProvider for Sheet {
    fn list(&self, _: domain::TitleKind) -> Result<Vec<Title>, application::MetadataError> {
        Ok(vec![])
    }
    fn poster(&self, _: &str) -> Result<Vec<u8>, application::MetadataError> {
        Err(application::MetadataError::Unavailable("prueba".into()))
    }
    fn imdb_id(
        &self,
        _: domain::TitleKind,
        _: u64,
    ) -> Result<Option<String>, application::MetadataError> {
        Ok(Some("tt0000001".into()))
    }
    fn details(
        &self,
        _: domain::TitleKind,
        _: u64,
    ) -> Result<domain::TitleDetails, application::MetadataError> {
        Ok(sample_details(self.0, 0))
    }
    fn episodes(&self, _: u64, _: u16) -> Result<Vec<Episode>, application::MetadataError> {
        Ok(vec![])
    }
}

/// Dos relacionados con tarjeta completa.
struct TwoRelated;

impl application::RelatedProvider for TwoRelated {
    fn related(&self, _: &domain::TitleDetails) -> Result<Vec<Title>, application::MetadataError> {
        let mut titles = sample_details(0, 2).recommendations;
        for title in &mut titles {
            title.poster = Some("portada".into());
        }
        Ok(titles)
    }
}

fn suggesting(cast: usize) -> BrowseCatalog {
    BrowseCatalog::new(Arc::new(Sheet(cast))).with_related(Arc::new(TwoRelated))
}

#[gpui::test]
fn related_titles_arrive_after_the_sheet_without_moving_focus_or_content(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, cx| movie.load_details(suggesting(3), cx));
    cx.run_until_parked();
    assert!(painted_section("movie-more", cx));
    assert_eq!(
        movie.read_with(cx, |movie, _| movie.detail.more_heading()),
        "También te puede gustar"
    );
    focus_is(sources::TRIGGER, cx);

    // La persona está en «Volver» cuando llega la lista: ni el foco ni lo pintado se mueven.
    cx.simulate_keystrokes("up");
    cx.run_until_parked();
    movie.update(cx, |movie, cx| {
        movie.set_details_for_test(sample_details(3, 0));
        cx.notify();
    });
    cx.run_until_parked();
    let cast = cx.debug_bounds("movie-cast");
    assert!(!painted_section("movie-more", cx));
    movie.update(cx, |movie, cx| {
        let titles = sample_details(0, 2).recommendations;
        // La de una carga anterior no entra.
        assert!(
            !movie
                .detail
                .suggest(movie.detail.generation - 1, titles.clone())
        );
        assert!(movie.detail.details().unwrap().recommendations.is_empty());
        assert!(movie.detail.suggest(movie.detail.generation, titles));
        cx.notify();
    });
    cx.run_until_parked();
    assert!(painted_section("movie-more", cx));
    assert_eq!(cx.debug_bounds("movie-cast"), cast);
    focus_is("movie/back", cx);
}

#[gpui::test]
fn a_sheet_without_suggestions_keeps_its_heading_and_has_no_empty_row(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    let catalog = BrowseCatalog::new(Arc::new(Sheet(1)));
    movie.update(cx, |movie, cx| movie.load_details(catalog, cx));
    cx.run_until_parked();
    assert!(painted_section("movie-cast", cx));
    assert!(!painted_section("movie-more", cx));
    assert_eq!(
        movie.read_with(cx, |movie, _| movie.detail.more_heading()),
        "Más como esta"
    );
}

/// Foto para «Actor 0» y para una persona que solo conoce la fuente; `Err` si está caída.
struct Faces(bool);

impl application::PortraitProvider for Faces {
    fn performers(
        &self,
        _: &str,
    ) -> Result<Vec<application::Performer>, application::MetadataError> {
        if !self.0 {
            return Err(application::MetadataError::Unavailable("prueba".into()));
        }
        Ok(["Actor 0", "Otra Persona"]
            .map(|name| application::Performer {
                name: name.into(),
                file: Some(name.into()),
                prominence: 1,
            })
            .into())
    }
    fn portraits(
        &self,
        files: &[String],
    ) -> Result<Vec<Option<application::Portrait>>, application::MetadataError> {
        Ok(files
            .iter()
            .map(|file| {
                Some(application::Portrait {
                    url: file.clone(),
                    credit: application::PhotoCredit {
                        author: "Autora".into(),
                        license: "CC BY 4.0".into(),
                        license_url: format!("https://creativecommons.org/{}", file.len()),
                        source_url: format!("https://commons.wikimedia.org/{}", file.len()),
                    },
                })
            })
            .collect())
    }
    fn photo(&self, _: &str) -> Result<Vec<u8>, application::MetadataError> {
        Ok(Vec::new())
    }
}

fn cast_names(movie: &Entity<MovieView>, cx: &mut VisualTestContext) -> Vec<String> {
    movie.read_with(cx, |movie, _| {
        let details = movie.detail.details().unwrap();
        details.cast.iter().map(|m| m.name.clone()).collect()
    })
}

#[gpui::test]
fn photo_credits_open_and_close_with_keyboard_mouse_and_gamepad(cx: &mut TestAppContext) {
    use crate::input::gamepad::{Command as Pad, connect_for_test};
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    let catalog = suggesting(1).with_portraits(Arc::new(Faces(true)));
    movie.update(cx, |movie, cx| movie.load_details(catalog, cx));
    cx.run_until_parked();
    assert_eq!(cast_names(&movie, cx), ["Actor 0", "Otra Persona"]);
    assert!(painted_section("movie-more", cx));
    focus_is(sources::TRIGGER, cx);

    // Teclado: bajar hasta la acción, abrir, abrir la licencia y cerrar con Esc.
    cx.simulate_keystrokes("down");
    focus_is("sheet/photo-credits", cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    focus_is("credits/license/0", cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://creativecommons.org/7")
    );
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    focus_is("sheet/photo-credits", cx);
    assert!(!page.read_with(cx, |page, _| page.went_back));

    // Ratón.
    click("sheet/photo-credits", cx);
    cx.run_until_parked();
    click("credits/source/1", cx);
    assert_eq!(
        cx.opened_url().as_deref(),
        Some("https://commons.wikimedia.org/12")
    );
    click("credits/close", cx);
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));

    // Mando.
    let mut send = connect_for_test(cx);
    cx.update(|window, cx| input::focus_for_test("sheet/photo-credits", window, cx));
    send(Pad::Activate, cx);
    cx.run_until_parked();
    focus_is("credits/license/0", cx);
    send(Pad::Back, cx);
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(input::top_dialog(cx), None));
    focus_is("sheet/photo-credits", cx);
}

#[gpui::test]
fn a_failing_photo_source_leaves_the_sheet_as_it_was(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    let catalog = suggesting(1).with_portraits(Arc::new(Faces(false)));
    movie.update(cx, |movie, cx| movie.load_details(catalog, cx));
    cx.run_until_parked();

    assert_eq!(cast_names(&movie, cx), ["Actor 0"]);
    assert!(!cx.update(|_, cx| input::is_painted_for_test("sheet/photo-credits", cx)));
    assert!(painted_section("movie-more", cx));
    focus_is(sources::TRIGGER, cx);
}

#[gpui::test]
fn a_late_cast_is_dropped_and_a_current_one_keeps_the_focus(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, cx| {
        movie.load_details(BrowseCatalog::new(Arc::new(Sheet(1))), cx)
    });
    cx.run_until_parked();
    let photos = suggesting(1)
        .with_portraits(Arc::new(Faces(true)))
        .cast_photos(&sample_details(1, 0), 6)
        .unwrap()
        .unwrap();
    let synopsis = cx.debug_bounds("sheet-title");
    movie.update(cx, |movie, cx| {
        let generation = movie.detail.generation;
        assert!(!movie.detail.portray(generation - 1, photos.clone()));
        assert_eq!(movie.detail.details().unwrap().cast.len(), 1);
        assert!(movie.detail.portray(generation, photos));
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(cast_names(&movie, cx).len(), 2);
    assert_eq!(cx.debug_bounds("sheet-title"), synopsis);
    focus_is(sources::TRIGGER, cx);
}
