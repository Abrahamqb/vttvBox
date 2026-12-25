use super::*;
use crate::input::actions::GoBack;
use crate::player::view::tests::{Call, FakePlayer, frame};
use crate::screens::library::LibrarySession;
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
            button("activate", "Activar", theme::surface_2()),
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
    movie_page_on(cx, Torrents::new(Arc::new(engine)))
}

fn movie_page_on(
    cx: &mut TestAppContext,
    torrents: Torrents,
) -> (Entity<MoviePage>, &mut VisualTestContext, Arc<FakePlayer>) {
    let player = Arc::new(FakePlayer::default());
    cx.update(|cx| {
        cx.bind_keys(input::actions::bindings());
        cx.bind_keys(crate::player::controls::bindings());
    });
    let (page, cx) = cx.add_window_view(|window, cx| {
        let watch = Watch::Movie(Title {
            original_language: None,
            id: 1,
            kind: domain::TitleKind::Movie,
            name: "Película de prueba".into(),
            year: Some(2026),
            synopsis: String::new(),
            poster: None,
        });
        let torrents = cx.new(|_| TorrentPanel::new(Ok(torrents)));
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
        binge_group: None,
        source,
        subtitles: vec![],
    }
}

fn http() -> Stream {
    stream(StreamSource::Url("http://127.0.0.1/prueba.mp4".into()))
}

fn report(addons: Vec<AddonStreams>) -> StreamsState {
    let report = StreamsReport {
        installed: addons.len(),
        addons,
        connection: Connection::Stable,
        mbps: None,
    };
    StreamsState::Ready(report.into())
}

fn ready(streams: Vec<Stream>) -> StreamsState {
    report(vec![AddonStreams {
        addon: "Prueba".into(),
        result: Ok(streams),
    }])
}

/// Sin addons no vuelve a llegar nada: el foco va a «Ir a Fuentes» y no a la X.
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

/// Filas enteras con idioma, en el peor caso: pie del mando y aviso de que ninguna fuente lo
/// dice. `height` es el alto del panel, que en la aplicación ocupa toda la ventana.
fn rows_with_a_language(
    cx: &mut TestAppContext,
    (width, height, rem): (f32, f32, f32),
    engine_on: bool,
) -> usize {
    let engine = TestEngine(Default::default(), engine_on);
    let (page, cx, _) = movie_page_with(cx, engine);
    cx.simulate_resize(gpui::size(px(width), px(height)));
    cx.update(|window, _| window.set_rem_size(px(rem)));
    speaks(Some(Language::SpanishLatam), cx);
    if engine_on {
        let torrents = page.read_with(cx, |page, cx| page.movie.read(cx).torrents.clone());
        torrents.update(cx, |panel, cx| {
            panel.ask(cx);
            panel.accept(cx);
        });
        cx.run_until_parked();
    }
    cx.simulate_keystrokes("enter");
    update_sources(&page, ready(vec![torrent_stream(); 9]), cx);
    // La página de prueba tiene encima su botón: la ventana crece lo que él ocupa.
    let panel = cx.debug_bounds("sources-panel").unwrap();
    cx.simulate_resize(gpui::size(px(width), px(2. * height) - panel.size.height));
    cx.run_until_parked();
    let panel = cx.debug_bounds("sources-panel").unwrap();
    assert_eq!(panel.size.height, px(height));
    assert!(cx.debug_bounds("sources-no-language").is_some());
    let list = cx.debug_bounds("sources-list").unwrap();
    (0..9)
        .filter_map(|n| cx.debug_bounds(format!("source-0-{n}").leak()))
        .filter(|row| row.top() >= list.top() && row.bottom() <= list.bottom())
        .count()
}

/// CA-64.3: tres filas en Televisión a 1600 × 900 y escala de 125 % con el motor apagado.
#[gpui::test]
fn three_sources_fit_on_television_with_a_language(cx: &mut TestAppContext) {
    let rows = rows_with_a_language(cx, (1266., 682., 20.), false);
    assert!(rows >= 3, "{rows}");
}

#[gpui::test]
fn four_sources_fit_on_television_with_the_engine_on(cx: &mut TestAppContext) {
    let rows = rows_with_a_language(cx, (1266., 682., 20.), true);
    assert!(rows >= 4, "{rows}");
}

/// CA-52.3, también con idioma.
#[gpui::test]
fn six_sources_fit_on_desktop_with_a_language(cx: &mut TestAppContext) {
    let rows = rows_with_a_language(cx, (1280., 720., 16.), false);
    assert!(rows >= 6, "{rows}");
}

fn torrent_stream() -> Stream {
    stream(StreamSource::Torrent(TorrentFile {
        info_hash: "a".repeat(40),
        file_index: None,
        trackers: vec![],
    }))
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
        original_language: None,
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

#[path = "movie_view_check_tests.rs"]
mod check;

/// Proveedor de una ficha sin recomendaciones propias, como Cinemeta.
struct Sheet(usize);

impl application::MetadataProvider for Sheet {
    fn list(&self, _: domain::TitleKind) -> Result<Vec<Title>, application::MetadataError> {
        Ok(vec![])
    }
    fn poster(&self, url: &str) -> Result<Vec<u8>, application::MetadataError> {
        Err(match url {
            "no-existe" => application::MetadataError::NotFound,
            _ => application::MetadataError::Unavailable("prueba".into()),
        })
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

/// Como `TwoRelated`, pero la portada del primero no existe.
struct OneWithoutCover;

impl application::RelatedProvider for OneWithoutCover {
    fn related(&self, _: &domain::TitleDetails) -> Result<Vec<Title>, application::MetadataError> {
        let mut titles = sample_details(0, 2).recommendations;
        titles[0].poster = Some("no-existe".into());
        titles[1].poster = Some("portada".into());
        Ok(titles)
    }
}

/// CA-47.2: la que no existe sale de la fila; con un fallo pasajero el título se queda.
#[gpui::test]
fn a_related_title_whose_cover_does_not_exist_leaves_the_row(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    let catalog = BrowseCatalog::new(Arc::new(Sheet(0))).with_related(Arc::new(OneWithoutCover));
    movie.update(cx, |movie, cx| movie.load_details(catalog, cx));
    cx.run_until_parked();
    let shown = movie.read_with(cx, |movie, _| {
        let details = movie.detail.details().unwrap();
        details
            .recommendations
            .iter()
            .map(|t| t.id)
            .collect::<Vec<_>>()
    });
    assert_eq!(shown, [11]);

    // Con el foco en otro de la fila, se queda en él.
    movie.update(cx, |movie, cx| {
        let mut details = sample_details(0, 3);
        for title in &mut details.recommendations {
            title.poster = Some(title.id.to_string());
        }
        movie.set_details_for_test(details);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| input::focus_for_test("movie/more/11", window, cx));
    movie.update(cx, |movie, cx| {
        let gone = application::MetadataError::NotFound;
        movie.detail.picture_failed("10".into(), &gone);
        cx.notify();
    });
    cx.run_until_parked();
    assert!(!cx.update(|_, cx| input::is_painted_for_test("movie/more/10", cx)));
    focus_is("movie/more/11", cx);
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

#[cfg(target_os = "windows")]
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

/// Sesión de un perfil con idioma de audio (HU-64); se lee al abrir las fuentes.
fn speaks(language: Option<Language>, cx: &mut VisualTestContext) {
    prefers(
        domain::Preferences {
            audio: language.map(domain::AudioPreference::Language),
            subtitles: None,
        },
        cx,
    );
}

fn prefers(preferences: domain::Preferences, cx: &mut VisualTestContext) {
    cx.update(|_, cx| {
        cx.set_global(ActiveLibrary(Some(LibrarySession {
            profile: domain::ProfileId(1),
            preferences,
            service: Err("sin listas".into()),
            collections: Err("sin colecciones".into()),
            catalog: None,
            settings: None,
        })));
    });
}

fn seeded(description: &str) -> Stream {
    let mut stream = torrent_stream();
    stream.description = description.into();
    stream
}

/// La primera tiene más semillas y es en inglés; la segunda, en latino.
fn two_languages() -> Vec<Stream> {
    vec![seeded("👤 90 English"), seeded("👤 5 Latino")]
}

fn addons(first: Vec<Stream>, second: Vec<Stream>) -> StreamsState {
    report(
        [first, second]
            .into_iter()
            .map(|streams| AddonStreams {
                addon: "Prueba".into(),
                result: Ok(streams),
            })
            .collect(),
    )
}

#[track_caller]
fn above(first: &'static str, second: &'static str, cx: &mut VisualTestContext) {
    let top = |selector, cx: &mut VisualTestContext| cx.debug_bounds(selector).unwrap().top();
    assert!(
        top(first, cx) < top(second, cx),
        "{first} va antes que {second}"
    );
}

/// Los idiomas de la lista son `wanted`; ninguno son todas.
#[track_caller]
fn chosen(page: &Entity<MoviePage>, wanted: &[Language], cx: &mut VisualTestContext) {
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.read_with(cx, |movie, cx| {
        assert_eq!(movie.shown_tab(cx).languages(), wanted)
    });
}

/// Abre los idiomas, pulsa `keys` y vuelve a la lista.
fn pick(keys: &[&str], cx: &mut VisualTestContext) {
    click(sources::OPEN_TABS, cx);
    for key in keys {
        click(key, cx);
        focus_is(key, cx);
    }
    cx.simulate_keystrokes("escape");
    focus_is(sources::OPEN_TABS, cx);
}

const LATINO_TAB: &str = "sources/tab/es-419";
const ALL_TAB: &str = "sources/tab/all";
const ENGLISH_TAB: &str = "sources/tab/en";

#[gpui::test]
fn choosing_languages_keeps_the_focus_and_the_list_returns_to_the_top(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    speaks(Some(Language::SpanishLatam), cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, StreamsState::Loading, cx);
    let strip = cx.debug_bounds("sources-tabs").expect("desde la carga");

    let mut streams = two_languages();
    streams.extend(vec![seeded("👤 1"); 20]);
    update_sources(&page, addons(streams.clone(), vec![]), cx);
    assert_eq!(cx.debug_bounds("sources-tabs").unwrap(), strip);
    chosen(&page, &[Language::SpanishLatam], cx);
    // La de latino y, debajo, las que no lo dicen; la de inglés no.
    above("source-0-1", "sources-unknown", cx);
    above("sources-unknown", "source-0-2", cx);
    assert!(cx.debug_bounds("source-0-0").is_none());
    focus_is("sources/row/0-1", cx);

    // Arriba lleva a los idiomas y abajo, a la primera fila.
    cx.simulate_keystrokes("up");
    focus_is(sources::OPEN_TABS, cx);
    cx.simulate_keystrokes("down");
    focus_is("sources/row/0-1", cx);

    // Con el teclado: se marca otro sin quitar el primero, y Esc solo cierra los idiomas.
    let scroll = page.read_with(cx, |page, cx| page.movie.read(cx).streams_scroll.clone());
    scroll.set_offset(point(px(0.), px(-200.)));
    cx.update(|window, cx| input::focus_for_test(sources::OPEN_TABS, window, cx));
    cx.simulate_keystrokes("enter");
    focus_is(LATINO_TAB, cx);
    above(LATINO_TAB, ALL_TAB, cx);
    above(ALL_TAB, ENGLISH_TAB, cx);
    cx.simulate_keystrokes("down down enter");
    focus_is(ENGLISH_TAB, cx);
    cx.simulate_keystrokes("escape");
    focus_is(sources::OPEN_TABS, cx);
    chosen(&page, &[Language::SpanishLatam, Language::English], cx);
    assert_eq!(scroll.offset(), point(px(0.), px(0.)));
    above("source-0-0", "source-0-1", cx);
    above("source-0-1", "sources-unknown", cx);

    // Quitar los dos deja todas, y «Todas» quita los que haya.
    pick(&[LATINO_TAB, ENGLISH_TAB], cx);
    chosen(&page, &[], cx);
    pick(&[ENGLISH_TAB, ALL_TAB], cx);
    chosen(&page, &[], cx);
    assert!(cx.debug_bounds("sources-unknown").is_none());
    assert!(player.calls.lock().unwrap().is_empty());

    // Otro addon trae un idioma nuevo con los idiomas a la vista: va al final sin mover los
    // demás ni el foco.
    click(sources::OPEN_TABS, cx);
    let places = [LATINO_TAB, ALL_TAB, ENGLISH_TAB].map(|key| cx.debug_bounds(key).unwrap().top());
    let french = vec![seeded("👤 500 French"), seeded("👤 400 French")];
    update_sources(&page, addons(streams, french), cx);
    focus_is(ALL_TAB, cx);
    assert_eq!(
        [LATINO_TAB, ALL_TAB, ENGLISH_TAB].map(|key| cx.debug_bounds(key).unwrap().top()),
        places
    );
    above(ENGLISH_TAB, "sources/tab/fr", cx);
    click("sources/languages-done", cx);
    focus_is(sources::OPEN_TABS, cx);
    above("source-1-0", "source-0-0", cx);

    // Mirar los idiomas sin cambiarlos no mueve la lista.
    scroll.set_offset(point(px(0.), px(-100.)));
    pick(&[ALL_TAB], cx);
    assert_eq!(scroll.offset(), point(px(0.), px(-100.)));
}

#[gpui::test]
fn languages_chosen_while_loading_keep_the_focus_when_sources_arrive(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    speaks(Some(Language::SpanishSpain), cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, StreamsState::Loading, cx);
    pick(&[ALL_TAB], cx);
    update_sources(&page, ready(two_languages()), cx);
    focus_is(sources::OPEN_TABS, cx);
    above("source-0-0", "source-0-1", cx);
}

/// Una lista larga solo pinta lo que se ve y algo más, y se recorre entera (AD-110).
#[gpui::test]
fn a_long_list_paints_only_what_is_near_the_view(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(vec![seeded("👤 1"); 300]), cx);
    let painted = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            (0..300)
                .filter(|n| input::is_painted_for_test(&sources::row_key((0, *n)), cx))
                .collect::<Vec<_>>()
        })
    };
    let first = painted(cx);
    assert!(first.len() < 40 && first[0] == 0, "{first:?}");
    // El foco baja fila a fila más allá de lo pintado al abrir.
    for _ in 0..60 {
        cx.simulate_keystrokes("down");
    }
    focus_is("sources/row/0-60", cx);
    // Con la rueda lejos, la enfocada sigue ahí y se pinta lo que se ve.
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    let scroll = movie.read_with(cx, |movie, _| movie.streams_scroll.clone());
    let end = -scroll.max_offset().y;
    scroll.set_offset(point(px(0.), end));
    movie.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let last = painted(cx);
    assert!(
        last.contains(&299) && last.contains(&60) && last.len() < 40,
        "{last:?}"
    );
    focus_is("sources/row/0-60", cx);
}

#[gpui::test]
fn without_a_language_all_is_chosen_and_the_order_is_the_classic(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    speaks(None, cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(two_languages()), cx);
    chosen(&page, &[], cx);
    assert!(cx.debug_bounds("sources-no-language").is_none());
    above("source-0-0", "source-0-1", cx);
    focus_is("sources/row/0-0", cx);
    // La fila sí dice lo que declara la fuente (CA-64.4).
    assert!(cx.debug_bounds("source-audio-0-1").is_some());
    click(sources::OPEN_TABS, cx);
    above(ALL_TAB, ENGLISH_TAB, cx);
}

/// AD-111: no hay un «Español» aparte; una fuente que solo dice eso ofrece las dos variantes, y un
/// perfil que lo tenía empieza con las dos marcadas.
#[gpui::test]
fn plain_spanish_is_offered_as_its_two_variants(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    speaks(Some(Language::Spanish), cx);
    click(sources::TRIGGER, cx);
    update_sources(&page, ready(vec![seeded("👤 9 🇪🇸"), seeded("English")]), cx);
    chosen(&page, &Language::SPANISH_VARIANTS, cx);
    click(sources::OPEN_TABS, cx);
    assert!(cx.debug_bounds(LATINO_TAB).is_some());
    assert!(cx.debug_bounds("sources/tab/es-ES").is_some());
    assert!(cx.debug_bounds("sources/tab/es").is_none());
}

/// CA-66.1: las variantes del español van antes que idiomas con más fuentes.
#[gpui::test]
fn the_other_spanish_goes_before_languages_with_more_sources(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    speaks(Some(Language::SpanishLatam), cx);
    click(sources::TRIGGER, cx);
    let streams = ["English", "English", "Castellano", "Latino"].map(seeded);
    update_sources(&page, addons(streams.to_vec(), vec![]), cx);
    click(sources::OPEN_TABS, cx);
    above(LATINO_TAB, ALL_TAB, cx);
    above(ALL_TAB, "sources/tab/es-ES", cx);
    above("sources/tab/es-ES", ENGLISH_TAB, cx);
}

/// CA-66.4: la del perfil sale aunque no haya ninguna, y lo dice cuando ya respondieron todos
/// sin mover la fila que se mira.
#[gpui::test]
fn the_profile_tab_shows_with_nothing_and_says_so_once_all_answered(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    speaks(Some(Language::SpanishLatam), cx);
    click(sources::TRIGGER, cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, _| movie.unanswered = vec![1]);
    let english = vec![
        seeded("👤 9 English"),
        seeded("👤 2 Sub Latino"),
        seeded("👤 1"),
    ];
    update_sources(&page, addons(english.clone(), vec![]), cx);
    chosen(&page, &[Language::SpanishLatam], cx);
    assert!(cx.debug_bounds("sources-no-language").is_none());
    assert!(cx.debug_bounds("source-0-0").is_none(), "en inglés");
    assert!(cx.debug_bounds("source-audio-0-1").is_none(), "subtítulos");
    assert!(cx.debug_bounds("sources-more").unwrap().bottom() <= px(200.));
    cx.simulate_keystrokes("down");
    focus_is("sources/row/0-2", cx);
    let row = cx.debug_bounds("source-0-2").unwrap();

    movie.update(cx, |movie, _| movie.unanswered.clear());
    update_sources(&page, addons(english, vec![]), cx);
    assert!(cx.debug_bounds("sources-more").is_none());
    above("sources-no-language", "source-0-2", cx);
    above("sources-unknown", "source-0-2", cx);
    assert_eq!(cx.debug_bounds("source-0-2").unwrap(), row);
    focus_is("sources/row/0-2", cx);
}

/// CA-66.6: la pestaña se recuerda por perfil, también si el título no la trae.
#[gpui::test]
fn the_chosen_tab_is_remembered_for_each_profile(cx: &mut TestAppContext) {
    let store = Arc::new(infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
    let profiles = application::ManageProfiles::new(store.clone());
    let ids = ["Ana", "Luis"].map(|name| profiles.create(name).unwrap().id);
    let (page, cx, _) = movie_page(cx);
    let open = |profile, streams, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            cx.set_global(ActiveLibrary(Some(LibrarySession {
                profile,
                preferences: domain::Preferences {
                    audio: Some(domain::AudioPreference::Language(Language::SpanishLatam)),
                    subtitles: None,
                },
                service: Err("sin listas".into()),
                collections: Err("sin colecciones".into()),
                catalog: None,
                settings: Some(application::ManageSettings::new(store.clone())),
            })));
        });
        click(sources::TRIGGER, cx);
        update_sources(&page, ready(streams), cx);
    };
    open(ids[0], two_languages(), cx);
    pick(&[LATINO_TAB, ENGLISH_TAB], cx);
    cx.simulate_keystrokes("escape");
    open(ids[0], two_languages(), cx);
    chosen(&page, &[Language::English], cx);
    focus_is("sources/row/0-0", cx);
    cx.simulate_keystrokes("escape");
    open(ids[1], two_languages(), cx);
    chosen(&page, &[Language::SpanishLatam], cx);
    cx.simulate_keystrokes("escape");
    open(ids[0], vec![seeded("👤 1 Latino")], cx);
    chosen(&page, &[Language::English], cx);
}

