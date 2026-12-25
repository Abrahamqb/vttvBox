//! Fuentes que llegan addon a addon (HU-45), con el reloj simulado de GPUI.

use super::*;
use application::{
    AddonError, AddonStore, ConnectionMonitor, FoundSubtitle, LinkProbe, MetadataError,
    MetadataProvider, SpeedSample, StreamProvider, StreamTarget, SubtitleFinder,
};
use domain::{Addon, TitleDetails};
use gpui::Bounds;
use std::sync::Mutex;

/// Cada addon se llama como lo que responde: `n` fuentes directas, o ninguna si falla.
struct Fakes {
    addons: Vec<Option<usize>>,
    asked: Mutex<Vec<String>>,
    subtitles: Mutex<usize>,
    /// Los addons declaran subtítulos, y cuántas veces se consultó el respaldo.
    offers_subtitles: Mutex<bool>,
    fallback: Mutex<usize>,
    /// Idioma original que da la ficha; Cinemeta no da ninguno.
    original: Option<Language>,
    /// Fichas pedidas.
    sheets: Mutex<usize>,
    /// El addon declara su fuente equivalente en todos los episodios.
    grouped: Mutex<bool>,
    /// Las fuentes son torrents.
    torrents: Mutex<bool>,
    /// Cada episodio viene en un torrent distinto.
    other_torrent: Mutex<bool>,
    /// Las fuentes directas entregan su principio.
    alive: Mutex<bool>,
}

impl MetadataProvider for Fakes {
    fn list(&self, _: TitleKind) -> Result<Vec<Title>, MetadataError> {
        Ok(vec![])
    }
    fn poster(&self, _: &str) -> Result<Vec<u8>, MetadataError> {
        Ok(vec![])
    }
    fn imdb_id(&self, _: TitleKind, _: u64) -> Result<Option<String>, MetadataError> {
        Ok(Some("tt1".into()))
    }
    fn details(&self, kind: TitleKind, id: u64) -> Result<TitleDetails, MetadataError> {
        *self.sheets.lock().unwrap() += 1;
        Ok(TitleDetails {
            title: Title {
                id,
                kind,
                name: "Película de prueba".into(),
                year: None,
                synopsis: String::new(),
                poster: None,
                original_language: self.original,
            },
            backdrop: None,
            genres: vec![],
            runtime_minutes: None,
            directors: vec![],
            cast: vec![],
            recommendations: vec![],
            season_count: None,
            seasons: vec![],
        })
    }
    fn episodes(&self, _: u64, season: u16) -> Result<Vec<Episode>, MetadataError> {
        Ok((1..=3).map(|number| episode(season, number)).collect())
    }
}

impl LinkProbe for Fakes {
    fn sample(&self, _: &str) -> Result<SpeedSample, MetadataError> {
        Err(MetadataError::Unauthorized)
    }
}

impl AddonStore for Fakes {
    fn warning_accepted(&self) -> Result<bool, AddonError> {
        Ok(true)
    }
    fn accept_warning(&self) -> Result<(), AddonError> {
        Ok(())
    }
    fn list(&self) -> Result<Vec<Addon>, AddonError> {
        Ok((0..self.addons.len())
            .map(|i| Addon {
                manifest_url: format!("http://127.0.0.1/{i}/manifest.json"),
                name: i.to_string(),
                version: None,
                resources: match *self.offers_subtitles.lock().unwrap() {
                    true => vec!["stream".into(), "subtitles".into()],
                    false => Vec::new(),
                },
                types: Vec::new(),
            })
            .collect())
    }
    fn save(&self, _: &Addon) -> Result<(), AddonError> {
        Ok(())
    }
    fn remove(&self, _: &str) -> Result<(), AddonError> {
        Ok(())
    }
}

impl StreamProvider for Fakes {
    fn streams(
        &self,
        addon: &Addon,
        target: &StreamTarget,
        _: Duration,
    ) -> Result<Vec<Stream>, StreamError> {
        self.asked.lock().unwrap().push(addon.name.clone());
        let count = self.addons[addon.name.parse::<usize>().unwrap()];
        let count = count.ok_or(StreamError::TimedOut)?;
        let mut stream = match *self.torrents.lock().unwrap() {
            true => torrent_stream(),
            false => http(),
        };
        // El archivo del torrent es el del episodio.
        if let (StreamSource::Torrent(file), &StreamTarget::Episode { episode, .. }) =
            (&mut stream.source, target)
        {
            file.file_index = Some(episode.into());
            if *self.other_torrent.lock().unwrap() {
                file.info_hash = format!("{episode:040}");
            }
        }
        stream.binge_group = self.grouped.lock().unwrap().then(|| "g".into());
        stream.subtitles.push(Subtitle {
            url: "http://127.0.0.1/prueba.srt".into(),
            lang: "spa".into(),
        });
        Ok(vec![stream; count])
    }
    fn subtitle(&self, _: &Subtitle, _: Duration) -> Result<String, StreamError> {
        *self.subtitles.lock().unwrap() += 1;
        Ok(String::new())
    }
    fn subtitles(
        &self,
        _: &Addon,
        _: &StreamTarget,
        _: Duration,
    ) -> Result<Vec<FoundSubtitle>, StreamError> {
        Ok(vec![spanish()])
    }
    fn answers(&self, _: &str, _: Duration) -> Result<(), StreamError> {
        match *self.alive.lock().unwrap() {
            true => Ok(()),
            false => Err(StreamError::TimedOut),
        }
    }
}

fn episode(season: u16, number: u16) -> Episode {
    Episode {
        season,
        number,
        name: String::new(),
        runtime_minutes: None,
        thumbnail: None,
        aired: true,
    }
}

fn spanish() -> FoundSubtitle {
    FoundSubtitle {
        file_name: String::new(),
        subtitle: Subtitle {
            url: "http://127.0.0.1/otro.srt".into(),
            lang: "spa".into(),
        },
    }
}

impl SubtitleFinder for Fakes {
    fn find(&self, _: &StreamTarget, _: Duration) -> Result<Vec<FoundSubtitle>, StreamError> {
        *self.fallback.lock().unwrap() += 1;
        Ok(vec![spanish()])
    }
}

struct Lookup<'a> {
    page: Entity<MoviePage>,
    cx: &'a mut VisualTestContext,
    player: Arc<FakePlayer>,
    fakes: Arc<Fakes>,
}

impl Lookup<'_> {
    fn advance(&mut self, secs: u64) {
        self.cx.executor().advance_clock(Duration::from_secs(secs));
        self.cx.run_until_parked();
    }

    fn row(&mut self, selector: &'static str) -> Option<Bounds<Pixels>> {
        self.cx.debug_bounds(selector)
    }

    fn painted(&mut self, selector: &'static str) -> bool {
        self.cx.debug_bounds(selector).is_some()
    }

    fn asked(&self) -> Vec<String> {
        self.fakes.asked.lock().unwrap().clone()
    }

    fn loads(&self) -> usize {
        let calls = self.player.calls.lock().unwrap();
        calls.iter().filter(|call| **call == Call::Load).count()
    }
}

/// Abre «Elegir fuente» con un addon por entrada: cuántos segundos tarda y qué responde.
fn open<'a>(cx: &'a mut TestAppContext, addons: &[(u64, Option<usize>)]) -> Lookup<'a> {
    open_as(cx, addons, Default::default(), None)
}

