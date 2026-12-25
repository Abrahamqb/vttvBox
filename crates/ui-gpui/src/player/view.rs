use super::controls::{self, Command, Slider, Step};
use super::intro::IntroSkip;
use super::loading::{self, Cover, Download, Stall, Status};
use super::monitor::{self, Monitor, Readings};
use super::next::{NextUp, UpNext};
use super::progress::PlaybackProgress;
use super::tracks::{self, Tracks};
use crate::input::{self, Dir, Spot, actions::*};
use crate::screens::sources;
use crate::theme;
use crate::widgets::button::{button, ivory_button};
use application::{
    PlaybackInfo, PlaybackState, Player, PreferredAudio, preferred_audio, preferred_subtitle,
};
use domain::Language;
use futures::{StreamExt, channel::mpsc};
use gpui::{
    Animation, AnimationExt, Bounds, ClickEvent, Context, DispatchPhase, Div, EventEmitter,
    FocusHandle, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, Pixels,
    RenderImage, ScrollEvent, SharedString, Task, Window, WindowBackgroundAppearance,
    accesskit::Role, canvas, deferred, div, img, prelude::*, px,
};
use image::{Frame, RgbaImage};
use smallvec::smallvec;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

const HIDE_AFTER: Duration = Duration::from_secs(4);
const NOTICE_TIME: Duration = Duration::from_secs(6);
const DAMAGED_SOURCE: &str = "A esta fuente le faltan algunas partes. Puede haber saltos.";
/// Hasta cuándo un subtítulo mejor que llega tarde sustituye al activado (CA-60.5).
const UPGRADE_WINDOW: Duration = Duration::from_secs(5);
/// Margen para que el reproductor liste lo último que se le añadió antes de decir que no hay.
const TRACKS_SETTLE: Duration = Duration::from_secs(1);
/// Cuánto se enseña la barra de volumen tras cambiarlo sin el ratón.
const VOLUME_FLASH: Duration = Duration::from_millis(1500);
pub(super) const REFRESH_INFO: Duration = Duration::from_millis(200);
/// Cuánto antes del final se prepara el episodio siguiente (CA-81.1).
const PREPARE_AHEAD_SECS: f64 = 180.;
/// Mantener izquierda o derecha repite la acción cada 120 ms: con saltos de 10 s serían 80 s por
/// segundo. Entre dos saltos de teclado o mando hace falta esta pausa; los botones no la usan.
const SEEK_COOLDOWN: Duration = Duration::from_millis(500);

/// Lo que el reproductor pide a la vista que lo abrió.
pub(crate) enum PlayerAction {
    /// Volver a la ficha.
    Back,
    /// Reproducir otra vez desde el principio.
    Replay,
    /// Volver a «Elegir fuente» porque esta no trae el idioma (CA-64.7).
    ChooseSource,
    /// Ya se sabe cuántos segundos dura el medio (HU-101).
    Measured(f64),
    /// Ya se conocen las pistas de audio del medio (CA-65.6).
    Heard,
    /// Pasar a otro episodio (HU-78).
    Episode(Step),
    /// Terminó el vídeo; `announced` si el aviso del siguiente salió y nadie lo quitó (HU-80).
    Finished {
        /// Ya se había mostrado el aviso del episodio siguiente.
        announced: bool,
    },
    /// La persona quitó el aviso del siguiente.
    Stayed,
    /// En cada lectura del estado: faltan los últimos minutos o está sin datos (HU-81).
    Watching {
        /// Está cerca del final.
        ending: bool,
        /// Se quedó sin datos y está esperando.
        starved: bool,
    },
}

/// Si hay episodio antes y después del que se ve.
#[derive(Clone, Copy, Default, PartialEq)]
pub(crate) struct Episodes {
    /// Hay un episodio anterior.
    pub previous: bool,
    /// Hay un episodio siguiente.
    pub next: bool,
}

impl Episodes {
    pub(super) const fn has(self, step: Step) -> bool {
        match step {
            Step::Previous => self.previous,
            Step::Next => self.next,
        }
    }
}

impl EventEmitter<PlayerAction> for PlayerView {}

struct Drag {
    slider: Slider,
    bounds: Bounds<Pixels>,
    value: f64,
}

impl Drag {
    fn new(slider: Slider, bounds: Bounds<Pixels>, x: Pixels) -> Self {
        let value = f64::from((x - bounds.left()) / bounds.size.width).clamp(0., 1.);
        Self {
            slider,
            bounds,
            value,
        }
    }
}

/// La elección automática de subtítulos del medio en curso (HU-60).
#[derive(Default)]
struct AutoSubtitles {
    /// Desde cuándo se reproduce.
    since: Option<Instant>,
    /// La pista que activó.
    chosen: Option<u32>,
    /// La persona ya eligió, también «Desactivados»: no se toca más (CA-60.6).
    manual: bool,
    /// Cuándo se acabaron las vías para encontrar más.
    searched: Option<Instant>,
    /// Ya se dijo que no hay.
    warned: bool,
}

