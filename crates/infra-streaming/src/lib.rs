//! Motor de torrents integrado (AD-34) sobre `librqbit`, para el puerto `TorrentEngine`.
//!
//! Todo corre dentro del proceso: sin servidor HTTP y sin puertos TCP de escucha
//! (`listen: None`); el DHT usa un puerto UDP que elige el sistema. Los datos descargados van
//! a `data_dir`, que se borra al crear el motor y al apagarlo (CA-07.3).

use application::{MediaSource, TorrentEngine, TorrentError};
use domain::TorrentFile;
use librqbit::api::TorrentIdOrHash;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, DhtSessionConfig, Session, SessionOptions,
};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeek, AsyncSeekExt};
use tokio::runtime::{Handle, Runtime};
use tokio::sync::{Notify, watch};

/// Espera máxima a conocer el contenido de un torrent (sus metadatos) por DHT y trackers.
const OPEN_TIMEOUT: Duration = Duration::from_secs(60);
/// Hilos del runtime del motor: el equipo de referencia tiene 2 núcleos (AD-30).
const WORKERS: usize = 2;
const SHUTDOWN_WAIT: Duration = Duration::from_secs(5);

struct Running {
    runtime: Runtime,
    session: Arc<Session>,
    /// Al soltar el emisor se despiertan todas las aperturas y lecturas pendientes.
    stop: watch::Sender<()>,
    users: Arc<Users>,
}

/// Motor de torrents de `librqbit`. Apagado al crearse (CA-07.5).
pub struct RqbitEngine {
    data_dir: PathBuf,
    running: Mutex<Option<Running>>,
}