/// Como `open`, con un perfil de `preferences` y una ficha cuyo idioma original es `original`.
fn open_as<'a>(
    cx: &'a mut TestAppContext,
    addons: &[(u64, Option<usize>)],
    preferences: domain::Preferences,
    original: Option<Language>,
) -> Lookup<'a> {
    let torrents = Torrents::new(Arc::new(TestEngine::default()));
    open_on(cx, addons, preferences, original, torrents)
}

fn open_on<'a>(
    cx: &'a mut TestAppContext,
    addons: &[(u64, Option<usize>)],
    preferences: domain::Preferences,
    original: Option<Language>,
    torrents: Torrents,
) -> Lookup<'a> {
    let (page, cx, player) = movie_page_on(cx, torrents);
    prefers(preferences, cx);
    let fakes = Arc::new(Fakes {
        addons: addons.iter().map(|&(_, count)| count).collect(),
        asked: Mutex::default(),
        subtitles: Mutex::default(),
        offers_subtitles: Mutex::default(),
        fallback: Mutex::default(),
        original,
        sheets: Mutex::default(),
        grouped: Mutex::default(),
        torrents: Mutex::default(),
        other_torrent: Mutex::default(),
        alive: Mutex::default(),
    });
    let service = ListStreams::new(
        fakes.clone(),
        fakes.clone(),
        fakes.clone(),
        Arc::new(ConnectionMonitor::new(fakes.clone())),
    )
    .with_fallback_subtitles(fakes.clone());
    let movie = page.read_with(cx, |page, _| page.movie.clone());
    movie.update(cx, |movie, _| {
        movie.service = Ok(service);
        movie.delays = addons
            .iter()
            .map(|&(secs, _)| Duration::from_secs(secs))
            .collect();
    });
    click(sources::TRIGGER, cx);
    cx.run_until_parked();
    Lookup {
        page,
        cx,
        player,
        fakes,
    }
}

#[gpui::test]
fn each_addon_is_shown_when_it_answers_and_the_untouched_focus_stays_first(
    cx: &mut TestAppContext,
) {
    let mut it = open(cx, &[(5, Some(1)), (1, Some(2)), (20, None)]);
    assert!(it.painted("sources-loading"));
    it.advance(1);
    assert!(it.painted("source-1-0"));
    assert!(it.painted("sources-more"));
    focus_is("sources/row/1-0", it.cx);
    let first = it.row("source-1-0").unwrap();

    it.advance(4);
    // Las directas van en el orden de los addons: la del primero entra arriba.
    focus_is("sources/row/0-0", it.cx);
    assert_eq!(it.row("source-0-0").unwrap().origin, first.origin);
    assert!(it.painted("sources-more"));

    let last = it.row("source-1-1");
    it.advance(15);
    assert!(!it.painted("sources-more"));
    assert_eq!(it.row("source-1-1"), last, "al irse el indicador");
    assert!(!it.painted("sources-silent"));
    assert!(!it.painted("sources-error"));
}

#[gpui::test]
fn the_focused_row_does_not_move_when_rows_enter_above_a_long_list(cx: &mut TestAppContext) {
    let mut it = open(cx, &[(5, Some(3)), (1, Some(30))]);
    it.advance(1);
    for _ in 0..12 {
        it.cx.simulate_keystrokes("down");
        it.cx.run_until_parked();
    }
    focus_is("sources/row/1-12", it.cx);
    let before = it.row("source-1-12").unwrap();
    it.advance(4);
    focus_is("sources/row/1-12", it.cx);
    assert_eq!(it.row("source-1-12").unwrap(), before);
    assert!(it.painted("source-0-2"), "las nuevas están encima");
}

#[gpui::test]
fn the_focused_row_does_not_move_in_a_short_list_either(cx: &mut TestAppContext) {
    let mut it = open(cx, &[(5, Some(4)), (1, Some(2))]);
    it.advance(1);
    it.cx.simulate_keystrokes("down");
    it.cx.run_until_parked();
    focus_is("sources/row/1-1", it.cx);
    let before = it.row("source-1-1").unwrap();
    it.advance(4);
    focus_is("sources/row/1-1", it.cx);
    assert_eq!(it.row("source-1-1").unwrap(), before);
    it.cx.simulate_keystrokes("enter");
    assert_eq!(it.loads(), 1);
}

#[gpui::test]
fn the_row_under_the_pointer_stays_and_a_click_on_it_counts(cx: &mut TestAppContext) {
    let mut it = open(cx, &[(5, Some(3)), (1, Some(3))]);
    it.advance(1);
    let before = it.row("source-1-1").unwrap();
    it.cx
        .simulate_mouse_move(before.center(), None, Modifiers::default());
    it.advance(4);
    assert_eq!(it.row("source-1-1").unwrap(), before);
    it.cx.simulate_click(before.center(), Modifiers::default());
    assert_eq!(it.loads(), 1);
}

#[gpui::test]
fn a_click_right_after_the_list_moved_does_not_choose_another_source(cx: &mut TestAppContext) {
    let mut it = open(cx, &[(5, Some(3)), (1, Some(3))]);
    it.advance(1);
    it.advance(4);
    // El puntero no estaba sobre ninguna fila: llega y hace clic justo tras el cambio.
    let at = it.row("source-0-1").unwrap().center();
    it.cx.simulate_click(at, Modifiers::default());
    assert_eq!(it.loads(), 0);
    it.advance(1);
    it.cx.simulate_click(at, Modifiers::default());
    assert_eq!(it.loads(), 1);
}

#[gpui::test]
fn choosing_early_cancels_the_rest_and_going_back_asks_again(cx: &mut TestAppContext) {
    let mut it = open(cx, &[(60, Some(1)), (1, Some(1))]);
    it.advance(1);
    it.cx.simulate_keystrokes("enter");
    assert_eq!(it.loads(), 1);
    it.advance(120);
    assert_eq!(it.asked(), ["1"], "al lento ya no se le pregunta");
    assert_eq!(
        *it.fakes.subtitles.lock().unwrap(),
        1,
        "con un addon pendiente, el subtítulo se pide igual"
    );

    let back = it.cx.debug_bounds("player-back").unwrap().center();
    it.cx.simulate_click(back, Modifiers::default());
    it.cx.run_until_parked();
    assert!(it.painted("sources-more"));
    it.advance(60);
    assert!(it.painted("source-0-0"));
    assert!(!it.painted("sources-more"));
}

/// CA-36.1, 36.2 y 36.4: los de un addon se añaden con su nombre y evitan el respaldo.
#[gpui::test]
fn subtitles_come_from_the_addons_before_the_fallback(cx: &mut TestAppContext) {
    let wants = domain::Preferences {
        audio: None,
        subtitles: Some(Language::SpanishLatam),
    };
    let mut it = open_as(cx, &[(0, Some(1))], wants, None);
    let english = application::Track {
        id: 1,
        lang: Some("eng".into()),
        title: None,
        selected: false,
        external: false,
        forced: false,
        hearing_impaired: false,
        visual_impaired: false,
    };
    let from = |it: &Lookup<'_>, origin: &str| {
        let added = Call::AddSubtitle(Some("es".into()), Some(origin.into()));
        it.player.calls.lock().unwrap().contains(&added)
    };
    for (offers, origin, fallback) in [(true, "0", 0), (false, "OpenSubtitles", 1)] {
        *it.fakes.offers_subtitles.lock().unwrap() = offers;
        assert!(!from(&it, origin));
        click("sources/row/0-0", it.cx);
        {
            let mut info = it.player.info.lock().unwrap();
            info.state = PlaybackState::Playing;
            info.position_secs = Some(1.);
            info.subtitle_tracks = vec![english.clone()];
        }
        for _ in 0..4 {
            it.advance(1);
        }
        assert!(from(&it, origin), "{origin}");
        assert_eq!(*it.fakes.fallback.lock().unwrap(), fallback);
        let back = it.cx.debug_bounds("player-back").unwrap().center();
        it.cx.simulate_click(back, Modifiers::default());
        it.cx.run_until_parked();
    }
}

