//! Fuentes de una película (HU-03) o de un episodio (HU-06, AD-33).

pub(crate) mod checks;
pub(crate) mod labels;
mod upcoming;

use crate::input::{self, Spot};
use crate::player::controls::Step;
use crate::player::loading::Cover;
use crate::player::next::{Departure, NextUp};
use crate::player::progress::PlaybackProgress;
use crate::player::view::{Episodes, PlayerAction, PlayerView};
use crate::screens::library::{ActiveLibrary, DiscardSilent, Languages, SkipIntros};
use crate::screens::movie::{Controls, Detail, Show, back_link};
use crate::screens::sources::{self, StreamsState};
use crate::torrent_panel::{Engine, TorrentPanel, category};
use crate::widgets::{add_to_panel::AddToPanel, button::primary_button, continue_row};
use application::{
    AddonSubtitles, BrowseCatalog, Connection, ExternalSubtitle, FALLBACK_ORIGIN, ListStreams,
    ManageProgress, PlaybackState, Player, ProgressEntry, ProgressError, ReadSource, SourcePrefs,
    SourceTab, StreamError, StreamsError, StreamsQuery, Torrents, preferred_subtitle,
};
use domain::{
    AudioPreference, Episode, Language, ProfileId, Stream, StreamSource, Subtitle, Title,
    TitleKind, TorrentFile,
};
use futures::{StreamExt, channel::mpsc};
use gpui::{
    AnyWindowHandle, AsyncApp, ClickEvent, Context, Entity, EventEmitter, Image, Pixels,
    ScrollHandle, Task, WeakEntity, Window, div, prelude::*,
};
use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;
use upcoming::{Ahead, Found, Upcoming};

/// Cada cuánto se mira si el medio ya cargó, para saber si trae subtítulos (HU-41).
const TRACKS_POLL: Duration = Duration::from_millis(500);
/// Cada cuánto se mira si la fuente mandó datos dañados (HU-42).
const DAMAGE_POLL: Duration = Duration::from_secs(1);

/// El usuario quiere volver a la vista anterior.
pub struct Back;

/// Lo que se va a ver: una película, o un episodio de una serie (AD-33).
#[derive(Clone)]
pub enum Watch {
    /// Una película.
    Movie(Title),
    /// Un episodio, con su serie.
    Episode(Title, Episode),
}

impl Watch {
    /// Lo que hay que reproducir para seguir una entrada del progreso.
    pub(crate) fn from_progress(entry: &ProgressEntry) -> Option<Self> {
        let title = Title {
            id: entry.title.id,
            kind: entry.title.kind,
            name: entry.title.name.clone(),
            poster: entry.title.poster.clone(),
            year: None,
            synopsis: String::new(),
            original_language: None,
        };
        Some(match title.kind {
            TitleKind::Movie => Self::Movie(title),
            TitleKind::Series => Self::Episode(
                title,
                Episode {
                    season: entry.season?,
                    number: entry.episode?,
                    name: String::new(),
                    runtime_minutes: None,
                    thumbnail: None,
                    // Ya se estaba viendo.
                    aired: true,
                },
            ),
        })
    }

    fn heading(&self) -> String {
        match self {
            Self::Movie(movie) => title_heading(movie),
            Self::Episode(series, episode) => {
                let mut heading = format!(
                    "{} · T{}E{}",
                    title_heading(series),
                    episode.season,
                    episode.number
                );
                if !episode.name.is_empty() {
                    heading.push_str(" · ");
                    heading.push_str(&episode.name);
                }
                heading
            }
        }
    }

    /// "esta película" o "este episodio", para los mensajes.
    const fn this(&self) -> &'static str {
        match self {
            Self::Movie(_) => "esta película",
            Self::Episode(..) => "este episodio",
        }
    }

    /// El título y, si es una serie, su episodio.
    fn parts(&self) -> (Title, Option<Episode>) {
        match self {
            Self::Movie(title) => (title.clone(), None),
            Self::Episode(title, episode) => (title.clone(), Some(episode.clone())),
        }
    }

    const fn title(&self) -> &Title {
        match self {
            Self::Movie(title) | Self::Episode(title, _) => title,
        }
    }
}

fn title_heading(title: &Title) -> String {
    match title.year {
        Some(year) => format!("{} ({year})", title.name),
        None => title.name.clone(),
    }
}

/// Lo necesario para pedir subtítulos de una reproducción a los addons y, si hace falta, al
/// respaldo (HU-36, HU-41).
struct SubtitleSearch {
    service: ListStreams,
    player: Option<Arc<dyn Player>>,
    title: Title,
    episode: Option<Episode>,
    release: String,
    wanted: Option<Language>,
    /// Si el respaldo se puede consultar cuando no haya con qué cumplir.
    fallback: bool,
    connection: Connection,
    play_id: u64,
}

impl SubtitleSearch {
    /// Con el medio cargado, añade los de cada addon según llegan. Si ni él ni ellos cumplen
    /// (ninguno, o ninguno en el idioma del perfil), pide los del respaldo. Un fallo solo se
    /// registra.
    async fn run(self, this: &WeakEntity<MovieView>, cx: &mut AsyncApp) {
        let background = cx.background_executor().clone();
        let ask = {
            let service = self.service.clone();
            let (title, episode) = (self.title.clone(), self.episode.clone());
            (service, title, episode, self.release.clone())
        };
        // Se les pregunta ya: suelen tardar más que el video en cargar.
        let (sender, mut replies) = mpsc::unbounded();
        let (wanted, (service, title, episode, release)) = (self.wanted, ask.clone());
        let asking = background.spawn(async move {
            let asked =
                service.addon_subtitles(&title, episode.as_ref(), &release, wanted, |reply| {
                    // Falla solo si ya no se ve.
                    let _ = sender.unbounded_send(reply);
                });
            if let Err(error) = asked {
                tracing::warn!(%error, "no se pudieron pedir subtítulos a los addons");
            }
        });
        let Some(enough) = self.loaded(this, cx).await else {
            return;
        };
        let (mut seen, mut helped) = (HashSet::new(), false);
        while let Some(AddonSubtitles { addon, result }) = replies.next().await {
            match result {
                Ok(mut found) => {
                    // Varios addons reparten los mismos archivos.
                    found.retain(|subtitle| seen.insert(subtitle.url.clone()));
                    let Some(added) = self.add(&addon, found, this, cx).await else {
                        return;
                    };
                    helped |= added;
                }
                Err(error) => tracing::warn!(addon, %error, "un addon no dio subtítulos"),
            }
        }
        asking.await;
        if !self.fallback || enough || helped {
            return;
        }
        let (connection, (service, title, episode, release)) = (self.connection, ask);
        let found = background.spawn(async move {
            service.fallback_subtitles(&title, episode.as_ref(), &release, wanted, connection)
        });
        match found.await {
            Ok(found) => {
                self.add(FALLBACK_ORIGIN, found, this, cx).await;
            }
            Err(error) => tracing::warn!(%error, "no se pudieron pedir subtítulos de respaldo"),
        }
    }

    fn current(&self, this: &WeakEntity<MovieView>, cx: &AsyncApp) -> bool {
        this.read_with(cx, |view, _| {
            view.play_id == self.play_id && view.playing.is_some()
        })
        .unwrap_or(false)
    }

