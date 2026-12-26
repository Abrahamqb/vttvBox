//! Comprobación del idioma de las fuentes (HU-65), con un motor falso que responde cuando la
//! prueba quiere y la memoria de SQLite.

use super::*;
use application::{ManageSettings, SourceCodes, TrackInfo, Tracks};
use infra_store::SqliteStore;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

#[derive(Default)]
struct Checker {
    on: AtomicBool,
    /// Hashes por los que se ha preguntado, en orden.
    asked: Mutex<Vec<String>>,
    /// Como `asked`, de las pruebas de conexión.
    tested: Mutex<Vec<String>>,
    cancelled: AtomicUsize,
    finished: AtomicUsize,
    /// Sin respuesta para un hash, se espera hasta que se dé o se cancele.
    answers: Mutex<HashMap<String, Result<Tracks, TorrentError>>>,
    /// No atiende a la cancelación: su resultado llega tarde.
    deaf: AtomicBool,
}

impl TorrentEngine for Checker {
    fn is_on(&self) -> bool {
        self.on.load(Ordering::SeqCst)
    }
    fn turn_on(&self) -> Result<(), TorrentError> {
        self.on.store(true, Ordering::SeqCst);
        Ok(())
    }
    fn turn_off(&self) {
        self.on.store(false, Ordering::SeqCst);
    }
    fn open(&self, _: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError> {
        Ok(Box::new(TestMedia))
    }
    fn tracks(&self, file: &TorrentFile, cancelled: &AtomicBool) -> Result<Tracks, TorrentError> {
        self.asked.lock().unwrap().push(file.info_hash.clone());
        self.wait(file, cancelled)
    }
    fn answers(
        &self,
        file: &TorrentFile,
        read_tracks: bool,
        cancelled: &AtomicBool,
    ) -> Result<(Duration, Option<Tracks>), TorrentError> {
        self.tested.lock().unwrap().push(file.info_hash.clone());
        let tracks = self.wait(file, cancelled)?;
        let after = Duration::from_millis(match &file.info_hash[..1] {
            "f" => 100,
            "b" => 300,
            _ => 1200,
        });
        Ok((after, read_tracks.then_some(tracks)))
    }
}

impl Checker {
    /// Espera la respuesta que dé la prueba, o la cancelación.
    fn wait(&self, file: &TorrentFile, cancelled: &AtomicBool) -> Result<Tracks, TorrentError> {
        let result = loop {
            if cancelled.load(Ordering::SeqCst) && !self.deaf.load(Ordering::SeqCst) {
                self.cancelled.fetch_add(1, Ordering::SeqCst);
                break Err(TorrentError::Open("comprobación cancelada".into()));
            }
            if let Some(answer) = self.answers.lock().unwrap().get(&file.info_hash) {
                break answer.clone();
            }
            std::thread::sleep(Duration::from_millis(1));
        };
        self.finished.fetch_add(1, Ordering::SeqCst);
        result
    }
}

struct Checks<'a> {
    movie: Entity<MovieView>,
    cx: &'a mut VisualTestContext,
    player: Arc<FakePlayer>,
    engine: Arc<Checker>,
    store: Arc<SqliteStore>,
}

/// Página con el motor encendido o no, sin abrir aún las fuentes.
fn setup(cx: &mut TestAppContext, engine_on: bool) -> Checks<'_> {
    // Las comprobaciones van en hilos propios.
    cx.executor().allow_parking();
    let engine = Arc::new(Checker::default());
    let store = Arc::new(SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
    let torrents = Torrents::new(engine.clone())
        .remembering(ManageSettings::new(store.clone()))
        .with_memory(store.clone());
    let (page, cx, player) = movie_page_on(cx, torrents);
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    let mut checks = Checks {
        movie,
        cx,
        player,
        engine,
        store,
    };
    if engine_on {
        checks.turn_on();
    }
    checks
}