/// CA-66.10: con todo lo que puede decir una fila, en Televisión a 1600 × 900 y 125 % lo único
/// que se recorta es el nombre del addon. La letra de las pruebas es más ancha que la real.
fn the_fullest_row_fits(cx: &mut TestAppContext, engine_on: bool) {
    let engine = TestEngine(Default::default(), engine_on);
    let (page, cx, _) = movie_page_with(cx, engine);
    cx.simulate_resize(gpui::size(px(1266.), px(682.)));
    cx.update(|window, _| window.set_rem_size(px(20.)));
    speaks(Some(Language::SpanishLatam), cx);
    if engine_on {
        let torrents = page.read_with(cx, |page, cx| page.movie.read(cx).torrents.clone());
        torrents.update(cx, |panel, cx| {
            panel.ask(cx);
            panel.accept(cx);
        });
        cx.run_until_parked();
    }
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    cx.simulate_keystrokes("enter");
    movie.update(cx, |movie, _| {
        movie.title_language = Some(Language::English)
    });
    // «Multi audio» deja además el botón de comprobar.
    let mut full = seeded("👤 886 💾 8.8 GB Multi Audio Latino");
    full.addon = "Un addon de nombre larguísimo que no cabe en la fila".into();
    full.subtitles.push(Subtitle {
        url: "http://127.0.0.1/prueba.srt".into(),
        lang: "spa".into(),
    });
    update_sources(&page, ready(vec![full]), cx);
    let row = cx.debug_bounds("source-0-0").unwrap();
    assert_eq!(row.size.height, px(70.));
    let edge = match cx.debug_bounds("sources/check/0-0") {
        Some(check) => check.left(),
        None => row.right(),
    };
    assert_eq!(cx.debug_bounds("sources/check/0-0").is_some(), engine_on);
    let last = if engine_on {
        "source-subtitles-0-0"
    } else {
        "source-torrent-0-0"
    };
    let last = cx.debug_bounds(last).unwrap();
    assert!(last.right() <= edge, "{last:?} {row:?} {edge:?}");
}