    /// Espera a que cargue el medio y dice si sus subtítulos bastan; `None` si dejó de verse.
    async fn loaded(&self, this: &WeakEntity<MovieView>, cx: &mut AsyncApp) -> Option<bool> {
        let player = self.player.as_ref()?;
        let mut loaded = false;
        loop {
            cx.background_executor().timer(TRACKS_POLL).await;
            if !self.current(this, cx) {
                return None;
            }
            let info = player.info();
            match info.state {
                PlaybackState::Ended | PlaybackState::Failed(_) => return None,
                // El reproductor avisa de la carga un instante antes de leer las pistas: se
                // decide en la segunda lectura.
                PlaybackState::Playing | PlaybackState::Paused if info.position_secs.is_some() => {
                    let tracks = &info.subtitle_tracks;
                    let enough = match self.wanted {
                        Some(language) => preferred_subtitle(tracks, language).is_some(),
                        None => !tracks.is_empty(),
                    };
                    if enough || loaded {
                        return Some(enough);
                    }
                    loaded = true;
                }
                _ => {}
            }
        }
    }

    /// Descarga y añade los de `origin`, y dice si alguno sirve a lo que se pide; `None` si dejó
    /// de verse.
    async fn add(
        &self,
        origin: &str,
        found: Vec<Subtitle>,
        this: &WeakEntity<MovieView>,
        cx: &mut AsyncApp,
    ) -> Option<bool> {
        let player = self.player.as_ref()?;
        // Se descargan a la vez, pero se añaden en orden: el más parecido va primero.
        let downloads: Vec<_> = found
            .into_iter()
            .map(|subtitle| {
                let (service, connection) = (self.service.clone(), self.connection);
                cx.background_executor().spawn(async move {
                    let text = service.subtitle(&subtitle, connection);
                    (subtitle.lang, text)
                })
            })
            .collect();
        let mut helped = false;
        for download in downloads {
            let (lang, text) = download.await;
            if !self.current(this, cx) {
                return None;
            }
            match text {
                Ok(text) => {
                    helped |= self.wanted.is_none_or(|wanted| {
                        let found = Language::of_track(Some(&lang), None);
                        wanted.distance(found.as_slice()) < 3
                    });
                    player.add_subtitle(ExternalSubtitle {
                        text,
                        lang: Some(lang),
                        title: Some(origin.to_owned()),
                    });
                }
                Err(error) => tracing::warn!(origin, %error, "no se pudo descargar un subtítulo"),
            }
        }
        Some(helped)
    }
}

impl EventEmitter<Back> for MovieView {}

/// Pide abrir los addons en Configuración.
pub(crate) struct OpenAddons;
impl EventEmitter<OpenAddons> for MovieView {}

/// Avisa de que empezó o terminó una reproducción.
pub(crate) struct PlaybackChanged;

/// Se eligió un título de «Más como esta»: la pantalla que aloja la ficha abre la suya.
pub(crate) struct OpenTitle(pub Title);

impl EventEmitter<OpenTitle> for MovieView {}

impl EventEmitter<PlaybackChanged> for MovieView {}

/// Con qué se quiere ver algo sin elegir.
enum Wanted {
    /// La fuente de esta huella (HU-79).
    Same(String),
    /// La que sigue a esta en otro episodio (HU-78).
    After(Box<Stream>),
}

/// Se va a ver algo sin elegir la fuente y aún no se reproduce.
struct Switch {
    /// Lo que se busca tras la pantalla de apertura; `None` si ya elige la persona.
    wanted: Option<Wanted>,
    window: AnyWindowHandle,
    /// Si la ventana estaba a pantalla completa antes de reproducir.
    was_fullscreen: bool,
    /// El archivo ya abierto de la fuente que se espera reproducir (HU-81).
    ahead: Option<Ahead>,
    /// La lista vino de lo preparado: lo que le falte se pide si llega a verse.
    unasked: bool,
}

/// Ficha de una película o de un episodio, con sus fuentes y su reproductor.
pub struct MovieView {
    watch: Watch,
    service: Result<ListStreams, String>,
    streams: StreamsState,
    /// La consulta en curso: su preparación y una tarea por addon. Soltarlas la cancela.
    lookup: Vec<Task<()>>,
    query: Option<Arc<StreamsQuery>>,
    /// Addons de `query` que aún no han respondido.
    unanswered: Vec<usize>,
    /// Lo que se ve en la lista de fuentes: pestaña, filas y selección.
    pub(crate) listing: sources::Listing,
    /// Idiomas comprobados de las fuentes de torrent.
    pub(crate) checks: checks::Checks,
    /// En las pruebas, cuánto tarda cada addon según el reloj simulado.
    #[cfg(test)]
    delays: Vec<Duration>,
    sources_open: bool,
    /// Idioma del audio del perfil, leído al abrir las fuentes (HU-64). Con «Idioma original»
    /// es el del título, y sigue vacío si no se sabe.
    language: Option<Language>,
    /// El perfil pide el idioma original (CA-60.2).
    original: bool,
    /// Lo que dice la ficha de la serie, para un episodio, que no tiene la suya.
    series_original: Option<Option<Language>>,
    /// Idioma de los subtítulos del perfil, leído con `language` (HU-60).
    subtitles: Option<Language>,
    /// Idioma original del título, para decir qué fuentes están dobladas (HU-62).
    title_language: Option<Language>,
    /// Los idiomas guardados del perfil; `None` sigue su audio (CA-66.6).
    tab: Option<SourceTab>,
    /// Los idiomas que se ofrecen, en el orden en que aparecieron, que no cambia (CA-66.2).
    tabs: Vec<Language>,
    tabs_scroll: ScrollHandle,
    /// Se ven los idiomas en lugar de las fuentes (AD-110).
    choosing: bool,
    add_to: AddToPanel,
    detail: Detail,
    streams_scroll: ScrollHandle,
    player: Result<Arc<dyn Player>, String>,
    playing: Option<Entity<PlayerView>>,
    progress: Option<(ManageProgress, ProfileId)>,
    /// Dónde retomar lo que se dejó a medias.
    resume: Option<f64>,
    /// Cuánto dura, si se sabe: la ficha dice lo que queda (CA-70.6).
    resume_total: Option<f64>,
    /// La fuente que va la primera, leída al abrir las fuentes (HU-75).
    last_source: Option<sources::Remembered>,
    /// Huella de la fuente del episodio anterior.
    before: Option<String>,
    catalog: Option<BrowseCatalog>,
    /// Los episodios anterior y siguiente, si los hay, y la tarea que los pide.
    around: (Option<Episode>, Option<Episode>),
    asking_around: Option<Task<()>>,
    switch: Option<Switch>,
    /// Lo preparado para el episodio siguiente (HU-81).
    upcoming: Option<Upcoming>,
    /// La foto del episodio siguiente: su dirección y lo que llegó.
    next_art: Option<(String, Option<Arc<Image>>)>,
    /// La persona quitó el aviso de este episodio (CA-80.4).
    stayed: bool,
    /// La última fuente reproducida.
    current: Option<Stream>,
    /// La foto de donde se abrió, mientras la ficha no tenga la suya.
    art: Option<Arc<Image>>,
    /// Se abrió desde Mi biblioteca: cerrar las fuentes o el reproductor vuelve a ella.
    from_library: bool,
    message: Option<String>,
    /// Cuenta las reproducciones, para descartar un subtítulo que llega cuando ya se eligió otro stream.
    play_id: u64,
    /// Motor de torrents, que se muestra en la cabecera de la ventana.
    torrents: Entity<TorrentPanel>,
    /// Stream de torrent elegido con el motor apagado: se reproduce si el usuario lo activa
    /// (CA-08.3).
    waiting: Option<Stream>,
}