/// Reproductor a pantalla completa de la ventana, con sus controles.
pub(crate) struct PlayerView {
    title: SharedString,
    pub(super) player: Arc<dyn Player>,
    pub(super) frame: Option<Arc<RenderImage>>,
    /// Último estado que dio el reproductor.
    pub(crate) info: PlaybackInfo,
    progress: Option<PlaybackProgress>,
    waiting_for_source: bool,
    /// Ya llegó el primer fotograma del medio en curso.
    pub(super) started: bool,
    pub(super) cover: Cover,
    download: Download,
    stall: Stall,
    /// La pantalla de apertura se está fundiendo con el vídeo.
    fading: Option<Task<()>>,
    /// «Elegir otra fuente», cuando la apertura tarda.
    retry_focus: FocusHandle,
    /// Ya se le dio el foco a «Elegir otra fuente» de este fallo (CA-44.1).
    failure_offered: bool,
    pub(super) message: Option<String>,
    /// Avisos arriba a la derecha que no piden decidir nada; cada uno se quita solo.
    notices: Vec<(SharedString, Task<()>)>,
    /// Idioma del audio del perfil (HU-64).
    language: Option<Language>,
    /// Idioma de los subtítulos del perfil (HU-60); `None` es ninguno.
    subtitles: Option<Language>,
    auto_subtitles: AutoSubtitles,
    /// El audio de este medio ya se decidió, por el perfil o por la persona.
    audio_settled: bool,
    /// La fuente no trae el idioma del perfil: el panel de pistas ofrece cambiar (CA-64.7).
    pub(super) lacks_language: bool,
    /// Ya se avisó de las pistas de este medio.
    heard: bool,
    pub(super) focus: FocusHandle,
    /// Botón «Pistas»: recibe el foco al cerrar el panel que abrió.
    pub(super) tracks_focus: FocusHandle,
    /// Botón «Monitor de recursos».
    pub(super) monitor_focus: FocusHandle,
    /// Botón de la banda elegido con el mando; `None` es la línea de tiempo (AD-162).
    pub(super) chosen: Option<&'static str>,
    /// Lo que enseña el monitor de recursos (HU-119).
    pub(super) readings: Readings,
    /// El panel de pistas se abrió desde el botón y no con el atajo o el mando.
    pub(super) tracks_from_button: bool,
    was_fullscreen: bool,
    /// `None` si no es un episodio de una serie.
    pub(super) episodes: Option<Episodes>,
    /// El aviso del siguiente episodio (HU-80).
    pub(super) upnext: UpNext,
    /// El botón «Omitir intro» (HU-101).
    pub(super) intro: IntroSkip,
    pub(super) visible: bool,
    last_input: Instant,
    last_seek: Option<Instant>,
    hide: Option<Task<()>>,
    pub(super) tracks: Tracks,
    drag: Option<Drag>,
    volume_target: Option<f64>,
    muted_target: Option<bool>,
    /// El puntero está sobre el control de volumen: se ve su barra.
    volume_hover: bool,
    /// El puntero está sobre el altavoz: se ve su nombre.
    pub(super) mute_hint: bool,
    volume_flash: Option<Task<()>>,
    _frames: Task<()>,
    _status: Task<()>,
    /// Solo si el monitor está encendido en Configuración: si no, no se mide nada.
    _monitor: Option<Task<()>>,
}

