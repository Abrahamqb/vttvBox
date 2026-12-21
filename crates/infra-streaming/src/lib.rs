//! Motor de torrents integrado (AD-34) sobre `librqbit`, para el puerto `TorrentEngine`.
//!
//! Todo corre dentro del proceso: sin servidor HTTP y sin puertos TCP de escucha
//! (`listen: None`); el DHT usa un puerto UDP que elige el sistema. Los datos descargados van
//! a `data_dir`, que se borra al crear el motor y al apagarlo (CA-07.3). De cada torrent solo
//! se conserva en disco una ventana que avanza con la lectura (AD-78, `cache`).

use application::{MediaSource, TorrentEngine, TorrentError};
use domain::TorrentFile;
use librqbit::api::TorrentIdOrHash;
use librqbit::storage::StorageFactoryExt;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, ConnectionOptions, DhtSessionConfig,
    ListOnlyResponse, PeerConnectionOptions, Session, SessionOptions,
};
use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeek, AsyncSeekExt};
use tokio::runtime::{Handle, Runtime};
use tokio::sync::{Notify, watch};

mod cache;
mod damaged;
mod storage;
#[cfg(test)]
mod window_tests;

use cache::{Ring, Windowed};
use damaged::{KEEP_EDGES, SKIP_AFTER, SkipDamaged};
use storage::{VideoOnlyFactory, is_video_path};

/// Espera máxima a conocer el contenido de un torrent (sus metadatos) por DHT y trackers.
const OPEN_TIMEOUT: Duration = Duration::from_secs(60);
/// Hilos del runtime del motor: el equipo de referencia tiene 2 núcleos (AD-30).
const WORKERS: usize = 2;
const SHUTDOWN_WAIT: Duration = Duration::from_secs(5);
/// Disco que ocupa como máximo un torrent si no se elige otra cosa (AD-78).
pub const DEFAULT_CACHE_LIMIT: u64 = 4 << 30;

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
    cache_limit: AtomicU64,
    /// Pares de una prueba local; con ellos no se usa el DHT.
    #[cfg(test)]
    test_peers: Vec<std::net::SocketAddr>,
}

impl RqbitEngine {
    /// `data_dir` es solo del motor: se borra entero al crear el motor y al apagarlo.
    pub fn new(data_dir: PathBuf) -> Self {
        remove_dir(&data_dir);
        Self {
            data_dir,
            running: Mutex::new(None),
            cache_limit: AtomicU64::new(DEFAULT_CACHE_LIMIT),
            #[cfg(test)]
            test_peers: Vec::new(),
        }
    }