impl MovieView {
    /// Crea la ficha de `watch`. Los servicios que fallaron llegan con el texto que se muestra.
    pub fn new(
        watch: Watch,
        service: Result<ListStreams, String>,
        player: Result<Arc<dyn Player>, String>,
        torrents: Entity<TorrentPanel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_in(&torrents, window, |view, panel, window, cx| {
            view.engine_changed(&panel, window, cx);
        })
        .detach();
        Self {
            watch,
            service,
            streams: StreamsState::Loading,
            lookup: Vec::new(),
            query: None,
            unanswered: Vec::new(),
            listing: sources::Listing::default(),
            checks: checks::Checks::default(),
            #[cfg(test)]
            delays: Vec::new(),
            sources_open: false,
            language: None,
            original: false,
            series_original: None,
            subtitles: None,
            title_language: None,
            tab: None,
            tabs: Vec::new(),
            tabs_scroll: ScrollHandle::new(),
            choosing: false,
            add_to: AddToPanel::default(),
            detail: Detail::new(),
            streams_scroll: ScrollHandle::new(),
            player,
            playing: None,
            progress: None,
            resume: None,
            resume_total: None,
            last_source: None,
            before: None,
            catalog: None,
            around: (None, None),
            asking_around: None,
            switch: None,
            upcoming: None,
            next_art: None,
            stayed: false,
            current: None,
            art: None,
            from_library: false,
            message: None,
            play_id: 0,
            torrents,
            waiting: None,
        }
    }

    /// Guarda el progreso en ese perfil y busca desde dónde seguir. `None` no guarda nada.
    pub(crate) fn track_progress(&mut self, progress: Option<(ManageProgress, ProfileId)>) {
        self.progress = progress;
        self.reload_resume();
    }

    /// Con qué se vio el episodio anterior, por si este está en el mismo torrent.
    pub(crate) fn came_from(&mut self, source: Option<String>) {
        self.before = source;
    }

    /// Lo guardado de esta película o episodio, también si ya se vio.
    fn saved(&self) -> Result<Option<ProgressEntry>, ProgressError> {
        let Some((service, profile)) = &self.progress else {
            return Ok(None);
        };
        let title = self.watch.title();
        let episode = match &self.watch {
            Watch::Episode(_, episode) => Some((episode.season, episode.number)),
            Watch::Movie(_) => None,
        };
        let entries = service.for_title(*profile, title.kind, title.id)?;
        Ok((entries.into_iter()).find(|entry| entry.season.zip(entry.episode) == episode))
    }

    fn reload_resume(&mut self) {
        if self.progress.is_none() {
            return;
        }
        match self.saved() {
            Ok(entry) => {
                let entry = entry.filter(|entry| !entry.is_watched());
                self.resume = entry.as_ref().map(|entry| entry.position_secs);
                self.resume_total = entry.and_then(|entry| entry.duration_secs);
            }
            Err(error) => tracing::warn!(%error, "no se pudo leer el progreso del título"),
        }
    }

    /// Abre las fuentes desde «Continuar viendo» o la biblioteca: al cerrar se vuelve allí.
    pub(crate) fn open_from_library(&mut self, cx: &mut Context<Self>) {
        self.from_library = true;
        self.open_sources(cx);
    }

    /// Pide a TMDB la ficha completa de la película (HU-16). Un episodio no tiene ficha propia:
    /// el catálogo le sirve para pasar a otro.
    pub(crate) fn load_details(&mut self, catalog: BrowseCatalog, cx: &mut Context<Self>) {
        self.catalog = Some(catalog.clone());
        if let Watch::Movie(title) = &self.watch {
            let key = (title.kind, title.id);
            self.detail
                .load(catalog, key, cx, |view| &mut view.detail, |_, _, _| {});
        }
    }

    /// Desplazamiento vertical de la ficha.
    pub(crate) fn scroll_y(&self) -> Pixels {
        self.detail.scroll_y()
    }

    /// Usa la imagen de fondo y el idioma original de la ficha de la serie, ya cargados.
    pub(crate) fn borrow_backdrop(&mut self, series: &Detail) {
        self.detail.borrow_backdrop(series);
        self.series_original = series.details().map(|d| d.title.original_language);
    }

    /// El idioma original que ya se sabe sin pedir nada: el del título o el de una ficha que ya
    /// llegó. `Some(None)` es que el proveedor no lo da.
    fn held_original(&self) -> Option<Option<Language>> {
        let sheet = || self.detail.details().map(|d| d.title.original_language);
        let title = self.watch.title().original_language;
        title.map(Some).or(self.series_original).or_else(sheet)
    }

    #[cfg(test)]
    pub(crate) fn resume_for_test(&self) -> Option<f64> {
        self.resume
    }

    #[cfg(test)]
    pub(crate) fn set_details_for_test(&mut self, details: domain::TitleDetails) {
        self.detail.set_for_test(details);
    }

    /// Abre el diálogo de fuentes y las busca.
    pub(crate) fn open_sources(&mut self, cx: &mut Context<Self>) {
        input::open_dialog(sources::DIALOG, cx);
        self.sources_open = true;
        self.load_sources(cx);
    }

    /// Deja la lista como recién abierta, sin nada dentro.
    fn reset_sources(&mut self, cx: &mut Context<Self>) {
        let preferences = ActiveLibrary::preferences(cx);
        self.subtitles = preferences.subtitles;
        let audio = preferences.audio;
        let held = self.held_original();
        self.original = audio == Some(AudioPreference::Original);
        self.language = match audio {
            Some(AudioPreference::Language(language)) => Some(language),
            Some(AudioPreference::Original) => held.flatten(),
            None => None,
        };
        self.title_language = held.flatten();
        self.tab = ActiveLibrary::source_prefs(cx).tab;
        // Solo aquí: al volver del reproductor a la lista, las filas no cambian de sitio.
        let own = self.saved().ok().flatten().and_then(|entry| entry.source);
        self.last_source = own
            .map(sources::Remembered::Last)
            .or_else(|| self.before.clone().map(sources::Remembered::Before));
        self.tabs.clear();
        self.tabs_scroll = ScrollHandle::new();
        self.choosing = false;
        self.streams_scroll = ScrollHandle::new();
        self.lookup.clear();
        self.query = None;
        self.unanswered.clear();
        self.listing = sources::Listing::default();
        // Soltar lo de antes cancela sus comprobaciones.
        self.checks = checks::Checks::default();
    }

    /// Pide las fuentes de lo que se va a ver.
    fn load_sources(&mut self, cx: &mut Context<Self>) {
        self.reset_sources(cx);
        let held = self.held_original();
        self.streams = match self.service.clone() {
            Ok(service) => {
                let wanted = self.watch.clone();
                // La ficha de un título que llegó sin ella (biblioteca, Continuar viendo) se
                // pide sin retrasar la lista; si el perfil pide el idioma original, antes de
                // pintar ninguna fila, para que la lista no salte después.
                let unknown = self.original && held.is_none();
                if !self.original {
                    self.ask_title_language(cx);
                }
                self.lookup.push(cx.spawn(async move |this, cx| {
                    // Antes de preguntar se mide la conexión, que decide cuánto esperar (AD-25).
                    // La ficha se pide a la vez que se prepara, no antes.
                    let original = unknown.then(|| {
                        let (service, title) = (service.clone(), wanted.title().clone());
                        cx.background_executor()
                            .spawn(async move { service.original_language(&title) })
                    });
                    let query = cx
                        .background_executor()
                        .spawn(async move {
                            match &wanted {
                                Watch::Movie(movie) => service.prepare(movie, None),
                                Watch::Episode(series, episode) => {
                                    service.prepare(series, Some(episode))
                                }
                            }
                        })
                        .await;
                    let original = match original {
                        Some(sheet) => sheet.await,
                        None => None,
                    };
                    this.update(cx, |view, cx| {
                        view.language = view.language.or(original);
                        view.title_language = view.title_language.or(original);
                        view.prepared(query, cx);
                    })
                    .ok();
                }));
                StreamsState::Loading
            }
            Err(message) => StreamsState::Failed {
                message,
                retryable: false,
            },
        };
        cx.notify();
    }

