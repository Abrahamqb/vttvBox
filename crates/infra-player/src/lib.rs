//! Backend libmpv del puerto `Player` (AD-11, AD-24).
//!
//! Un hilo propio crea mpv y hace todas las llamadas. mpv avisa por callbacks de que hay
//! un fotograma o un evento nuevo; los callbacks solo despiertan al hilo. El dibujo es por
//! software, sincronizado con ese aviso y no con un temporizador.

mod api;
mod source;

use api::{Api, Core, Event};
use application::{
    AudioInfo, ExternalSubtitle, MediaSource, PlaybackInfo, PlaybackState, Player, PlayerError,
    PreferredAudio, Track, VideoFrame, VideoStats, preferred_audio,
};
use domain::Language;
use source::Pending;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Variable de entorno con la ruta completa de la biblioteca libmpv (AD-24).
pub const LIBRARY_VAR: &str = "VTTVBOX_LIBMPV";
/// Variable de entorno que quita el sonido en las pruebas con mpv real.
const SILENT_VAR: &str = "VTTVBOX_TEST_SILENT";
/// Tope del fotograma dibujado: un video menor se dibuja a su tamaño (AD-72).
// shortcut: render por software con tope fijo; la vía por GPU y el tamaño según la ventana
// quedan para después, o si una pantalla mayor que 1080p o un video a 60 fps lo piden
// (AD-11, AD-72).
const FRAME_WIDTH: u32 = 1920;
/// Alto máximo del fotograma, en píxeles.
const FRAME_HEIGHT: u32 = 1080;
/// Cada cuánto se leen la posición y el audio, y cuánto espera el hilo sin avisos.
const POLL: Duration = Duration::from_millis(200);
/// Cada cuánto se leen los datos del monitor de recursos (CA-119.5). Algo menos de un segundo: la
/// interfaz los recoge cada segundo y así siempre encuentra una lectura nueva.
const STATS: Duration = Duration::from_millis(800);
/// Espera máxima a que mpv arranque.
const START_TIMEOUT: Duration = Duration::from_secs(10);
/// Pistas que se leen de mpv: un medio no puede llenar la interfaz con miles.
const MAX_TRACKS: usize = 64;
/// Cuántas entradas de `track-list` se miran: el número lo dicta un archivo externo.
const MAX_TRACK_ENTRIES: usize = 512;

/// Archivo de la biblioteca en Windows.
#[cfg(windows)]
const LIBRARY_FILE: &str = "libmpv-2.dll";
#[cfg(target_os = "macos")]
const LIBRARY_FILE: &str = "libmpv.2.dylib";
/// Archivo de la biblioteca en Linux.
#[cfg(not(any(windows, target_os = "macos")))]
const LIBRARY_FILE: &str = "libmpv.so.2";

/// Opciones fijas de mpv: sin configuración del usuario, sin scripts ni `yt-dlp`, sin
/// terminal, y con el reproductor dibujando solo a través de la API de render.
const OPTIONS: &[(&str, &str)] = &[
    ("config", "no"),
    ("load-scripts", "no"),
    ("ytdl", "no"),
    ("terminal", "no"),
    ("input-default-bindings", "no"),
    ("osc", "no"),
    ("idle", "yes"),
    // Ningún subtítulo se muestra hasta que el usuario lo elige (HU-05), y mpv no busca
    // archivos de subtítulos por su cuenta.
    ("sid", "no"),
    ("sub-auto", "no"),
    // mpv solo guarda por adelantado lo que viene de la red; un torrent leído por `vttvbox://`
    // no cuenta como red y se quedaba con 1 s de margen (AD-72).
    ("cache", "yes"),
    ("audio-client-name", "vttvBox"),
    // Lo que un HLS o un archivo de lista puede abrir además del medio: solo la red.
    // `%N%` fija la longitud del valor, porque contiene comas.
    (
        "demuxer-lavf-o",
        "protocol_whitelist=%30%http,https,tcp,tls,crypto,data",
    ),
];

/// La vía compatible: la interfaz dibuja cada fotograma.
const COMPATIBLE: &[(&str, &str)] = &[
    ("vo", "libmpv"),
    // La GPU decodifica y copia el fotograma a memoria, que es lo que necesita el render
    // por software; si no puede, mpv decodifica en la CPU (AD-72).
    ("hwdec", "auto-copy-safe"),
];

/// Las dos vías en las que dibuja la tarjeta gráfica (AD-157).
const ON_GPU: &[(&str, &str)] = &[
    // Con `force-window`, cambiar `vo` crea la salida al momento, sin medio abierto: así se sabe a
    // tiempo si la tarjeta sirve.
    ("vo", "null"),
    ("force-window", "yes"),
    ("gpu-context", "d3d11"),
    // Sin tarjeta, la vía compatible gasta menos que un Direct3D emulado.
    ("d3d11-warp", "no"),
    // Los códecs que la tarjeta no admite los decodifica la CPU.
    ("hwdec", "auto-safe"),
    ("osd-level", "0"),
    // Como en la vía compatible: subtítulos sobre la imagen, y sin HDR hasta su corte.
    ("sub-use-margins", "no"),
    ("target-colorspace-hint", "no"),
];

/// La vía por composición: mpv dibuja en una superficie que Windows pone debajo de la interfaz
/// (AD-158).
const COMPOSED: &[(&str, &str)] = &[
    ("d3d11-output-mode", "composition"),
    // Obligatorio para crear la superficie; la interfaz da el suyo al abrir el reproductor.
    ("d3d11-composition-size", "1280x720"),
];

/// Nombre de la tarjeta con la que se prueban esas vías; uno que no existe prueba el respaldo.
const ADAPTER_VAR: &str = "VTTVBOX_TEST_ADAPTER";
/// Anota cada segundo los fotogramas perdidos, para medir (HU-110).
const FRAMES_VAR: &str = "VTTVBOX_TEST_FRAMES";
/// Tiempo para que mpv prepare su superficie antes de pasar a la vía compatible.
const SURFACE_TIMEOUT: Duration = Duration::from_secs(3);
/// Tras parar, lo que se conserva la última imagen: el siguiente episodio crece sobre ella.
const KEEP_IMAGE: Duration = Duration::from_secs(2);