#[gpui::test]
fn closing_the_dialog_cancels_and_a_new_search_ignores_the_old_one(cx: &mut TestAppContext) {
    let mut it = open(cx, &[(1, Some(1)), (10, Some(1))]);
    it.advance(1);
    it.cx.simulate_keystrokes("escape");
    it.advance(30);
    assert_eq!(it.asked(), ["0"]);
    it.page.read_with(it.cx, |page, cx| {
        assert!(page.movie.read(cx).lookup.is_empty());
    });
    click(sources::TRIGGER, it.cx);
    it.advance(1);
    assert!(it.painted("source-0-0"));
    assert!(!it.painted("source-1-0"), "nada de la búsqueda anterior");
}

#[gpui::test]
fn nothing_is_said_until_every_addon_has_finished(cx: &mut TestAppContext) {
    let mut it = open(cx, &[(1, None), (10, None)]);
    it.advance(1);
    assert!(it.painted("sources-loading"));
    assert!(!it.painted("sources-silent"));
    it.advance(9);
    assert!(it.painted("sources-silent"));
    assert!(!it.painted("sources-loading"));
}

fn original_audio() -> domain::Preferences {
    domain::Preferences {
        audio: Some(domain::AudioPreference::Original),
        subtitles: None,
    }
}

/// Reproduce la primera fuente y devuelve el idioma que se le pidió al reproductor.
fn preferred_on_play(it: &mut Lookup<'_>) -> Option<Language> {
    it.cx.simulate_keystrokes("enter");
    it.cx.run_until_parked();
    it.player.preferred.lock().unwrap().last().unwrap().0
}

/// CA-60.2: un título que llega sin su idioma (biblioteca, progreso) lo toma de su ficha, antes
/// de pintar ninguna fuente.
#[gpui::test]
fn the_original_language_comes_from_the_sheet_before_the_list(cx: &mut TestAppContext) {
    let japanese = Some(Language::Japanese);
    let mut it = open_as(cx, &[(1, Some(1))], original_audio(), japanese);
    it.advance(1);
    assert!(it.painted("sources-no-language"));
    assert_eq!(*it.fakes.sheets.lock().unwrap(), 1);
    assert_eq!(preferred_on_play(&mut it), japanese);
}

/// Sin pedir el idioma original en el perfil, la ficha se pide una vez para las etiquetas y la
/// lista no la espera.
#[gpui::test]
fn the_original_language_is_also_asked_to_label_the_sources(cx: &mut TestAppContext) {
    let english = Some(Language::English);
    let mut it = open_as(cx, &[(1, Some(1))], Default::default(), english);
    it.advance(1);
    assert_eq!(*it.fakes.sheets.lock().unwrap(), 1);
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.read_with(it.cx, |movie, _| {
        assert_eq!(movie.title_language, english);
        assert_eq!(movie.language, None);
    });
    assert!(it.painted("source-0-0"));
}

/// Con la ficha ya en pantalla no se pide otra, tampoco para saber que no lo da.
#[gpui::test]
fn a_sheet_that_already_arrived_is_not_asked_again(cx: &mut TestAppContext) {
    let japanese = Some(Language::Japanese);
    let mut it = open_as(cx, &[(1, Some(1))], original_audio(), japanese);
    it.advance(1);
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    let sheet = it.fakes.details(TitleKind::Movie, 1).unwrap();
    let asked = *it.fakes.sheets.lock().unwrap();
    movie.update(it.cx, |movie, cx| {
        let mut sheet = sheet;
        sheet.title.original_language = None;
        movie.set_details_for_test(sheet);
        movie.retry_sources(cx);
    });
    it.advance(1);
    assert_eq!(*it.fakes.sheets.lock().unwrap(), asked);
    assert!(it.painted("source-0-0"));
    assert!(!it.painted("sources-no-language"));
}

/// CA-60.2: Cinemeta no lo da, así que no hay preferencia.
#[gpui::test]
fn without_an_original_language_there_is_no_preference(cx: &mut TestAppContext) {
    let mut it = open_as(cx, &[(1, Some(1))], original_audio(), None);
    it.advance(1);
    assert!(it.painted("source-0-0"));
    assert!(!it.painted("sources-no-language"));
    assert_eq!(preferred_on_play(&mut it), None);
}

/// Reproduce el segundo de tres episodios con un addon que tarda un segundo.
fn play_the_second_episode(cx: &mut TestAppContext, grouped: bool) -> Lookup<'_> {
    let mut it = open(cx, &[(1, Some(2))]);
    *it.fakes.grouped.lock().unwrap() = grouped;
    play_second(&mut it);
    it
}

fn play_second(it: &mut Lookup) {
    it.cx.simulate_keystrokes("escape");
    // Lejos del final, para que no se prepare el siguiente.
    it.player.info.lock().unwrap().duration_secs = Some(3600.);
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    let catalog = BrowseCatalog::new(it.fakes.clone());
    movie.update(it.cx, |movie, cx| {
        movie.watch = Watch::Episode(movie.watch.title().clone(), episode(1, 2));
        movie.load_details(catalog, cx);
        movie.open_sources(cx);
    });
    it.advance(1);
    it.cx.simulate_keystrokes("enter");
    it.advance(1);
    assert_eq!(it.loads(), 1);
}

/// Llega el primer fotograma: se va la pantalla de carga y se ve la banda.
fn show_band(it: &mut Lookup) {
    it.player.info.lock().unwrap().state = PlaybackState::Playing;
    let view = it.page.read_with(it.cx, |page, cx| {
        page.movie.read(cx).playback().unwrap().clone()
    });
    frame(&view, &it.player, it.cx);
    it.advance(1);
    assert!(it.painted("player-pause"));
}

fn watching(it: &mut Lookup) -> (u16, bool) {
    it.page.read_with(it.cx, |page, cx| {
        let movie = page.movie.read(cx);
        let Watch::Episode(_, episode) = &movie.watch else {
            panic!("no es un episodio");
        };
        (episode.number, movie.playback().is_some())
    })
}

#[gpui::test]
fn the_next_episode_plays_with_the_same_source_and_keeps_the_window(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    show_band(&mut it);
    it.cx.simulate_keystrokes("f");
    let next = it.row("player-next").unwrap().center();
    it.cx.simulate_click(next, Modifiers::default());
    it.cx.run_until_parked();
    // Mientras busca se ve la pantalla de apertura del otro, nunca la lista.
    assert_eq!(watching(&mut it), (3, true));
    assert!(it.painted("player-loading"));
    assert_eq!(it.loads(), 1);
    assert!(it.cx.update(|window, _| window.is_fullscreen()));
    it.advance(1);
    assert!(it.painted("player-loading"));
    assert_eq!(watching(&mut it), (3, true));
    assert_eq!(it.loads(), 2);
    assert!(it.cx.update(|window, _| window.is_fullscreen()));

    // Es el último: el botón y su tecla no hacen nada. El anterior sí.
    it.advance(1);
    it.cx.simulate_keystrokes("n");
    assert_eq!(watching(&mut it), (3, true));
    it.cx.simulate_keystrokes("p");
    it.advance(1);
    assert_eq!(watching(&mut it), (2, true));

    // Al salir, la ventana vuelve a como estaba antes del primero.
    it.cx.simulate_keystrokes("escape");
    assert!(!it.cx.update(|window, _| window.is_fullscreen()));
    it.page.read_with(it.cx, |page, _| assert!(page.went_back));
}