#[gpui::test]
fn the_fullest_row_fits_on_television_with_the_engine_off(cx: &mut TestAppContext) {
    the_fullest_row_fits(cx, false);
}

#[gpui::test]
fn the_fullest_row_fits_on_television_with_the_engine_on(cx: &mut TestAppContext) {
    the_fullest_row_fits(cx, true);
}

fn audio_track(id: u32, lang: &str, selected: bool) -> application::Track {
    application::Track {
        id,
        lang: Some(lang.into()),
        title: None,
        selected,
        external: false,
        forced: false,
        hearing_impaired: false,
        visual_impaired: false,
    }
}

/// El reproductor ya lee las pistas del medio que se le dio.
fn playing(player: &FakePlayer, tracks: Vec<application::Track>, cx: &mut VisualTestContext) {
    {
        let mut info = player.info.lock().unwrap();
        info.state = PlaybackState::Playing;
        info.audio_tracks = tracks;
    }
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    cx.run_until_parked();
}

fn play_first(page: &Entity<MoviePage>, language: Option<Language>, cx: &mut VisualTestContext) {
    speaks(language, cx);
    click(sources::TRIGGER, cx);
    update_sources(page, ready(vec![http()]), cx);
    cx.simulate_keystrokes("enter");
}

#[gpui::test]
fn the_profile_audio_is_asked_before_loading_and_not_changed_afterwards(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    play_first(&page, Some(Language::SpanishLatam), cx);
    // Se prefirió antes de cargar.
    assert_eq!(
        *player.preferred.lock().unwrap(),
        [(Some(Language::SpanishLatam), 0)]
    );
    // La pista la elige el reproductor al abrir el medio (CA-66.9): la pantalla no la cambia,
    // aunque suene otra, ni avisa, porque el medio trae el idioma.
    let tracks = vec![audio_track(1, "eng", true), audio_track(2, "es-419", false)];
    playing(&player, tracks, cx);
    assert_eq!(*player.calls.lock().unwrap(), [Call::Load]);
    assert!(cx.debug_bounds("player-notice").is_none());
}