    /// Como `load_sources`, con las respuestas que ya trae lo preparado (CA-81.1).
    fn adopt_sources(&mut self, found: Found, cx: &mut Context<Self>) {
        // Es la misma serie: su idioma original ya se averiguó.
        let original = self.title_language;
        self.reset_sources(cx);
        self.title_language = self.title_language.or(original);
        if self.original {
            self.language = self.language.or(original);
        }
        for streams in found.report.addons.iter().flat_map(|a| &a.result) {
            self.recall(streams, cx);
        }
        self.streams = StreamsState::Ready(found.report.into());
        self.query = Some(found.query);
        self.unanswered = found.unanswered;
        self.ask_title_language(cx);
        cx.notify();
    }

    /// Pide el idioma original que falte; al llegar cambian las etiquetas, no las filas.
    fn ask_title_language(&mut self, cx: &mut Context<Self>) {
        let Ok(service) = self.service.clone() else {
            return;
        };
        if self.held_original().is_some() || !Languages::on(cx) {
            return;
        }
        let title = self.watch.title().clone();
        self.lookup.push(cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { service.original_language(&title) })
                .await;
            this.update(cx, |view, cx| {
                view.title_language = found;
                cx.notify();
            })
            .ok();
        }));
    }

    /// De qué depende ahora la lista.
    fn table_key(&self, cx: &gpui::App) -> sources::TableKey {
        let languages = Languages::on(cx);
        sources::TableKey {
            tab: self.shown_tab(cx),
            profile: self.language.filter(|_| languages),
            original: self.title_language,
            subtitles: self.subtitles,
            languages,
            last: self.last_source.clone(),
            discard: DiscardSilent::on(cx),
        }
    }

    /// Los idiomas que se ven: los guardados o el del audio del perfil.
    fn shown_tab(&self, cx: &gpui::App) -> SourceTab {
        if !Languages::on(cx) {
            return SourceTab::All;
        }
        SourcePrefs {
            tab: self.tab.clone(),
        }
        .shown(self.language)
    }

    /// Abre la lista de idiomas en lugar de la de fuentes.
    pub(crate) fn choose_languages(&mut self, cx: &mut Context<Self>) {
        self.choosing = true;
        self.tabs_scroll = ScrollHandle::new();
        let first = self.shown_tab(cx).languages().first().copied();
        input::refocus(sources::tab_key(first), cx);
        cx.notify();
    }

    /// Marca o desmarca un idioma, o elige todas, y lo guarda para el perfil. La lista vuelve
    /// arriba.
    pub(crate) fn choose_tab(&mut self, language: Option<Language>, cx: &mut Context<Self>) {
        let before = self.shown_tab(cx);
        let tab = language.map_or(SourceTab::All, |language| before.toggled(language));
        let changed = before != tab;
        self.tab = Some(tab);
        let tab = self.tab.clone();
        ActiveLibrary::set_source_prefs(SourcePrefs { tab }, cx);
        if changed {
            self.listing.reorder(cx.background_executor().now());
            self.streams_scroll.set_offset(Default::default());
        }
        cx.notify();
    }

    fn prepared(&mut self, query: Result<StreamsQuery, StreamsError>, cx: &mut Context<Self>) {
        match query {
            Ok(query) => {
                self.streams = StreamsState::Ready(query.report().into());
                self.unanswered = (0..query.len()).collect();
                self.query = Some(Arc::new(query));
                self.ask_unanswered(cx);
            }
            Err(error) => {
                tracing::warn!(%error, "no se pudieron pedir los streams");
                self.streams = StreamsState::Failed {
                    message: crate::messages::streams(&error).into(),
                    retryable: !matches!(
                        &error,
                        StreamsError::NoImdbId
                            | StreamsError::Metadata(application::MetadataError::Unauthorized)
                    ),
                };
            }
        }
        self.keep_source(cx);
        cx.notify();
    }

    /// Pregunta a la vez a los addons que faltan; cada respuesta se muestra al llegar (AD-80).
    fn ask_unanswered(&mut self, cx: &mut Context<Self>) {
        let (Ok(service), Some(query)) = (&self.service, &self.query) else {
            return;
        };
        for &addon in &self.unanswered {
            let (service, query) = (service.clone(), query.clone());
            #[cfg(test)]
            let delay = self.delays.get(addon).copied().unwrap_or_default();
            self.lookup.push(cx.spawn(async move |this, cx| {
                #[cfg(test)]
                cx.background_executor().timer(delay).await;
                let result = cx
                    .background_executor()
                    .spawn(async move { service.ask(&query, addon) })
                    .await;
                this.update(cx, |view, cx| view.answered(addon, result, cx))
                    .ok();
            }));
        }
    }

    fn answered(
        &mut self,
        addon: usize,
        result: Result<Vec<Stream>, StreamError>,
        cx: &mut Context<Self>,
    ) {
        if let Ok(streams) = &result {
            self.recall(streams, cx);
        }
        let StreamsState::Ready(found) = &mut self.streams else {
            return;
        };
        let report = found.edit();
        let (Some(at), Some(slot)) = (
            self.unanswered.iter().position(|&a| a == addon),
            report.addons.get_mut(addon),
        ) else {
            return;
        };
        self.unanswered.remove(at);
        // Sin direcciones: los errores del adaptador no las llevan.
        if let Err(error) = &result {
            tracing::warn!(addon = slot.addon, %error, "un addon no dio fuentes");
        }
        slot.result = result;
        if self.unanswered.is_empty()
            && let Ok(service) = &self.service
        {
            service.record(report);
        }
        self.auto_check(cx);
        self.keep_source(cx);
        cx.notify();
    }

    /// Vuelve a preguntar a los addons; el foco pasa a la primera fuente que llegue.
    pub(crate) fn retry_sources(&mut self, cx: &mut Context<Self>) {
        self.open_sources(cx);
        input::focus_initial(cx);
    }

    fn close_sources(&mut self, cx: &mut Context<Self>) {
        input::close_dialog(sources::DIALOG, cx);
        self.sources_open = false;
        self.choosing = false;
        // Se dejó sin reproducir el otro episodio: la ventana vuelve a como estaba.
        if let Some(switch) = self.switch.take() {
            cx.defer(move |cx| {
                let restore = |_, window: &mut Window, _: &mut gpui::App| {
                    if window.is_fullscreen() != switch.was_fullscreen {
                        window.toggle_fullscreen();
                    }
                };
                switch.window.update(cx, restore).ok();
            });
        }
        // Reproducir o cerrar el panel (CA-65.7).
        self.cancel_checks();
        self.lookup.clear();
        self.waiting = None;
        self.message = None;
        cx.notify();
    }

    /// Cierra las fuentes y lleva a los addons.
    pub(crate) fn go_to_addons(&mut self, cx: &mut Context<Self>) {
        self.upcoming = None;
        self.close_sources(cx);
        cx.emit(OpenAddons);
    }

    /// «Activar» de la cabecera de fuentes: el mismo consentimiento que al elegir un torrent.
    pub(crate) fn ask_engine(&mut self, cx: &mut Context<Self>) {
        self.torrents.update(cx, |panel, cx| panel.ask(cx));
    }

    /// Cierra lo último que se abrió del diálogo de fuentes: el menú de idiomas o el diálogo
    /// entero.
    pub(crate) fn dismiss_sources(&mut self, cx: &mut Context<Self>) {
        if self.choosing {
            self.choosing = false;
            input::refocus(sources::OPEN_TABS, cx);
            self.auto_test(cx);
            cx.notify();
            return;
        }
        self.upcoming = None;
        self.close_sources(cx);
        if self.from_library || matches!(self.watch, Watch::Episode(..)) {
            cx.emit(Back);
        }
    }

    /// Si el usuario activó el motor tras elegir un torrent, se reproduce; si lo rechazó, la
    /// lista sigue igual (CA-08.3).
    fn engine_changed(
        &mut self,
        panel: &Entity<TorrentPanel>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if *panel.read(cx).engine() != Engine::On {
            self.cancel_torrent_checks(cx);
            // Apagarlo suelta lo abierto por adelantado (CA-81.5).
            if let Some(upcoming) = &mut self.upcoming {
                upcoming.ahead = None;
            }
            if let Some(switch) = &mut self.switch {
                switch.ahead = None;
            }
        }
        match panel.read(cx).engine() {
            Engine::On => {
                if let Some(stream) = self.waiting.take() {
                    self.play(&stream, window, cx);
                }
                self.auto_check(cx);
            }
            Engine::Asking | Engine::Starting | Engine::Stopping => {}
            Engine::Off => {
                self.waiting = None;
            }
            Engine::Failed(why) => {
                if self.waiting.take().is_some() {
                    self.message = Some(why.clone());
                }
            }
        }
        // Lo que se busca pudo estar esperando al motor.
        self.keep_source(cx);
        cx.notify();
    }

    /// Reproduce una fuente o, si es un torrent con el motor apagado, pide encenderlo.
    pub(crate) fn play(&mut self, stream: &Stream, window: &mut Window, cx: &mut Context<Self>) {
        self.waiting = None;
        let player = match &self.player {
            Ok(player) => player,
            Err(why) => {
                self.message = Some(why.clone());
                cx.notify();
                return;
            }
        };
        let player = player.clone();
        self.message = None;
        // Siempre, también sin preferencia: el reproductor se comparte entre perfiles.
        player.prefer_audio(self.language);
        match &stream.source {
            StreamSource::Url(url) => match player.load(url) {
                Ok(()) => {
                    self.started(stream, &player, window, cx);
                    self.fetch_subtitles(stream, cx);
                }
                Err(error) => {
                    let message = crate::messages::player(&error).to_owned();
                    if self.playing.is_some() {
                        self.playback_message(Some(message), cx);
                    } else {
                        self.message = Some(message);
                    }
                }
            },
            StreamSource::Torrent(file) => {
                let panel = self.torrents.read(cx);
                match (panel.engine(), panel.torrents()) {
                    (Engine::On, Some(torrents)) => {
                        let ahead = (self.switch.as_mut())
                            .and_then(|switch| switch.ahead.take())
                            .filter(|ahead| ahead.file == *file);
                        let playback = self.started(stream, &player, window, cx);
                        let (counting, wanted) = (torrents.clone(), file.clone());
                        playback.update(cx, |view, cx| {
                            view.wait_for_source(cx);
                            view.count_received(Box::new(move || counting.received(&wanted)));
                        });
                        let (file, stream) = (file.clone(), stream.clone());
                        self.open_torrent(torrents, file, stream, ahead, player, cx);
                    }
                    (Engine::Stopping, _) => {
                        self.message = Some("El motor de torrents se está desactivando. Inténtalo de nuevo en unos instantes.".into());
                    }
                    (_, None) => {
                        self.message = Some("El motor de torrents no está disponible.".into());
                    }
                    (_, Some(_)) => {
                        self.waiting = Some(stream.clone());
                        self.torrents.update(cx, |panel, cx| panel.ask(cx));
                    }
                }
            }
        }
        cx.notify();
    }

    fn started(
        &mut self,
        stream: &Stream,
        player: &Arc<dyn Player>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<PlayerView> {
        self.play_id += 1;
        // Con otra fuente lo preparado ya no sirve (CA-81.5).
        if self.current.as_ref() != Some(stream) {
            self.upcoming = None;
        }
        self.current = Some(stream.clone());
        let switch = self.switch.take();
        let open = self.playing.clone();
        if let Some(view) = &open {
            view.update(cx, |view, cx| view.restart(window, cx));
            if switch.is_none() {
                return view.clone();
            }
        }
        self.close_sources(cx);
        let view = open.unwrap_or_else(|| {
            input::open_screen(window, cx);
            self.open_player(player, window, cx)
        });
        view.update(cx, |view, cx| {
            if let Some(switch) = switch {
                view.return_to_fullscreen(switch.was_fullscreen);
            }
            view.prefer_language(self.language);
            view.prefer_subtitles(self.subtitles);
            if let Some(progress) = self.progress.clone() {
                let episode = match &self.watch {
                    Watch::Episode(_, episode) => Some((episode.season, episode.number)),
                    Watch::Movie(_) => None,
                };
                view.track_progress(
                    PlaybackProgress::new(
                        progress,
                        self.watch.title().into(),
                        episode,
                        (
                            self.resume.take(),
                            ReadSource::new((0, 0), stream).fingerprint(),
                        ),
                        cx.background_executor().now(),
                    ),
                    cx,
                );
            }
        });
        cx.emit(PlaybackChanged);
        view
    }

    /// El reproductor de lo que se va a ver, con su pantalla de apertura.
    fn open_player(
        &mut self,
        player: &Arc<dyn Player>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<PlayerView> {
        let cover = self.cover();
        let view = cx.new(|cx| {
            let mut view = PlayerView::new(self.watch.heading(), player.clone(), window, cx);
            view.describe(cover);
            view
        });
        cx.subscribe_in(&view, window, |movie, view, action, window, cx| {
            let stream = movie.current.clone();
            match (action, stream) {
                (PlayerAction::Back, _) => movie.leave_player(window, cx),
                (PlayerAction::ChooseSource, _) => movie.choose_another(window, cx),
                (&PlayerAction::Measured(duration), _) => movie.find_intros(duration, cx),
                (PlayerAction::Heard, Some(stream)) => movie.remember_tracks(&stream, view, cx),
                (&PlayerAction::Watching { ending, starved }, _) => {
                    movie.prepare_next(ending, starved, cx);
                }
                (PlayerAction::Episode(step), Some(stream)) => {
                    movie.go_to(*step, &stream, window, cx);
                }
                (&PlayerAction::Finished { announced }, Some(stream)) => {
                    movie.finished(announced, &stream, window, cx);
                }
                (PlayerAction::Stayed, _) => {
                    movie.stayed = true;
                    movie.offer_episodes(cx);
                }
                (PlayerAction::Replay, Some(stream)) => {
                    movie.stayed = false;
                    movie.offer_episodes(cx);
                    view.update(cx, |view, _| view.finish_progress());
                    movie.play(&stream, window, cx);
                }
                (_, None) => {}
            }
        })
        .detach();
        self.playing = Some(view.clone());
        self.look_around(cx);
        view
    }

    /// Enciende los botones de episodio con lo que se sabe y pide lo que falte (HU-78).
    fn look_around(&mut self, cx: &mut Context<Self>) {
        let (Watch::Episode(series, episode), Some(catalog)) = (&self.watch, &self.catalog) else {
            return;
        };
        if self.asking_around.is_none() {
            let (catalog, series) = (catalog.clone(), series.clone());
            let (season, number) = (episode.season, episode.number);
            self.asking_around = Some(cx.spawn(async move |this, cx| {
                let found = cx
                    .background_executor()
                    .spawn(async move { catalog.around(&series, season, number) })
                    .await;
                this.update(cx, |view, cx| match found {
                    Ok(around) => {
                        view.around = around;
                        view.offer_episodes(cx);
                    }
                    Err(error) => {
                        tracing::warn!(%error, "no se pudo saber qué episodios hay al lado");
                        // Al reproducir otra vez se vuelve a pedir.
                        view.asking_around = None;
                    }
                })
                .ok();
            }));
        }
        self.offer_episodes(cx);
    }

    fn offer_episodes(&self, cx: &mut Context<Self>) {
        // En una película no hay botones de episodio, ni apagados (CA-78.1).
        if !matches!(self.watch, Watch::Episode(..)) {
            return;
        }
        let episodes = Episodes {
            previous: self.around.0.is_some(),
            next: self.around.1.is_some(),
        };
        let next = self.next_up(cx);
        if let Some(view) = &self.playing {
            view.update(cx, |view, cx| view.offer_episodes(episodes, next, cx));
        }
    }

    /// Lo que el reproductor enseña del episodio que sigue (HU-80).
    fn next_up(&self, cx: &gpui::App) -> Option<NextUp> {
        let (Watch::Episode(series, _), Some(episode)) = (&self.watch, &self.around.1) else {
            return None;
        };
        let name = match episode.name.trim() {
            "" => format!("Episodio {}", episode.number),
            name => format!("{}. {name}", episode.number),
        };
        // Sin foto del episodio, la de la serie.
        let own = (self.next_art.as_ref())
            .filter(|(url, _)| episode.thumbnail.as_ref() == Some(url))
            .and_then(|(_, image)| image.clone());
        Some(NextUp {
            series: series.name.clone().into(),
            name: name.into(),
            art: own.or_else(|| self.cover().art),
            ready: self.next_ready(cx),
            stayed: self.stayed,
        })
    }

    /// Hay con qué seguir sin preguntar ni pedir permiso (CA-80.3).
    fn next_ready(&self, cx: &gpui::App) -> bool {
        let now = cx.background_executor().now();
        let ready = (self.around.1.as_ref().zip(self.upcoming.as_ref()))
            .and_then(|(next, upcoming)| upcoming.ready(next, now));
        ready.is_some_and(|stream| {
            !matches!(stream.source, StreamSource::Torrent(_))
                || *self.torrents.read(cx).engine() == Engine::On
        })
    }

    /// Pide la foto del siguiente antes de que haga falta, por la caché de imágenes.
    fn load_next_art(&mut self, cx: &mut Context<Self>) {
        let url = (self.around.1.as_ref()).and_then(|episode| episode.thumbnail.clone());
        let (Some(catalog), Some(url)) = (self.catalog.clone(), url) else {
            return;
        };
        if self.next_art.as_ref().is_some_and(|(held, _)| *held == url) {
            return;
        }
        self.next_art = Some((url.clone(), None));
        cx.spawn(async move |this, cx| {
            let wanted = url.clone();
            let bytes = cx
                .background_executor()
                .spawn(async move { catalog.poster(&wanted) })
                .await;
            let Ok(bytes) = bytes else {
                return;
            };
            let image = Arc::new(crate::widgets::picture(bytes));
            this.update(cx, |view, cx| {
                if let Some((held, slot)) = &mut view.next_art
                    && *held == url
                {
                    *slot = Some(image);
                    view.offer_episodes(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Terminó el vídeo. Se pasa solo si se avisó y ya hay con qué; si no, el reproductor enseña
    /// la pantalla del final.
    fn finished(
        &mut self,
        announced: bool,
        played: &Stream,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if announced && self.next_ready(cx) {
            self.go_to(Step::Next, played, window, cx);
        } else {
            self.load_next_art(cx);
        }
    }

    /// Pasa al episodio de al lado: se ve su pantalla de apertura mientras se busca con qué seguir
    /// tras `played`.
    fn go_to(&mut self, step: Step, played: &Stream, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(player) = self.player.clone() else {
            return;
        };
        let (previous, next) = &mut self.around;
        let wanted = match step {
            Step::Previous => previous.take(),
            Step::Next => next.take(),
        };
        let (Some(episode), Some(view)) = (wanted, self.playing.take()) else {
            return;
        };
        let departure: Option<Departure> = (step == Step::Next)
            .then(|| view.update(cx, |view, _| view.depart(window)))
            .flatten();
        let was_fullscreen = view.update(cx, |view, cx| view.stop_for_another(window, cx));
        // Lo que aún llegue de la fuente anterior ya no sirve.
        self.play_id += 1;
        self.watch = Watch::Episode(self.watch.title().clone(), episode.clone());
        self.around = (None, None);
        self.asking_around = None;
        self.stayed = false;
        self.message = None;
        self.reload_resume();
        self.before = ReadSource::new((0, 0), played).fingerprint();
        let wanted = Wanted::After(Box::new(played.clone()));
        let now = cx.background_executor().now();
        // Lo de otro episodio, o lo que ya no vale, se suelta aquí.
        let prepared = (self.upcoming.take())
            .filter(|upcoming| upcoming.ready(&episode, now).is_some())
            .and_then(Upcoming::into_parts);
        self.play_wanted(wanted, prepared, was_fullscreen, &player, window, cx);
        if let (Some(departure), Some(view)) = (departure, &self.playing) {
            view.update(cx, |view, cx| view.arrive(departure, window, cx));
        }
    }

    /// Retoma con la fuente de esa huella sin pasar por la lista (HU-79). `art` es la foto de la
    /// tarjeta.
    pub(crate) fn play_last(
        &mut self,
        source: String,
        art: Option<Arc<Image>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Ok(player) = self.player.clone() else {
            return self.open_from_library(cx);
        };
        self.from_library = true;
        self.art = art;
        input::open_screen(window, cx);
        let was_fullscreen = window.is_fullscreen();
        let wanted = Wanted::Same(source);
        self.play_wanted(wanted, None, was_fullscreen, &player, window, cx);
    }

    /// Busca `wanted` tras la pantalla de apertura, o usa lo ya preparado.
    fn play_wanted(
        &mut self,
        wanted: Wanted,
        prepared: Option<(Found, Option<Ahead>)>,
        was_fullscreen: bool,
        player: &Arc<dyn Player>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (found, ahead) = prepared.map_or((None, None), |(found, ahead)| (Some(found), ahead));
        self.switch = Some(Switch {
            wanted: Some(wanted),
            window: window.window_handle(),
            was_fullscreen,
            unasked: found.is_some(),
            ahead,
        });
        self.open_player(player, window, cx).update(cx, |view, cx| {
            view.return_to_fullscreen(was_fullscreen);
            view.wait_for_source(cx);
        });
        match found {
            Some(found) => self.adopt_sources(found, cx),
            None => self.load_sources(cx),
        }
        self.keep_source(cx);
        cx.emit(PlaybackChanged);
    }

    /// Reproduce la fuente que se busca en cuanto llega (AD-128, AD-129). Si ya no puede llegar, abre
    /// la lista.
    fn keep_source(&mut self, cx: &mut Context<Self>) {
        let Some(switch) = &mut self.switch else {
            return;
        };
        let Some(wanted) = &switch.wanted else {
            return;
        };
        let (found, message) = match &self.streams {
            StreamsState::Loading => return,
            StreamsState::Failed { .. } => (None, None),
            StreamsState::Ready(found) => {
                let (next, missing) = match wanted {
                    Wanted::Same(print) => (
                        found.report.recognized(print).cloned(),
                        "La última fuente que usaste ya no está disponible. Elige otra.",
                    ),
                    Wanted::After(played) => (
                        found.report.continuation(played),
                        "La fuente que veías no tiene este episodio. Elige otra.",
                    ),
                };
                if next.is_none() && !self.unanswered.is_empty() {
                    return;
                }
                let some = found.report.streams().next().is_some();
                (next, some.then(|| missing.to_owned()))
            }
        };
        let torrent = |stream: &Stream| matches!(stream.source, StreamSource::Torrent(_));
        let engine = self.torrents.read(cx).engine();
        let blocked = found.as_ref().is_some_and(torrent) && *engine != Engine::On;
        // Al abrir la aplicación puede estar encendiéndose: `engine_changed` vuelve aquí.
        if blocked && *engine == Engine::Starting {
            return;
        }
        switch.wanted = None;
        let (window, view) = (switch.window, cx.entity());
        cx.defer(move |cx| {
            let go_on = |_, window: &mut Window, cx: &mut gpui::App| {
                view.update(cx, |view, cx| {
                    if view.switch.is_none() || view.playing.is_none() {
                        return;
                    }
                    match found {
                        Some(stream) => {
                            // Activar el motor pide un permiso, que se ve sobre la lista.
                            if blocked {
                                view.choose_for_another(None, window, cx);
                            }
                            view.play(&stream, window, cx);
                        }
                        None => view.choose_for_another(message, window, cx),
                    }
                });
            };
            window.update(cx, go_on).ok();
        });
    }

    /// Cambia la pantalla de apertura por la lista de fuentes, que puede seguir
    /// llegando.
    fn choose_for_another(
        &mut self,
        message: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(switch) = &mut self.switch {
            switch.wanted = None;
            if std::mem::take(&mut switch.unasked) {
                self.ask_unanswered(cx);
            }
        }
        if let Some(view) = self.playing.take() {
            view.update(cx, |view, cx| view.stop_for_another(window, cx));
            input::close_screen(cx);
        }
        input::open_dialog(sources::DIALOG, cx);
        self.sources_open = true;
        self.message = message;
        self.auto_check(cx);
        cx.notify();
    }

    /// La foto que ya tiene la ficha y el nombre, para la pantalla de apertura (HU-63).
    fn cover(&self) -> Cover {
        let title = self.watch.title();
        let (detail, episode) = match &self.watch {
            Watch::Episode(_, episode) => {
                let number = format!("Temporada {} · Episodio {}", episode.season, episode.number);
                (Some(number), true)
            }
            Watch::Movie(_) => {
                let sheet = || self.detail.details().and_then(|d| d.title.year);
                let year = title.year.or_else(sheet);
                (year.map(|year| year.to_string()), false)
            }
        };
        Cover {
            title: title.name.clone().into(),
            detail: detail.map(Into::into),
            art: self.detail.backdrop().or_else(|| self.art.clone()),
            episode,
        }
    }

    /// Reproductor abierto, si hay uno.
    pub(crate) fn playback(&self) -> Option<&Entity<PlayerView>> {
        self.playing.as_ref()
    }

    #[cfg(test)]
    pub(crate) fn set_playback_for_test(&mut self, view: Entity<PlayerView>) {
        self.playing = Some(view);
    }

    fn playback_message(&self, message: Option<String>, cx: &mut Context<Self>) {
        if let Some(view) = &self.playing {
            view.update(cx, |view, cx| view.set_message(message, cx));
        }
    }

    /// Abre el archivo del torrent fuera del hilo de la interfaz (puede tardar hasta conocer
    /// el torrent) y se lo da al reproductor, que lo lee dentro del proceso (AD-34).
    fn open_torrent(
        &self,
        torrents: Torrents,
        file: TorrentFile,
        stream: Stream,
        ahead: Option<Ahead>,
        player: Arc<dyn Player>,
        cx: &mut Context<Self>,
    ) {
        let play_id = self.play_id;
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    // Lo preparado ya tiene reservado el torrent (HU-81).
                    if let Some(ahead) = ahead
                        && let Some(source) = ahead.take().await
                    {
                        return Ok(source);
                    }
                    torrents.open(&file)
                })
                .await;
            let unused = this
                .update(cx, |view, cx| {
                    let Some(playback) = view.playing.as_ref().filter(|_| play_id == view.play_id)
                    else {
                        return result.ok();
                    };
                    let result = match result {
                        Ok(source) => {
                            view.watch_damage(source.damage_probe(), cx);
                            player
                                .load_source(source)
                                .map_err(|error| crate::messages::player(&error).to_owned())
                        }
                        Err(error) => {
                            // El texto del motor puede traer nombres o direcciones: solo la categoría.
                            tracing::warn!(
                                category = category(&error),
                                "no se pudo abrir un torrent"
                            );
                            Err(crate::messages::torrent(&error).into())
                        }
                    };
                    // Cargar un medio vacía la cola de subtítulos.
                    if result.is_ok() {
                        view.fetch_subtitles(&stream, cx);
                    }
                    playback.update(cx, |player, cx| player.source_ready(result, cx));
                    None
                })
                .ok()
                .flatten();
            // Un torrent que ya no se quiere ver se suelta fuera del hilo de la interfaz:
            // al soltarlo, el motor lo quita y borra sus datos.
            if let Some(source) = unused {
                cx.background_executor()
                    .spawn(async move { drop(source) })
                    .await;
            }
        })
        .detach();
    }

    /// Avisa una vez por reproducción si la fuente manda datos dañados (HU-42, AD-75).
    fn watch_damage(&self, damaged: Box<dyn Fn() -> bool + Send + Sync>, cx: &mut Context<Self>) {
        let play_id = self.play_id;
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(DAMAGE_POLL).await;
                let done = this.update(cx, |view, cx| {
                    let Some(playback) = view.playing.as_ref().filter(|_| play_id == view.play_id)
                    else {
                        return true;
                    };
                    let damaged = damaged();
                    if damaged {
                        playback.update(cx, PlayerView::warn_damaged_source);
                    }
                    damaged
                });
                if done.unwrap_or(true) {
                    return;
                }
            }
        })
        .detach();
    }

    /// Descarga los subtítulos que ofrece el addon para este stream y los añade al
    /// reproductor según llegan (AD-28). Después, los de los addons de subtítulos y, si hace
    /// falta, los del respaldo (HU-36, HU-41).
    /// El video no espera por ellos.
    fn fetch_subtitles(&self, stream: &Stream, cx: &mut Context<Self>) {
        let (Ok(service), StreamsState::Ready(report)) = (&self.service, &self.streams) else {
            return;
        };
        let (play_id, connection) = (self.play_id, report.report.connection);
        let downloads: Vec<_> = stream
            .subtitles
            .iter()
            .cloned()
            .map(|subtitle| {
                let service = service.clone();
                cx.spawn(async move |this, cx| {
                    let wanted = subtitle.clone();
                    let result = cx
                        .background_executor()
                        .spawn(async move { service.subtitle(&wanted, connection) })
                        .await;
                    this.update(cx, |view, cx| {
                        view.subtitle_ready(play_id, &subtitle, result, cx);
                    })
                    .ok();
                })
            })
            .collect();
        // Sin preferencia el respaldo solo se usa cuando la fuente no ofrece ninguno (AD-74); con
        // ella, cuando ninguno sirve en su idioma (CA-60.4).
        let fallback = self.subtitles.is_some() || downloads.is_empty();
        let search = self.subtitle_search(service.clone(), stream, connection, fallback);
        cx.spawn(async move |this, cx| {
            for download in downloads {
                download.await;
            }
            search.run(&this, cx).await;
            this.update(cx, |view, cx| {
                if let Some(playback) = view.playing.as_ref().filter(|_| play_id == view.play_id) {
                    playback.update(cx, PlayerView::subtitles_searched);
                }
            })
            .ok();
        })
        .detach();
    }

    /// Pide las intros de lo que se ve (HU-101). El vídeo no espera, y un fallo solo se registra.
    fn find_intros(&self, duration: f64, cx: &mut Context<Self>) {
        let Some(service) = self.service.clone().ok().filter(|_| SkipIntros::on(cx)) else {
            return;
        };
        let (play_id, (title, episode)) = (self.play_id, self.watch.parts());
        let found = cx
            .background_executor()
            .spawn(async move { service.intros(&title, episode.as_ref(), duration) });
        cx.spawn(async move |this, cx| {
            let intros = match found.await {
                Ok(intros) => intros,
                Err(error) => {
                    tracing::warn!(%error, "no se pudo saber dónde está la intro");
                    return;
                }
            };
            this.update(cx, |view, cx| {
                if let Some(playback) = view.playing.as_ref().filter(|_| play_id == view.play_id) {
                    playback.update(cx, |playback, cx| playback.offer_intros(intros, cx));
                }
            })
            .ok();
        })
        .detach();
    }

    fn subtitle_search(
        &self,
        service: ListStreams,
        stream: &Stream,
        connection: Connection,
        fallback: bool,
    ) -> SubtitleSearch {
        let (title, episode) = self.watch.parts();
        SubtitleSearch {
            service,
            player: self.player.clone().ok(),
            title,
            episode,
            release: format!("{} {}", stream.name, stream.description),
            wanted: self.subtitles,
            fallback,
            connection,
            play_id: self.play_id,
        }
    }

    fn subtitle_ready(
        &mut self,
        play_id: u64,
        subtitle: &Subtitle,
        result: Result<String, StreamError>,
        cx: &mut Context<Self>,
    ) {
        if play_id != self.play_id || self.playing.is_none() {
            return;
        }
        let Ok(player) = &self.player else { return };
        match result {
            Ok(text) => player.add_subtitle(ExternalSubtitle {
                text,
                lang: Some(subtitle.lang.clone()).filter(|lang| !lang.is_empty()),
                title: None,
            }),
            Err(error) => {
                tracing::warn!(%error, "no se pudo descargar un subtítulo del addon");
                // El video sigue: basta la notificación breve (AD-77).
                if let Some(view) = &self.playing {
                    view.update(cx, |view, cx| {
                        view.notify(
                            "No se pudo cargar un subtítulo. Elige otro en Audio y subtítulos.",
                            cx,
                        );
                    });
                }
            }
        }
        cx.notify();
    }

    fn leave_player(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.upcoming = None;
        self.stop(window, cx);
        if self.from_library || matches!(self.watch, Watch::Episode(..)) {
            cx.emit(Back);
        } else {
            self.reopen_sources(cx);
        }
    }

    /// Cierra el reproductor y vuelve a «Elegir fuente» del mismo título (CA-64.7), que retoma
    /// donde iba.
    fn choose_another(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.switch.is_some() {
            return self.choose_for_another(None, window, cx);
        }
        let playing = self.playing.clone();
        let point = playing.and_then(|view| view.update(cx, |view, _| view.resume_point()));
        self.stop(window, cx);
        self.resume = point;
        self.reopen_sources(cx);
    }

    fn reopen_sources(&mut self, cx: &mut Context<Self>) {
        input::restore_dialog(sources::DIALOG, sources::TRIGGER, cx);
        self.sources_open = true;
        // Elegir canceló lo que faltaba: al volver a la lista se pide otra vez.
        self.ask_unanswered(cx);
        if self.title_language.is_none() {
            self.ask_title_language(cx);
        }
        self.auto_check(cx);
        cx.notify();
    }

    fn stop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.playing.take() {
            self.switch = None;
            view.update(cx, |view, cx| view.stop(window, cx));
            self.reload_resume();
            input::close_screen(cx);
            cx.emit(PlaybackChanged);
            cx.notify();
        }
    }

    /// Vuelve un paso: cierra las fuentes, detiene el vídeo o sale de la ficha.
    pub(crate) fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.sources_open {
            self.dismiss_sources(cx);
            return;
        }
        self.upcoming = None;
        self.stop(window, cx);
        cx.emit(Back);
    }
}