/// Recibe la superficie de vídeo de mpv (un `IDXGISwapChain`), o nulo para quitarla. El puntero
/// solo vale durante la llamada: quien la conserve toma su propia referencia.
pub type ShowVideo = Box<dyn Fn(*mut c_void) + Send>;

/// Dónde pone mpv la imagen que dibuja la tarjeta gráfica (AD-157).
pub enum Screen {
    /// En una superficie que se compone debajo de la interfaz.
    Composed(ShowVideo),
    /// Dentro de la ventana con este identificador. Aquí `ShowVideo` solo dice cuándo mostrarla.
    Window(isize, ShowVideo),
}

/// Ruta de la biblioteca: `VTTVBOX_LIBMPV` si está definida, y si no, junto al ejecutable.
/// Nunca se busca por nombre, para que no se cargue una copia del directorio actual o de `PATH`.
pub fn default_library_path() -> PathBuf {
    if let Some(path) = std::env::var_os(LIBRARY_VAR).filter(|v| !v.is_empty()) {
        return PathBuf::from(path);
    }
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(LIBRARY_FILE)))
        .unwrap_or_else(|| PathBuf::from(LIBRARY_FILE))
}

/// Órdenes que la interfaz manda al hilo de mpv.
enum Command {
    /// Reproduce una dirección.
    Load(String),
    /// Medio leído dentro del proceso (AD-34).
    LoadSource(Box<dyn MediaSource>),
    /// Añade un subtítulo sin mostrarlo.
    AddSubtitle(ExternalSubtitle),
    /// Cambia el idioma de audio de los medios siguientes.
    PreferAudio(Option<Language>),
    /// Cambia la pista de audio.
    SelectAudio(u32),
    /// Muestra un subtítulo, o ninguno.
    SelectSubtitle(Option<u32>),
    /// Pausa o reanuda.
    Pause(bool),
    /// Cambia la posición.
    Seek {
        /// Destino, o desplazamiento si es relativo.
        seconds: f64,
        /// Cuenta desde la posición actual y no desde el inicio.
        relative: bool,
    },
    /// Cambia el volumen, de 0 a 100.
    Volume(f64),
    /// Quita o devuelve el sonido.
    Mute(bool),
    /// Cambia el tamaño de la superficie de vídeo.
    Resize,
    /// Descarta el medio.
    Stop,
    /// Termina el hilo.
    Quit,
}

/// Trabajo pendiente del hilo de mpv.
#[derive(Default)]
struct Signal {
    /// Órdenes sin atender, en su orden.
    commands: VecDeque<Command>,
    /// mpv tiene un fotograma nuevo.
    render: bool,
    /// mpv tiene eventos sin leer.
    events: bool,
}

/// Lo que comparten el hilo de mpv y la interfaz.
#[derive(Default)]
struct Shared {
    /// Trabajo pendiente.
    signal: Mutex<Signal>,
    /// Despierta al hilo cuando hay trabajo.
    wake: Condvar,
    /// Último fotograma sin recoger.
    frame: Mutex<Option<VideoFrame>>,
    /// Último estado conocido.
    info: Mutex<PlaybackInfo>,
    /// Aviso que pidió la interfaz para cada fotograma.
    notify: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
    /// Medio que espera a que mpv lo abra por `vttvbox://`.
    pending: Pending,
    /// mpv tiene su superficie puesta debajo de la interfaz.
    showing: AtomicBool,
    /// La interfaz pide `stats`.
    watching: AtomicBool,
    /// Última lectura para el monitor de recursos.
    stats: Mutex<Option<VideoStats>>,
    /// Tamaño pedido para esa superficie.
    size: Mutex<Option<(u32, u32)>>,
}

/// Un hilo que murió con un candado tomado no deja de ser usable: los datos son simples.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Shared {
    /// Anota trabajo y despierta al hilo de mpv.
    fn send(&self, update: impl FnOnce(&mut Signal)) {
        update(&mut lock(&self.signal));
        self.wake.notify_one();
    }

    /// Cambia el estado que ve la interfaz.
    fn set_state(&self, state: PlaybackState) {
        lock(&self.info).state = state;
    }
}

/// Aviso de mpv: hay un fotograma para dibujar.
unsafe extern "C" fn on_render_update(data: *mut c_void) {
    // SAFETY: `data` es el `Shared` que el hilo mantiene vivo hasta soltar `Core`, y
    // después de eso mpv ya no llama.
    let shared = unsafe { &*data.cast::<Shared>() };
    shared.send(|s| s.render = true);
}

/// Aviso de mpv: hay eventos en la cola.
unsafe extern "C" fn on_wakeup(data: *mut c_void) {
    // SAFETY: igual que `on_render_update`.
    let shared = unsafe { &*data.cast::<Shared>() };
    shared.send(|s| s.events = true);
}