#[gpui::test]
fn a_source_without_the_language_says_so_without_stopping(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    play_first(&page, Some(Language::English), cx);
    playing(&player, vec![audio_track(1, "spa", true)], cx);
    assert!(cx.debug_bounds("player-notice").is_some());
    assert_eq!(*player.calls.lock().unwrap(), [Call::Load]);
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(7));
    cx.run_until_parked();
    assert!(cx.debug_bounds("player-notice").is_none());
}

/// Reproduce con un perfil en inglés una fuente con audio `lang` y abre el panel de pistas.
fn tracks_of<'a>(
    cx: &'a mut TestAppContext,
    from_library: bool,
    lang: &str,
) -> (
    Entity<MoviePage>,
    &'a mut VisualTestContext,
    Arc<FakePlayer>,
) {
    let (page, cx, player) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, _| movie.from_library = from_library);
    play_first(&page, Some(Language::English), cx);
    playing(&player, vec![audio_track(1, lang, true)], cx);
    let view = movie.read_with(cx, |movie, _| movie.playback().unwrap().clone());
    frame(&view, &player, cx);
    cx.simulate_keystrokes("t");
    cx.run_until_parked();
    assert!(cx.debug_bounds("player-tracks-panel").is_some());
    (page, cx, player)
}

/// CA-64.7: la última acción del panel de pistas vuelve a la lista sin salir del título.
fn choose_another_returns_to_the_list(cx: &mut TestAppContext, from_library: bool) {
    let (page, cx, player) = tracks_of(cx, from_library, "spa");
    click("player/tracks/other", cx);
    cx.run_until_parked();
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    assert!(movie.read_with(cx, |movie, _| movie.playing.is_none() && movie.sources_open));
    assert!(cx.debug_bounds("sources-panel").is_some());
    assert!(player.calls.lock().unwrap().contains(&Call::Stop));
    assert!(!page.read_with(cx, |page, _| page.went_back));
    focus_is("sources/row/0-0", cx);
}