#[gpui::test]
fn without_the_same_source_the_list_stays_open(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, false);
    it.cx.simulate_keystrokes("f n");
    assert_eq!(watching(&mut it), (3, true));
    it.advance(1);
    assert_eq!(watching(&mut it), (3, false));
    assert!(it.painted("source-0-0"));
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.read_with(it.cx, |movie, _| assert!(movie.message.is_some()));
    focus_is("sources/row/0-0", it.cx);
    assert!(it.cx.update(|window, _| window.is_fullscreen()));
    it.cx.simulate_keystrokes("escape");
    assert!(!it.cx.update(|window, _| window.is_fullscreen()));
}

#[gpui::test]
fn a_slow_search_offers_the_list_and_can_be_left(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.update(it.cx, |movie, _| {
        movie.delays = vec![Duration::from_secs(30)]
    });
    it.cx.simulate_keystrokes("n");
    it.advance(21);
    let choose = it.row("player-choose").unwrap().center();
    it.cx.simulate_click(choose, Modifiers::default());
    assert_eq!(watching(&mut it), (3, false));
    assert!(it.painted("sources-loading"));
    // Lo que faltaba sigue llegando, y ya no se reproduce solo.
    it.advance(10);
    assert!(it.painted("source-0-0"));
    assert_eq!((watching(&mut it), it.loads()), ((3, false), 1));
    it.cx.simulate_keystrokes("enter");
    assert_eq!((watching(&mut it), it.loads()), ((3, true), 2));

    it.advance(1);
    it.cx.simulate_keystrokes("p escape");
    it.page.read_with(it.cx, |page, _| assert!(page.went_back));
    it.advance(31);
    assert_eq!((watching(&mut it), it.loads()), ((2, false), 2));
}

#[gpui::test]
fn a_movie_has_no_episode_buttons(cx: &mut TestAppContext) {
    let mut it = open(cx, &[(1, Some(1))]);
    it.advance(1);
    it.cx.simulate_keystrokes("enter");
    it.advance(1);
    assert_eq!(it.loads(), 1);
    show_band(&mut it);
    assert!(!it.painted("player-next") && !it.painted("player-previous"));
}

/// CA-78.1: tampoco salen, ni apagados, al volver a verla.
#[gpui::test]
fn a_movie_seen_again_has_no_episode_buttons(cx: &mut TestAppContext) {
    let mut it = open(cx, &[(1, Some(1))]);
    it.advance(1);
    it.press("enter");
    it.advance(1);
    show_band(&mut it);
    it.end();
    it.press("space");
    it.advance(1);
    assert_eq!(it.loads(), 2);
    show_band(&mut it);
    assert!(it.painted("player-pause"));
    assert!(!it.painted("player-next") && !it.painted("player-previous"));
}

/// CA-79.5: el permiso del motor se pide sobre la lista, y al darlo se reproduce.
#[gpui::test]
fn resuming_a_torrent_with_the_engine_off_asks_for_consent(cx: &mut TestAppContext) {
    let mut it = open(cx, &[(1, Some(1))]);
    it.cx.simulate_keystrokes("escape");
    *it.fakes.torrents.lock().unwrap() = true;
    let source = ReadSource::new((0, 0), &torrent_stream()).fingerprint();
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.update_in(it.cx, |movie, window, cx| {
        movie.play_last(source.unwrap(), None, window, cx);
    });
    it.cx.run_until_parked();
    let playing = |it: &mut Lookup| movie.read_with(it.cx, |movie, _| movie.playback().is_some());
    assert!(playing(&mut it) && it.painted("player-loading"));
    it.advance(1);
    assert!(!playing(&mut it));
    it.cx
        .update(|_, cx| assert_eq!(input::top_dialog(cx), Some(torrent_panel::DIALOG)));
    let torrents = movie.read_with(it.cx, |movie, _| movie.torrents.clone());
    torrents.update(it.cx, |panel, cx| panel.accept(cx));
    it.cx.run_until_parked();
    assert!(playing(&mut it));
}

// Preparar el siguiente episodio (HU-81).

/// Qué archivos se abrieron, cuáles por adelantado y cuáles de estos se soltaron.
#[derive(Default)]
struct Files {
    opened: Mutex<Vec<u32>>,
    ahead: Mutex<Vec<u32>>,
    released: Mutex<Vec<u32>>,
    broken: Mutex<bool>,
}

struct Opened(Arc<Files>, Option<u32>);

impl MediaSource for Opened {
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

impl Drop for Opened {
    fn drop(&mut self) {
        if let Some(index) = self.1 {
            self.0.released.lock().unwrap().push(index);
        }
    }
}

struct FilesEngine(Arc<Files>);

impl TorrentEngine for FilesEngine {
    fn is_on(&self) -> bool {
        true
    }
    fn turn_on(&self) -> Result<(), TorrentError> {
        Ok(())
    }
    fn turn_off(&self) {}
    fn open(&self, file: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError> {
        self.0.opened.lock().unwrap().extend(file.file_index);
        Ok(Box::new(Opened(self.0.clone(), None)))
    }
    fn prepare(
        &self,
        file: &TorrentFile,
        _: &std::sync::atomic::AtomicBool,
    ) -> Result<Box<dyn MediaSource>, TorrentError> {
        if *self.0.broken.lock().unwrap() {
            return Err(TorrentError::NotFound);
        }
        self.0.ahead.lock().unwrap().extend(file.file_index);
        Ok(Box::new(Opened(self.0.clone(), file.file_index)))
    }
}

impl Lookup<'_> {
    /// El reproductor va por `position` y da tiempo a que se busque.
    fn reading(&mut self, position: f64, duration: Option<f64>, buffering: Option<u8>) {
        {
            let mut info = self.player.info.lock().unwrap();
            info.state = PlaybackState::Playing;
            info.position_secs = Some(position);
            info.duration_secs = duration;
            info.buffering = buffering;
        }
        self.advance(2);
    }

    fn near_the_end(&mut self) {
        self.reading(900., Some(1000.), None);
    }

    /// Pulsa la tecla lejos del final, para que no se prepare también el que venga después.
    fn jump(&mut self, key: &str) {
        self.player.info.lock().unwrap().duration_secs = Some(3600.);
        self.cx.simulate_keystrokes(key);
        self.cx.run_until_parked();
    }

    fn choose_source(&mut self) {
        let view = self.page.read_with(self.cx, |page, cx| {
            page.movie.read(cx).playback().unwrap().clone()
        });
        view.update(self.cx, |_, cx| cx.emit(PlayerAction::ChooseSource));
        self.cx.run_until_parked();
    }
}

/// El segundo episodio, con las fuentes como torrents de un motor encendido.
fn watch_a_torrent(cx: &mut TestAppContext) -> (Lookup<'_>, Arc<Files>) {
    watch_a_torrent_from(cx, &[(1, Some(1))])
}

fn watch_a_torrent_from<'a>(
    cx: &'a mut TestAppContext,
    addons: &[(u64, Option<usize>)],
) -> (Lookup<'a>, Arc<Files>) {
    let files = Arc::new(Files::default());
    let torrents = Torrents::new(Arc::new(FilesEngine(files.clone())));
    let mut it = open_on(cx, addons, Default::default(), None, torrents);
    *it.fakes.torrents.lock().unwrap() = true;
    *it.fakes.grouped.lock().unwrap() = true;
    play_second(&mut it);
    (it, files)
}