/// Reproductor sobre libmpv.
pub struct MpvPlayer {
    /// Lo compartido con el hilo.
    shared: Arc<Shared>,
    /// Hilo de mpv, para esperarlo al cerrar.
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl MpvPlayer {
    /// Carga la biblioteca de `default_library_path()`.
    ///
    /// # Errors
    ///
    /// [`PlayerError::MissingLibrary`] si no existe el archivo y [`PlayerError::Unavailable`] si no
    /// se puede cargar o mpv no arranca.
    pub fn open_default() -> Result<Self, PlayerError> {
        Self::open_at(&default_library_path(), None)
    }

    /// Carga libmpv de `library` e inicia el hilo del reproductor. No entra en pánico si la
    /// biblioteca falta: devuelve un error para mostrarlo.
    ///
    /// # Errors
    ///
    /// [`PlayerError::Unavailable`] si no se puede cargar la biblioteca o mpv no arranca.
    pub fn open(library: &Path) -> Result<Self, PlayerError> {
        Self::start(library, None)
    }

    /// Como [`MpvPlayer::open_default`], con la tarjeta gráfica dibujando en `screen`. Si no puede, usa la vía compatible sin que nadie haga nada (HU-118).
    ///
    /// # Errors
    ///
    /// Los mismos que [`MpvPlayer::open_default`].
    pub fn open_on_gpu(screen: Screen) -> Result<Self, PlayerError> {
        Self::open_at(&default_library_path(), Some(screen))
    }

    /// Abre `path` y, si falla, distingue que no exista.
    fn open_at(path: &Path, screen: Option<Screen>) -> Result<Self, PlayerError> {
        Self::start(path, screen).map_err(|error| {
            if path.try_exists().is_ok_and(|exists| !exists) {
                tracing::warn!(?path, %error, "no se encontró libmpv");
                PlayerError::MissingLibrary
            } else {
                error
            }
        })
    }

    /// Carga la biblioteca y arranca el hilo; sin `screen`, por la vía compatible.
    fn start(library: &Path, screen: Option<Screen>) -> Result<Self, PlayerError> {
        let unavailable = PlayerError::Unavailable;
        let api = Api::load(library).map_err(unavailable)?;
        let shared = Arc::new(Shared::default());
        let (started_tx, started) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("vttvbox-mpv".into())
            .spawn({
                let shared = shared.clone();
                move || run(api, shared, started_tx, screen)
            })
            .map_err(|e| PlayerError::Unavailable(e.to_string()))?;
        match started.recv_timeout(START_TIMEOUT) {
            Ok(Ok(())) => Ok(Self {
                shared,
                thread: Mutex::new(Some(thread)),
            }),
            Ok(Err(why)) => {
                thread.join().ok();
                Err(PlayerError::Unavailable(why))
            }
            Err(_) => Err(PlayerError::Unavailable(
                "libmpv no terminó de iniciar".into(),
            )),
        }
    }
}

/// Solo `http` y `https`: mpv abriría también `file://`, `edl://`, `av://` y más.
fn check_url(url: &str) -> Result<(), PlayerError> {
    let lower = url.to_ascii_lowercase();
    let http = lower.starts_with("http://") || lower.starts_with("https://");
    if !http || url.chars().any(char::is_control) {
        return Err(PlayerError::UnsupportedUrl(
            "solo se reproducen direcciones http o https".into(),
        ));
    }
    Ok(())
}

impl MpvPlayer {
    /// Borra lo que se mostraba del medio anterior y manda cargar el nuevo.
    fn start_loading(&self, command: Command) {
        *lock(&self.shared.frame) = None;
        {
            let mut info = lock(&self.shared.info);
            info.state = PlaybackState::Loading;
            info.audio_tracks.clear();
            info.subtitle_tracks.clear();
            info.subtitle_shown = false;
            info.buffering = None;
        }
        self.shared.send(|s| s.commands.push_back(command));
    }
}

impl Player for MpvPlayer {
    fn load(&self, url: &str) -> Result<(), PlayerError> {
        check_url(url)?;
        self.start_loading(Command::Load(url.to_owned()));
        Ok(())
    }

    fn load_source(&self, source: Box<dyn MediaSource>) -> Result<(), PlayerError> {
        self.start_loading(Command::LoadSource(source));
        Ok(())
    }

    fn prefer_audio(&self, language: Option<Language>) {
        self.shared
            .send(|s| s.commands.push_back(Command::PreferAudio(language)));
    }

    fn add_subtitle(&self, subtitle: ExternalSubtitle) {
        self.shared
            .send(|s| s.commands.push_back(Command::AddSubtitle(subtitle)));
    }

    fn select_audio(&self, id: u32) {
        self.shared
            .send(|s| s.commands.push_back(Command::SelectAudio(id)));
    }

    fn select_subtitle(&self, id: Option<u32>) {
        self.shared
            .send(|s| s.commands.push_back(Command::SelectSubtitle(id)));
    }

    fn set_paused(&self, paused: bool) {
        self.shared
            .send(|s| s.commands.push_back(Command::Pause(paused)));
    }

    fn seek_to(&self, position_secs: f64) {
        if position_secs.is_finite() && position_secs >= 0.0 {
            self.shared.send(|s| {
                s.commands.push_back(Command::Seek {
                    seconds: position_secs,
                    relative: false,
                });
            });
        }
    }

    fn seek_by(&self, offset_secs: f64) {
        if offset_secs.is_finite() {
            self.shared.send(|s| {
                s.commands.push_back(Command::Seek {
                    seconds: offset_secs,
                    relative: true,
                });
            });
        }
    }

    fn set_volume(&self, percent: f64) {
        if percent.is_finite() {
            self.shared.send(|s| {
                s.commands
                    .push_back(Command::Volume(percent.clamp(0.0, 100.0)))
            });
        }
    }

    fn set_muted(&self, muted: bool) {
        self.shared
            .send(|s| s.commands.push_back(Command::Mute(muted)));
    }

    fn stop(&self) {
        *lock(&self.shared.frame) = None;
        self.shared.set_state(PlaybackState::Idle);
        self.shared.send(|s| s.commands.push_back(Command::Stop));
    }

    fn info(&self) -> PlaybackInfo {
        lock(&self.shared.info).clone()
    }

    fn watch_stats(&self, on: bool) {
        self.shared.watching.store(on, Ordering::Release);
        if !on {
            *lock(&self.shared.stats) = None;
        }
    }

    fn stats(&self) -> Option<VideoStats> {
        lock(&self.shared.stats).clone()
    }

    fn take_frame(&self) -> Option<VideoFrame> {
        lock(&self.shared.frame).take()
    }

    fn shows_itself(&self) -> bool {
        self.shared.showing.load(Ordering::Acquire)
    }

    fn resize(&self, width: u32, height: u32) {
        let size = Some((width.max(1), height.max(1)));
        if std::mem::replace(&mut *lock(&self.shared.size), size) != size {
            self.shared.send(|s| s.commands.push_back(Command::Resize));
        }
    }