#[gpui::test]
fn a_source_without_the_language_offers_another_one(cx: &mut TestAppContext) {
    choose_another_returns_to_the_list(cx, false);
}

#[gpui::test]
fn choosing_another_source_from_the_library_stays_in_the_title(cx: &mut TestAppContext) {
    choose_another_returns_to_the_list(cx, true);
}

#[gpui::test]
fn a_source_with_the_language_does_not_offer_another(cx: &mut TestAppContext) {
    let (_, cx, _) = tracks_of(cx, false, "eng");
    assert!(cx.debug_bounds("player-other-source").is_none());
}

/// CA-63.1: la pantalla de apertura lleva el año de una película o la temporada y el episodio.
#[gpui::test]
fn the_opening_screen_names_the_year_or_the_episode(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, _| {
        let cover = movie.cover();
        assert_eq!(cover.title.as_ref(), "Película de prueba");
        assert_eq!(cover.detail.as_deref(), Some("2026"));
        assert!(!cover.episode && cover.art.is_none());
        let episode = Episode {
            season: 1,
            number: 2,
            name: String::new(),
            runtime_minutes: None,
            thumbnail: None,
            aired: true,
        };
        movie.watch = Watch::Episode(movie.watch.title().clone(), episode);
        let cover = movie.cover();
        assert_eq!(cover.detail.as_deref(), Some("Temporada 1 · Episodio 2"));
        assert!(cover.episode);
    });
}