impl Checks<'_> {
    fn turn_on(&mut self) {
        let torrents = self
            .movie
            .read_with(self.cx, |movie, _| movie.torrents.clone());
        torrents.update(self.cx, |panel, cx| {
            panel.ask(cx);
            panel.accept(cx);
        });
        self.cx.run_until_parked();
    }

    /// Abre las fuentes con un perfil de `language` y llega la respuesta del único addon.
    fn open(&mut self, language: Option<Language>, streams: Vec<Stream>) {
        speaks(language, self.cx);
        click(sources::TRIGGER, self.cx);
        self.arrive(streams);
    }

    fn arrive(&mut self, streams: Vec<Stream>) {
        self.movie.update(self.cx, |movie, cx| {
            movie.streams = ready(vec![]);
            movie.unanswered = vec![0];
            movie.answered(0, Ok(streams), cx);
        });
        self.cx.run_until_parked();
    }

    fn until(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        for _ in 0..3000 {
            self.cx.run_until_parked();
            if done(self) {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("no llegó: {what}");
    }

    fn asked(&mut self, count: usize) -> Vec<String> {
        self.until("las comprobaciones", |this| {
            this.engine.asked.lock().unwrap().len() >= count
        });
        // Por si llegara alguna de más.
        std::thread::sleep(Duration::from_millis(20));
        let mut asked = self.engine.asked.lock().unwrap().clone();
        asked.sort();
        asked
    }

    fn answer(&mut self, of: char, answer: Result<&[&str], TorrentError>) {
        let tracks = answer.map(|codes| Tracks {
            audio: codes
                .iter()
                .map(|code| TrackInfo {
                    lang: Some((*code).into()),
                    ..TrackInfo::default()
                })
                .collect(),
            subtitles: vec![],
        });
        self.engine.answers.lock().unwrap().insert(hash(of), tracks);
        self.until("el resultado", |this| {
            this.movie.read_with(this.cx, |movie, _| {
                let key = (hash(of), None);
                movie.checks.states.get(&key) != Some(&checks::Check::Checking)
                    && !matches!(
                        movie.checks.links.get(&checks::LinkKey::File(key)),
                        Some(checks::Link::Testing { .. })
                    )
            })
        });
    }

    /// Los hashes cuya conexión se probó, cuando ya son `count`.
    fn tested(&mut self, count: usize) -> Vec<String> {
        self.until("las pruebas", |this| {
            this.engine.tested.lock().unwrap().len() >= count
        });
        std::thread::sleep(Duration::from_millis(20));
        self.cx.run_until_parked();
        let mut tested = self.engine.tested.lock().unwrap().clone();
        tested.sort();
        tested
    }

    fn painted(&mut self, selector: &'static str) -> bool {
        self.cx.debug_bounds(selector).is_some()
    }

    fn played(&mut self) -> bool {
        !self.player.calls.lock().unwrap().is_empty()
    }
}

fn hash(of: char) -> String {
    of.to_string().repeat(40)
}

fn source(of: char, description: &str) -> Stream {
    let mut stream = stream(StreamSource::Torrent(TorrentFile {
        info_hash: hash(of),
        file_index: None,
        trackers: vec![],
    }));
    stream.description = description.into();
    stream
}

/// Siete sin idioma, de más a menos semillas: a (70) … g (10).
fn seven() -> Vec<Stream> {
    "abcdefg"
        .chars()
        .zip((1..=7).rev())
        .map(|(of, n)| source(of, &format!("👤 {}0", n)))
        .collect()
}

fn hashes(of: &str) -> Vec<String> {
    of.chars().map(hash).collect()
}

const LATINO: Option<Language> = Some(Language::SpanishLatam);

/// CA-65.1: con el motor apagado no se pregunta por ninguna ni hay botones.
#[gpui::test]
fn with_the_engine_off_nothing_is_checked(cx: &mut TestAppContext) {
    let mut t = setup(cx, false);
    t.open(LATINO, seven());
    std::thread::sleep(Duration::from_millis(20));
    t.cx.run_until_parked();
    assert!(t.engine.asked.lock().unwrap().is_empty());
    assert!(!t.painted("sources/check/0-0"));
}

/// CA-61.2: con los idiomas apagados no hay orden, etiquetas, botones ni comprobaciones.
#[gpui::test]
fn with_languages_off_the_list_is_the_one_from_before(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::Languages(false)));
    t.open(
        LATINO,
        vec![source('a', "👤 9"), source('b', "👤 5 Latino")],
    );
    std::thread::sleep(Duration::from_millis(20));
    t.cx.run_until_parked();
    assert!(t.engine.asked.lock().unwrap().is_empty());
    for selector in ["sources-tabs", "sources/check/0-0", "source-audio-0-1"] {
        assert!(!t.painted(selector), "{selector}");
    }
    let (a, b) = (
        t.cx.debug_bounds("source-0-0"),
        t.cx.debug_bounds("source-0-1"),
    );
    assert!(a.unwrap().top() < b.unwrap().top());
}