#[gpui::test]
fn the_prepared_episode_is_not_asked_again_and_keeps_its_list(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    let asked = it.asked().len();
    it.near_the_end();
    it.near_the_end();
    assert_eq!(it.asked().len(), asked + 1, "se busca una sola vez");
    let subtitles = *it.fakes.subtitles.lock().unwrap();

    it.jump("n");
    assert_eq!((watching(&mut it), it.loads()), ((3, true), 2));
    assert_eq!(it.asked().len(), asked + 1);
    it.advance(1);
    assert!(*it.fakes.subtitles.lock().unwrap() > subtitles);
    // La lista es la del nuevo episodio y está completa.
    it.choose_source();
    assert!(it.painted("source-0-1"));
    assert!(!it.painted("sources-more"));
    assert_eq!(it.asked().len(), asked + 1);
}

#[gpui::test]
fn the_list_and_the_preparation_do_not_disturb_each_other(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.update(it.cx, |movie, _| {
        movie.delays = vec![Duration::from_secs(30)];
    });
    let asked = it.asked().len();
    it.near_the_end();
    it.choose_source();
    // La lista es la del episodio que se veía, sin nada pendiente.
    assert!(it.painted("source-0-1"));
    assert!(!it.painted("sources-more"));
    it.advance(31);
    assert_eq!(it.asked().len(), asked + 1);
    assert_eq!((watching(&mut it), it.loads()), ((2, false), 1));
    assert!(it.painted("source-0-1"));
    // Con la misma fuente lo preparado sigue valiendo.
    it.jump("enter");
    it.advance(1);
    it.jump("n");
    assert_eq!((watching(&mut it), it.loads()), ((3, true), 3));
    assert_eq!(it.asked().len(), asked + 1);
}

#[gpui::test]
fn a_prepared_address_older_than_ten_minutes_is_asked_again(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.near_the_end();
    let asked = it.asked().len();
    // Lejos del final no se vuelve a buscar sola: al pasar se descarta por vieja.
    it.reading(100., Some(1000.), None);
    it.advance(601);
    it.jump("n");
    assert_eq!(it.loads(), 1);
    it.advance(1);
    assert_eq!((it.asked().len(), it.loads()), (asked + 1, 2));
}

/// HU-80, punto pendiente de CA-81.1: una pausa larga al final caduca la dirección.
#[gpui::test]
fn a_pause_near_the_end_searches_the_expired_address_again_once(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.near_the_end();
    let asked = it.asked().len();
    it.player.info.lock().unwrap().state = PlaybackState::Paused;
    it.advance(590);
    assert_eq!(it.asked().len(), asked);
    it.advance(20);
    assert_eq!(it.asked().len(), asked + 1);
    it.advance(60);
    assert_eq!(it.asked().len(), asked + 1, "una vez por caducidad");
    it.jump("n");
    assert_eq!((it.asked().len(), it.loads()), (asked + 1, 2));
}

#[gpui::test]
fn without_a_next_source_the_change_of_episode_is_the_usual_one(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, false);
    it.near_the_end();
    let asked = it.asked().len();
    it.jump("n");
    it.advance(1);
    assert_eq!(it.asked().len(), asked + 1);
    assert_eq!(watching(&mut it), (3, false));
    assert!(it.painted("source-0-0"));
}

#[gpui::test]
fn the_next_file_of_the_torrent_is_opened_ahead_and_used(cx: &mut TestAppContext) {
    let (mut it, files) = watch_a_torrent(cx);
    let asked = it.asked().len();
    // Sin datos, sin duración o lejos del final no se empieza.
    it.reading(900., Some(1000.), Some(10));
    it.reading(900., None, None);
    it.reading(100., Some(1000.), None);
    assert_eq!(it.asked().len(), asked);
    assert!(files.ahead.lock().unwrap().is_empty());
    it.near_the_end();
    it.near_the_end();
    assert_eq!(*files.ahead.lock().unwrap(), [3]);
    assert!(files.released.lock().unwrap().is_empty());

    it.jump("n");
    it.advance(1);
    assert_eq!((watching(&mut it), it.loads()), ((3, true), 2));
    assert_eq!(*files.opened.lock().unwrap(), [2], "ya estaba abierto");
    assert_eq!(it.asked().len(), asked + 1);
}

#[gpui::test]
fn another_torrent_is_only_remembered(cx: &mut TestAppContext) {
    let (mut it, files) = watch_a_torrent(cx);
    *it.fakes.other_torrent.lock().unwrap() = true;
    let asked = it.asked().len();
    it.near_the_end();
    assert!(files.ahead.lock().unwrap().is_empty());
    it.jump("n");
    it.advance(1);
    assert_eq!(*files.opened.lock().unwrap(), [2, 3]);
    assert_eq!(it.asked().len(), asked + 1);
}

#[gpui::test]
fn an_address_or_an_engine_off_open_nothing_ahead(cx: &mut TestAppContext) {
    let (mut it, files) = watch_a_torrent(cx);
    *it.fakes.torrents.lock().unwrap() = false;
    it.near_the_end();
    assert!(files.ahead.lock().unwrap().is_empty());

    // Otra vez, ahora con torrents y el motor apagado.
    *it.fakes.torrents.lock().unwrap() = true;
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.update(it.cx, |movie, _| movie.upcoming = None);
    let torrents = movie.read_with(it.cx, |movie, _| movie.torrents.clone());
    torrents.update(it.cx, |panel, cx| panel.turn_off(|_| {}, cx));
    it.cx.run_until_parked();
    it.near_the_end();
    assert!(files.ahead.lock().unwrap().is_empty());
}

#[gpui::test]
fn what_was_opened_ahead_is_released_on_leaving(cx: &mut TestAppContext) {
    let (mut it, files) = watch_a_torrent(cx);
    it.near_the_end();
    it.cx.simulate_keystrokes("escape");
    it.cx.run_until_parked();
    assert_eq!(*files.released.lock().unwrap(), [3]);
}

#[gpui::test]
fn what_was_opened_ahead_is_released_with_the_engine(cx: &mut TestAppContext) {
    let (mut it, files) = watch_a_torrent(cx);
    it.near_the_end();
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    let torrents = movie.read_with(it.cx, |movie, _| movie.torrents.clone());
    torrents.update(it.cx, |panel, cx| panel.turn_off(|_| {}, cx));
    it.cx.run_until_parked();
    assert_eq!(*files.released.lock().unwrap(), [3]);
}

/// La lista que se abre para pedir el permiso no se queda buscando a quien no se preguntó.
#[gpui::test]
fn a_jump_that_needs_consent_asks_the_addons_that_were_missing(cx: &mut TestAppContext) {
    let (mut it, _) = watch_a_torrent_from(cx, &[(1, Some(1)), (30, Some(1))]);
    let asked = it.asked().len();
    it.near_the_end();
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    let torrents = movie.read_with(it.cx, |movie, _| movie.torrents.clone());
    torrents.update(it.cx, |panel, cx| panel.turn_off(|_| {}, cx));
    it.cx.run_until_parked();
    it.jump("n");
    assert_eq!(watching(&mut it), (3, false));
    assert_eq!(it.asked().len(), asked + 1);
    it.advance(31);
    assert_eq!(it.asked().len(), asked + 2);
    assert!(it.painted("source-1-0"));
}