#[gpui::test]
fn a_profile_without_a_language_clears_the_shared_player_preference(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    play_first(&page, Some(Language::SpanishSpain), cx);
    let back = cx.debug_bounds("player-back").unwrap().center();
    cx.simulate_click(back, Modifiers::default());
    cx.simulate_keystrokes("escape");
    play_first(&page, None, cx);
    let preferred: Vec<_> = player
        .preferred
        .lock()
        .unwrap()
        .iter()
        .map(|&(language, _)| language)
        .collect();
    assert_eq!(preferred, [Some(Language::SpanishSpain), None]);
    playing(&player, vec![audio_track(1, "eng", true)], cx);
    assert!(cx.debug_bounds("player-notice").is_none());
}

/// Lo que prefiere un perfil no pasa al siguiente, que comparte el reproductor.
#[gpui::test]
fn the_subtitles_of_a_profile_do_not_pass_to_the_next_one(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    let spanish = domain::Preferences {
        audio: Some(domain::AudioPreference::Language(Language::SpanishLatam)),
        subtitles: Some(Language::SpanishLatam),
    };
    let subtitle = || audio_track(7, "spa", false);
    let chosen = |player: &FakePlayer| {
        let calls = player.calls.lock().unwrap();
        calls
            .iter()
            .filter(|call| matches!(call, Call::Subtitle(_)))
            .count()
    };
    let play = |preferences, page: &Entity<MoviePage>, cx: &mut VisualTestContext| {
        prefers(preferences, cx);
        click(sources::TRIGGER, cx);
        update_sources(page, ready(vec![http()]), cx);
        cx.simulate_keystrokes("enter");
        player.info.lock().unwrap().subtitle_tracks = vec![subtitle()];
        playing(&player, vec![audio_track(1, "spa", true)], cx);
    };
    play(spanish, &page, cx);
    assert_eq!(chosen(&player), 1);
    let back = cx.debug_bounds("player-back").unwrap().center();
    cx.simulate_click(back, Modifiers::default());
    cx.simulate_keystrokes("escape");
    play(Default::default(), &page, cx);
    assert_eq!(chosen(&player), 1);
    assert_eq!(player.preferred.lock().unwrap().last().unwrap().0, None);
}