/// CA-65.1: las 5 con más semillas entre las que no dicen su idioma ni se recuerdan, sin las
/// de 0 y en el orden de semillas, no en el del idioma.
#[gpui::test]
fn the_five_best_seeded_unknown_sources_are_checked_once(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    application::LanguageMemory::remember(
        &*t.store,
        &TorrentFile {
            info_hash: hash('z'),
            file_index: None,
            trackers: vec![],
        },
        &SourceCodes {
            audio: vec!["es-419".into()],
            subtitles: None,
        },
    )
    .unwrap();
    let mut streams = seven();
    streams.push(source('y', "👤 900 Latino"));
    streams.push(source('z', "👤 800"));
    streams.push(source('x', "👤 0"));
    t.open(LATINO, streams.clone());
    assert_eq!(t.asked(5), hashes("abcde"));
    // La recordada dice su idioma sin preguntar.
    assert!(t.painted("source-audio-0-8"));
    assert!(t.painted("source-check-0-0"), "Comprobando…");

    // Otra respuesta no elige más en la misma apertura.
    t.arrive(streams);
    assert_eq!(t.asked(5), hashes("abcde"));
}

/// CA-65.2: pulsar el botón no reproduce, con ratón ni teclado, y la sexta espera turno.
#[gpui::test]
fn the_check_button_does_not_play_and_waits_its_turn(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    t.open(LATINO, seven());
    t.asked(5);
    click("sources/check/0-5", t.cx);
    click("sources/check/0-5", t.cx);
    assert!(!t.played());
    assert!(t.painted("source-check-0-5"));
    assert_eq!(t.asked(5).len(), 5);
    t.answer('a', Ok(&["eng"]));
    assert_eq!(t.asked(6), hashes("abcdef"));

    // Con el teclado: derecha desde la fila llega al botón y Enter comprueba sin reproducir.
    t.cx.update(|window, cx| input::focus_for_test("sources/row/0-6", window, cx));
    t.cx.simulate_keystrokes("right");
    focus_is("sources/check/0-6", t.cx);
    t.cx.simulate_keystrokes("enter");
    assert!(!t.played());
    assert!(t.painted("source-check-0-6"));
}

/// CA-65.3 y 65.6: el idioma, «sin indicar» o el fallo en la fila; lo que se supo se recuerda
/// y un fallo se puede repetir.
#[gpui::test]
fn results_are_shown_and_remembered_and_a_failure_can_be_retried(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    // Sin idioma en el perfil la pestaña es «Todas», que enseña cualquier resultado.
    t.open(None, seven());
    t.asked(5);
    let row = t.cx.debug_bounds("source-0-0").unwrap();
    t.answer('a', Ok(&["es-419"]));
    t.answer('b', Ok(&[]));
    t.answer('c', Err(TorrentError::NotFound));
    assert!(t.painted("source-audio-0-0"));
    assert!(!t.painted("sources/check/0-0"));
    assert!(t.painted("source-check-0-1"), "sin indicar");
    assert!(!t.painted("sources/check/0-1"));
    assert!(t.painted("source-check-0-2"), "no se pudo");
    assert_eq!(t.cx.debug_bounds("source-0-0").unwrap().size, row.size);

    // Lo del archivo que falló no se guarda.
    let files: Vec<_> = "abc"
        .chars()
        .map(|of| TorrentFile {
            info_hash: hash(of),
            file_index: None,
            trackers: vec![],
        })
        .collect();
    let audio = |codes: &[&str]| {
        Some(SourceCodes {
            audio: codes.iter().map(|code| (*code).into()).collect(),
            subtitles: Some(vec![]),
        })
    };
    assert_eq!(
        application::LanguageMemory::codes(&*t.store, &files).unwrap(),
        [audio(&["es-419"]), audio(&[]), None]
    );

    t.engine.answers.lock().unwrap().remove(&hash('c'));
    click("sources/check/0-2", t.cx);
    t.answer('c', Ok(&["eng"]));
    assert!(t.painted("source-audio-0-2"));

    // Al volver a abrir, las recordadas no se preguntan.
    t.cx.simulate_keystrokes("escape");
    t.engine.asked.lock().unwrap().clear();
    t.open(None, seven());
    assert_eq!(t.asked(4), hashes("defg"));
    assert!(t.painted("source-audio-0-0"));
}