    /// Cambia el límite de disco; vale para los torrents que se abran después.
    pub fn set_cache_limit(&self, bytes: u64) {
        self.cache_limit.store(bytes, Ordering::Relaxed);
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
        // Con la ventana llena no hay nada que pedir y el par calla (AD-78). Con los 10 s de
        // librqbit se cortaba y cada reconexión tardaba más; los clientes mandan señal de vida
        // cada 2 minutos o menos.
        connect: Some(ConnectionOptions {
            peer_opts: Some(PeerConnectionOptions {
                read_write_timeout: Some(Duration::from_secs(150)),
                keep_alive_interval: Some(Duration::from_secs(5)),
                ..PeerConnectionOptions::default()
            }),
            ..ConnectionOptions::default()
        }),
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
        #[allow(unused_mut)]
        let mut options = session_options();
        #[cfg(test)]
        if !self.test_peers.is_empty() {
            options.dht = None;
        }
        let session = runtime
            .block_on(Session::new_with_opts(self.data_dir.clone(), options))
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
        let request = Request {
            data_dir: self.data_dir.clone(),
            limit: self.cache_limit.load(Ordering::Relaxed),
            users: lease.users.clone(),
        };
        #[cfg(test)]
        let peers = self.test_peers.clone();
        #[cfg(not(test))]
        let peers = Vec::new();
        let source = TorrentSource::open(
            runtime,
            stopped,
            lease,
            OPEN_TIMEOUT,
            open_file(&session, file, request, peers),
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

/// Archivo a abrir (el que pide el addon si es un video y, si no, el video más grande) y, si el
/// torrent trae programas, el aviso. Lo que no es un video no se abre nunca (HU-40).
fn choose(
    files: &[(PathBuf, u64)],
    wanted: Option<u32>,
) -> Result<(usize, Option<String>), TorrentError> {
    let wanted = wanted.and_then(|index| usize::try_from(index).ok());
    let index = files
        .iter()
        .enumerate()
        .filter(|(_, (path, _))| is_video_path(path))
        .max_by_key(|&(i, (_, len))| (Some(i) == wanted, *len, std::cmp::Reverse(i)))
        .map(|(i, _)| i)
        .ok_or_else(|| TorrentError::Open("el torrent no tiene ningún archivo de video".into()))?;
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

/// Flujo de un archivo, su tamaño, si algún dato ha llegado dañado y el aviso sobre el torrent,
/// si lo hay.
type Opened = (Box<dyn ReadSeek>, u64, Arc<AtomicBool>, Option<String>);

/// Lo que una apertura necesita del motor para su ventana de caché.
struct Request {
    data_dir: PathBuf,
    limit: u64,
    users: Arc<Users>,
}

/// `peers` son pares ya conocidos; la aplicación no tiene ninguno.
async fn open_file(
    session: &Arc<Session>,
    file: &TorrentFile,
    request: Request,
    peers: Vec<std::net::SocketAddr>,
) -> Result<Opened, TorrentError> {
    let open = |e: &dyn std::fmt::Display| TorrentError::Open(e.to_string());
    // Primero solo los metadatos: se decide por los nombres antes de descargar o crear nada.
    let listed = session
        .add_torrent(
            AddTorrent::from_url(magnet(file)),
            Some(AddTorrentOptions {
                list_only: true,
                initial_peers: Some(peers.clone()),
                ..AddTorrentOptions::default()
            }),
        )
        .await
        .map_err(|e| open(&format!("{e:#}")))?;
    let AddTorrentResponse::ListOnly(mut listed) = listed else {
        return Err(open(&"respuesta inesperada al listar el torrent"));
    };
    listed.seen_peers.extend(peers);
    open_listed(session, file, listed, request, SKIP_AFTER, KEEP_EDGES).await
}

async fn open_listed(
    session: &Arc<Session>,
    file: &TorrentFile,
    listed: ListOnlyResponse,
    request: Request,
    wait: Duration,
    keep_edges: u64,
) -> Result<Opened, TorrentError> {
    let open = |e: &dyn std::fmt::Display| TorrentError::Open(e.to_string());
    let files: Vec<_> = listed
        .info
        .iter_file_details()
        .map(|details| (details.filename.to_pathbuf(), details.len))
        .collect();
    let (index, warning) = choose(&files, file.file_index)?;
    let file_start = listed.info.iter_file_lengths().take(index).sum();
    let piece = u64::from(listed.info.lengths().default_piece_length());
    let ring = request.users.ring(&file.info_hash, || {
        let free = fs4::available_space(&request.data_dir).map_err(|e| open(&e))?;
        let budget =
            cache::budget(request.limit, free, piece, files[index].1).map_err(|why| open(&why))?;
        let path = request.users.ring_path(&request.data_dir, &file.info_hash);
        let lengths = files.iter().map(|(_, len)| *len);
        Ring::new(path, piece, lengths, budget).map_err(|e| open(&e))
    })?;
    let added = session
        .add_torrent(
            // Con los metadatos y los pares ya conocidos no hay que volver a buscarlos.
            AddTorrent::from_bytes(listed.torrent_bytes),
            Some(AddTorrentOptions {
                // Nada se baja entero: solo se pide la ventana de cada lectura (AD-78).
                only_files: Some(Vec::new()),
                overwrite: true,
                initial_peers: Some(listed.seen_peers),
                trackers: Some(file.trackers.clone()),
                storage_factory: Some(VideoOnlyFactory(ring.clone()).boxed()),
                ..AddTorrentOptions::default()
            }),
        )
        .await
        .map_err(|e| open(&format!("{e:#}")))?;
    let handle = added
        .into_handle()
        .ok_or_else(|| open(&"el torrent no se añadió"))?;
    handle
        .wait_until_initialized()
        .await
        .map_err(|e| open(&format!("{e:#}")))?;
    let reading = ring.reading(&handle, index);
    let stream = handle
        .stream(index)
        .await
        .map_err(|e| open(&format!("{e:#}")))?;
    let size = stream.len();
    let stream = Windowed::new(stream, reading);
    let pieces = ring.damage.clone();
    let damaged = pieces.damaged.clone();
    let stream = SkipDamaged {
        inner: stream,
        pieces,
        file_start,
        size,
        wait,
        keep_edges,
        position: 0,
        skip_to: 0,
        timer: None,
    };
    Ok((Box::new(stream), size, damaged, warning))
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
    /// La caché de cada torrent abierto. Va aparte de `counts`, que se mantiene tomado
    /// mientras se quita un torrent.
    rings: Mutex<HashMap<String, Arc<Ring>>>,
    next_ring: AtomicU64,
}

impl Users {
    fn new(runtime: Handle, session: &Arc<Session>) -> Arc<Self> {
        // Una fuente que mpv aún no ha soltado no debe mantener viva la sesión apagada.
        let session = Arc::downgrade(session);
        Arc::new(Self {
            counts: Mutex::default(),
            rings: Mutex::default(),
            next_ring: AtomicU64::new(0),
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

    /// La caché del torrent, que comparten todas sus aperturas.
    fn ring(
        &self,
        hash: &str,
        create: impl FnOnce() -> Result<Arc<Ring>, TorrentError>,
    ) -> Result<Arc<Ring>, TorrentError> {
        let mut rings = lock(&self.rings);
        let hash = hash.to_ascii_lowercase();
        if let Some(ring) = rings.get(&hash) {
            return Ok(ring.clone());
        }
        let ring = create()?;
        rings.insert(hash, ring.clone());
        Ok(ring)
    }

    /// Un nombre nuevo cada vez: el anterior puede no haber terminado de borrarse.
    fn ring_path(&self, data_dir: &Path, hash: &str) -> PathBuf {
        let n = self.next_ring.fetch_add(1, Ordering::Relaxed);
        data_dir.join(format!("{}-{n}.ring", hash.to_ascii_lowercase()))
    }

    fn shutdown(&self, stop: watch::Sender<()>) {
        // Espera cualquier borrado en curso antes de despertar a los lectores.
        // Desde aquí se limpia la sesión entera, sin borrados por archivo.
        lock(&self.counts).clear();
        lock(&self.rings).clear();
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
            lock(&self.users.rings).remove(&self.hash);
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
    damaged: Arc<AtomicBool>,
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
        let (stream, size, damaged, warning) = runtime.block_on(async {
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
            damaged,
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

    fn damage_probe(&self) -> Box<dyn Fn() -> bool + Send + Sync> {
        let damaged = self.damaged.clone();
        Box::new(move || damaged.load(Ordering::Relaxed))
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
            rings: Mutex::default(),
            next_ring: AtomicU64::new(0),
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
            async {
                Ok((
                    Box::new(Waiting(started)) as Box<dyn ReadSeek>,
                    1,
                    Arc::default(),
                    None,
                ))
            },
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
                        Arc::default(),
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
    fn the_wanted_video_wins_and_anything_else_falls_back_to_the_largest_video() {
        let list = files(&[
            ("extra.mkv", 3),
            ("peli.mkv", 9),
            ("peli.mkv.exe", 900),
            ("x.mp4.lnk", 1),
            ("datos.bin", 800),
        ]);
        let opened = |wanted| choose(&list, Some(wanted)).unwrap().0;
        assert_eq!(opened(0), 0);
        for wanted in [2, 3, 4, 7] {
            assert_eq!(opened(wanted), 1, "{wanted}");
        }
        assert!(choose(&files(&[("a.mkv.exe", 5)]), Some(0)).is_err());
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

    fn files_in(dir: &Path) -> Vec<String> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            if entry.file_type().unwrap().is_dir() {
                found.extend(files_in(&entry.path()));
            } else {
                found.push(entry.file_name().into_string().unwrap());
            }
        }
        found
    }

    const PIECE: u32 = 65_536;

    fn bytes(len: u32, step: u32) -> Vec<u8> {
        (0..len)
            .map(|i| (i.wrapping_mul(step) >> 3) as u8)
            .collect()
    }

    /// Descarga real entre dos sesiones en `127.0.0.1`. `spoil` puede dañar los archivos del
    /// origen cuando ya los comprobó. Devuelve lo que dé `read` y los archivos descargados.
    fn download<T>(
        name: &str,
        files: &[(&str, &[u8])],
        spoil: impl FnOnce(&Path),
        read: impl AsyncFnOnce(Opened) -> T,
    ) -> (T, Vec<String>) {
        let root = std::env::temp_dir().join(format!("vttvbox-{name}-{}", std::process::id()));
        remove_dir(&root);
        let (seed_dir, data_dir) = (root.join("origen"), root.join("datos"));
        std::fs::create_dir_all(&seed_dir).unwrap();
        std::fs::create_dir_all(&data_dir).unwrap();
        for (name, content) in files {
            std::fs::write(seed_dir.join(name), content).unwrap();
        }
        let runtime = Runtime::new().unwrap();
        let read = runtime.block_on(async {
            let options = librqbit::CreateTorrentOptions {
                name: Some("prueba"),
                piece_length: Some(PIECE),
                ..Default::default()
            };
            let spawner = librqbit::spawn_utils::BlockingSpawner::new(1);
            let torrent = librqbit::create_torrent(&seed_dir, options, &spawner)
                .await
                .unwrap()
                .as_bytes()
                .unwrap();
            let offline = || SessionOptions {
                dht: None,
                ..session_options()
            };
            let listen = librqbit::ListenerOptions {
                listen_addr: ([127, 0, 0, 1], 0).into(),
                ipv4_only: true,
                ..Default::default()
            };
            let seeder = Session::new_with_opts(
                seed_dir.clone(),
                SessionOptions {
                    listen: Some(listen),
                    ..offline()
                },
            )
            .await
            .unwrap();
            let seed = AddTorrentOptions {
                output_folder: Some(seed_dir.to_str().unwrap().to_owned()),
                overwrite: true,
                ..Default::default()
            };
            seeder
                .add_torrent(AddTorrent::from_bytes(torrent.clone()), Some(seed))
                .await
                .unwrap()
                .into_handle()
                .unwrap()
                .wait_until_initialized()
                .await
                .unwrap();
            spoil(&seed_dir);

            let session = Session::new_with_opts(data_dir.clone(), offline())
                .await
                .unwrap();
            let list = AddTorrentOptions {
                list_only: true,
                ..Default::default()
            };
            let listed = session
                .add_torrent(AddTorrent::from_bytes(torrent), Some(list))
                .await
                .unwrap();
            let AddTorrentResponse::ListOnly(mut listed) = listed else {
                panic!("se esperaba solo la lista");
            };
            // El addon señala un archivo que no es video, si lo hay.
            let program = listed
                .info
                .iter_file_details()
                .position(|d| !is_video_path(&d.filename.to_pathbuf()));
            listed.seen_peers = vec![seeder.listen_addr().unwrap()];
            let file = file(&[], program.map(|i| i as u32));
            let request = Request {
                data_dir: data_dir.clone(),
                limit: DEFAULT_CACHE_LIMIT,
                users: Users::new(Handle::current(), &session),
            };
            let opened = open_listed(&session, &file, listed, request, Duration::from_secs(1), 0)
                .await
                .unwrap();
            tokio::time::timeout(Duration::from_secs(60), read(opened))
                .await
                .unwrap()
        });
        let found = files_in(&data_dir);
        runtime.shutdown_timeout(SHUTDOWN_WAIT);
        remove_dir(&root);
        (read, found)
    }

    /// Las piezas del video también llevan bytes del programa y del texto.
    #[test]
    fn a_program_next_to_the_video_never_reaches_the_disk() {
        let video = bytes(200_000, 7);
        let files: [(&str, &[u8]); 3] = [
            ("a-instalador.exe", &bytes(90_000, 11)),
            ("b-video.mkv", &video),
            ("c-leeme.txt", &bytes(20_000, 13)),
        ];
        let ((read, damaged, warning), found) = download(
            "solo-video",
            &files,
            |_| (),
            async |(mut stream, size, damaged, warning)| {
                assert_eq!(size, 200_000);
                let mut read = Vec::new();
                stream.read_to_end(&mut read).await.unwrap();
                (read, damaged.load(Ordering::Relaxed), warning)
            },
        );
        assert!(read == video, "el video llega entero");
        assert!(!damaged);
        assert!(warning.unwrap().contains("a-instalador.exe"));
        // En disco solo está la caché (AD-78), y puede haberse borrado ya al cerrarse.
        assert!(
            found.iter().all(|name| name.ends_with(".ring")),
            "{found:?}"
        );
    }

    /// El único origen manda mal la segunda pieza: se entregan ceros, nunca sus datos.
    #[test]
    fn a_damaged_piece_is_skipped_and_reported() {
        let video = bytes(PIECE * 4, 7);
        let piece = PIECE as usize;
        let ((read, damaged), _) = download(
            "pieza-danada",
            &[("video.mkv", &video)],
            |dir| {
                use std::io::{Seek, Write};
                let mut file = std::fs::OpenOptions::new()
                    .write(true)
                    .open(dir.join("video.mkv"))
                    .unwrap();
                file.seek(io::SeekFrom::Start(PIECE.into())).unwrap();
                file.write_all(&[0xAA; 1000]).unwrap();
            },
            async |(mut stream, _, damaged, _)| {
                let mut read = vec![1; piece * 2];
                stream.read_exact(&mut read).await.unwrap();
                (read, damaged.load(Ordering::Relaxed))
            },
        );
        assert!(read[..piece] == video[..piece], "la primera llega bien");
        assert!(read[piece..].iter().all(|&b| b == 0), "la dañada se salta");
        assert!(damaged);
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