/// HU-75: la fuente con la que se vio sale primera y enfocada, también si llega después que otras,
/// y otra pasa a serlo al verla.
#[gpui::test]
fn the_last_source_used_comes_first_and_focused(cx: &mut TestAppContext) {
    let (page, cx, player) = movie_page(cx);
    let store = infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap();
    let profile = application::ProfileStore::insert(&store, "Ana").unwrap().id;
    let progress = ManageProgress::new(Arc::new(store));
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, _| {
        movie.track_progress(Some((progress.clone(), profile)))
    });
    let named = |name: &str| Stream {
        name: name.into(),
        ..http()
    };
    let list = || vec![named("Una"), named("Dos"), named("Tres")];
    let saved = || {
        let entries = progress.continue_watching(profile).unwrap();
        entries.first().and_then(|entry| entry.source.clone())
    };

    cx.simulate_keystrokes("enter");
    update_sources(&page, ready(list()), cx);
    focus_is("sources/row/0-0", cx);
    assert!(cx.debug_bounds("source-last-0-2").is_none());
    cx.simulate_keystrokes("down down enter");
    assert_eq!(saved(), None, "todavía no se ha visto nada");
    {
        let mut info = player.info.lock().unwrap();
        info.state = PlaybackState::Playing;
        info.position_secs = Some(30.);
        info.duration_secs = Some(100.);
    }
    cx.executor().advance_clock(Duration::from_secs(6));
    cx.run_until_parked();
    let back = cx.debug_bounds("player-back").unwrap().center();
    cx.simulate_click(back, Modifiers::default());
    assert!(saved().unwrap().contains("Tres"));
    // Al volver del reproductor nada cambia de sitio.
    above("source-0-0", "source-0-2", cx);

    cx.simulate_keystrokes("escape enter");
    update_sources(&page, addons(vec![named("Una")], vec![]), cx);
    focus_is("sources/row/0-0", cx);
    update_sources(&page, addons(vec![named("Una")], vec![named("Tres")]), cx);
    focus_is("sources/row/1-0", cx);
    above("source-1-0", "source-0-0", cx);
    assert!(cx.debug_bounds("source-last-1-0").is_some());
    assert!(cx.debug_bounds("source-last-0-0").is_none());
}