/// CA-65.7: reproducir la que se está comprobando funciona igual y cancela lo pendiente.
fn cancels(cx: &mut TestAppContext, how: fn(&mut Checks<'_>)) {
    let mut t = setup(cx, true);
    t.open(LATINO, seven());
    t.asked(5);
    click("sources/check/0-5", t.cx);
    how(&mut t);
    t.until("la cancelación", |t| {
        t.engine.cancelled.load(Ordering::SeqCst) == 5
    });
    // La que esperaba turno no llega al motor y nada queda como fallo.
    assert_eq!(t.asked(5).len(), 5);
    assert!(
        t.movie
            .read_with(t.cx, |movie, _| movie.checks.states.is_empty())
    );
}

#[gpui::test]
fn playing_cancels_the_pending_checks(cx: &mut TestAppContext) {
    cancels(cx, |t| {
        click("sources/row/0-0", t.cx);
        t.cx.run_until_parked();
        assert_eq!(*t.player.calls.lock().unwrap(), [Call::Load]);
    });
}

#[gpui::test]
fn closing_the_panel_cancels_the_pending_checks(cx: &mut TestAppContext) {
    cancels(cx, |t| t.cx.simulate_keystrokes("escape"));
}

#[gpui::test]
fn turning_the_engine_off_cancels_the_pending_checks(cx: &mut TestAppContext) {
    cancels(cx, |t| {
        let torrents = t.movie.read_with(t.cx, |movie, _| movie.torrents.clone());
        torrents.update(t.cx, |panel, cx| panel.turn_off(|_| {}, cx));
        t.cx.run_until_parked();
    });
}

/// Un resultado que llega después de cerrar no aparece en la lista siguiente.
#[gpui::test]
fn a_late_result_does_not_reach_another_list(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    t.engine.deaf.store(true, Ordering::SeqCst);
    t.open(LATINO, seven());
    t.asked(5);
    t.cx.simulate_keystrokes("escape");
    // Con 0 semillas no se comprueba sola.
    t.open(None, vec![source('q', "👤 0")]);
    for of in "abcde".chars() {
        t.answer(of, Ok(&["es-419"]));
    }
    t.until("los hilos", |t| {
        t.engine.finished.load(Ordering::SeqCst) == 5
    });
    t.cx.run_until_parked();
    assert!(
        t.movie
            .read_with(t.cx, |movie, _| movie.checks.states.is_empty())
    );
    assert!(!t.painted("source-audio-0-0"));
}

/// CA-65.8: con el interruptor apagado no se comprueba solo, y el botón sigue valiendo.
#[gpui::test]
fn with_the_switch_off_checking_is_only_manual(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    ManageSettings::new(t.store.clone())
        .set_check_languages(false)
        .unwrap();
    t.open(LATINO, seven());
    std::thread::sleep(Duration::from_millis(20));
    t.cx.run_until_parked();
    assert!(t.engine.asked.lock().unwrap().is_empty());
    click("sources/check/0-0", t.cx);
    assert_eq!(t.asked(1), hashes("a"));
}

/// CA-66.5: también sin idioma en el perfil, y las «multi audio» aunque declaren alguno.
#[gpui::test]
fn without_a_language_and_with_many_dubs_it_is_checked_too(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    let streams = vec![
        source('m', "👤 9 Multi Audio Latino"),
        source('n', "👤 5"),
        source('o', "👤 3 English"),
    ];
    t.open(None, streams);
    assert_eq!(t.asked(2), hashes("mn"));
    assert!(t.painted("sources/check/0-0"));
    assert!(!t.painted("sources/check/0-2"));
    // La que ya dice un idioma también muestra cómo va (CA-65.3).
    assert!(t.painted("source-check-0-0"), "Comprobando…");
    t.answer('m', Err(TorrentError::NotFound));
    assert!(t.painted("source-check-0-0"), "no se pudo");
    assert!(t.painted("source-audio-0-0"));
}

#[gpui::test]
fn turning_the_engine_on_with_the_panel_open_starts_checking(cx: &mut TestAppContext) {
    let mut t = setup(cx, false);
    t.open(LATINO, seven());
    assert!(t.engine.asked.lock().unwrap().is_empty());
    t.turn_on();
    assert_eq!(t.asked(5), hashes("abcde"));
}

/// Si el resultado quita el botón enfocado, el foco va a su fila.
#[gpui::test]
fn the_focus_of_a_button_that_goes_away_moves_to_its_row(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    t.open(None, seven());
    t.asked(5);
    t.cx.simulate_keystrokes("right");
    focus_is("sources/check/0-0", t.cx);
    t.answer('a', Ok(&["eng"]));
    focus_is("sources/row/0-0", t.cx);
}

/// CA-65.5: el idioma comprobado sube la fuente sin mover la fila enfocada.
#[gpui::test]
fn a_result_reorders_without_moving_the_focused_row(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    t.open(LATINO, seven());
    t.asked(5);
    t.cx.simulate_keystrokes("down");
    focus_is("sources/row/0-1", t.cx);
    let focused = t.cx.debug_bounds("source-0-1").unwrap();
    t.answer('c', Ok(&["es-419"]));
    t.cx.run_until_parked();
    focus_is("sources/row/0-1", t.cx);
    assert_eq!(t.cx.debug_bounds("source-0-1").unwrap(), focused);
    above("source-0-2", "source-0-0", t.cx);
}

/// El clic que iba al botón no reproduce si el resultado llega justo antes.
#[gpui::test]
fn a_click_on_a_button_that_just_went_away_does_not_play(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    // En «Todas» la fila no cambia de sitio con el resultado.
    t.open(None, seven());
    t.asked(5);
    let button = t.cx.debug_bounds("sources/check/0-0").unwrap().center();
    t.answer('a', Ok(&["es-419"]));
    t.cx.simulate_click(button, Modifiers::default());
    assert!(!t.played());
    t.cx.executor().advance_clock(Duration::from_secs(1));
    t.cx.simulate_click(button, Modifiers::default());
    assert!(t.played());
}

/// CA-65.6: lo que se reproduce también se recuerda, a partir de sus pistas.
#[gpui::test]
fn the_tracks_of_a_played_torrent_are_remembered(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    ManageSettings::new(t.store.clone())
        .set_check_languages(false)
        .unwrap();
    t.open(LATINO, seven());
    click("sources/row/0-0", t.cx);
    t.cx.run_until_parked();
    // Del video, ni el forzado ni el subtítulo externo cuentan.
    let subtitle = |lang: &str, external, forced| application::Track {
        external,
        forced,
        ..audio_track(1, lang, false)
    };
    t.player.info.lock().unwrap().subtitle_tracks = vec![
        subtitle("spa", false, false),
        subtitle("eng", true, false),
        subtitle("fre", false, true),
    ];
    playing(&t.player, vec![audio_track(1, "jpn", true)], t.cx);
    let file = TorrentFile {
        info_hash: hash('a'),
        file_index: None,
        trackers: vec![],
    };
    assert_eq!(
        application::LanguageMemory::codes(&*t.store, &[file]).unwrap(),
        [Some(SourceCodes {
            audio: vec!["jpn".into()],
            subtitles: Some(vec!["spa".into()]),
        })]
    );
}

/// Página con el motor encendido y la prueba de conexión activa (HU-122).
fn testing(cx: &mut TestAppContext) -> Checks<'_> {
    let t = setup(cx, true);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::TestSources(true)));
    t
}

