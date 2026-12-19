//! Backend libmpv del puerto `Player` (AD-11, AD-24).
//!
//! Un hilo propio crea mpv y hace todas las llamadas. mpv avisa por callbacks de que hay
//! un fotograma o un evento nuevo; los callbacks solo despiertan al hilo. El dibujo es por
//! software, sincronizado con ese aviso y no con un temporizador.

mod api;

use api::{Api, Core, Event};
use application::{AudioInfo, PlaybackInfo, PlaybackState, Player, PlayerError, VideoFrame};
use std::collections::VecDeque;
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Variable de entorno con la ruta completa de la biblioteca libmpv (AD-24).
pub const LIBRARY_VAR: &str = "VTTVBOX_LIBMPV";
/// Tamaño del fotograma dibujado; mpv escala el video dentro de él y deja bandas negras.
// shortcut: tamaño fijo con render por software; la vía por GPU y el tamaño según la
// ventana quedan para después (AD-11).
const FRAME_WIDTH: u32 = 960;
const FRAME_HEIGHT: u32 = 540;
/// Cada cuánto se leen la posición y el audio, y cuánto espera el hilo sin avisos.
const POLL: Duration = Duration::from_millis(200);
const START_TIMEOUT: Duration = Duration::from_secs(10);

#[cfg(windows)]
const LIBRARY_FILE: &str = "libmpv-2.dll";
#[cfg(target_os = "macos")]
const LIBRARY_FILE: &str = "libmpv.2.dylib";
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
    ("vo", "libmpv"),
    ("hwdec", "no"),
    ("audio-client-name", "vttvBox"),
    // Lo que un HLS o un archivo de lista puede abrir además del medio: solo la red.
    // `%N%` fija la longitud del valor, porque contiene comas.
    (
        "demuxer-lavf-o",
        "protocol_whitelist=%30%http,https,tcp,tls,crypto,data",
    ),
];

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

enum Command {
    Load(String),
    Pause(bool),
    Stop,
    Quit,
}

#[derive(Default)]
struct Signal {
    commands: VecDeque<Command>,
    render: bool,
    events: bool,
}

#[derive(Default)]
struct Shared {
    signal: Mutex<Signal>,
    wake: Condvar,
    frame: Mutex<Option<VideoFrame>>,
    info: Mutex<PlaybackInfo>,
    notify: Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

/// Un hilo que murió con un candado tomado no deja de ser usable: los datos son simples.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl Shared {
    fn send(&self, update: impl FnOnce(&mut Signal)) {
        update(&mut lock(&self.signal));
        self.wake.notify_one();
    }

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
    shared: Arc<Shared>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl MpvPlayer {
    /// Carga la biblioteca de `default_library_path()`.
    pub fn open_default() -> Result<Self, PlayerError> {
        Self::open(&default_library_path())
    }

    /// Carga libmpv de `library` e inicia el hilo del reproductor. No entra en pánico si la
    /// biblioteca falta: devuelve un error para mostrarlo.
    pub fn open(library: &Path) -> Result<Self, PlayerError> {
        let unavailable = PlayerError::Unavailable;
        let api = Api::load(library).map_err(unavailable)?;
        let shared = Arc::new(Shared::default());
        let (started_tx, started) = mpsc::channel();
        let thread = std::thread::Builder::new()
            .name("vttvbox-mpv".into())
            .spawn({
                let shared = shared.clone();
                move || run(api, shared, started_tx)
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

impl Player for MpvPlayer {
    fn load(&self, url: &str) -> Result<(), PlayerError> {
        check_url(url)?;
        *lock(&self.shared.frame) = None;
        self.shared.set_state(PlaybackState::Loading);
        self.shared
            .send(|s| s.commands.push_back(Command::Load(url.to_owned())));
        Ok(())
    }

    fn set_paused(&self, paused: bool) {
        self.shared
            .send(|s| s.commands.push_back(Command::Pause(paused)));
    }

    fn stop(&self) {
        *lock(&self.shared.frame) = None;
        self.shared.set_state(PlaybackState::Idle);
        self.shared.send(|s| s.commands.push_back(Command::Stop));
    }

    fn info(&self) -> PlaybackInfo {
        lock(&self.shared.info).clone()
    }

    fn take_frame(&self) -> Option<VideoFrame> {
        lock(&self.shared.frame).take()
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

/// Hilo de mpv: crea el núcleo, avisa del resultado y atiende órdenes, eventos y fotogramas.
fn run(api: Arc<Api>, shared: Arc<Shared>, started: mpsc::Sender<Result<(), String>>) {
    let data = Arc::as_ptr(&shared).cast_mut().cast::<c_void>();
    let core = match Core::new(api, OPTIONS, on_wakeup, on_render_update, data) {
        Ok(core) => {
            started.send(Ok(())).ok();
            core
        }
        Err(why) => {
            started.send(Err(why)).ok();
            return;
        }
    };
    let mut last_poll = Instant::now();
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
        for command in commands {
            match command {
                Command::Quit => return,
                command => apply(&core, &shared, command),
            }
        }
        if events {
            drain_events(&core, &shared);
        }
        if render && core.frame_ready() {
            draw(&core, &shared);
        }
        if last_poll.elapsed() >= POLL {
            last_poll = Instant::now();
            refresh_info(&core, &shared);
        }
    }
}

fn apply(core: &Core, shared: &Shared, command: Command) {
    let result = match command {
        Command::Load(url) => core.command(&["loadfile", &url, "replace"]),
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
        Command::Stop => core.command(&["stop"]),
        Command::Quit => Ok(()),
    };
    if let Err(why) = result {
        tracing::warn!(%why, "mpv rechazó una orden");
        shared.set_state(PlaybackState::Failed(why));
    }
}

fn drain_events(core: &Core, shared: &Shared) {
    loop {
        match core.next_event() {
            Event::None | Event::Shutdown => return,
            Event::FileLoaded => {
                let paused = core.property("pause").as_deref() == Some("yes");
                shared.set_state(if paused {
                    PlaybackState::Paused
                } else {
                    PlaybackState::Playing
                });
            }
            Event::Ended => shared.set_state(PlaybackState::Ended),
            Event::Failed(why) => {
                tracing::warn!(%why, "mpv no pudo reproducir el medio");
                shared.set_state(PlaybackState::Failed(why));
            }
            Event::Other => {}
        }
    }
}

fn draw(core: &Core, shared: &Shared) {
    let mut bgra = vec![0u8; FRAME_WIDTH as usize * FRAME_HEIGHT as usize * 4];
    if let Err(why) = core.render_bgra(FRAME_WIDTH, FRAME_HEIGHT, &mut bgra) {
        tracing::warn!(%why, "no se pudo dibujar un fotograma");
        return;
    }
    *lock(&shared.frame) = Some(VideoFrame {
        width: FRAME_WIDTH,
        height: FRAME_HEIGHT,
        bgra,
    });
    if let Some(notify) = lock(&shared.notify).as_ref() {
        notify();
    }
}

fn refresh_info(core: &Core, shared: &Shared) {
    let number = |name| core.property(name).and_then(|v| v.parse::<f64>().ok());
    let position = number("time-pos");
    let duration = number("duration");
    let audio = core.property("current-ao").map(|output| AudioInfo {
        output,
        clock_secs: number("audio-pts"),
    });
    let mut info = lock(&shared.info);
    info.position_secs = position;
    info.duration_secs = duration;
    info.audio = audio;
}

#[cfg(test)]
mod tests {
    use super::*;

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