/// Con un idioma elegido, la última usada sube aunque no diga el suyo; sin semillas se marca, pero
/// no sube; y si es de otro idioma no sale.
#[gpui::test]
fn the_last_source_used_respects_the_languages_and_the_dead_torrents(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    speaks(Some(Language::SpanishLatam), cx);
    cx.simulate_keystrokes("enter");
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    for (last, marked, first) in [
        ("👤 5 Sin decir", true, "source-0-1"),
        ("👤 0 Sin decir", true, "source-0-0"),
        ("👤 5 English", false, "source-0-0"),
    ] {
        let mut last = seeded(last);
        if let StreamSource::Torrent(file) = &mut last.source {
            file.info_hash = "b".repeat(40);
        }
        movie.update(cx, |movie, _| {
            movie.last_source = ReadSource::new((0, 0), &last)
                .fingerprint()
                .map(sources::Remembered::Last);
        });
        update_sources(&page, ready(vec![seeded("👤 9 Latino"), last]), cx);
        assert_eq!(cx.debug_bounds("source-last-0-1").is_some(), marked);
        let other = if first == "source-0-0" {
            "source-0-1"
        } else {
            "source-0-0"
        };
        if marked {
            above(first, other, cx);
        } else {
            assert!(cx.debug_bounds(other).is_none());
        }
    }
    // Sola arriba, no cuenta como una del idioma: se sigue diciendo que no hay ninguna.
    let mut last = seeded("👤 5 Sin decir");
    last.name = "Otra".into();
    movie.update(cx, |movie, _| {
        movie.last_source = ReadSource::new((0, 0), &last)
            .fingerprint()
            .map(sources::Remembered::Last);
    });
    update_sources(&page, ready(vec![last]), cx);
    let row = cx.debug_bounds("source-0-0").unwrap();
    let notice = cx.debug_bounds("sources-no-language").unwrap();
    assert!(row.bottom() <= notice.top(), "{row:?} {notice:?}");
}

/// El siguiente episodio, sin fuente propia, propone la del mismo torrent que el anterior; con
/// fuente propia manda la suya, y con dos archivos posibles no se propone ninguno.
#[gpui::test]
fn the_next_episode_offers_the_same_pack(cx: &mut TestAppContext) {
    let (page, cx, _) = movie_page(cx);
    let store = infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap();
    let profile = application::ProfileStore::insert(&store, "Ana").unwrap().id;
    let progress = ManageProgress::new(Arc::new(store));
    let file = |hash: &str, index, text: &str| {
        let mut stream = seeded(text);
        if let StreamSource::Torrent(file) = &mut stream.source {
            file.info_hash = hash.repeat(40);
            file.file_index = Some(index);
        }
        stream
    };
    let print = |stream: &Stream| ReadSource::new((0, 0), stream).fingerprint();
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, _| {
        movie.track_progress(Some((progress.clone(), profile)));
        movie.came_from(print(&file("b", 3, "")));
    });
    let other = file("a", 0, "👤 90 Otra");
    let pack = file("b", 4, "👤 5 Paquete");
    let list = || ready(vec![other.clone(), pack.clone()]);

    cx.simulate_keystrokes("enter");
    update_sources(&page, list(), cx);
    focus_is("sources/row/0-1", cx);
    above("source-0-1", "source-0-0", cx);
    assert!(cx.debug_bounds("source-last-0-1").is_some());

    // Otro addon ofrece el mismo archivo: sigue siendo uno solo.
    let twice = addons(vec![other.clone(), pack.clone()], vec![pack.clone()]);
    update_sources(&page, twice, cx);
    assert!(cx.debug_bounds("source-last-0-1").is_some());
    let unclear = vec![other.clone(), pack.clone(), file("b", 5, "👤 4 Extra")];
    update_sources(&page, ready(unclear), cx);
    assert!(cx.debug_bounds("source-last-0-1").is_none());
    above("source-0-0", "source-0-1", cx);
    let dead = vec![other.clone(), file("b", 4, "👤 0 Paquete")];
    update_sources(&page, ready(dead), cx);
    above("source-0-0", "source-0-1", cx);

    let title = movie.read_with(cx, |movie, _| movie.watch.title().into());
    let entry = ProgressEntry {
        title,
        season: None,
        episode: None,
        position_secs: 30.,
        duration_secs: Some(100.),
        updated_at_ms: 1,
        watched: false,
        source: print(&other),
    };
    progress.save(profile, &entry).unwrap();
    cx.simulate_keystrokes("escape enter");
    update_sources(&page, list(), cx);
    focus_is("sources/row/0-0", cx);
    assert!(cx.debug_bounds("source-last-0-0").is_some());
    assert!(cx.debug_bounds("source-last-0-1").is_none());
}