/// Doce, de más a menos semillas: a (120) … l (10).
fn twelve() -> Vec<Stream> {
    "abcdefghijkl"
        .chars()
        .zip((1..=12).rev())
        .map(|(of, n)| source(of, &format!("👤 {n}0")))
        .collect()
}

/// CA-122.2 y CA-122.6: las 10 primeras, de 5 en 5; la prueba da el idioma y las comprobaciones
/// de idioma van a las demás.
#[gpui::test]
fn the_first_ten_are_tested_and_their_language_is_not_asked_again(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.open(None, twelve());
    assert_eq!(t.tested(5), hashes("abcde"));
    assert!(t.engine.asked.lock().unwrap().is_empty());
    for of in "abcdefghij".chars() {
        t.answer(of, Ok(&["eng"]));
    }
    assert_eq!(t.tested(10), hashes("abcdefghij"));
    assert_eq!(t.asked(2), hashes("kl"));
    assert!(t.painted("source-audio-0-0"));
    assert!(t.painted("source-link-0-0"));
    assert!(!t.painted("sources-quiet"));
}

/// CA-122.10: se prueban tantas como se eligió.
#[gpui::test]
fn the_chosen_number_of_sources_is_tested(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::TestCount(3)));
    t.open(None, twelve());
    assert_eq!(t.tested(3), hashes("abc"));
}

