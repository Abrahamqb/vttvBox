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
        _: &StreamTarget,
        _: Duration,
    ) -> Result<Vec<Stream>, StreamError> {
        self.asked.lock().unwrap().push(addon.name.clone());
        let count = self.addons[addon.name.parse::<usize>().unwrap()];
        let count = count.ok_or(StreamError::TimedOut)?;
        let mut stream = match *self.torrents.lock().unwrap() {
            true => torrent_stream(),
            false => http(),
        };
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
    let (page, cx, player) = movie_page(cx);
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
    it.cx.simulate_keystrokes("escape");
    *it.fakes.grouped.lock().unwrap() = grouped;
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
    it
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