    fn on_frame(&self, notify: Box<dyn Fn() + Send + Sync>) {
        *lock(&self.shared.notify) = Some(notify);
    }
}

impl Drop for MpvPlayer {
    fn drop(&mut self) {
        self.shared.send(|s| s.commands.push_back(Command::Quit));
        if let Some(thread) = lock(&self.thread).take() {
            thread.join().ok();
        }
    }
}

/// Crea mpv para dibujar en `surface` o, sin ella, por la vía compatible.
fn create(api: Arc<Api>, shared: &Shared, surface: Option<&Surface>) -> Result<Core, String> {
    let data = std::ptr::from_ref(shared).cast_mut().cast::<c_void>();
    let mut options = OPTIONS.to_vec();
    options.extend(surface.map_or(COMPATIBLE, |_| ON_GPU));
    let window = surface.and_then(|surface| surface.window);
    let window = window.map(|id| id.to_string());
    match (&window, surface) {
        (Some(id), _) => options.push(("wid", id)),
        (None, Some(_)) => options.extend(COMPOSED),
        (None, None) => {}
    }
    // Solo para las pruebas con libmpv real: sin abrir el dispositivo de sonido.
    if std::env::var_os(SILENT_VAR).is_some() {
        options.push(("ao", "null"));
    }
    let adapter = std::env::var(ADAPTER_VAR)
        .ok()
        .filter(|_| surface.is_some());
    if let Some(name) = &adapter {
        options.push(("d3d11-adapter", name));
    }
    let draw = surface
        .is_none()
        .then_some(on_render_update as unsafe extern "C" fn(*mut c_void));
    let core = Core::new(api, &options, on_wakeup, draw, data)?;
    // `shared` vive más que `core`: lo mantiene el hilo.
    let pending = std::ptr::from_ref(&shared.pending)
        .cast_mut()
        .cast::<c_void>();
    if let Err(why) = core.add_protocol(source::PROTOCOL, pending, source::open) {
        tracing::warn!(%why, "mpv no aceptó el protocolo propio; los torrents no se reproducirán");
    }
    if let Err(why) = core.pause_before_tracks() {
        tracing::warn!(%why, "el vídeo no empezará en el idioma del perfil");
    }
    Ok(core)
}

/// La superficie de mpv puesta debajo de la interfaz.
struct Surface {
    /// Recibe la superficie, o nulo para quitarla.
    show: ShowVideo,
    /// La ventana donde va, si no se compone.
    window: Option<isize>,
    /// Cuándo se quita la última imagen, tras parar.
    clear_at: Option<Instant>,
}

impl Surface {
    /// Prepara la superficie antes de abrir un medio, para saber a tiempo si se puede usar.
    fn prepare(&mut self, core: &Core) -> Result<(), String> {
        self.clear_at = None;
        core.set_property("vo", "gpu-next")?;
        let since = Instant::now();
        while self.ready(core).is_none() {
            if since.elapsed() >= SURFACE_TIMEOUT {
                return Err("mpv no preparó su superficie de vídeo".into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    }

    /// El `IDXGISwapChain` de mpv o, en una ventana, su identificador, si mpv ya puede dibujar.
    fn ready(&self, core: &Core) -> Option<isize> {
        if self.window.is_some() {
            let ready = core.property("vo-configured").as_deref() == Some("yes");
            return self.window.filter(|_| ready);
        }
        (core.property("display-swapchain")?.parse().ok()).filter(|&chain| chain != 0)
    }

    /// Pone la superficie debajo de la interfaz, con el medio ya a la vista. Solo este hilo manda
    /// órdenes a mpv, así que no la destruye entre leerla y entregarla.
    fn publish(&mut self, core: &Core, shared: &Shared) {
        if let Some(chain) = self.ready(core) {
            (self.show)(chain as *mut c_void);
            shared.showing.store(true, Ordering::Release);
        }
    }

    /// mpv suelta su superficie al parar. La interfaz conserva la suya, con la última imagen, por
    /// si empieza otro medio.
    fn release(&mut self, core: &Core) {
        warn_control_error(core.set_property("vo", "null"));
        self.clear_at = Some(Instant::now() + KEEP_IMAGE);
    }

    /// Quita la última imagen si ya venció.
    fn expire(&mut self, shared: &Shared) {
        if self.clear_at.is_some_and(|at| Instant::now() >= at) {
            self.clear(shared);
        }
    }

    /// Quita la superficie de debajo de la interfaz.
    fn clear(&mut self, shared: &Shared) {
        self.clear_at = None;
        shared.showing.store(false, Ordering::Release);
        (self.show)(std::ptr::null_mut());
    }
}

/// Prepara la superficie, si se usa. Devuelve por qué no se pudo.
fn prepare(surface: Option<&mut Surface>, core: &Core) -> Option<String> {
    surface.and_then(|surface| surface.prepare(core).err())
}

/// Pasa a la vía compatible conservando el volumen y el silencio.
fn fall_back(core: &Core, api: Arc<Api>, shared: &Shared) -> Result<Core, String> {
    let next = create(api, shared, None)?;
    for name in ["volume", "mute"] {
        if let Some(value) = core.property(name) {
            warn_control_error(next.set_property(name, &value));
        }
    }
    Ok(next)
}

/// Ajusta la superficie de mpv al tamaño que pidió la interfaz.
fn fit(core: &Core, shared: &Shared) {
    if let Some((width, height)) = *lock(&shared.size) {
        warn_control_error(
            core.set_property("d3d11-composition-size", &format!("{width}x{height}")),
        );
    }
}

/// Hilo de mpv: crea el núcleo, avisa del resultado y atiende órdenes, eventos y fotogramas.
fn run(
    api: Arc<Api>,
    shared: Arc<Shared>,
    started: mpsc::Sender<Result<(), String>>,
    screen: Option<Screen>,
) {
    let mut surface = screen.map(|screen| {
        let (show, window) = match screen {
            Screen::Composed(show) => (show, None),
            Screen::Window(id, show) => (show, Some(id)),
        };
        Surface {
            show,
            window,
            clear_at: None,
        }
    });
    let mut created = create(api.clone(), &shared, surface.as_ref());
    if let (Err(why), Some(_)) = (&created, &surface) {
        tracing::warn!(%why, "mpv no arranca con la tarjeta gráfica; se usa la vía compatible");
        surface = None;
        created = create(api.clone(), &shared, None);
    }
    let mut core = match created {
        Ok(core) => {
            started.send(Ok(())).ok();
            core
        }
        Err(why) => {
            started.send(Err(why)).ok();
            return;
        }
    };
    let counting = std::env::var_os(FRAMES_VAR).is_some();
    let mut last_count = Instant::now();
    let mut last_poll = Instant::now();
    let mut last_stats = Instant::now();
    // Subtítulos que llegaron antes de que el medio terminara de cargar, que mpv solo acepta
    // una vez cargado.
    let mut subtitles = SubtitleQueue::default();
    // Idioma de las cargas siguientes: cambiarlo no toca lo que ya suena.
    let mut preferred = None;
    loop {
        let (commands, render, events) = {
            let mut signal = lock(&shared.signal);
            if signal.commands.is_empty() && !signal.render && !signal.events {
                signal = shared
                    .wake
                    .wait_timeout(signal, POLL)
                    .unwrap_or_else(std::sync::PoisonError::into_inner)
                    .0;
            }
            (
                std::mem::take(&mut signal.commands),
                std::mem::take(&mut signal.render),
                std::mem::take(&mut signal.events),
            )
        };
        let refresh_now = !commands.is_empty();
        for command in commands {
            match command {
                Command::Quit => {
                    if let Some(surface) = &mut surface {
                        surface.clear(&shared);
                    }
                    return;
                }
                Command::PreferAudio(language) => preferred = language,
                Command::Resize => {
                    // mpv sigue por su cuenta el tamaño de una ventana.
                    if surface.as_ref().is_some_and(|s| s.window.is_none()) {
                        fit(&core, &shared);
                    }
                }
                command => {
                    let opens = matches!(command, Command::Load(_) | Command::LoadSource(_));
                    if opens && let Some(why) = prepare(surface.as_mut(), &core) {
                        tracing::warn!(%why, "la tarjeta gráfica no puede mostrar el vídeo; se usa la vía compatible");
                        match fall_back(&core, api.clone(), &shared) {
                            Ok(next) => {
                                core = next;
                                if let Some(mut surface) = surface.take() {
                                    surface.clear(&shared);
                                }
                            }
                            Err(why) => tracing::error!(%why, "la vía compatible tampoco arrancó"),
                        }
                    }
                    if let (Command::Stop, Some(surface)) = (&command, &mut surface) {
                        surface.release(&core);
                    }
                    apply(&core, &shared, command, &mut subtitles);
                }
            }
        }
        if events {
            let seen = drain_events(&core, &shared, preferred);
            if seen.loaded {
                subtitles.media_loaded(&core);
            }
            if seen.shown
                && let Some(surface) = surface.as_mut().filter(|s| s.clear_at.is_none())
            {
                let first = !shared.showing.load(Ordering::Acquire);
                surface.publish(&core, &shared);
                if first || seen.loaded {
                    let decoder = core.property("hwdec-current").unwrap_or_default();
                    let window = surface.window.is_some();
                    tracing::info!(decoder, window, "vídeo por la tarjeta gráfica");
                }
                if let Some(notify) = lock(&shared.notify).as_ref() {
                    notify();
                }
            }
        }
        if let Some(surface) = &mut surface {
            surface.expire(&shared);
        }
        if counting && last_count.elapsed() >= Duration::from_secs(1) {
            last_count = Instant::now();
            if let Some(lost) = core.property("frame-drop-count") {
                let late = core.property("vo-delayed-frame-count").unwrap_or_default();
                let decoder = core.property("hwdec-current").unwrap_or_default();
                tracing::info!(lost, late, decoder, "vídeo");
            }
        }
        if shared.watching.load(Ordering::Acquire) && last_stats.elapsed() >= STATS {
            last_stats = Instant::now();
            *lock(&shared.stats) = read_stats(|name| core.property(name));
        }
        if render && core.frame_ready() {
            draw(&core, &shared);
        }
        if refresh_now || last_poll.elapsed() >= POLL {
            last_poll = Instant::now();
            refresh_info(&core, &shared);
        }
    }
}

/// Ejecuta una orden en el hilo de mpv.
fn apply(core: &Core, shared: &Shared, command: Command, subtitles: &mut SubtitleQueue) {
    let result = match command {
        Command::Load(url) => {
            shared.pending.clear();
            load(core, subtitles, &url)
        }
        Command::LoadSource(source) => {
            let url = shared.pending.put(source);
            load(core, subtitles, &url)
        }
        Command::SelectAudio(id) => core.set_property("aid", &id.to_string()),
        Command::SelectSubtitle(id) => core.set_property(
            "sid",
            &id.map_or_else(|| "no".to_owned(), |id| id.to_string()),
        ),
        Command::Pause(paused) => {
            let result = core.set_property("pause", if paused { "yes" } else { "no" });
            let mut info = lock(&shared.info);
            match (&info.state, paused) {
                (PlaybackState::Playing, true) => info.state = PlaybackState::Paused,
                (PlaybackState::Paused, false) => info.state = PlaybackState::Playing,
                _ => {}
            }
            result
        }
        Command::Seek { seconds, relative } => {
            let flags = if relative {
                "relative+exact"
            } else {
                "absolute+exact"
            };
            return warn_control_error(core.command(&["seek", &seconds.to_string(), flags]));
        }
        Command::Volume(percent) => {
            return warn_control_error(core.set_property("volume", &percent.to_string()));
        }
        Command::Mute(muted) => {
            return warn_control_error(core.set_property("mute", if muted { "yes" } else { "no" }));
        }
        Command::AddSubtitle(subtitle) => {
            subtitles.add(core, subtitle);
            Ok(())
        }
        Command::Stop => {
            shared.pending.clear();
            subtitles.reset();
            core.command(&["stop"])
        }
        // El hilo atiende estas tres antes de llegar aquí.
        Command::PreferAudio(_) | Command::Resize | Command::Quit => Ok(()),
    };
    if let Err(why) = result {
        tracing::warn!(%why, "mpv rechazó una orden");
        shared.set_state(PlaybackState::Failed(why));
    }
}

/// Registra que mpv rechazó un ajuste que no impide seguir.
fn warn_control_error(result: Result<(), String>) {
    if let Err(why) = result {
        tracing::warn!(%why, "mpv rechazó un ajuste de posición o audio");
    }
}

/// Abre `url` con los ajustes de un medio nuevo.
fn load(core: &Core, subtitles: &mut SubtitleQueue, url: &str) -> Result<(), String> {
    subtitles.reset();
    // Cada medio empieza reproduciendo, con la pista de audio que toque y sin subtítulos.
    for (name, value) in [("aid", "auto"), ("sid", "no"), ("pause", "no")] {
        if let Err(why) = core.set_property(name, value) {
            tracing::warn!(%why, name, "no se pudo restablecer el ajuste para la carga");
        }
    }
    core.command(&["loadfile", url, "replace"])
}

/// Con el medio abierto y antes de que mpv lea datos, elige la pista del idioma del perfil con
/// las reglas de `preferred_audio` (CA-66.9). Cambiarla después dejaría oír otra, y en una fuente
/// que no admite saltos perdería el principio (AD-100).
fn start_in(core: &Core, language: Language) {
    // Aún no suena ninguna: a igualdad manda la que el medio marca por defecto.
    let (mut audio, _) = read_tracks(|name| match name.strip_suffix("/selected") {
        Some(track) => core.property(&format!("{track}/default")),
        None => core.property(name),
    });
    audio.sort_by_key(|track| !track.selected);
    audio.iter_mut().for_each(|track| track.selected = false);
    if let PreferredAudio::Switch(id) = preferred_audio(&audio, language) {
        warn_control_error(core.set_property("aid", &id.to_string()));
    }
}

/// Lo que pasó al vaciar la cola de eventos.
#[derive(Default)]
struct Seen {
    /// El medio acaba de cargarse.
    loaded: bool,
    /// Empezó a verse.
    shown: bool,
}

/// Vacía la cola de eventos.
fn drain_events(core: &Core, shared: &Shared, preferred: Option<Language>) -> Seen {
    let mut seen = Seen::default();
    loop {
        match core.next_event() {
            Event::None | Event::Shutdown => return seen,
            // mpv espera la respuesta para seguir cargando: se le da siempre.
            Event::Opened(id) => {
                if let Some(language) = preferred {
                    start_in(core, language);
                }
                core.resume_load(id);
            }
            Event::FileLoaded => {
                seen.loaded = true;
                publish_loaded(shared, |name| core.property(name));
            }
            Event::Shown => seen.shown = true,
            Event::Ended => shared.set_state(PlaybackState::Ended),
            Event::Failed(why) => {
                tracing::warn!(%why, "mpv no pudo reproducir el medio");
                shared.set_state(PlaybackState::Failed(why));
            }
            Event::Other => {}
        }
    }
}

/// El medio ya se abrió: publica el estado y las pistas a la vez. La lista leída durante la
/// carga puede estar a medias, y la interfaz decide el aviso de idioma con la primera que ve
/// con el medio listo.
fn publish_loaded(shared: &Shared, get: impl Fn(&str) -> Option<String>) {
    let paused = get("pause").as_deref() == Some("yes");
    let (audio_tracks, subtitle_tracks) = read_tracks(get);
    let mut info = lock(&shared.info);
    info.audio_tracks = audio_tracks;
    info.subtitle_tracks = subtitle_tracks;
    info.state = if paused {
        PlaybackState::Paused
    } else {
        PlaybackState::Playing
    };
}

/// Subtítulos externos del medio actual. mpv solo los acepta con el medio ya cargado, así
/// que los que llegan antes esperan aquí.
#[derive(Default)]
struct SubtitleQueue {
    /// El medio ya se abrió, así que mpv acepta subtítulos.
    loaded: bool,
    /// Los que llegaron antes de que se abriera.
    waiting: Vec<ExternalSubtitle>,
}

impl SubtitleQueue {
    /// Medio nuevo o detenido: lo que esperaba era del anterior.
    fn reset(&mut self) {
        self.loaded = false;
        self.waiting.clear();
    }

    /// Añade el subtítulo ahora o, si el medio no se ha abierto, después.
    fn add(&mut self, core: &Core, subtitle: ExternalSubtitle) {
        if self.loaded {
            add_to_mpv(core, &subtitle);
        } else {
            self.waiting.push(subtitle);
        }
    }

    /// Añade los que esperaban a que se abriera el medio.
    fn media_loaded(&mut self, core: &Core) {
        self.loaded = true;
        for subtitle in std::mem::take(&mut self.waiting) {
            add_to_mpv(core, &subtitle);
        }
    }
}

/// Lo añade sin seleccionarlo (`auto`) con `memory://`, así mpv no hace ninguna petición de
/// red. Un fallo no afecta a la reproducción; no se registra el contenido.
fn add_to_mpv(core: &Core, subtitle: &ExternalSubtitle) {
    let source = format!("memory://{}", subtitle.text);
    let args = [
        "sub-add",
        &source,
        "auto",
        subtitle.title.as_deref().unwrap_or(""),
        subtitle.lang.as_deref().unwrap_or(""),
    ];
    if let Err(why) = core.command(&args) {
        tracing::warn!(%why, "mpv no pudo añadir un subtítulo");
    }
}

/// El tamaño al que se ve el video (ya con su proporción), reducido si pasa del tope. Ampliarlo
/// al dibujar gasta CPU sin ganar nitidez. Sin tamaño conocido, el tope.
fn frame_size(video: Option<(u32, u32)>) -> (u32, u32) {
    let Some((width, height)) = video.filter(|&(w, h)| w > 0 && h > 0) else {
        return (FRAME_WIDTH, FRAME_HEIGHT);
    };
    let scale = (f64::from(FRAME_WIDTH) / f64::from(width))
        .min(f64::from(FRAME_HEIGHT) / f64::from(height))
        .min(1.0);
    let side = |pixels: u32| (f64::from(pixels) * scale).round().max(1.0) as u32;
    (side(width), side(height))
}

/// Dibuja el fotograma actual y avisa a la interfaz.
fn draw(core: &Core, shared: &Shared) {
    let number = |name| core.property(name).and_then(|v| v.parse::<u32>().ok());
    let (width, height) = frame_size(number("dwidth").zip(number("dheight")));
    let mut bgra = vec![0u8; width as usize * height as usize * 4];
    if let Err(why) = core.render_bgra(width, height, &mut bgra) {
        tracing::warn!(%why, "no se pudo dibujar un fotograma");
        return;
    }
    *lock(&shared.frame) = Some(VideoFrame {
        width,
        height,
        bgra,
    });
    if let Some(notify) = lock(&shared.notify).as_ref() {
        notify();
    }
}

/// Lee de mpv la posición, el volumen y las pistas para la interfaz.
fn refresh_info(core: &Core, shared: &Shared) {
    let number = |name| core.property(name).and_then(|v| v.parse::<f64>().ok());
    let position = number("time-pos");
    let duration = number("duration");
    let volume = number("volume");
    let muted = core.property("mute").as_deref() == Some("yes");
    let audio = core.property("current-ao").map(|output| AudioInfo {
        output,
        clock_secs: number("audio-pts"),
    });
    let (audio_tracks, subtitle_tracks) = read_tracks(|name| core.property(name));
    // Los subtítulos de imagen no dan texto.
    let text = core.property("sub-text");
    let shown = text.is_some_and(|text| !text.trim().is_empty());
    let waiting = buffering(|name| core.property(name));
    let mut info = lock(&shared.info);
    info.buffering = waiting;
    info.position_secs = position;
    info.duration_secs = duration;
    info.volume_percent = volume;
    info.muted = muted;
    info.audio = audio;
    info.audio_tracks = audio_tracks;
    info.subtitle_tracks = subtitle_tracks;
    info.subtitle_shown |= shown;
}

/// Lo que mpv sabe del vídeo en curso; `None` si no hay.
fn read_stats(get: impl Fn(&str) -> Option<String>) -> Option<VideoStats> {
    let size = |name| get(name).and_then(|value| value.parse::<u32>().ok());
    let count = |name| get(name).and_then(|value| value.parse::<u64>().ok());
    let rate = |name| {
        let fps = get(name).and_then(|value| value.parse::<f64>().ok());
        fps.filter(|fps| fps.is_finite() && *fps > 0.0)
    };
    Some(VideoStats {
        width: size("width")?,
        height: size("height")?,
        fps: rate("container-fps").or_else(|| rate("estimated-vf-fps")),
        codec: get("video-format").filter(|codec| !codec.is_empty()),
        decoder: get("hwdec-current").filter(|name| !name.is_empty() && name != "no"),
        // Los que no llegaron a la pantalla y los que ni se decodificaron.
        lost: count("frame-drop-count").unwrap_or(0)
            + count("decoder-frame-drop-count").unwrap_or(0),
    })
}

/// Si mpv espera datos, el porcentaje de búfer que lleva para seguir. Tras un salto mpv busca
/// (`seeking`) sin declarar la pausa por caché, y todavía no tiene nada del sitio nuevo.
fn buffering(get: impl Fn(&str) -> Option<String>) -> Option<u8> {
    let yes = |name| get(name).as_deref() == Some("yes");
    if yes("paused-for-cache") {
        let percent = get("cache-buffering-state").and_then(|v| v.parse::<u8>().ok());
        Some(percent.unwrap_or(0).min(100))
    } else {
        yes("seeking").then_some(0)
    }
}

/// Pistas de audio y de subtítulos a partir de las propiedades `track-list/N/...` de mpv.
/// `get` devuelve el valor de una propiedad.
fn read_tracks(get: impl Fn(&str) -> Option<String>) -> (Vec<Track>, Vec<Track>) {
    let count = get("track-list/count")
        .and_then(|c| c.parse::<usize>().ok())
        .unwrap_or(0);
    let (mut audio, mut subtitles) = (Vec::new(), Vec::new());
    for n in 0..count.min(MAX_TRACK_ENTRIES) {
        let field = |name: &str| get(&format!("track-list/{n}/{name}"));
        let text = |name: &str| {
            field(name)
                .map(|v| v.trim().to_owned())
                .filter(|v| !v.is_empty())
        };
        let Some(id) = field("id").and_then(|v| v.parse().ok()) else {
            continue;
        };
        let track = Track {
            id,
            lang: text("lang"),
            title: text("title"),
            selected: field("selected").as_deref() == Some("yes"),
            external: field("external").as_deref() == Some("yes"),
            forced: field("forced").as_deref() == Some("yes"),
            hearing_impaired: field("hearing-impaired").as_deref() == Some("yes"),
            visual_impaired: field("visual-impaired").as_deref() == Some("yes"),
        };
        // Cada lista tiene su tope: muchos audios no dejan al medio sin sus subtítulos.
        let list = match field("type").as_deref() {
            Some("audio") => &mut audio,
            Some("sub") => &mut subtitles,
            _ => continue,
        };
        if list.len() < MAX_TRACKS {
            list.push(track);
        }
    }
    (audio, subtitles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stats_say_only_what_mpv_knows() {
        let read = |list: &[(&str, &str)]| {
            read_stats(|name| {
                let found = list.iter().find(|(key, _)| *key == name)?;
                Some(found.1.to_owned())
            })
        };
        assert_eq!(read(&[("frame-drop-count", "3")]), None);
        let size = [("width", "1920"), ("height", "800")];
        let bare = VideoStats {
            width: 1920,
            height: 800,
            ..VideoStats::default()
        };
        assert_eq!(read(&size), Some(bare.clone()));
        let mut all = size.to_vec();
        all.extend([
            ("container-fps", "0"),
            ("estimated-vf-fps", "23.976"),
            ("video-format", "hevc"),
            ("hwdec-current", "no"),
            ("frame-drop-count", "3"),
            ("decoder-frame-drop-count", "2"),
        ]);
        let known = VideoStats {
            fps: Some(23.976),
            codec: Some("hevc".into()),
            lost: 5,
            ..bare
        };
        assert_eq!(read(&all), Some(known.clone()));
        all[5].1 = "d3d11va";
        let decoder = Some("d3d11va".into());
        assert_eq!(read(&all), Some(VideoStats { decoder, ..known }));
    }

    #[test]
    fn only_http_and_https_are_played() {
        for ok in ["http://127.0.0.1:1/a.mp4", "HTTPS://127.0.0.1/a.m3u8"] {
            assert!(check_url(ok).is_ok(), "{ok}");
        }
        for bad in [
            "",
            "file:///C:/secreto.mkv",
            "edl://x",
            "av://lavfi:testsrc",
            "C:\\video.mkv",
            "ftp://127.0.0.1/a.mp4",
            "http://127.0.0.1/a\n--option",
        ] {
            assert!(
                matches!(check_url(bad), Err(PlayerError::UnsupportedUrl(_))),
                "{bad:?}"
            );
        }
    }

    /// `track-list` de un medio con video, dos audios (el segundo elegido), un subtítulo
    /// del medio y uno externo.
    fn fake_property(name: &str) -> Option<String> {
        let value = match name {
            "track-list/count" => "6",
            "track-list/0/type" => "video",
            "track-list/0/id" => "1",
            "track-list/1/type" | "track-list/2/type" => "audio",
            "track-list/1/id" => "1",
            "track-list/1/lang" => "spa",
            "track-list/1/title" => "Español",
            "track-list/1/selected" => "no",
            "track-list/2/id" => "2",
            "track-list/2/lang" => "eng",
            "track-list/2/selected" => "yes",
            "track-list/3/type" | "track-list/4/type" => "sub",
            "track-list/3/id" => "1",
            "track-list/3/lang" => "spa",
            "track-list/3/external" => "no",
            "track-list/4/id" => "2",
            "track-list/4/title" => "  ",
            "track-list/4/external" => "yes",
            "track-list/1/visual-impaired"
            | "track-list/3/forced"
            | "track-list/4/hearing-impaired" => "yes",
            "track-list/5/type" => "sub",
            "track-list/5/id" => "no-es-un-numero",
            _ => return None,
        };
        Some(value.to_owned())
    }

    fn track(
        id: u32,
        lang: Option<&str>,
        title: Option<&str>,
        selected: bool,
        external: bool,
    ) -> Track {
        Track {
            id,
            lang: lang.map(Into::into),
            title: title.map(Into::into),
            selected,
            external,
            forced: false,
            hearing_impaired: false,
            visual_impaired: false,
        }
    }

    #[test]
    fn a_loaded_medium_is_never_shown_with_the_partial_track_list_of_its_load() {
        let shared = Shared::default();
        lock(&shared.info).audio_tracks = vec![track(1, Some("eng"), None, true, false)];
        publish_loaded(&shared, fake_property);
        let info = lock(&shared.info).clone();
        assert_eq!(info.state, PlaybackState::Playing);
        let (audio, subtitles) = read_tracks(fake_property);
        assert_eq!(info.audio_tracks, audio);
        assert_eq!(info.subtitle_tracks, subtitles);
    }

    #[test]
    fn the_track_list_is_split_into_audio_and_subtitles() {
        let (audio, subtitles) = read_tracks(fake_property);
        assert_eq!(
            audio,
            [
                Track {
                    visual_impaired: true,
                    ..track(1, Some("spa"), Some("Español"), false, false)
                },
                track(2, Some("eng"), None, true, false),
            ]
        );
        assert_eq!(
            subtitles,
            [
                Track {
                    forced: true,
                    ..track(1, Some("spa"), None, false, false)
                },
                Track {
                    hearing_impaired: true,
                    ..track(2, None, None, false, true)
                },
            ]
        );
    }

    #[test]
    fn no_track_list_gives_no_tracks_and_a_huge_count_is_capped() {
        assert_eq!(read_tracks(|_| None), (vec![], vec![]));
        let many = |name: &str| match name {
            "track-list/count" => Some("1000000".to_owned()),
            n if n.ends_with("/type") => Some("audio".to_owned()),
            n if n.ends_with("/id") => Some("1".to_owned()),
            _ => None,
        };
        assert_eq!(read_tracks(many).0.len(), MAX_TRACKS);
    }

    /// Regresión: con 64 audios delante, el medio parecía no traer subtítulos (HU-41).
    #[test]
    fn many_audio_tracks_do_not_hide_the_subtitles() {
        let media = |name: &str| {
            let (n, field) = match name.strip_prefix("track-list/")?.split_once('/') {
                Some((n, field)) => (n.parse::<usize>().ok()?, field),
                None => return Some("101".to_owned()),
            };
            match field {
                "type" => Some(if n < 100 { "audio" } else { "sub" }.to_owned()),
                "id" => Some((n + 1).to_string()),
                _ => None,
            }
        };
        let (audio, subtitles) = read_tracks(media);
        assert_eq!((audio.len(), subtitles.len()), (MAX_TRACKS, 1));
    }

    /// Regresión: la imagen se congelaba con la app creyendo que reproducía.
    #[test]
    fn waiting_for_data_is_reported_with_the_buffer_percentage() {
        let properties = |values: &'static [(&str, &str)]| {
            move |name: &str| values.iter().find(|v| v.0 == name).map(|v| v.1.to_owned())
        };
        assert_eq!(buffering(properties(&[("paused-for-cache", "no")])), None);
        assert_eq!(
            buffering(properties(&[
                ("paused-for-cache", "yes"),
                ("cache-buffering-state", "40")
            ])),
            Some(40)
        );
        assert_eq!(
            buffering(properties(&[("paused-for-cache", "yes")])),
            Some(0)
        );
        // Al saltar, `cache-buffering-state` sigue en 100 del sitio anterior.
        assert_eq!(
            buffering(properties(&[
                ("seeking", "yes"),
                ("cache-buffering-state", "100")
            ])),
            Some(0)
        );
    }

    #[test]
    fn the_frame_follows_the_video_up_to_1080p_keeping_its_shape() {
        assert_eq!(frame_size(Some((854, 480))), (854, 480));
        assert_eq!(frame_size(Some((1920, 800))), (1920, 800));
        assert_eq!(frame_size(Some((3840, 2160))), (1920, 1080));
        assert_eq!(frame_size(Some((3840, 1600))), (1920, 800));
        assert_eq!(frame_size(Some((1080, 1920))), (608, 1080));
        assert_eq!(frame_size(Some((0, 480))), (1920, 1080));
        assert_eq!(frame_size(None), (1920, 1080));
    }

    #[test]
    fn a_missing_library_is_an_error_not_a_panic() {
        let result = MpvPlayer::open(Path::new("no-existe/libmpv-2.dll"));
        assert!(
            matches!(result, Err(PlayerError::Unavailable(_))),
            "{:?}",
            result.err()
        );
    }

    #[test]
    fn the_library_path_is_absolute_by_default_or_from_the_variable() {
        // La variable se lee del entorno del proceso; esta prueba no la modifica.
        if std::env::var_os(LIBRARY_VAR).is_none() {
            assert!(default_library_path().ends_with(LIBRARY_FILE));
        }
    }
}