/// CA-122.3: solo con todas las pruebas terminadas se sabe cuál es la más rápida.
#[gpui::test]
fn the_fastest_is_named_when_every_test_ends(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.open(None, twelve().into_iter().take(3).collect());
    let fastest = |t: &mut Checks<'_>| {
        t.movie.update(t.cx, |movie, cx| {
            let key = movie.table_key(cx);
            let StreamsState::Ready(found) = &mut movie.streams else {
                panic!("sin fuentes");
            };
            let table = found.table(key, &movie.checks);
            let rows = table.rows.iter().filter(|row| row.fastest);
            rows.map(|row| row.id).collect::<Vec<_>>()
        })
    };
    t.tested(3);
    t.answer('a', Ok(&["eng"]));
    t.answer('b', Ok(&["eng"]));
    assert!(fastest(&mut t).is_empty());
    t.answer('c', Err(TorrentError::NotFound));
    assert_eq!(fastest(&mut t), [(0, 1)]);
}

/// CA-122.5: de la más rápida a la más lenta, luego las que no se probaron y al final las mudas.
#[gpui::test]
fn sources_go_from_the_fastest_to_the_slowest(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.open(None, twelve());
    t.answer('a', Err(TorrentError::NotFound));
    for of in "bcdefghij".chars() {
        t.answer(of, Ok(&["eng"]));
    }
    let order = t.movie.update(t.cx, |movie, cx| {
        let key = movie.table_key(cx);
        let StreamsState::Ready(found) = &mut movie.streams else {
            panic!("sin fuentes");
        };
        let table = found.table(key, &movie.checks);
        table.rows.iter().map(|row| row.id.1).collect::<Vec<_>>()
    });
    // «f» tarda 100 ms; «b», 300; las demás, 1200 y conservan su orden. Sin probar: «k» y «l».
    assert_eq!(order, [5, 1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 0]);
}

/// CA-124.3 y CA-124.4: sin descartarlas, las que fallan van tras las probadas y antes que las
/// demás, aunque sea la última que se usó, y el foco no las sigue.
#[gpui::test]
fn silent_sources_kept_go_right_after_the_tested_ones(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::DiscardSilent(false)));
    t.open(None, twelve());
    t.tested(5);
    let order = |t: &mut Checks<'_>| {
        t.movie.update(t.cx, |movie, cx| {
            let key = movie.table_key(cx);
            let StreamsState::Ready(found) = &mut movie.streams else {
                panic!("sin fuentes");
            };
            let table = found.table(key, &movie.checks);
            table.rows.iter().map(|row| row.id.1).collect::<Vec<_>>()
        })
    };
    t.cx.simulate_keystrokes("down");
    focus_is("sources/row/0-1", t.cx);
    // Con las demás a medio probar, ya va detrás de ellas y delante de «k» y «l».
    t.answer('b', Err(TorrentError::NotFound));
    t.cx.run_until_parked();
    assert_eq!(order(&mut t), [0, 2, 3, 4, 5, 6, 7, 8, 9, 1, 10, 11]);
    focus_is("sources/row/0-2", t.cx);
    t.answer('a', Err(TorrentError::NotFound));
    for of in "cdefghij".chars() {
        t.answer(of, Ok(&["eng"]));
    }
    assert_eq!(order(&mut t), [5, 2, 3, 4, 6, 7, 8, 9, 0, 1, 10, 11]);
    assert!(!t.painted("sources-quiet"));

    // La última que se usó no va la primera si no responde.
    let print = t.movie.update(t.cx, |movie, _| {
        let StreamsState::Ready(found) = &movie.streams else {
            panic!("sin fuentes");
        };
        let read = found.report.read();
        read.in_tab(&SourceTab::All, &|_| None).shown[0]
            .fingerprint()
            .unwrap()
    });
    t.movie.update(t.cx, |movie, _| {
        movie.last_source = Some(sources::Remembered::Last(print));
    });
    assert_eq!(order(&mut t), [5, 2, 3, 4, 6, 7, 8, 9, 0, 1, 10, 11]);

    // Al encenderlo vuelven al final, con su título.
    t.cx.update(|_, cx| cx.set_global(crate::screens::library::DiscardSilent(true)));
    assert_eq!(order(&mut t)[..10], [5, 2, 3, 4, 6, 7, 8, 9, 10, 11]);
}