#[gpui::test]
fn a_failed_opening_ahead_opens_as_usual(cx: &mut TestAppContext) {
    let (mut it, files) = watch_a_torrent(cx);
    *files.broken.lock().unwrap() = true;
    it.near_the_end();
    it.jump("n");
    it.advance(1);
    assert_eq!((watching(&mut it), it.loads()), ((3, true), 2));
    assert_eq!(*files.opened.lock().unwrap(), [2, 3]);
}

// Pasar solo al siguiente episodio (HU-80).

impl Lookup<'_> {
    /// El segundo episodio en pantalla, con lo siguiente ya preparado.
    fn on_screen(&mut self) {
        show_band(self);
        self.near_the_end();
    }

    /// El vídeo llega a su final, si ya estaba en los últimos segundos, y termina.
    fn end(&mut self) {
        let last = {
            let info = self.player.info.lock().unwrap();
            (info.duration_secs.zip(info.position_secs)).filter(|(of, at)| of - at <= 15.)
        };
        if let Some((duration, _)) = last {
            self.reading(duration - 0.5, Some(duration), None);
        }
        self.stop_at(PlaybackState::Ended);
    }

    /// Acaba donde va y se lee una vez.
    fn stop_at(&mut self, state: PlaybackState) {
        self.player.info.lock().unwrap().state = state;
        self.cx.executor().advance_clock(Duration::from_millis(200));
        self.cx.run_until_parked();
    }

    fn view(&mut self) -> Entity<PlayerView> {
        self.page.read_with(self.cx, |page, cx| {
            page.movie.read(cx).playback().unwrap().clone()
        })
    }

    /// Deja que termine la animación de tamaño del aviso.
    fn settled(&mut self) {
        self.cx.executor().advance_clock(Duration::from_millis(320));
        self.cx.update(|window, _| window.refresh());
        self.cx.run_until_parked();
    }

    fn press(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn click(&mut self, at: gpui::Point<Pixels>) {
        self.cx.simulate_click(at, Modifiers::default());
        self.cx.run_until_parked();
    }

    /// Se ve «Elegir fuente» o se pidió un permiso.
    fn interrupted(&mut self) -> bool {
        let asked = self
            .page
            .read_with(self.cx, |page, _| page.consent_requested);
        asked || self.painted("source-0-0")
    }
}

/// CA-80.1 y CA-80.7.
#[gpui::test]
fn the_notice_needs_a_next_episode_a_duration_and_the_last_seconds(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    assert!(!it.painted("player-next-go"), "aún faltan 100 s");
    it.reading(990., None, None);
    assert!(!it.painted("player-next-go"), "sin duración");
    it.reading(985., Some(1000.), None);
    assert!(it.painted("player-next-go") && it.painted("player-next-status"));
    // Al abrirse como tarjeta nada se sale de la ventana a medio camino.
    it.press("shift");
    let width = it.cx.update(|window, _| window.viewport_size().width);
    assert!(it.row("player-next-stay").unwrap().right() <= width);
    // Al retroceder por encima de los 15 segundos se va.
    it.reading(984., Some(1000.), None);
    assert!(!it.painted("player-next-go") && !it.painted("player-next-status"));
}

/// CA-80.1: el último episodio no tiene a dónde seguir.
#[gpui::test]
fn the_last_episode_ends_as_before(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    it.jump("n");
    it.advance(1);
    assert_eq!(watching(&mut it), (3, true));
    show_band(&mut it);
    it.reading(990., Some(1000.), None);
    assert!(!it.painted("player-next-go"));
    it.end();
    assert!(!it.painted("player-end"));
    assert!(it.painted("player-pause"), "la banda dice «Ver de nuevo»");
}

#[gpui::test]
fn a_movie_ends_as_before(cx: &mut TestAppContext) {
    let mut it = open(cx, &[(1, Some(1))]);
    it.advance(1);
    it.press("enter");
    it.advance(1);
    show_band(&mut it);
    it.reading(990., Some(1000.), None);
    assert!(!it.painted("player-next-go"));
    it.end();
    assert!(!it.painted("player-end") && it.painted("player-pause"));
}

/// CA-80.3 y CA-80.5: salta al terminar y no antes, con lo preparado, y el episodio que termina
/// queda visto.
#[gpui::test]
fn ending_jumps_with_what_was_prepared_and_saves_the_episode(cx: &mut TestAppContext) {
    let store = infra_store::SqliteStore::open(std::path::Path::new(":memory:")).unwrap();
    let profile = application::ProfileStore::insert(&store, "Ana").unwrap().id;
    let progress = ManageProgress::new(Arc::new(store));
    let mut it = open(cx, &[(1, Some(2))]);
    *it.fakes.grouped.lock().unwrap() = true;
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    movie.update(it.cx, |movie, _| {
        if let Watch::Movie(title) = &mut movie.watch {
            title.kind = domain::TitleKind::Series;
        }
        movie.track_progress(Some((progress.clone(), profile)));
    });
    play_second(&mut it);
    it.on_screen();
    let asked = it.asked().len();
    it.reading(999., Some(1000.), None);
    assert_eq!(it.loads(), 1, "nunca antes del final");
    let watched = || {
        let kind = domain::TitleKind::Series;
        let entries = progress.for_title(profile, kind, 1).unwrap();
        entries
            .iter()
            .any(|e| e.episode == Some(2) && e.is_watched())
    };

    it.end();
    assert!(watched());
    assert_eq!((watching(&mut it), it.loads()), ((3, true), 2));
    assert_eq!(it.asked().len(), asked, "no se vuelve a preguntar");
    assert!(!it.interrupted());
    let kind = domain::TitleKind::Series;
    let entries = progress.for_title(profile, kind, 1).unwrap();
    assert!(
        entries.iter().all(|entry| entry.episode != Some(3)),
        "el nuevo no hereda el avance del anterior"
    );
}

/// CA-80.5: la foto crece desde el aviso y el primer fotograma no la corta a medias.
#[gpui::test]
fn the_photo_grows_from_the_notice_and_then_gives_way(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    it.reading(990., Some(1000.), None);
    it.settled();
    it.end();
    let viewport = it.cx.update(|window, _| window.viewport_size());
    let from = it.row("player-next-grow").expect("crece");
    assert!(from.size.width < viewport.width / 2., "{from:?}");
    assert!(it.painted("player-back") && !it.painted("player-loading"));
    // El vídeo llega mientras crece: la foto sigue hasta el final.
    let view = it.view();
    it.player.info.lock().unwrap().state = PlaybackState::Playing;
    view.update(it.cx, |view, cx| view.source_ready(Ok(()), cx));
    frame(&view, &it.player, it.cx);
    assert!(it.painted("player-next-grow"));
    it.advance(1);
    assert!(!it.painted("player-next-grow") && !it.painted("player-loading"));
}

#[gpui::test]
fn without_a_first_frame_the_opening_screen_follows_the_photo(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    it.reading(990., Some(1000.), None);
    it.end();
    it.advance(1);
    assert!(it.painted("player-loading") && !it.painted("player-next-grow"));
}