impl Render for MovieView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (add_button, add_panel) = match &self.watch {
            Watch::Movie(title) => {
                let (button, panel) = self.add_to.render(title, cx, |view| &mut view.add_to);
                (Some(button), panel)
            }
            Watch::Episode(..) => (None, None),
        };
        let key = self.table_key(cx);
        let (languages, tab, profile) = (key.languages, key.tab.clone(), key.profile);
        let searching = !self.unanswered.is_empty();
        let (table, lead) = match &mut self.streams {
            StreamsState::Ready(found) if self.sources_open => (
                found.table(key, &self.checks),
                sources::lead(&found.report, searching),
            ),
            _ => Default::default(),
        };
        let mut new: Vec<_> = (table.counts.iter())
            .map(|&(language, _)| language)
            .filter(|language| !self.tabs.contains(language))
            .collect();
        // La otra variante del español, junto a la del perfil aunque tenga menos fuentes.
        let near = profile.unwrap_or(Language::Spanish);
        new.sort_by_key(|&language| near.distance(&[language]));
        self.tabs.append(&mut new);
        let tabs = if languages {
            sources::tabs(profile, &self.tabs, &tab, &table)
        } else {
            Vec::new()
        };
        let notice = table.none_in(&tab, searching);
        let anchor = match &self.streams {
            StreamsState::Ready(_) if self.sources_open => self.listing.sync(
                table.rows.iter().map(|source| source.id).collect(),
                (table.slots(lead, notice), notice, table.failed()),
                &self.streams_scroll,
                self.choosing,
                window,
                cx,
            ),
            _ => None,
        };
        let engine_on = *self.torrents.read(cx).engine() == Engine::On;
        let mut focused = None;
        for source in &table.rows {
            let id = source.id;
            if input::is_focused(&sources::row_key(id), window, cx) {
                focused = Some(id);
            } else if input::is_focused(&sources::check_key(id), window, cx) {
                focused = Some(id);
                // Si el resultado quitó el botón enfocado, el foco va a su fila.
                if !source.has_button(engine_on) {
                    input::refocus(sources::row_key(id), cx);
                }
            }
        }
        let dialog = self.sources_open.then(|| {
            sources::Panel {
                title: self.watch.heading(),
                subject: self.watch.this(),
                state: &self.streams,
                table,
                tabs,
                tab,
                tabs_scroll: &self.tabs_scroll,
                choosing: self.choosing,
                rem: f32::from(window.rem_size()),
                window_height: f32::from(window.viewport_size().height),
                scroll: &self.streams_scroll,
                searching,
                anchor,
                touched: self.listing.touched(),
                engine: self.torrents.read(cx).engine().clone(),
                focused,
                pointed: self.listing.pointed(),
                waiting: self.waiting.is_some(),
                error: self.message.as_deref(),
            }
            .render(cx)
        });
        let controls = Controls {
            back: input::clickable(
                back_link(),
                // Mientras la ficha llega, el foco espera en «Volver» (CA-54.7).
                if self.detail.waiting() {
                    Spot::new("movie/back").meanwhile()
                } else {
                    Spot::new("movie/back")
                },
                cx,
                |view, _: &ClickEvent, window, cx| view.back(window, cx),
            )
            .into_any_element(),
            play: input::clickable(
                primary_button(
                    "movie-play",
                    if self.resume.is_some() {
                        "Continuar"
                    } else {
                        "Reproducir"
                    },
                ),
                Spot::new(sources::TRIGGER).initial(),
                cx,
                |view, _, _, cx| view.open_sources(cx),
            )
            .into_any_element(),
            add: add_button.map(IntoElement::into_any_element),
            resume: (self.resume).and_then(|at| continue_row::resume(at, self.resume_total)),
            body: None,
            show: Show::All,
        };
        let page = self.detail.render(
            self.watch.title(),
            controls,
            window,
            cx,
            |_, title, _, cx| cx.emit(OpenTitle(title)),
        );
        div()
            .size_full()
            .relative()
            .child(page)
            .children(dialog)
            .children(add_panel)
    }
}

#[cfg(test)]
#[path = "movie_view_tests.rs"]
pub(crate) mod tests;