/// CA-124.3: la que falla no sale de su grupo de idioma.
#[gpui::test]
fn a_silent_source_kept_stays_in_its_language_group(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.cx.update(|_, cx| {
        cx.set_global(crate::screens::library::DiscardSilent(false));
        cx.set_global(crate::screens::library::TestCount(2));
    });
    t.open(
        LATINO,
        vec![
            source('a', "👤 90 Latino"),
            source('b', "👤 80 Latino"),
            source('c', "👤 70 Latino"),
            source('d', "👤 60"),
        ],
    );
    t.answer('a', Err(TorrentError::NotFound));
    t.answer('b', Ok(&["spa"]));
    t.cx.run_until_parked();
    above("source-0-1", "source-0-0", t.cx);
    above("source-0-0", "source-0-2", t.cx);
    above("source-0-2", "source-0-3", t.cx);
}

/// CA-122.4 y CA-122.5: la que falla va al final sin llevarse el foco ni la lista, y si responde
/// después vuelve a su sitio.
#[gpui::test]
fn a_silent_source_goes_last_and_comes_back_when_it_answers(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.open(None, twelve().into_iter().take(4).collect());
    t.tested(4);
    t.cx.simulate_keystrokes("down");
    focus_is("sources/row/0-1", t.cx);
    t.answer('b', Err(TorrentError::NotFound));
    t.cx.run_until_parked();
    focus_is("sources/row/0-2", t.cx);
    assert!(t.painted("sources-quiet"));
    above("source-0-3", "source-0-1", t.cx);
    above("source-0-0", "source-0-2", t.cx);

    // Mientras se repite no se mueve.
    t.engine.answers.lock().unwrap().remove(&hash('b'));
    t.cx.executor().advance_clock(Duration::from_secs(1));
    click("sources/check/0-1", t.cx);
    assert_eq!(t.tested(5).len(), 5);
    assert!(!t.played());
    above("source-0-3", "source-0-1", t.cx);
    t.answer('b', Ok(&["eng"]));
    t.cx.run_until_parked();
    assert!(!t.painted("sources-quiet"));
    above("source-0-1", "source-0-2", t.cx);
}

/// CA-122.7 y CA-122.8: apagar el motor o cerrar cancela y no cuenta como fallo.
#[gpui::test]
fn turning_the_engine_off_or_closing_cancels_the_tests(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    t.open(None, twelve());
    t.tested(5);
    let torrents = t.movie.read_with(t.cx, |movie, _| movie.torrents.clone());
    torrents.update(t.cx, |panel, cx| panel.turn_off(|_| {}, cx));
    let cancelled = |t: &mut Checks<'_>, count| {
        t.until("la cancelación", |t| {
            t.engine.cancelled.load(Ordering::SeqCst) == count
        });
        let left = |movie: &MovieView, _: &gpui::App| movie.checks.links.len();
        assert_eq!(t.movie.read_with(t.cx, left), 0);
    };
    cancelled(&mut t, 5);
    // Al encenderlo se prueban las mismas.
    t.turn_on();
    t.tested(10);
    t.cx.simulate_keystrokes("escape");
    cancelled(&mut t, 10);
}

/// CA-122.2: otro idioma trae otras primeras, que se prueban al cerrar el menú.
#[gpui::test]
fn another_language_tests_its_own_first_sources(cx: &mut TestAppContext) {
    let mut t = testing(cx);
    let mut streams: Vec<_> = twelve().into_iter().take(10).collect();
    streams.push(source('m', "👤 1 English"));
    t.open(None, streams);
    for of in "abcdefghijm".chars() {
        t.answer(of, Ok(&["spa"]));
    }
    assert_eq!(t.tested(10), hashes("abcdefghij"));
    t.movie.update(t.cx, |movie, cx| {
        movie.choose_languages(cx);
        movie.choose_tab(Some(Language::English), cx);
    });
    assert_eq!(t.tested(10).len(), 10);
    t.movie.update(t.cx, |movie, cx| movie.dismiss_sources(cx));
    assert_eq!(t.tested(11), hashes("abcdefghijm"));
}

/// CA-122.9: apagado, que es como empieza, no se prueba ninguna.
#[gpui::test]
fn without_the_switch_no_source_is_tested(cx: &mut TestAppContext) {
    let mut t = setup(cx, true);
    t.open(None, twelve());
    t.asked(5);
    assert!(t.engine.tested.lock().unwrap().is_empty());
    assert!(!t.painted("source-link-0-0"));
}