impl PlayerView {
    /// Abre el reproductor sobre `player`, que ya puede estar cargando un medio.
    pub(crate) fn new(
        title: String,
        player: Arc<dyn Player>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let (tx, mut frames) = mpsc::unbounded();
        player.on_frame(Box::new(move || {
            tx.unbounded_send(()).ok();
        }));
        let frame_task = cx.spawn_in(window, async move |this, cx| {
            while frames.next().await.is_some() {
                // Si se acumulan avisos solo hace falta el último fotograma (AD-11).
                while frames.try_recv().is_ok() {}
                if this.update_in(cx, Self::show_frame).is_err() {
                    break;
                }
            }
        });
        let status_task = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(REFRESH_INFO).await;
                if this.update(cx, Self::refresh_info).is_err() {
                    break;
                }
            }
        });
        player.watch_stats(Monitor::offered(cx));
        let title = SharedString::from(title);
        let mut view = Self {
            cover: Cover {
                title: title.clone(),
                detail: None,
                art: None,
                episode: false,
            },
            title,
            info: player.info(),
            progress: None,
            waiting_for_source: false,
            started: false,
            download: Download::new(cx.background_executor().now()),
            stall: Stall::default(),
            fading: None,
            retry_focus: cx.focus_handle(),
            failure_offered: false,
            player,
            frame: None,
            message: None,
            notices: Vec::new(),
            language: None,
            subtitles: None,
            auto_subtitles: AutoSubtitles::default(),
            audio_settled: false,
            lacks_language: false,
            heard: false,
            focus,
            tracks_focus: cx.focus_handle(),
            monitor_focus: cx.focus_handle(),
            chosen: None,
            readings: Readings::default(),
            tracks_from_button: false,
            was_fullscreen: window.is_fullscreen(),
            episodes: None,
            upnext: UpNext::default(),
            intro: IntroSkip::default(),
            visible: true,
            last_input: cx.background_executor().now(),
            last_seek: None,
            hide: None,
            tracks: Tracks::default(),
            drag: None,
            volume_target: None,
            muted_target: None,
            volume_hover: false,
            mute_hint: false,
            volume_flash: None,
            _frames: frame_task,
            _status: status_task,
            _monitor: Monitor::offered(cx).then(|| monitor::watch(cx)),
        };
        view.activity(cx);
        view
    }

    fn show_frame(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.player.shows_itself() {
            self.see_through(window);
        } else {
            let Some(frame) = self.player.take_frame() else {
                return;
            };
            // GPUI espera el mismo orden BGRA que entrega el puerto.
            let Some(pixels) = RgbaImage::from_raw(frame.width, frame.height, frame.bgra) else {
                return;
            };
            self.drop_frame(window);
            self.frame = Some(Arc::new(RenderImage::new(smallvec![Frame::new(pixels)])));
        }
        // mpv puede dibujar en negro antes de abrir el medio: ese no es su primer fotograma.
        let opened = !self.waiting_for_source
            && matches!(
                self.player.info().state,
                PlaybackState::Playing | PlaybackState::Paused
            );
        if !self.started && opened {
            let covered = self.loading();
            self.started = true;
            if covered {
                // Si la foto aún crece, se funde al acabar: no se corta a medias (CA-80.5).
                if !self.arriving() {
                    self.upnext.bare_fade = false;
                    self.fade(cx);
                }
                self.activity(cx);
            }
        }
        cx.notify();
    }

    pub(super) fn fade(&mut self, cx: &mut Context<Self>) {
        self.fading = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(loading::FADE).await;
            this.update(cx, |view, cx| {
                view.fading = None;
                cx.notify();
            })
            .ok();
        }));
    }

    /// Deja ver lo que el reproductor pone debajo de la ventana. Solo mientras hay vídeo: en una
    /// ventana transparente GPUI suaviza peor el texto (AD-158).
    pub(super) fn see_through(&self, window: &Window) {
        if self.player.shows_itself() {
            window.set_background_appearance(WindowBackgroundAppearance::Transparent);
        }
    }

    fn drop_frame(&mut self, window: &mut Window) {
        if let Some(old) = self.frame.take() {
            // El atlas de GPUI conserva la textura si no la damos de baja.
            window.drop_image(old).ok();
        }
    }

    /// Lo que se dice bajo el título: un mensaje o un error. Las esperas tienen su pantalla.
    pub(crate) fn status(&self) -> Option<String> {
        match (&self.message, &self.info.state) {
            (Some(message), _) => Some(message.clone()),
            (None, PlaybackState::Failed(_)) => Some(crate::messages::PLAY.into()),
            (None, _) => None,
        }
    }

    /// Se ve la pantalla de apertura: aún no hay fotograma ni nada que lo impida (CA-63.5).
    pub(super) fn loading(&self) -> bool {
        !self.started
            && self.message.is_none()
            && !matches!(
                self.info.state,
                PlaybackState::Ended | PlaybackState::Failed(_)
            )
    }

    pub(super) fn loading_status(&self, now: Instant) -> Status {
        let prepared = matches!(
            self.info.state,
            PlaybackState::Playing | PlaybackState::Paused
        ) && self.info.buffering.is_none();
        self.download.status(now, prepared, self.cover.episode)
    }

    /// La foto y el nombre de la pantalla de apertura.
    pub(crate) fn describe(&mut self, cover: Cover) {
        self.cover = cover;
    }

    /// Cuenta lo que va llegando de la fuente que se abre.
    pub(crate) fn count_received(&mut self, received: Box<dyn Fn() -> Option<u64>>) {
        self.download.count(received);
    }

    fn refresh_info(&mut self, cx: &mut Context<Self>) {
        // La pantalla de apertura cambia aunque el reproductor no diga nada nuevo.
        if self.loading() {
            self.download.tick(cx.background_executor().now());
            cx.notify();
        }
        if self.waiting_for_source {
            return;
        }
        let mut info = self.player.info();
        if info.state == PlaybackState::Ended {
            // El backend libera el medio; la barra conserva la duración del que terminó.
            info.duration_secs = info.duration_secs.or(self.info.duration_secs);
            info.position_secs = info
                .duration_secs
                .or(info.position_secs)
                .or(self.info.position_secs);
        }
        if let Some(progress) = &mut self.progress {
            progress.update(&*self.player, &info, cx.background_executor().now());
        }
        // Terminar, fallar o quedarse sin datos devuelve la banda: nada de eso puede quedar oculto.
        let ends = |state: &PlaybackState| {
            matches!(state, PlaybackState::Ended | PlaybackState::Failed(_))
        };
        if (ends(&info.state)
            && std::mem::discriminant(&info.state) != std::mem::discriminant(&self.info.state))
            || (info.buffering.is_some() && self.info.buffering.is_none())
        {
            self.activity(cx);
        }
        // Después de guardar el avance: al pasar, este episodio ya consta como visto.
        let finished = info.state == PlaybackState::Ended && self.info.state != info.state;
        if self.info != info {
            let offered = self.intro_now().is_some();
            self.info = info;
            // Sin controles, el botón de la intro también se va llenando.
            if self.visible || offered || self.intro_now().is_some() {
                cx.notify();
            }
        }
        self.settle_audio(cx);
        self.settle_subtitles(cx);
        self.read_notice(cx);
        if finished {
            let announced = self.announced();
            cx.emit(PlayerAction::Finished { announced });
        }
        let playing = matches!(
            self.info.state,
            PlaybackState::Playing | PlaybackState::Paused
        );
        let waiting = self.started && playing && self.info.buffering.is_some();
        if self.stall.tick(cx.background_executor().now(), waiting) {
            cx.notify();
        }
        let ending = (self.info.duration_secs.zip(self.info.position_secs))
            .is_some_and(|(of, at)| of > 0. && of - at <= PREPARE_AHEAD_SECS);
        let ending = ending && self.info.buffering.is_none();
        // Un salto también dice que espera datos durante un instante: eso no es quedarse sin ellos.
        let starved = self.stall.shown;
        if playing && (ending || starved) {
            cx.emit(PlayerAction::Watching { ending, starved });
        }
        if !self.intro.asked
            && playing
            && let Some(duration) = self.duration()
        {
            self.intro.asked = true;
            cx.emit(PlayerAction::Measured(duration));
        }
        if !self.heard && playing && !self.info.audio_tracks.is_empty() {
            self.heard = true;
            cx.emit(PlayerAction::Heard);
        }
    }

    /// Idioma de audio que se elige solo.
    pub(crate) fn prefer_language(&mut self, language: Option<Language>) {
        self.language = language;
    }

    /// Idioma de subtítulos que se activa solo.
    pub(crate) fn prefer_subtitles(&mut self, language: Option<Language>) {
        self.subtitles = language;
    }

    /// Ya no van a llegar más subtítulos de este medio (CA-60.4).
    pub(crate) fn subtitles_searched(&mut self, cx: &mut Context<Self>) {
        self.auto_subtitles.searched = Some(cx.background_executor().now());
    }

    /// Activa el subtítulo del perfil en cuanto hay uno (CA-60.5). Uno mejor que llega tarde solo
    /// lo sustituye al principio y si aún no se vio texto; lo que elija la persona manda.
    fn settle_subtitles(&mut self, cx: &mut Context<Self>) {
        let playing = matches!(
            self.info.state,
            PlaybackState::Playing | PlaybackState::Paused
        );
        let Some(language) = self.subtitles.filter(|_| playing) else {
            return;
        };
        let now = cx.background_executor().now();
        let auto = &mut self.auto_subtitles;
        if self.info.position_secs.is_some() && self.info.buffering.is_none() {
            auto.since.get_or_insert(now);
        }
        if auto.manual {
            return;
        }
        let past = |at: Option<Instant>, wait| at.is_some_and(|at| now - at >= wait);
        match preferred_subtitle(&self.info.subtitle_tracks, language) {
            Some(id) => {
                let early = !self.info.subtitle_shown && !past(auto.since, UPGRADE_WINDOW);
                if auto.chosen != Some(id) && (auto.chosen.is_none() || early) {
                    auto.chosen = Some(id);
                    // Sin `pick_subtitle`, que es la elección de la persona.
                    self.player.select_subtitle(Some(id));
                    tracks::mark_selected(&mut self.info.subtitle_tracks, Some(id));
                    cx.notify();
                }
            }
            None => {
                if auto.chosen.is_none()
                    && !auto.warned
                    && past(auto.searched, TRACKS_SETTLE)
                    && past(auto.since, TRACKS_SETTLE)
                {
                    auto.warned = true;
                    self.notify(
                        format!(
                            "No hay subtítulos en {} para esta fuente.",
                            sources::spoken(language)
                        ),
                        cx,
                    );
                }
            }
        }
    }

    /// Una sola vez por medio, cuando ya se ven sus pistas, dice si no trae el audio del perfil
    /// (CA-64.7). La pista la elige el reproductor al abrirlo (CA-66.9).
    fn settle_audio(&mut self, cx: &mut Context<Self>) {
        let playing = matches!(
            self.info.state,
            PlaybackState::Playing | PlaybackState::Paused
        );
        let Some(language) = self.language.filter(|_| !self.audio_settled && playing) else {
            return;
        };
        if self.info.audio_tracks.is_empty() {
            return;
        }
        self.audio_settled = true;
        if preferred_audio(&self.info.audio_tracks, language) == PreferredAudio::Unavailable {
            self.lacks_language = true;
            self.notify(
                format!(
                    "Esta fuente no trae audio en {}. Puedes elegir otra en Audio y subtítulos.",
                    sources::spoken(language)
                ),
                cx,
            );
        }
    }

    /// Vuelve a empezar con el medio que se acaba de cargar.
    pub(crate) fn restart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.drop_frame(window);
        self.waiting_for_source = false;
        self.info = self.player.info();
        if let Some(progress) = &mut self.progress {
            progress.restart(cx.background_executor().now());
        }
        self.message = None;
        self.notices.clear();
        self.audio_settled = false;
        self.auto_subtitles = AutoSubtitles::default();
        self.lacks_language = false;
        self.heard = false;
        self.intro = IntroSkip::default();
        self.readings = Readings::default();
        self.started = false;
        self.download = Download::new(cx.background_executor().now());
        self.stall = Stall::default();
        self.fading = None;
        if self.upnext.restart() {
            // Los botones del final se van: el foco vuelve al reproductor.
            window.focus(&self.focus, cx);
        }
        self.tracks.reset();
        self.drag = None;
        self.activity(cx);
        cx.notify();
    }

    /// Muestra la carga mientras se abre un torrent, antes de que el reproductor tenga el medio.
    pub(crate) fn wait_for_source(&mut self, cx: &mut Context<Self>) {
        self.waiting_for_source = true;
        self.download = Download::new(cx.background_executor().now());
        self.info.state = PlaybackState::Loading;
        self.info.position_secs = None;
        self.info.duration_secs = None;
        self.set_message(None, cx);
    }

    /// Termina esa espera: el medio se abrió o falló, con el texto que se muestra.
    pub(crate) fn source_ready(&mut self, result: Result<(), String>, cx: &mut Context<Self>) {
        match result {
            Ok(()) => {
                self.waiting_for_source = false;
                self.refresh_info(cx);
                self.set_message(None, cx);
            }
            Err(message) => {
                self.info.state = PlaybackState::Failed(String::new());
                self.set_message(Some(message), cx);
            }
        }
    }

    /// Guarda el progreso, detiene el vídeo y devuelve la ventana a como estaba.
    pub(crate) fn stop(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_progress();
        self.progress = None;
        self.player.stop();
        window.set_background_appearance(WindowBackgroundAppearance::Opaque);
        self.drop_frame(window);
        self.drop_arrival(window);
        self.close_tracks(window, cx);
        if window.is_fullscreen() != self.was_fullscreen {
            window.toggle_fullscreen();
        }
    }

    /// Indica qué episodios hay a los lados y qué se sabe del siguiente.
    pub(crate) fn offer_episodes(
        &mut self,
        episodes: Episodes,
        next: Option<NextUp>,
        cx: &mut Context<Self>,
    ) {
        if self.episodes != Some(episodes) || self.upnext.episode != next {
            self.episodes = Some(episodes);
            self.upnext.episode = next;
            cx.notify();
        }
    }

    /// Se detiene para ver otro episodio: la ventana se queda como está. Devuelve si estaba a
    /// pantalla completa antes de reproducir, para `return_to_fullscreen` del siguiente.
    pub(crate) fn stop_for_another(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let before = std::mem::replace(&mut self.was_fullscreen, window.is_fullscreen());
        self.stop(window, cx);
        before
    }

    /// Al cerrar, la pantalla completa queda como estaba antes de abrir el primer episodio.
    pub(crate) fn return_to_fullscreen(&mut self, before: bool) {
        self.was_fullscreen = before;
    }

    /// Guarda el progreso con `progress`, también al cerrar la aplicación.
    pub(crate) fn track_progress(&mut self, progress: PlaybackProgress, cx: &mut Context<Self>) {
        self.progress = Some(progress);
        cx.on_release(|view, _| view.finish_progress()).detach();
        cx.on_app_quit(|view, _| {
            view.finish_progress();
            std::future::ready(())
        })
        .detach();
    }

    /// Se detiene para cambiar de fuente: guarda el avance y dice dónde retomarlo.
    pub(crate) fn resume_point(&mut self) -> Option<f64> {
        self.finish_progress();
        self.progress.as_ref().and_then(PlaybackProgress::position)
    }

    pub(super) fn choose_source(&mut self, cx: &mut Context<Self>) {
        cx.emit(PlayerAction::ChooseSource);
    }

    fn failed(&self) -> bool {
        matches!(self.info.state, PlaybackState::Failed(_))
    }

    /// Si la fuente falló, qué se puede hacer: elegir otra del mismo título (CA-44.1).
    fn failure_action(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<Div> {
        const KEY: &str = "player/failed/other";
        if !self.failed() {
            return None;
        }
        if !std::mem::replace(&mut self.failure_offered, true) {
            // El panel de pistas de una fuente caída no sirve, y se quedaría con las teclas.
            self.tracks_from_button = false;
            self.close_tracks(window, cx);
            input::refocus(KEY, cx);
        }
        let name = "Elegir otra fuente";
        let other = input::clickable(
            ivory_button("player-failed-choose", name)
                .role(Role::Button)
                .aria_label(name)
                .debug_selector(|| "player-failed-choose".into()),
            Spot::new(KEY).initial(),
            cx,
            |view, _, _, cx| view.choose_source(cx),
        );
        // Sin `occlude`: solo el botón recibe el puntero.
        let centred = div().absolute().inset_0().flex().items_center();
        Some(centred.justify_center().child(other))
    }

    /// Guarda la última posición.
    pub(crate) fn finish_progress(&mut self) {
        if let Some(progress) = &mut self.progress {
            let info = (!self.waiting_for_source).then(|| self.player.info());
            progress.finish(info.as_ref());
        }
    }

    /// Muestra un aviso sobre el vídeo, o lo quita con `None`.
    pub(crate) fn set_message(&mut self, message: Option<String>, cx: &mut Context<Self>) {
        self.message = message;
        self.activity(cx);
        cx.notify();
    }

    /// Aviso arriba a la derecha, que se quita solo (AD-77). No mueve el foco ni pide nada.
    pub(crate) fn notify(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        let text = text.into();
        let shown_text = text.clone();
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(NOTICE_TIME).await;
            this.update(cx, |view, cx| {
                view.notices.retain(|(shown, _)| *shown != shown_text);
                cx.notify();
            })
            .ok();
        });
        self.notices.retain(|(shown, _)| *shown != text);
        self.notices.push((text, task));
        cx.notify();
    }

    /// La fuente envió datos dañados (HU-42).
    pub(crate) fn warn_damaged_source(&mut self, cx: &mut Context<Self>) {
        self.notify(DAMAGED_SOURCE, cx);
    }

    fn activity(&mut self, cx: &mut Context<Self>) {
        self.last_input = cx.background_executor().now();
        if !self.visible {
            self.visible = true;
            self.guard_notice(cx);
            cx.notify();
        }
        if self.hide.is_none() {
            self.hide = Some(cx.spawn(async move |this, cx| {
                let mut wait = HIDE_AFTER;
                loop {
                    cx.background_executor().timer(wait).await;
                    match this.update(cx, Self::hide_if_idle) {
                        Ok(Some(remaining)) => wait = remaining,
                        _ => break,
                    }
                }
            }));
        }
    }

    fn hide_if_idle(&mut self, cx: &mut Context<Self>) -> Option<Duration> {
        // Una espera o un error siguen visibles: solo se oculta mientras se reproduce, en pausa o
        // al terminar.
        let settled = match self.info.state {
            PlaybackState::Playing | PlaybackState::Paused => self.info.buffering.is_none(),
            PlaybackState::Ended => true,
            _ => false,
        };
        if self.tracks.open || self.drag.is_some() || !settled {
            return Some(HIDE_AFTER);
        }
        let remaining = (self.last_input + HIDE_AFTER)
            .saturating_duration_since(cx.background_executor().now());
        if !remaining.is_zero() {
            return Some(remaining);
        }
        self.visible = false;
        self.hide = None;
        // La banda deja de pintarse y el aviso de que el puntero salió no llegaría.
        self.volume_hover = false;
        self.mute_hint = false;
        cx.notify();
        None
    }

    pub(super) fn perform(
        &mut self,
        command: Command,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.activity(cx);
        // Mientras se elige una pista, las flechas y el botón principal recorren el diálogo.
        if self.tracks.open {
            match command {
                Command::Back | Command::Tracks => self.close_tracks(window, cx),
                _ => cx.propagate(),
            }
            return;
        }
        match command {
            Command::Back => cx.emit(PlayerAction::Back),
            Command::Pause => self.toggle_pause(cx),
            Command::Seek(offset) => {
                if self.can_seek() {
                    self.player.seek_by(offset);
                }
            }
            Command::Volume(offset) => {
                // Subir pide oírlo; bajar en silencio no lo rompe.
                if offset > 0. {
                    self.unmute();
                }
                self.set_volume(self.volume() + offset);
                self.flash_volume(cx);
            }
            Command::Mute => self.set_mute(!self.muted()),
            Command::Fullscreen => window.toggle_fullscreen(),
            Command::Tracks if self.has_tracks() && !self.loading() && !self.ending() => {
                self.tracks_from_button = self.tracks_focus.is_focused(window);
                self.tracks.open = true;
                input::open_dialog(controls::TRACKS_DIALOG, cx);
            }
            Command::Tracks => {}
            Command::Monitor => Monitor::toggle(cx),
            Command::SkipIntro => {
                if let Some(intro) = self.intro_now() {
                    self.player.seek_to(intro.end_secs);
                }
            }
            Command::Episode(step) => {
                if self.episodes.is_some_and(|episodes| episodes.has(step)) {
                    cx.emit(PlayerAction::Episode(step));
                }
            }
        }
        cx.notify();
    }

    fn key_seek(&mut self, offset: f64, window: &mut Window, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        // Con el diálogo de pistas abierto las flechas lo recorren: no cuentan como salto.
        if !self.tracks.open {
            if self
                .last_seek
                .is_some_and(|last| now.duration_since(last) < SEEK_COOLDOWN)
            {
                self.activity(cx);
                return;
            }
            self.last_seek = Some(now);
        }
        self.perform(Command::Seek(offset), window, cx);
    }

    /// Mueve lo elegido con el mando; `false` si la dirección no es suya: en la línea de tiempo,
    /// los lados saltan (CA-121.4).
    fn pad_move(&mut self, dir: Dir, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if input::help_state(cx).0.is_none() || self.tracks.open {
            return false;
        }
        // Mientras abre no hay botones que elegir, y arriba y abajo no son el volumen.
        if self.loading() {
            return matches!(dir, Dir::Up | Dir::Down);
        }
        let stops = controls::stops(self, window, cx);
        let at = self
            .chosen
            .and_then(|id| stops.iter().position(|stop| stop.id == id));
        let next = match (at, dir) {
            (None, Dir::Left | Dir::Right) => return false,
            (None, Dir::Up) => None,
            (None, Dir::Down) => stops
                .iter()
                .position(|stop| stop.id == controls::PAUSE)
                .or(Some(0)),
            (Some(at), Dir::Up | Dir::Down) if stops[at].id == controls::MUTE => {
                let step = if dir == Dir::Up { 5. } else { -5. };
                self.perform(Command::Volume(step), window, cx);
                return true;
            }
            (Some(_), Dir::Up) => None,
            (Some(at), Dir::Down) => Some(at),
            (Some(at), Dir::Left) => Some(at.saturating_sub(1)),
            (Some(at), Dir::Right) => Some((at + 1).min(stops.len() - 1)),
        };
        // El foco que dejó un clic en un botón no compite con lo elegido.
        window.focus(&self.focus, cx);
        self.chosen = next.and_then(|at| stops.get(at)).map(|stop| stop.id);
        self.activity(cx);
        cx.notify();
        true
    }

    /// Lo que pulsa el botón principal del mando si hay un botón elegido.
    fn chosen_command(&self, window: &Window, cx: &gpui::App) -> Option<Command> {
        let id = self.chosen?;
        let stops = controls::stops(self, window, cx);
        stops
            .iter()
            .find(|stop| stop.id == id)
            .map(|stop| stop.command)
    }

    fn toggle_pause(&mut self, cx: &mut Context<Self>) {
        match self.info.state {
            PlaybackState::Ended => cx.emit(PlayerAction::Replay),
            PlaybackState::Playing | PlaybackState::Paused => {
                let paused = self.info.state == PlaybackState::Playing;
                self.player.set_paused(paused);
                self.info.state = if paused {
                    PlaybackState::Paused
                } else {
                    PlaybackState::Playing
                };
            }
            _ => {}
        }
    }

    pub(super) fn close_tracks(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tracks.open {
            self.tracks.open = false;
            input::close_dialog(controls::TRACKS_DIALOG, cx);
            // Vuelve a quien lo abrió: el botón si fue él, el reproductor si fue el atajo o el mando.
            window.focus(
                if self.tracks_from_button {
                    &self.tracks_focus
                } else {
                    &self.focus
                },
                cx,
            );
            cx.notify();
        }
    }

    pub(super) fn pick_audio(&mut self, id: u32, cx: &mut Context<Self>) {
        self.audio_settled = true;
        self.player.select_audio(id);
        tracks::mark_selected(&mut self.info.audio_tracks, Some(id));
        cx.notify();
    }

    pub(super) fn pick_subtitle(&mut self, id: Option<u32>, cx: &mut Context<Self>) {
        self.auto_subtitles.manual = true;
        self.player.select_subtitle(id);
        tracks::mark_selected(&mut self.info.subtitle_tracks, id);
        cx.notify();
    }

    pub(super) fn has_tracks(&self) -> bool {
        // Una sola pista de audio y sin subtítulos también abre el panel: dice que no hay más.
        !self.info.audio_tracks.is_empty() || !self.info.subtitle_tracks.is_empty()
    }

    pub(super) fn duration(&self) -> Option<f64> {
        self.info
            .duration_secs
            .filter(|secs| secs.is_finite() && *secs > 0.)
    }

    pub(super) fn can_seek(&self) -> bool {
        matches!(
            self.info.state,
            PlaybackState::Playing | PlaybackState::Paused
        )
    }

    pub(super) fn volume(&self) -> f64 {
        self.volume_target
            .or(self.info.volume_percent)
            .unwrap_or(100.)
    }

    pub(super) fn muted(&self) -> bool {
        self.muted_target.unwrap_or(self.info.muted)
    }

    fn set_mute(&mut self, muted: bool) {
        self.player.set_muted(muted);
        self.muted_target = Some(muted);
    }

    fn unmute(&mut self) {
        if self.muted() {
            self.set_mute(false);
        }
    }

    fn flash_volume(&mut self, cx: &mut Context<Self>) {
        self.volume_flash = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(VOLUME_FLASH).await;
            this.update(cx, |view, cx| {
                view.volume_flash = None;
                cx.notify();
            })
            .ok();
        }));
    }

    pub(super) fn point_volume(&mut self, over: bool, cx: &mut Context<Self>) {
        self.volume_hover = over;
        cx.notify();
    }

    pub(super) fn volume_shown(&self) -> bool {
        self.volume_hover
            || self.volume_flash.is_some()
            || self.preview(Slider::Volume).is_some()
            || self.chosen == Some(controls::MUTE)
    }

    fn set_volume(&mut self, percent: f64) {
        let target = percent.clamp(0., 100.);
        self.player.set_volume(target);
        self.volume_target = Some(target);
    }

    pub(super) fn start_drag(
        &mut self,
        slider: Slider,
        bounds: Bounds<Pixels>,
        x: Pixels,
        cx: &mut Context<Self>,
    ) {
        if bounds.size.width > gpui::px(0.) {
            self.drag = Some(Drag::new(slider, bounds, x));
            cx.notify();
        }
    }

    pub(super) fn preview(&self, slider: Slider) -> Option<f64> {
        self.drag
            .as_ref()
            .filter(|drag| drag.slider == slider)
            .map(|drag| drag.value)
    }

    /// Clic en el tercio central: pausa. Doble clic a un lado: salta 10 s, y cada clic seguido
    /// salta otra vez. Uno solo a un lado no hace nada, así la pausa no espera un segundo clic.
    fn video_click(&mut self, event: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let third = window.viewport_size().width / 3.;
        let x = event.position().x;
        let command = if x < third {
            Command::Seek(-10.)
        } else if x > third * 2. {
            Command::Seek(10.)
        } else {
            return self.perform(Command::Pause, window, cx);
        };
        if event.click_count() > 1 {
            self.perform(command, window, cx);
        }
    }

    fn pointer_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.activity(cx);
        if let Some(drag) = &self.drag {
            // Si el botón se soltó fuera de la ventana, el próximo movimiento descarta el gesto.
            self.drag = (event.pressed_button == Some(MouseButton::Left))
                .then(|| Drag::new(drag.slider, drag.bounds, event.position.x));
            cx.notify();
        }
    }

    fn pointer_up(&mut self, event: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.activity(cx);
        if event.button != MouseButton::Left {
            return;
        }
        if let Some(drag) = self.drag.take() {
            let drag = Drag::new(drag.slider, drag.bounds, event.position.x);
            match drag.slider {
                Slider::Progress => {
                    if let Some(duration) = self.duration().filter(|_| self.can_seek()) {
                        self.player.seek_to(duration * drag.value);
                    }
                }
                Slider::Volume => {
                    self.unmute();
                    self.set_volume(100. * drag.value);
                }
            }
            cx.notify();
        }
    }
}