/// CA-121.4: lo elegido con el mando manda sobre el aviso, y la pantalla del final sobre lo elegido.
#[cfg(target_os = "windows")]
#[gpui::test]
fn the_gamepad_reaches_the_notice_and_the_buttons_at_the_end(cx: &mut TestAppContext) {
    use crate::input::gamepad::{Command as Pad, connect_for_test};
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    let mut send = connect_for_test(it.cx);
    it.reading(990., Some(1000.), None);
    send(Pad::Down, it.cx);
    it.player.calls.lock().unwrap().clear();
    send(Pad::Activate, it.cx);
    assert_eq!(*it.player.calls.lock().unwrap(), [Call::Pause(true)]);
    assert_eq!(watching(&mut it), (2, true), "pulsa la pausa, no el aviso");
    send(Pad::Activate, it.cx);
    send(Pad::Back, it.cx);
    assert_eq!(watching(&mut it), (2, true), "quita el aviso sin salir");
    assert!(it.painted("player-chosen"));

    it.end();
    assert!(it.painted("player-end") && !it.painted("player-chosen"));
    focus_is("player/next/play", it.cx);
    send(Pad::Right, it.cx);
    focus_is("player/next/again", it.cx);
    send(Pad::Left, it.cx);
    send(Pad::Activate, it.cx);
    assert_eq!(watching(&mut it).0, 3);
}

/// CA-80.4 y CA-80.6.
#[gpui::test]
fn dismissing_stays_and_the_end_offers_both_ways(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    it.reading(990., Some(1000.), None);
    it.press("escape");
    assert_eq!(watching(&mut it), (2, true), "sin salir");
    assert!(!it.painted("player-next-go"));
    it.reading(995., Some(1000.), None);
    assert!(!it.painted("player-next-go"), "no vuelve");
    it.end();
    assert_eq!((watching(&mut it), it.loads()), ((2, true), 1));
    assert!(it.painted("player-end") && !it.painted("player-pause"));
    focus_is("player/next/play", it.cx);
    it.press("right");
    focus_is("player/next/again", it.cx);
    it.press("left");
    focus_is("player/next/play", it.cx);
    // «Ver de nuevo» devuelve el aviso.
    it.press("right enter");
    it.advance(1);
    assert_eq!(it.loads(), 2);
    assert!(!it.painted("player-end"));
    show_band(&mut it);
    it.reading(990., Some(1000.), None);
    assert!(it.painted("player-next-go"));
    it.end();
    assert_eq!(watching(&mut it), (3, true));
}

#[gpui::test]
fn the_end_screen_goes_on_with_space_or_leaves_with_escape(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    it.reading(990., Some(1000.), None);
    it.press("escape");
    it.end();
    it.player.info.lock().unwrap().duration_secs = Some(3600.);
    it.press("space");
    assert_eq!(watching(&mut it), (3, true));

    it.advance(2);
    show_band(&mut it);
    it.press("p");
    it.advance(2);
    show_band(&mut it);
    it.reading(990., Some(1000.), None);
    it.press("escape");
    it.end();
    it.press("escape");
    it.page.read_with(it.cx, |page, _| assert!(page.went_back));
}

/// CA-80.3: sin con qué seguir no se abre la lista.
#[gpui::test]
fn without_a_ready_source_nothing_opens_on_its_own(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, false);
    it.on_screen();
    it.reading(990., Some(1000.), None);
    assert!(it.painted("player-next-go"), "la píldora sale igual");
    it.end();
    it.advance(30);
    assert_eq!((watching(&mut it), it.loads()), ((2, true), 1));
    assert!(it.painted("player-end"));
    assert!(!it.interrupted());
}

/// CA-80.3: con el motor apagado lo preparado no vale, y no se pide permiso.
#[gpui::test]
fn a_torrent_with_the_engine_off_never_asks_for_consent(cx: &mut TestAppContext) {
    let (mut it, _files) = watch_a_torrent(cx);
    it.on_screen();
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    let torrents = movie.read_with(it.cx, |movie, _| movie.torrents.clone());
    torrents.update(it.cx, |panel, cx| panel.turn_off(|_| {}, cx));
    it.cx.run_until_parked();
    it.reading(990., Some(1000.), None);
    it.end();
    assert_eq!((watching(&mut it), it.loads()), ((2, true), 1));
    assert!(it.painted("player-end"));
    assert!(!it.interrupted());
}

/// CA-80.3: llegar al final de golpe, sin que el aviso saliera, no salta.
#[gpui::test]
fn ending_without_a_previous_notice_does_not_jump(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    it.end();
    assert_eq!((watching(&mut it), it.loads()), ((2, true), 1));
    assert!(it.painted("player-end"));
}

/// CA-80.3: un corte o un error con el aviso a la vista no es el final.
#[gpui::test]
fn a_video_cut_short_or_failed_does_not_jump(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    it.reading(988., Some(1000.), None);
    assert!(it.painted("player-next-go"));
    it.stop_at(PlaybackState::Failed("corte".into()));
    assert_eq!((watching(&mut it), it.loads()), ((2, true), 1));
    it.reading(988., Some(1000.), None);
    it.stop_at(PlaybackState::Ended);
    assert_eq!((watching(&mut it), it.loads()), ((2, true), 1));
    assert!(it.painted("player-end"));
}

/// CA-44.1: con la fuente caída, el foco está en «Elegir otra fuente» y lleva a la lista.
#[gpui::test]
fn a_failed_source_leads_to_the_sources_of_the_same_episode(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    it.cx.simulate_accessibility_activation();
    let focused = |it: &mut Lookup| {
        it.cx
            .update(|window, _| crate::input::accessible_for_test(window).1)
    };
    // Dos veces: el segundo fallo, tras reintentar, también se lleva el foco.
    for _ in 0..2 {
        it.stop_at(PlaybackState::Failed("corte".into()));
        assert_eq!(
            focused(&mut it).as_deref(),
            Some("Button Elegir otra fuente")
        );
        let view = it.view();
        it.player.info.lock().unwrap().state = PlaybackState::Loading;
        view.update_in(it.cx, |view, window, cx| view.restart(window, cx));
        it.advance(1);
    }
    it.stop_at(PlaybackState::Failed("corte".into()));
    it.press("enter");
    assert!(it.painted("sources-list"));
    assert_eq!(watching(&mut it).0, 2);
}

/// CA-80.1: un clip corto en lugar del episodio no encadena saltos.
#[gpui::test]
fn a_short_clip_does_not_jump(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    show_band(&mut it);
    it.reading(2., Some(10.), None);
    assert!(!it.painted("player-next-go"));
    it.end();
    assert_eq!((watching(&mut it), it.loads()), ((2, true), 1));
    assert!(it.painted("player-end"));
}

/// CA-80.6: terminar con el panel de pistas abierto deja los botones del final con sus teclas.
#[gpui::test]
fn the_end_closes_the_tracks_panel(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    it.player.info.lock().unwrap().audio_tracks = vec![application::Track {
        id: 1,
        lang: None,
        title: None,
        selected: true,
        external: false,
        forced: false,
        hearing_impaired: false,
        visual_impaired: false,
    }];
    it.advance(1);
    it.press("t");
    assert!(it.painted("player-tracks-panel"));
    it.reading(990., Some(1000.), None);
    it.end();
    assert_eq!(watching(&mut it), (2, true), "el aviso no llegó a salir");
    assert!(!it.painted("player-tracks-panel") && it.painted("player-end"));
    it.player.info.lock().unwrap().duration_secs = Some(3600.);
    it.press("enter");
    assert_eq!(watching(&mut it), (3, true));
}

/// CA-81.3: quedarse sin datos deja de adelantar; un salto, que espera un instante, no.
#[gpui::test]
fn only_running_out_of_data_stops_the_reading_ahead(cx: &mut TestAppContext) {
    let (mut it, _files) = watch_a_torrent(cx);
    it.on_screen();
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    let stopped = |it: &mut Lookup| {
        movie.read_with(it.cx, |movie, _| {
            let ahead = movie.upcoming.as_ref().unwrap().ahead.as_ref().unwrap();
            ahead.stop.0.load(std::sync::atomic::Ordering::SeqCst)
        })
    };
    let step = |it: &mut Lookup, buffering| {
        it.player.info.lock().unwrap().buffering = buffering;
        it.cx.executor().advance_clock(Duration::from_millis(200));
        it.cx.run_until_parked();
    };
    step(&mut it, Some(0));
    step(&mut it, None);
    assert!(!stopped(&mut it));
    it.reading(900., Some(1000.), Some(0));
    assert!(stopped(&mut it));
}