impl RqbitEngine {
    /// `data_dir` es solo del motor: se borra entero al crear el motor y al apagarlo.
    pub fn new(data_dir: PathBuf) -> Self {
        remove_dir(&data_dir);
        Self {
            data_dir,
            running: Mutex::new(None),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn remove_dir(dir: &Path) {
    if dir.exists()
        && let Err(error) = std::fs::remove_dir_all(dir)
    {
        tracing::warn!(%error, "no se pudieron borrar los datos de torrents");
    }
}

/// Sin escucha TCP, sin descubrimiento local por multidifusión y sin nada guardado entre
/// sesiones (AD-34, RNF-05.1).
fn session_options() -> SessionOptions {
    SessionOptions {
        dht: Some(DhtSessionConfig {
            bootstrap_addrs: None,
            port: None,
            persistence: None,
        }),
        listen: None,
        persistence: None,
        fastresume: false,
        disable_local_service_discovery: true,
        ..SessionOptions::default()
    }
}

impl TorrentEngine for RqbitEngine {
    fn is_on(&self) -> bool {
        lock(&self.running).is_some()
    }

    fn turn_on(&self) -> Result<(), TorrentError> {
        let mut running = lock(&self.running);
        if running.is_some() {
            return Ok(());
        }
        let start = |e: &dyn std::fmt::Display| TorrentError::Start(e.to_string());
        std::fs::create_dir_all(&self.data_dir).map_err(|e| start(&e))?;
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(WORKERS)
            .enable_all()
            .thread_name("vttvbox-torrents")
            .build()
            .map_err(|e| start(&e))?;
        let session = runtime
            .block_on(Session::new_with_opts(
                self.data_dir.clone(),
                session_options(),
            ))
            .map_err(|e| start(&format!("{e:#}")))?;
        tracing::info!("motor de torrents encendido");
        let users = Users::new(runtime.handle().clone(), &session);
        *running = Some(Running {
            runtime,
            session,
            stop: watch::channel(()).0,
            users,
        });
        Ok(())
    }

    fn turn_off(&self) {
        // La siguiente sesión no puede reutilizar el directorio hasta terminar el borrado.
        let mut slot = lock(&self.running);
        let Some(running) = slot.take() else {
            return;
        };
        running.users.shutdown(running.stop);
        drop(running.users);
        running.runtime.block_on(running.session.stop());
        drop(running.session);
        running.runtime.shutdown_timeout(SHUTDOWN_WAIT);
        remove_dir(&self.data_dir);
        tracing::info!("motor de torrents apagado");
    }

    fn open(&self, file: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError> {
        let (runtime, session, stopped, lease) = {
            let running = lock(&self.running);
            let running = running.as_ref().ok_or(TorrentError::Off)?;
            (
                running.runtime.handle().clone(),
                running.session.clone(),
                running.stop.subscribe(),
                running.users.reserve(&file.info_hash),
            )
        };
        let source = TorrentSource::open(
            runtime,
            stopped,
            lease,
            OPEN_TIMEOUT,
            open_file(&session, file),
        )?;
        Ok(Box::new(source))
    }
}

/// `magnet:?xt=urn:btih:<hash>&tr=<tracker>…`. El hash ya viene validado por el adaptador de
/// addons; los trackers se codifican.
fn magnet(file: &TorrentFile) -> String {
    let mut magnet = format!("magnet:?xt=urn:btih:{}", file.info_hash);
    for tracker in &file.trackers {
        magnet.push_str("&tr=");
        magnet.extend(url::form_urlencoded::byte_serialize(tracker.as_bytes()));
    }
    magnet
}

const VIDEO: &[&str] = &[
    "3gp", "avi", "flv", "m2ts", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "mts", "ogm", "ogv",
    "ts", "vob", "webm", "wmv",
];
/// Lo que Windows u otro sistema ejecuta. Un torrent de video no necesita traer nada de esto.
const PROGRAMS: &[&str] = &[
    "apk", "bat", "cmd", "com", "cpl", "exe", "hta", "jar", "js", "jse", "lnk", "msi", "msp",
    "pif", "ps1", "reg", "scr", "vbe", "vbs", "wsf", "wsh",
];

fn has_extension(path: &Path, list: &[&str]) -> bool {
    // Windows descarta los puntos y espacios finales: «a.exe. » abre `a.exe`.
    let name = path.to_string_lossy();
    name.trim_end_matches(['.', ' '])
        .rsplit_once('.')
        .is_some_and(|(_, ext)| list.iter().any(|known| ext.eq_ignore_ascii_case(known)))
}

/// Nombre de un archivo del torrent apto para un mensaje: lo elige quien publica el torrent.
fn shown(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    name.chars()
        // Sin controles ni marcas de dirección, que disfrazan la extensión.
        .filter(|c| {
            !c.is_control() && !matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
        .take(80)
        .collect()
}

/// Archivo a abrir (el que pide el addon o, sin `fileIdx`, el video más grande) y, si el
/// torrent trae programas, el aviso. Lo que no es un video no se abre.
fn choose(
    files: &[(PathBuf, u64)],
    wanted: Option<u32>,
) -> Result<(usize, Option<String>), TorrentError> {
    let fail = |why: String| TorrentError::Open(why);
    let index = match wanted {
        Some(wanted) => {
            let index = usize::try_from(wanted).unwrap_or(usize::MAX);
            let (path, _) = files
                .get(index)
                .ok_or_else(|| fail("el torrent no tiene el archivo que pide el addon".into()))?;
            if !has_extension(path, VIDEO) {
                return Err(fail(format!("«{}» no es un archivo de video", shown(path))));
            }
            index
        }
        None => files
            .iter()
            .enumerate()
            .filter(|(_, (path, _))| has_extension(path, VIDEO))
            .max_by_key(|&(i, (_, len))| (*len, std::cmp::Reverse(i)))
            .map(|(i, _)| i)
            .ok_or_else(|| fail("el torrent no tiene ningún archivo de video".into()))?,
    };
    let mut programs = files
        .iter()
        .filter(|(path, _)| has_extension(path, PROGRAMS));
    let warning = programs.next().map(|(first, _)| {
        let others = match programs.count() {
            0 => String::new(),
            n => format!(" y {n} más"),
        };
        format!(
            "Fuente sospechosa: el torrent incluye programas ({}{others}).",
            shown(first)
        )
    });
    Ok((index, warning))
}

trait ReadSeek: AsyncRead + AsyncSeek + Unpin + Send {}
impl<T: AsyncRead + AsyncSeek + Unpin + Send> ReadSeek for T {}

/// Flujo de un archivo, su tamaño y el aviso sobre el torrent, si lo hay.
type Opened = (Box<dyn ReadSeek>, u64, Option<String>);

async fn open_file(session: &Arc<Session>, file: &TorrentFile) -> Result<Opened, TorrentError> {
    let open = |e: &dyn std::fmt::Display| TorrentError::Open(e.to_string());
    // Primero solo los metadatos: se decide por los nombres antes de descargar o crear nada.
    let listed = session
        .add_torrent(
            AddTorrent::from_url(magnet(file)),
            Some(AddTorrentOptions {
                list_only: true,
                ..AddTorrentOptions::default()
            }),
        )
        .await
        .map_err(|e| open(&format!("{e:#}")))?;
    let AddTorrentResponse::ListOnly(listed) = listed else {
        return Err(open(&"respuesta inesperada al listar el torrent"));
    };
    let files: Vec<_> = listed
        .info
        .iter_file_details()
        .map(|details| (details.filename.to_pathbuf(), details.len))
        .collect();
    let (index, warning) = choose(&files, file.file_index)?;
    // Con los metadatos y los pares ya conocidos no hay que volver a buscarlos.
    let added = session
        .add_torrent(
            AddTorrent::from_bytes(listed.torrent_bytes),
            Some(AddTorrentOptions {
                only_files: Some(vec![index]),
                overwrite: true,
                initial_peers: Some(listed.seen_peers),
                ..AddTorrentOptions::default()
            }),
        )
        .await
        .map_err(|e| open(&format!("{e:#}")))?;
    let handle = added
        .into_handle()
        .ok_or_else(|| open(&"el torrent no se añadió"))?;
    let stream = handle
        .stream(index)
        .await
        .map_err(|e| open(&format!("{e:#}")))?;
    let size = stream.len();
    Ok((Box::new(stream), size, warning))
}

#[derive(Default)]
struct Cancel {
    cancelled: AtomicBool,
    notify: Notify,
}

/// librqbit comparte el mismo torrent por hash, incluso entre archivos distintos.
/// Se cuenta desde antes del alta para cubrir errores y plazos vencidos tras el alta.
struct Users {
    counts: Mutex<HashMap<String, usize>>,
    delete: Box<dyn Fn(&str) + Send + Sync>,
}

impl Users {
    fn new(runtime: Handle, session: &Arc<Session>) -> Arc<Self> {
        // Una fuente que mpv aún no ha soltado no debe mantener viva la sesión apagada.
        let session = Arc::downgrade(session);
        Arc::new(Self {
            counts: Mutex::default(),
            delete: Box::new(move |hash| {
                let Some(session) = session.upgrade() else {
                    return;
                };
                let Ok(id @ TorrentIdOrHash::Hash(_)) = TorrentIdOrHash::try_from(hash) else {
                    return;
                };
                // Si la apertura falló antes del alta, no hay nada que quitar.
                if let Some(handle) = session.get(id)
                    && let Err(error) = runtime.block_on(session.delete(handle.id().into(), true))
                {
                    tracing::warn!(error = format!("{error:#}"), "no se pudo quitar un torrent");
                }
            }),
        })
    }

    fn reserve(self: &Arc<Self>, hash: &str) -> Lease {
        let hash = hash.to_ascii_lowercase();
        *lock(&self.counts).entry(hash.clone()).or_default() += 1;
        Lease {
            users: self.clone(),
            hash,
        }
    }

    fn shutdown(&self, stop: watch::Sender<()>) {
        // Espera cualquier borrado en curso antes de despertar a los lectores.
        // Desde aquí se limpia la sesión entera, sin borrados por archivo.
        lock(&self.counts).clear();
        drop(stop);
    }
}

struct Lease {
    users: Arc<Users>,
    hash: String,
}

impl Drop for Lease {
    fn drop(&mut self) {
        // Se mantiene el candado hasta terminar el borrado para que otra apertura
        // no reciba de librqbit el torrent que se está quitando.
        let mut counts = lock(&self.users.counts);
        let Some(count) = counts.get_mut(&self.hash) else {
            return;
        };
        *count -= 1;
        if *count == 0 {
            counts.remove(&self.hash);
            (self.users.delete)(&self.hash);
        }
    }
}

/// Archivo de un torrent leído mientras se descarga. Las lecturas esperan a que lleguen las
/// piezas que faltan, salvo que se cancelen o se apague el motor. Al soltar el último
/// archivo de un torrent se quitan el torrent y sus datos.
///
/// Se usa desde hilos que no son del runtime (el de mpv), así que `block_on` es válido.
struct TorrentSource {
    runtime: Handle,
    stream: Box<dyn ReadSeek>,
    size: u64,
    warning: Option<String>,
    stopped: watch::Receiver<()>,
    cancel: Arc<Cancel>,
    // Se suelta después de cerrar el archivo.
    _lease: Lease,
}

fn interrupted() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "lectura cancelada")
}

impl TorrentSource {
    fn open(
        runtime: Handle,
        mut stopped: watch::Receiver<()>,
        lease: Lease,
        timeout: Duration,
        open_file: impl Future<Output = Result<Opened, TorrentError>>,
    ) -> Result<Self, TorrentError> {
        // La reserva vive fuera de block_on. Si falla la apertura, su destructor
        // puede entrar en el runtime para quitar el torrent sin anidar block_on.
        let (stream, size, warning) = runtime.block_on(async {
            tokio::select! {
                biased;
                _ = stopped.changed() => Err(TorrentError::Off),
                result = async { tokio::time::timeout(timeout, open_file).await } =>
                    result.map_err(|_| TorrentError::Open("no se encontró el torrent a tiempo".into()))?,
            }
        })?;
        Ok(Self {
            runtime,
            stream,
            size,
            warning,
            stopped,
            cancel: Arc::default(),
            _lease: lease,
        })
    }

    fn usable(&self) -> io::Result<()> {
        if self.stopped.has_changed().is_err() {
            return Err(io::Error::other("el motor de torrents está apagado"));
        }
        if self.cancel.cancelled.load(Ordering::SeqCst) {
            return Err(interrupted());
        }
        Ok(())
    }
}

impl MediaSource for TorrentSource {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.usable()?;
        let (stream, cancel, stopped) = (&mut self.stream, &self.cancel, &mut self.stopped);
        self.runtime.block_on(async {
            tokio::select! {
                biased;
                _ = stopped.changed() => Err(interrupted()),
                () = cancel.notify.notified() => Err(interrupted()),
                read = stream.read(buf) => read,
            }
        })
    }

    fn seek(&mut self, offset: u64) -> io::Result<u64> {
        self.usable()?;
        let (stream, stopped) = (&mut self.stream, &mut self.stopped);
        self.runtime.block_on(async {
            tokio::select! {
                biased;
                _ = stopped.changed() => Err(interrupted()),
                position = stream.seek(io::SeekFrom::Start(offset)) => position,
            }
        })
    }

    fn size(&self) -> Option<u64> {
        Some(self.size)
    }

    fn warning(&self) -> Option<String> {
        self.warning.clone()
    }

    fn canceller(&self) -> Box<dyn Fn() + Send + Sync> {
        let cancel = self.cancel.clone();
        Box::new(move || {
            cancel.cancelled.store(true, Ordering::SeqCst);
            // `notify_one` guarda el aviso si todavía no hay una lectura esperando.
            cancel.notify.notify_one();
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::pin::Pin;
    use std::sync::mpsc;
    use std::task::{Context, Poll};
    use tokio::io::ReadBuf;

    fn runtime() -> Runtime {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_time()
            .build()
            .unwrap()
    }

    fn fake_users() -> (Arc<Users>, mpsc::Receiver<String>) {
        let (tx, rx) = mpsc::channel();
        let users = Users {
            counts: Mutex::default(),
            delete: Box::new(move |hash| tx.send(hash.to_owned()).unwrap()),
        };
        (Arc::new(users), rx)
    }

    struct Waiting(mpsc::Sender<()>);

    impl AsyncRead for Waiting {
        fn poll_read(
            self: Pin<&mut Self>,
            _: &mut Context<'_>,
            _: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            self.0.send(()).unwrap();
            Poll::Pending
        }
    }

    impl AsyncSeek for Waiting {
        fn start_seek(self: Pin<&mut Self>, _: io::SeekFrom) -> io::Result<()> {
            Ok(())
        }

        fn poll_complete(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<u64>> {
            Poll::Pending
        }
    }

    #[test]
    fn stopping_wakes_a_read_already_waiting_for_a_piece() {
        let runtime = runtime();
        let (users, _deleted) = fake_users();
        let (stop, stopped) = watch::channel(());
        let (started, reading) = mpsc::channel();
        let (done, finished) = mpsc::channel();
        let mut source = TorrentSource::open(
            runtime.handle().clone(),
            stopped,
            users.reserve("a"),
            OPEN_TIMEOUT,
            async { Ok((Box::new(Waiting(started)) as Box<dyn ReadSeek>, 1, None)) },
        )
        .unwrap();
        let reader = std::thread::spawn(move || {
            done.send(source.read(&mut [0])).unwrap();
        });
        reading.recv_timeout(SHUTDOWN_WAIT).unwrap();
        drop(stop);
        let error = finished.recv_timeout(SHUTDOWN_WAIT).unwrap().unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::Interrupted);
        reader.join().unwrap();
    }

    #[test]
    fn shutdown_cancels_an_open_without_deleting_twice() {
        let runtime = runtime();
        let (users, deleted) = fake_users();
        let (stop, stopped) = watch::channel(());
        let result = TorrentSource::open(
            runtime.handle().clone(),
            stopped,
            users.reserve("a"),
            SHUTDOWN_WAIT,
            async {
                users.shutdown(stop);
                std::future::pending().await
            },
        );
        assert_eq!(result.err(), Some(TorrentError::Off));
        assert!(deleted.try_recv().is_err());
    }

    #[test]
    fn an_error_or_timeout_after_adding_a_torrent_releases_it() {
        let runtime = runtime();
        let (users, deleted) = fake_users();
        let (_stop, stopped) = watch::channel(());
        let failure = TorrentError::Open("falló la inicialización".into());
        let result = TorrentSource::open(
            runtime.handle().clone(),
            stopped.clone(),
            users.reserve("a"),
            OPEN_TIMEOUT,
            async { Err(failure.clone()) },
        );
        assert_eq!(result.err(), Some(failure));
        assert_eq!(deleted.try_recv().unwrap(), "a");
        let result = TorrentSource::open(
            runtime.handle().clone(),
            stopped,
            users.reserve("b"),
            Duration::ZERO,
            std::future::pending(),
        );
        assert!(matches!(result, Err(TorrentError::Open(_))));
        assert_eq!(deleted.try_recv().unwrap(), "b");
        assert!(lock(&users.counts).is_empty());
    }

    #[test]
    fn a_stale_open_cannot_remove_the_new_playback_of_the_same_torrent() {
        let runtime = runtime();
        let (users, deleted) = fake_users();
        let (_stop, stopped) = watch::channel(());
        let first = users.reserve("ABC");
        let second = users.reserve("abc");
        let open = |lease| {
            TorrentSource::open(
                runtime.handle().clone(),
                stopped.clone(),
                lease,
                OPEN_TIMEOUT,
                async {
                    Ok((
                        Box::new(io::Cursor::new([42u8])) as Box<dyn ReadSeek>,
                        1,
                        None,
                    ))
                },
            )
            .unwrap()
        };
        let mut current = open(second);
        drop(open(first));
        assert!(deleted.try_recv().is_err());
        let mut buf = [0];
        assert_eq!(current.read(&mut buf).unwrap(), 1);
        assert_eq!(buf, [42]);
        drop(current);
        assert_eq!(deleted.try_recv().unwrap(), "abc");
        assert!(deleted.try_recv().is_err());
    }

    fn file(trackers: &[&str], file_index: Option<u32>) -> TorrentFile {
        TorrentFile {
            info_hash: "0123456789abcdef0123456789abcdef01234567".into(),
            file_index,
            trackers: trackers.iter().map(|t| (*t).to_owned()).collect(),
        }
    }

    #[test]
    fn the_magnet_carries_the_hash_and_encoded_trackers() {
        let magnet = magnet(&file(&["udp://t.example:1337/announce?a=b&c"], None));
        assert_eq!(
            magnet,
            "magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567\
             &tr=udp%3A%2F%2Ft.example%3A1337%2Fannounce%3Fa%3Db%26c"
        );
    }

    fn files(names: &[(&str, u64)]) -> Vec<(PathBuf, u64)> {
        names
            .iter()
            .map(|(n, len)| (PathBuf::from(n), *len))
            .collect()
    }

    #[test]
    fn without_an_index_the_largest_video_is_chosen_and_ties_go_to_the_first() {
        let list = files(&[
            ("a.MKV", 10),
            ("b.mp4", 300),
            ("setup.zip", 900),
            ("c.mp4", 300),
        ]);
        assert_eq!(choose(&list, None), Ok((1, None)));
        assert!(choose(&files(&[("leeme.txt", 5)]), None).is_err());
        assert!(choose(&[], None).is_err());
    }

    #[test]
    fn a_file_that_is_not_a_video_is_never_opened() {
        let list = files(&[("peli.mkv", 9), ("peli.mkv.exe", 900), ("x.mp4.lnk", 1)]);
        for index in [1, 2, 7] {
            assert!(
                matches!(choose(&list, Some(index)), Err(TorrentError::Open(_))),
                "{index}"
            );
        }
    }

    #[test]
    fn programs_in_the_torrent_raise_a_warning_with_a_safe_name() {
        let list = files(&[
            ("peli.mkv", 9),
            ("d/Codec\u{202e}4pm.EXE. ", 1),
            ("leeme.scr", 1),
        ]);
        let (index, warning) = choose(&list, Some(0)).unwrap();
        assert_eq!(index, 0);
        assert_eq!(
            warning.as_deref(),
            Some("Fuente sospechosa: el torrent incluye programas (Codec4pm.EXE.  y 1 más).")
        );
    }

    #[test]
    fn a_new_engine_is_off_and_removes_old_torrent_data() {
        let dir = std::env::temp_dir().join(format!("vttvbox-torrents-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("viejo")).unwrap();
        std::fs::write(dir.join("viejo/pieza"), b"x").unwrap();
        let engine = RqbitEngine::new(dir.clone());
        assert!(!engine.is_on());
        assert!(!dir.exists());
        assert_eq!(
            engine.open(&file(&[], Some(0))).err(),
            Some(TorrentError::Off)
        );
        // Apagar un motor apagado no hace nada.
        engine.turn_off();
    }

    #[test]
    fn no_listening_port_and_nothing_persisted() {
        let options = session_options();
        assert!(options.listen.is_none());
        assert!(options.persistence.is_none());
        assert!(!options.fastresume);
        assert!(options.disable_local_service_discovery);
        let dht = options.dht.unwrap();
        assert!(dht.port.is_none() && dht.persistence.is_none());
    }
}