impl Render for PlayerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pointer_move = cx.listener(Self::pointer_move);
        let pointer_up = cx.listener(|this, event: &MouseUpEvent, window, cx| {
            this.pointer_up(event, window, cx);
            this.release_notice(event, window, cx);
        });
        let pointer_down = cx.listener(|this, event: &MouseDownEvent, window, cx| {
            this.activity(cx);
            this.press_notice(event, window, cx);
        });
        let wheel = cx.listener(|this, _: &ScrollEvent, _, cx| this.activity(cx));
        let pointer = canvas(
            |_, _, _| (),
            move |_, (), window, _| {
                // La banda y el diálogo ocluyen el vídeo; aun allí la entrada cuenta como actividad.
                window.on_mouse_event(move |event, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        pointer_move(event, window, cx);
                    }
                });
                window.on_mouse_event(move |event, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        pointer_up(event, window, cx);
                    }
                });
                window.on_mouse_event(move |event, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        pointer_down(event, window, cx);
                    }
                });
                window.on_mouse_event(move |event, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        wheel(event, window, cx);
                    }
                });
            },
        )
        .absolute()
        .size_0();

        // Lo elegido con el mando se quita al ocultarse la banda, al usar otra cosa y cuando la
        // pantalla ofrece sus propios botones.
        if !self.visible
            || input::ring_now(cx) != input::Ring::Thick
            || self.loading()
            || self.ending()
            || self.failed()
        {
            self.chosen = None;
        }
        // Si la banda se oculta con el botón enfocado, el foco vuelve al reproductor.
        if !self.visible
            && (self.tracks_focus.is_focused(window) || self.monitor_focus.is_focused(window))
        {
            window.focus(&self.focus, cx);
        }
        let area = window
            .viewport_size()
            .to_device_pixels(window.scale_factor());
        self.player
            .resize(area.width.0 as u32, area.height.0 as u32);
        // Sin imagen debajo, el fondo es sólido: nunca se ve el escritorio.
        let through = self.player.shows_itself() && (self.started || self.arriving());
        let mut player = div()
            .size_full()
            .relative()
            .when(!through, |player| player.bg(theme::video_bg()))
            .text_color(theme::text())
            .track_focus(&self.focus)
            .key_context(controls::CONTEXT)
            .on_key_down(cx.listener(|this, _: &gpui::KeyDownEvent, _, cx| this.activity(cx)))
            .on_action(cx.listener(|this, _: &Activate, w, cx| {
                // Con el botón «Pistas» enfocado, Enter lo pulsa en lugar de pausar. El botón
                // principal del mando pausa siempre.
                let from_pad = input::help_state(cx).0.is_some();
                // En la pantalla del final y en la de fallo pulsa el botón enfocado.
                if this.ending() || this.failed() {
                    return cx.propagate();
                }
                // Con el aviso de tardanza, el botón principal y Enter lo pulsan.
                let late =
                    this.loading() && this.loading_status(cx.background_executor().now()).late;
                if late && (from_pad || this.retry_focus.is_focused(w)) {
                    return this.choose_source(cx);
                }
                let chosen = this.chosen_command(w, cx).filter(|_| from_pad);
                let command = if let Some(command) = chosen.filter(|_| !this.tracks.open) {
                    command
                } else if this.tracks_focus.is_focused(w) && !from_pad {
                    Command::Tracks
                } else if this.monitor_focus.is_focused(w) && !from_pad {
                    Command::Monitor
                } else if this.noticing() {
                    Command::Episode(Step::Next)
                } else if this.intro_now().is_some() {
                    Command::SkipIntro
                } else {
                    Command::Pause
                };
                this.perform(command, w, cx)
            }))
            .on_action(cx.listener(|this, _: &controls::TogglePause, w, cx| {
                if this.ending() || this.failed() {
                    return cx.propagate();
                }
                this.perform(Command::Pause, w, cx)
            }))
            // En la pantalla del final y en la de fallo las flechas recorren los botones.
            .on_action(cx.listener(|this, _: &MoveLeft, w, cx| {
                if this.ending() || this.failed() {
                    return cx.propagate();
                }
                if !this.pad_move(Dir::Left, w, cx) {
                    this.key_seek(-10., w, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &MoveRight, w, cx| {
                if this.ending() || this.failed() {
                    return cx.propagate();
                }
                if !this.pad_move(Dir::Right, w, cx) {
                    this.key_seek(10., w, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &MoveUp, w, cx| {
                if this.ending() || this.failed() {
                    return cx.propagate();
                }
                if !this.pad_move(Dir::Up, w, cx) {
                    this.perform(Command::Volume(5.), w, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &MoveDown, w, cx| {
                if this.ending() || this.failed() {
                    return cx.propagate();
                }
                if !this.pad_move(Dir::Down, w, cx) {
                    this.perform(Command::Volume(-5.), w, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &GoBack, w, cx| {
                // Con el aviso a la vista lo quita, sin salir.
                if this.noticing() {
                    return this.stay(cx);
                }
                if this.intro_now().is_some() {
                    return this.keep_intro(cx);
                }
                this.perform(Command::Back, w, cx)
            }))
            .on_action(cx.listener(|this, _: &controls::Fullscreen, w, cx| {
                this.perform(Command::Fullscreen, w, cx)
            }))
            .on_action(
                cx.listener(|this, _: &controls::Mute, w, cx| this.perform(Command::Mute, w, cx)),
            )
            .on_action(cx.listener(|this, _: &controls::PreviousEpisode, w, cx| {
                this.perform(Command::Episode(Step::Previous), w, cx)
            }))
            .on_action(cx.listener(|this, _: &controls::NextEpisode, w, cx| {
                this.perform(Command::Episode(Step::Next), w, cx)
            }))
            .on_action(cx.listener(|this, _: &controls::ToggleMonitor, w, cx| {
                this.perform(Command::Monitor, w, cx)
            }))
            .on_action(cx.listener(|this, _: &controls::ChooseTracks, w, cx| {
                this.perform(Command::Tracks, w, cx)
            }))
            .children(self.frame.as_ref().map(|frame| {
                img(frame.clone())
                    .debug_selector(|| "player-frame".into())
                    // Con solo `size_full`, GPUI le da el alto de su proporción y se sale.
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(ObjectFit::Contain)
            }))
            .child(
                div()
                    .id("player-video")
                    .absolute()
                    .inset_0()
                    .on_click(cx.listener(Self::video_click)),
            )
            .child(pointer);

        // Aquí y no al pintar el botón: al reintentar manda la pantalla de apertura.
        if !self.failed() {
            self.failure_offered = false;
        }
        let now = cx.background_executor().now();
        let status = self.loading().then(|| self.loading_status(now));
        // El botón toma el foco solo si nadie lo tiene, y lo devuelve al irse.
        let late = status.as_ref().is_some_and(|status| status.late);
        if late && self.focus.is_focused(window) {
            window.focus(&self.retry_focus, cx);
        } else if !late && self.retry_focus.is_focused(window) {
            window.focus(&self.focus, cx);
        }
        let growing = self.growing(window);
        if !self.ending() {
            self.upnext.end_shown = false;
        }
        if let Some(layers) = growing {
            player = player.children(layers).child(controls::loading_back(cx));
        } else if let Some(status) = &status {
            let retry = late.then(|| {
                let name = "Elegir otra fuente";
                let retry = button("player-choose", name, theme::surface_2())
                    .role(Role::Button)
                    .aria_label(name)
                    .debug_selector(|| "player-choose".into())
                    .track_focus(&self.retry_focus)
                    .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.choose_source(cx)));
                let shown = input::ring_now(cx);
                input::focus_ring(retry, shown)
            });
            let screen = loading::screen(&self.cover, status, retry, window, cx).occlude();
            player = player
                .children(self.entering(screen))
                .child(controls::loading_back(cx));
        } else {
            if self.fading.is_some() && self.upnext.bare_fade {
                player = player.child(self.leaving_photo());
            } else if self.fading.is_some() {
                let last = self.loading_status(now);
                player = player.child(
                    loading::screen(&self.cover, &last, None, window, cx).with_animation(
                        "player-loading-out",
                        Animation::new(loading::FADE),
                        |screen, gone| screen.opacity(1. - gone),
                    ),
                );
            }
            if self.stall.shown {
                player = player.child(loading::stall());
            }
            if self.ending() {
                player = player
                    .child(self.end_screen(window, cx))
                    .child(controls::loading_back(cx));
            } else {
                // Un fallo se explica en ese sitio.
                if self.status().is_none() {
                    player = player.children(self.monitor_panel(cx));
                }
                if self.visible {
                    let message = self.status();
                    player = player
                        .child(deferred(
                            controls::header(self.title.clone(), message.as_deref(), cx).occlude(),
                        ))
                        .child(controls::band(self, window, cx));
                }
                if let Some(other) = self.failure_action(window, cx) {
                    player = player.child(other);
                }
                if self.noticing() {
                    let notice = self.notice(window, cx);
                    player = player.child(notice);
                }
                player = player
                    .children(self.intro_button(window, cx))
                    .children(self.notice_guard());
            }
        }
        if !self.notices.is_empty() {
            // Bajo la cabecera, y sin tapar los clics: no hay nada que pulsar.
            player = player.child(deferred(
                div()
                    .absolute()
                    .top(px(96.))
                    .right_6()
                    .w(px(360.))
                    .flex()
                    .flex_col()
                    .gap_2()
                    .children(self.notices.iter().map(|(text, _)| {
                        let selector = match text.as_ref() {
                            DAMAGED_SOURCE => "player-damaged-source",
                            _ => "player-notice",
                        };
                        div()
                            .p_4()
                            .rounded(px(12.))
                            .border_1()
                            .border_color(theme::warning())
                            .bg(theme::glass_panel())
                            .debug_selector(move || selector.to_owned())
                            .child(text.clone())
                    })),
            ));
        }
        input::root(div().size_full().child(player), cx)
    }
}

#[cfg(test)]
#[path = "tests.rs"]
pub(crate) mod tests;