/// CA-80.4: Enter pasa ya, aunque estuviera en pausa; Espacio y las flechas hacen lo de siempre.
#[gpui::test]
fn with_the_notice_enter_goes_on_and_the_other_keys_keep_their_job(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    it.reading(990., Some(1000.), None);
    it.player.calls.lock().unwrap().clear();
    it.press("space");
    it.advance(1);
    it.press("left up");
    assert_eq!(
        *it.player.calls.lock().unwrap(),
        [Call::Pause(true), Call::Jump(-10.), Call::Volume(85.)]
    );
    assert!(it.painted("player-next-go"), "en pausa sigue");
    it.player.info.lock().unwrap().duration_secs = Some(3600.);
    it.cx.simulate_keystrokes("enter");
    it.cx.run_until_parked();
    assert_eq!((watching(&mut it), it.loads()), ((3, true), 1));
}

/// CA-80.2: un clic que iba a la píldora no se lo queda la banda recién salida.
#[gpui::test]
fn a_click_where_the_pill_was_still_counts_for_half_a_second(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    it.reading(990., Some(1000.), None);
    it.advance(5);
    assert!(!it.painted("player-band") && !it.painted("player-next-card"));
    let spot = it.cx.update(|window, _| {
        crate::player::next::pill_rect(window.viewport_size(), window.rem_size()).center()
    });
    it.cx.simulate_mouse_move(spot, None, Modifiers::default());
    it.settled();
    assert!(it.painted("player-band") && it.painted("player-next-guard"));
    // «Ver créditos» aún no recibe clics.
    let stay = it.row("player-next-stay").unwrap().center();
    it.click(stay);
    assert!(it.painted("player-next-go"));
    it.player.info.lock().unwrap().duration_secs = Some(3600.);
    it.cx.simulate_click(spot, Modifiers::default());
    it.cx.run_until_parked();
    assert_eq!((watching(&mut it), it.loads()), ((3, true), 2));
}

/// CA-80.2: en los últimos 5 segundos ya era tarjeta, y la esquina no salta sola.
#[gpui::test]
fn with_the_card_already_out_the_corner_does_not_jump(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    it.reading(997., Some(1000.), None);
    it.advance(5);
    it.settled();
    let spot = it.cx.update(|window, _| {
        crate::player::next::pill_rect(window.viewport_size(), window.rem_size()).center()
    });
    it.cx.simulate_mouse_move(spot, None, Modifiers::default());
    it.cx.simulate_click(spot, Modifiers::default());
    it.cx.run_until_parked();
    assert_eq!((watching(&mut it), it.loads()), ((2, true), 1));
}

/// CA-80.2 y CA-80.4: pasado ese tiempo la banda y «Ver créditos» responden.
#[gpui::test]
fn after_the_guard_the_buttons_answer(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    it.reading(990., Some(1000.), None);
    it.advance(5);
    let spot = gpui::point(gpui::px(10.), gpui::px(200.));
    it.cx.simulate_mouse_move(spot, None, Modifiers::default());
    it.advance(1);
    it.settled();
    assert!(!it.painted("player-next-guard"));
    let stay = it.row("player-next-stay").unwrap().center();
    it.click(stay);
    assert!(!it.painted("player-next-go"));
    assert_eq!(watching(&mut it), (2, true));
}

/// CA-80.2: en ventanas estrechas, bajas o en modo televisión no se sale ni se corta.
#[gpui::test]
fn the_card_and_the_end_fit_narrow_windows_and_television(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    it.on_screen();
    for (width, height, rem) in [(960., 600., 20.), (400., 640., 16.), (400., 640., 20.)] {
        it.cx.simulate_resize(gpui::size(px(width), px(height)));
        it.cx.update(|window, _| window.set_rem_size(px(rem)));
        it.press("shift");
        it.reading(997., Some(1000.), None);
        // La banda se parte en filas y se mide de nuevo antes de asentarse.
        for _ in 0..3 {
            it.settled();
        }
        for selector in ["player-next-card", "player-next-go", "player-next-stay"] {
            let bounds = it.row(selector).unwrap();
            assert!(
                bounds.left() >= px(0.) && bounds.right() <= px(width),
                "{selector} {width}x{height} {rem}: {bounds:?}"
            );
            assert!(
                bounds.top() >= px(0.) && bounds.bottom() <= px(height),
                "{selector} {width}x{height} {rem}: {bounds:?}"
            );
        }
        let band = it.row("player-band").unwrap();
        assert!(
            it.row("player-next-go").unwrap().bottom() <= band.top(),
            "{band:?}"
        );
    }
    it.press("escape");
    it.end();
    for selector in ["player-next-play", "player-next-again", "player-next-title"] {
        let bounds = it.row(selector).unwrap();
        assert!(
            bounds.left() >= px(0.) && bounds.right() <= px(400.),
            "{selector} {bounds:?}"
        );
        assert!(
            bounds.top() >= px(0.) && bounds.bottom() <= px(640.),
            "{selector} {bounds:?}"
        );
    }
}

/// CA-80.7: sin foto del episodio, la de la serie; la del episodio se pide antes de usarla.
#[gpui::test]
fn without_an_episode_photo_the_series_one_is_used(cx: &mut TestAppContext) {
    let mut it = play_the_second_episode(cx, true);
    show_band(&mut it);
    let movie = it.page.read_with(it.cx, |page, _| page.movie.clone());
    let series = Arc::new(crate::widgets::picture(vec![1]));
    let shown = |it: &mut Lookup| movie.read_with(it.cx, |movie, cx| movie.next_up(cx)?.art);
    movie.update(it.cx, |movie, _| movie.art = Some(series.clone()));
    assert_eq!(shown(&mut it).map(|art| art.id()), Some(series.id()));
    movie.update(it.cx, |movie, cx| {
        movie.around.1.as_mut().unwrap().thumbnail = Some("foto".into());
        movie.load_next_art(cx);
    });
    it.cx.run_until_parked();
    assert_ne!(shown(&mut it).map(|art| art.id()), Some(series.id()));
}

/// CA-122.4 y CA-122.7: un enlace directo se prueba con el motor apagado; el que no responde va
/// aparte y se puede volver a probar.
#[gpui::test]
fn a_direct_source_is_tested_with_the_engine_off_and_again_on_request(cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    cx.update(|cx| cx.set_global(crate::screens::library::TestSources(true)));
    let mut it = open(cx, &[(0, Some(1))]);
    let until = |it: &mut Lookup<'_>, quiet: bool| {
        for _ in 0..3000 {
            it.cx.run_until_parked();
            if it.painted("source-link-0-0") && it.painted("sources-quiet") == quiet {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("la fuente no quedó con quiet = {quiet}");
    };
    until(&mut it, true);
    *it.fakes.alive.lock().unwrap() = true;
    // Tras apartarse la fila, un clic inmediato no cuenta.
    it.advance(1);
    click("sources/check/0-0", it.cx);
    until(&mut it, false);
    assert!(!it.painted("sources/check/0-0"));
    assert_eq!(it.loads(), 0);
}
