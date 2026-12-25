//! Ventana de caché de extremo a extremo (AD-78, HU-43): dos sembradores en `127.0.0.1` y el
//! motor de la aplicación como cliente. Las que escriben varios GiB van con `--ignored`.
//!
//! `VTTV_WINDOW_DIR` (carpeta de trabajo), `VTTV_SIZE_MB`, `VTTV_LIMIT_MB` y `VTTV_PIECE_KB`
//! cambian el escenario.

use super::*;
use librqbit::spawn_utils::BlockingSpawner;
use librqbit::{CreateTorrentOptions, ListenerMode, ListenerOptions, create_torrent};
use std::fs::File;
use std::io::{Read, Seek, Write};
use std::net::{Ipv4Addr, SocketAddr};
use std::time::Instant;

const MIB: u64 = 1 << 20;
static CLOCK: std::sync::LazyLock<Instant> = std::sync::LazyLock::new(Instant::now);

fn number(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

fn work_dir(name: &str) -> PathBuf {
    let base = std::env::var_os("VTTV_WINDOW_DIR")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join(name);
    remove_dir(&base);
    std::fs::create_dir_all(&base).unwrap();
    base
}

/// Bytes pseudoaleatorios: ninguna pieza se parece a otra.
fn write_random(path: &Path, len: u64, seed: u64) {
    let mut file = File::create(path).unwrap();
    let mut block = vec![0u8; MIB as usize];
    let mut x = seed | 1;
    let mut left = len;
    while left > 0 {
        for word in block.as_chunks_mut::<8>().0 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            *word = x.to_le_bytes();
        }
        let n = left.min(MIB);
        file.write_all(&block[..n as usize]).unwrap();
        left -= n;
    }
}

struct Seeder {
    runtime: Runtime,
    session: Arc<Session>,
    addr: SocketAddr,
}

impl Seeder {
    fn new(source: &Path, torrent: &[u8]) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let session = runtime
            .block_on(Session::new_with_opts(
                source.to_owned(),
                SessionOptions {
                    dht: None,
                    listen: Some(ListenerOptions {
                        mode: ListenerMode::TcpOnly,
                        listen_addr: (Ipv4Addr::LOCALHOST, 0).into(),
                        ..ListenerOptions::default()
                    }),
                    disable_local_service_discovery: true,
                    ..SessionOptions::default()
                },
            ))
            .unwrap();
        runtime.block_on(async {
            let added = session
                .add_torrent(
                    AddTorrent::from_bytes(torrent.to_vec()),
                    Some(AddTorrentOptions {
                        overwrite: true,
                        output_folder: Some(source.to_string_lossy().into_owned()),
                        ..AddTorrentOptions::default()
                    }),
                )
                .await
                .unwrap();
            added
                .into_handle()
                .unwrap()
                .wait_until_completed()
                .await
                .unwrap();
        });
        let port = session.listen_addr().unwrap().port();
        Self {
            runtime,
            session,
            addr: (Ipv4Addr::LOCALHOST, port).into(),
        }
    }

    fn stop(self) {
        self.runtime.block_on(self.session.stop());
        self.runtime.shutdown_timeout(SHUTDOWN_WAIT);
    }
}

/// Lo que ocupan los archivos de la caché, muestreado mientras dura la prueba.
struct Peak {
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<u64>>,
}

fn used(dir: &Path) -> u64 {
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| std::fs::metadata(e.path()).ok())
        // Una carpeta mide 0 en Windows y más que eso en Linux: solo cuentan los archivos.
        .filter(std::fs::Metadata::is_file)
        .map(|m| m.len())
        .sum()
}

impl Peak {
    fn watch(dir: PathBuf) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let thread = std::thread::spawn(move || {
            let mut peak = 0;
            while !flag.load(Ordering::Relaxed) {
                peak = peak.max(used(&dir));
                std::thread::sleep(Duration::from_millis(50));
            }
            peak
        });
        Self {
            stop,
            thread: Some(thread),
        }
    }

    fn finish(mut self) -> u64 {
        self.stop.store(true, Ordering::Relaxed);
        self.thread.take().unwrap().join().unwrap()
    }
}

/// Lee `len` bytes desde `from` comparándolos con el original y devuelve cuánto tardó el
/// primer MiB.
fn check(source: &mut dyn MediaSource, original: &mut File, from: u64, len: u64) -> Duration {
    let size = source.size().unwrap();
    let start = Instant::now();
    let mut first = None;
    source.seek(from).unwrap();
    original.seek(io::SeekFrom::Start(from)).unwrap();
    let mut got = vec![0u8; MIB as usize];
    let mut want = vec![0u8; MIB as usize];
    let end = (from + len).min(size);
    let mut at = from;
    while at < end {
        let n = (end - at).min(MIB) as usize;
        let mut filled = 0;
        let began = Instant::now();
        while filled < n {
            let read = source.read(&mut got[filled..n]).unwrap();
            assert!(read > 0, "fin antes de tiempo en {at}");
            filled += read;
        }
        if began.elapsed() > Duration::from_secs(1) {
            eprintln!(
                "  PAUSA en {at} ({} MiB) de {:?} en t={:?}",
                at / MIB,
                began.elapsed(),
                CLOCK.elapsed()
            );
        }
        original.read_exact(&mut want[..n]).unwrap();
        assert!(got[..n] == want[..n], "datos distintos cerca de {at}");
        at += n as u64;
        first.get_or_insert_with(|| start.elapsed());
    }
    first.unwrap_or_default()
}

/// Una lectura colgada no falla sola: se corta la prueba.
fn watchdog(limit: Duration) -> mpsc::Sender<()> {
    let (done, waiting) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        if waiting.recv_timeout(limit) == Err(mpsc::RecvTimeoutError::Timeout) {
            eprintln!("la prueba de la ventana se ha colgado");
            std::process::exit(2);
        }
    });
    done
}

use std::sync::mpsc;

#[test]
#[ignore = "escribe varios GiB; prueba de AD-78"]
fn a_large_torrent_is_watched_within_the_disk_limit() {
    let size = number("VTTV_SIZE_MB", 10 * 1024) * MIB;
    let limit = number("VTTV_LIMIT_MB", 4 * 1024) * MIB;
    let _ = *CLOCK;
    let piece = number("VTTV_PIECE_KB", 4 * 1024) * 1024;
    let _guard = watchdog(Duration::from_secs(number("VTTV_TIMEOUT_S", 900)));

    let work = work_dir("vttvbox-window");
    let source = work.join("source");
    std::fs::create_dir_all(&source).unwrap();
    // El archivo impar de delante deja las piezas del video sin alinear.
    write_random(&source.join("a-notas.bin"), 1_234_567, 7);
    let video = source.join("b-video.mkv");
    write_random(&video, size, 99);

    let seed_runtime = tokio::runtime::Runtime::new().unwrap();
    let torrent = seed_runtime.block_on(async {
        create_torrent(
            &source,
            CreateTorrentOptions {
                piece_length: Some(u32::try_from(piece).unwrap()),
                ..CreateTorrentOptions::default()
            },
            &BlockingSpawner::new(4),
        )
        .await
        .unwrap()
    });
    let bytes = torrent.as_bytes().unwrap();
    let first = Seeder::new(&source, &bytes);
    let second = Seeder::new(&source, &bytes);

    let data = work.join("data");
    let mut engine = RqbitEngine::new(data.clone());
    engine.test_peers = vec![first.addr, second.addr];
    engine.set_cache_limit(limit);
    engine.turn_on().unwrap();
    let wanted = TorrentFile {
        info_hash: torrent.info_hash().as_string(),
        file_index: None,
        trackers: Vec::new(),
    };
    let peak = Peak::watch(data.clone());
    let mut original = File::open(&video).unwrap();

    let start = Instant::now();
    let mut player = engine.open(&wanted).unwrap();
    assert_eq!(player.size(), Some(size));
    check(&mut *player, &mut original, 0, 4 * MIB);
    println!("arranque: {:?}", start.elapsed());

    // Sin leer más, la descarga se para al llenar la ventana.
    std::thread::sleep(Duration::from_secs(15));
    println!("en reposo tras arrancar: {} MiB", used(&data) / MIB);

    let tail = size - 4 * MIB;
    for (name, at) in [
        ("adelante (dentro de la ventana)", size / 10),
        ("adelante (fuera de la ventana)", size * 6 / 10),
        ("atrás (ya borrado)", size * 2 / 10),
        ("al final", tail),
        ("de vuelta", size * 2 / 10 + 4 * MIB),
    ] {
        let took = check(&mut *player, &mut original, at, 32 * MIB);
        println!("salto {name}: {took:?}; en disco {} MiB", used(&data) / MIB);
    }

    let took = check(&mut *player, &mut original, 0, size);
    println!("de principio a fin: primer MiB en {took:?}");
    let took = check(&mut *player, &mut original, 0, 16 * MIB);
    println!("vuelta al principio tras verlo entero: {took:?}");
    let took = check(&mut *player, &mut original, size / 2, 16 * MIB);
    println!("atrás a la mitad (ya borrada): {took:?}");
    let back = size / 2 + 16 * MIB - limit / 16;
    let took = check(&mut *player, &mut original, back, MIB);
    println!("atrás dentro del margen: {took:?}");

    // Dos lecturas del mismo torrent, en sitios distintos.
    eprintln!("abriendo la segunda lectura t={:?}", CLOCK.elapsed());
    let mut other = engine.open(&wanted).unwrap();
    eprintln!("segunda lectura abierta t={:?}", CLOCK.elapsed());
    let mut second_original = File::open(&video).unwrap();
    let step = (size / 8).min(256 * MIB);
    for i in 0..8 {
        check(
            &mut *player,
            &mut original,
            size / 10 + i * step / 8,
            step / 8,
        );
        check(
            &mut *other,
            &mut second_original,
            size * 7 / 10 + i * step / 8,
            step / 8,
        );
    }
    println!("dos lecturas: bien; en disco {} MiB", used(&data) / MIB);
    drop(other);

    // Cae un sembrador con piezas a medias y se sigue.
    first.stop();
    let took = check(
        &mut *player,
        &mut original,
        size / 3,
        512 * MIB.min(size / 8),
    );
    println!("salto sin un sembrador: {took:?}");

    let peak = peak.finish();
    println!(
        "tamaño {} MiB, pieza {} KiB, límite {} MiB, máximo en disco {} MiB ({peak} bytes)",
        size / MIB,
        piece / 1024,
        limit / MIB,
        peak / MIB,
    );
    let tolerance = 8 * piece;
    assert!(peak <= limit + tolerance, "se pasó del límite: {peak}");

    drop(player);
    gone(&data);
    engine.turn_off();
    assert!(!data.exists());
    second.stop();
    remove_dir(&work);
}

/// Sintel (Blender Foundation, CC BY), permitido por el usuario el 2026-12-20: se baja entero
/// como referencia y después se ve con una ventana menor que el archivo.
#[test]
#[ignore = "usa la red de torrents; prueba de AD-78"]
fn sintel_is_watched_through_a_window_smaller_than_the_file() {
    let _guard = watchdog(Duration::from_secs(number("VTTV_TIMEOUT_S", 900)));
    let limit = number("VTTV_LIMIT_MB", 48) * MIB;
    let wanted = TorrentFile {
        info_hash: "08ada5a7a6183aae1e09d831df6748d566095a10".into(),
        file_index: None,
        trackers: [
            "udp://tracker.opentrackr.org:1337/announce",
            "udp://open.stealth.si:80/announce",
            "udp://tracker.torrent.eu.org:451/announce",
            "udp://explodie.org:6969/announce",
        ]
        .map(String::from)
        .to_vec(),
    };
    let work = work_dir("vttvbox-sintel");
    let reference = work.join("reference.mp4");

    let engine = RqbitEngine::new(work.join("reference"));
    engine.set_cache_limit(1 << 30);
    engine.turn_on().unwrap();
    let mut full = engine.open(&wanted).unwrap();
    let size = full.size().unwrap();
    let mut file = File::create(&reference).unwrap();
    let mut buf = vec![0u8; MIB as usize];
    loop {
        let n = full.read(&mut buf).unwrap();
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).unwrap();
    }
    drop((file, full));
    engine.turn_off();

    let data = work.join("data");
    let engine = RqbitEngine::new(data.clone());
    engine.set_cache_limit(limit);
    engine.turn_on().unwrap();
    let peak = Peak::watch(data.clone());
    let mut original = File::open(&reference).unwrap();
    let start = Instant::now();
    let mut player = engine.open(&wanted).unwrap();
    check(&mut *player, &mut original, 0, MIB);
    println!("arranque: {:?}", start.elapsed());
    for (name, at) in [
        ("adelante", size * 6 / 10),
        ("atrás", size / 10),
        ("al final", size - 2 * MIB),
        ("de vuelta", size / 10 + 2 * MIB),
    ] {
        let took = check(&mut *player, &mut original, at, 2 * MIB);
        println!("salto {name}: {took:?}");
    }
    check(&mut *player, &mut original, 0, size);
    let took = check(&mut *player, &mut original, size / 4, 2 * MIB);
    println!("atrás a lo ya borrado: {took:?}");
    let peak = peak.finish();
    println!(
        "Sintel {} MiB, límite {} MiB, máximo en disco {} MiB ({peak} bytes)",
        size / MIB,
        limit / MIB,
        peak / MIB,
    );
    assert!(peak <= limit + MIB, "se pasó del límite: {peak}");
    drop(player);
    engine.turn_off();
    remove_dir(&work);
}

/// librqbit suelta el torrent en sus propias tareas: el borrado tarda un momento.
fn gone(dir: &Path) {
    let start = Instant::now();
    while used(dir) > 0 {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "quitar el torrent no borró la caché"
        );
        std::thread::sleep(Duration::from_millis(10));
    }
    eprintln!("caché borrada a los {:?}", start.elapsed());
}

/// Un torrent de un solo video, sembrado por dos sesiones locales, y el motor que lo ve.
struct Local {
    work: PathBuf,
    video: PathBuf,
    seeders: Vec<Seeder>,
    engine: RqbitEngine,
    wanted: TorrentFile,
}

impl Local {
    fn new(name: &str, size: u64, piece: u32, limit: u64) -> Self {
        Self::with(name, piece, limit, |video| write_random(video, size, 5))
    }

    fn with(name: &str, piece: u32, limit: u64, write: impl FnOnce(&Path)) -> Self {
        let work = work_dir(&format!("vttvbox-{name}-{}", std::process::id()));
        let source = work.join("source");
        std::fs::create_dir_all(&source).unwrap();
        let video = source.join("video.mkv");
        write(&video);
        let torrent = Runtime::new().unwrap().block_on(async {
            create_torrent(
                &source,
                CreateTorrentOptions {
                    piece_length: Some(piece),
                    ..CreateTorrentOptions::default()
                },
                &BlockingSpawner::new(1),
            )
            .await
            .unwrap()
        });
        let bytes = torrent.as_bytes().unwrap();
        let seeders = vec![Seeder::new(&source, &bytes), Seeder::new(&source, &bytes)];
        let mut engine = RqbitEngine::new(work.join("data"));
        engine.test_peers = seeders.iter().map(|s| s.addr).collect();
        engine.set_cache_limit(limit);
        engine.turn_on().unwrap();
        Self {
            work,
            video,
            seeders,
            engine,
            wanted: TorrentFile {
                info_hash: torrent.info_hash().as_string(),
                file_index: None,
                trackers: Vec::new(),
            },
        }
    }

    fn finish(self) {
        self.engine.turn_off();
        self.seeders.into_iter().for_each(Seeder::stop);
        remove_dir(&self.work);
    }
}

#[test]
fn an_evicted_piece_is_downloaded_again_and_is_not_taken_for_damaged() {
    let _guard = watchdog(Duration::from_secs(120));
    let (size, piece, limit) = (8 * MIB, 64 * 1024, 2 * MIB);
    let local = Local::new("expulsada", size, piece, limit);
    let peak = Peak::watch(local.work.join("data"));
    let mut original = File::open(&local.video).unwrap();
    let mut player = local.engine.open(&local.wanted).unwrap();
    let damaged = player.damage_probe();
    // La segunda vuelta pide otra vez piezas que ya se comprobaron y se expulsaron.
    check(&mut *player, &mut original, 0, size);
    check(&mut *player, &mut original, 0, size);
    assert!(!damaged());
    let peak = peak.finish();
    assert!(peak <= limit + 8 * u64::from(piece), "se pasó: {peak}");
    drop(player);
    gone(&local.work.join("data"));
    local.finish();
}

/// Con la ventana llena el enjambre calla. librqbit cortaba a los 10 s de silencio y tardaba
/// cada vez más en volver: tras una pausa, un salto se quedaba sin pares.
#[test]
fn a_pause_with_the_window_full_does_not_lose_the_peers() {
    let _guard = watchdog(Duration::from_secs(120));
    let local = Local::new("pausa", 32 * MIB, 256 * 1024, 8 * MIB);
    let mut original = File::open(&local.video).unwrap();
    let mut player = local.engine.open(&local.wanted).unwrap();
    check(&mut *player, &mut original, 0, MIB);
    std::thread::sleep(Duration::from_secs(12));
    let took = check(&mut *player, &mut original, 24 * MIB, MIB);
    assert!(took < Duration::from_secs(4), "el salto tardó {took:?}");
    drop(player);
    local.finish();
}

#[test]
fn a_damaged_piece_does_not_leave_the_window_waiting() {
    let _guard = watchdog(Duration::from_secs(240));
    let (size, piece) = (48 * MIB, 256 * 1024);
    let local = Local::new("danada-en-ventana", size, piece, 16 * MIB);
    let want = std::fs::read(&local.video).unwrap();
    // En el centro, fuera de los extremos que nunca se saltan.
    let bad = (24 * MIB) as usize..(24 * MIB) as usize + piece as usize;
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .open(&local.video)
        .unwrap();
    file.seek(io::SeekFrom::Start(bad.start as u64)).unwrap();
    file.write_all(&[0xAA; 1000]).unwrap();
    drop(file);

    let mut player = local.engine.open(&local.wanted).unwrap();
    let damaged = player.damage_probe();
    // Dos veces: la segunda, después de que todo lo anterior haya salido de la ventana.
    for _ in 0..2 {
        player.seek(0).unwrap();
        let mut got = vec![0u8; want.len()];
        let mut filled = 0;
        while filled < got.len() {
            let read = player.read(&mut got[filled..]).unwrap();
            assert!(read > 0);
            filled += read;
        }
        assert!(got[bad.clone()].iter().all(|&b| b == 0), "se salta");
        assert!(got[..bad.start] == want[..bad.start]);
        assert!(got[bad.end..] == want[bad.end..]);
    }
    assert!(damaged());
    drop(player);
    local.finish();
}

/// HU-81: preparar el otro archivo no deja su lectura de alta, sostiene el torrent cuando se
/// suelta el que se veía y después se lee entero, también lo que no se adelantó.
#[test]
fn a_prepared_file_holds_the_torrent_without_a_reading_and_reads_well_later() {
    let _guard = watchdog(Duration::from_secs(120));
    let local = Local::with("preparado", 256 * 1024, DEFAULT_CACHE_LIMIT, |video| {
        write_random(video, 24 * MIB, 5);
        write_random(&video.with_file_name("video2.mkv"), 28 * MIB, 7);
    });
    let file = |index| TorrentFile {
        file_index: Some(index),
        ..local.wanted.clone()
    };
    let readers = || -> usize {
        let users = playback_users(&local.engine);
        lock(&users.rings).values().map(|ring| ring.readers()).sum()
    };
    let original = |size| {
        let name = if size == 24 * MIB {
            "video.mkv"
        } else {
            "video2.mkv"
        };
        File::open(local.video.with_file_name(name)).unwrap()
    };

    let mut current = local.engine.open(&file(0)).unwrap();
    let size = current.size().unwrap();
    check(&mut *current, &mut original(size), 0, MIB);
    // Con el primero entero en la caché, lo que se sume es del que se prepara.
    let users = playback_users(&local.engine);
    let whole = usize::try_from(24 * MIB / (256 * 1024)).unwrap();
    let start = Instant::now();
    while cached_pieces(&users) < whole {
        assert!(start.elapsed() < Duration::from_secs(20), "no llegó entero");
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut next = local
        .engine
        .prepare(&file(1), &AtomicBool::new(false))
        .unwrap();
    // 16 MiB del principio y 1 del final.
    assert!(cached_pieces(&users) >= whole + 68, "no se adelantó nada");
    drop(users);
    assert_eq!(readers(), 1);
    assert_ne!(next.size(), current.size());

    drop(current);
    assert_eq!(readers(), 0);
    assert!(used(&local.work.join("data")) > 0, "se borró la caché");

    let size = next.size().unwrap();
    check(&mut *next, &mut original(size), 0, size);
    assert_eq!(readers(), 1);
    drop(next);
    gone(&local.work.join("data"));

    // Pidiendo que pare, lo entregado vale igual.
    let mut stopped = local
        .engine
        .prepare(&file(1), &AtomicBool::new(true))
        .unwrap();
    assert_eq!(readers(), 0);
    let size = stopped.size().unwrap();
    check(&mut *stopped, &mut original(size), 0, size);
    drop(stopped);
    local.finish();
}

// Comprobación de pistas (HU-65, AD-106).

use crate::tracks::fixtures;
use std::sync::Barrier;

fn noise(len: u64) -> Vec<u8> {
    let mut x = 9u64;
    std::iter::repeat_with(|| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x.to_le_bytes()
    })
    .flatten()
    .take(len as usize)
    .collect()
}

/// Bytes que ha recibido el torrent que se está comprobando.
fn fetched(probes: &Probes) -> u64 {
    probes
        .session
        .with_torrents(|torrents| {
            { torrents }
                .next()
                .and_then(|(_, torrent)| torrent.stats().live)
                .map(|live| live.snapshot.fetched_bytes)
        })
        .unwrap()
}

fn cached_pieces(users: &Users) -> usize {
    lock(&users.rings).values().map(|ring| ring.pieces()).sum()
}

fn playback_users(engine: &RqbitEngine) -> Arc<Users> {
    lock(&engine.running).as_ref().unwrap().users.clone()
}

/// La reproducción llena su ventana: con la de una comprobación no pasaría de una pieza.
fn fills_its_window(engine: &RqbitEngine) {
    let users = playback_users(engine);
    let start = Instant::now();
    while cached_pieces(&users) < 100 {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "la ventana se quedó en {} piezas",
            cached_pieces(&users)
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_probe_asks_only_for_the_pieces_it_reads() {
    let _guard = watchdog(Duration::from_secs(120));
    const PIECE: u32 = 64 * 1024;
    let padding = noise(40 * MIB);
    // Matroska: todo al principio. MP4: además, `moov` en la última pieza.
    for (name, content, most) in [
        ("sonda-mkv", fixtures::mkv(&padding), 2),
        ("sonda-mp4", fixtures::mp4(&padding), 4),
    ] {
        let local = Local::with(name, PIECE, DEFAULT_CACHE_LIMIT, |video| {
            std::fs::write(video, &content).unwrap();
        });
        let start = Instant::now();
        let (tracks, pieces, bytes) = local
            .engine
            .probe(&local.wanted, &AtomicBool::new(false), |probe, probes| {
                let tracks = probe.tracks().unwrap();
                // Si pidiera por delante, en este rato llegaría.
                std::thread::sleep(Duration::from_secs(1));
                (tracks, cached_pieces(&probes.users), fetched(probes))
            })
            .unwrap();
        println!(
            "{name}: {pieces} piezas, {bytes} bytes, {:?} con la espera",
            start.elapsed()
        );
        assert_eq!((tracks.audio.len(), tracks.subtitles.len()), (2, 1));
        assert_eq!(tracks.audio[0].title.as_deref(), Some("Latino"));
        assert!(pieces <= most, "{name}: {pieces} piezas");
        assert!(bytes <= most as u64 * u64::from(PIECE), "{name}: {bytes}");
        // Se soltó el torrent y se borraron sus datos.
        gone(&local.work.join("data").join(PROBE_DIR));
        let cell = lock(&local.engine.running).as_ref().unwrap().probes.clone();
        let session = &cell.get().unwrap().session;
        assert_eq!(session.with_torrents(|torrents| torrents.count()), 0);
        // Por el puerto, lo mismo.
        let again = local.engine.tracks(&local.wanted, &AtomicBool::new(false));
        assert_eq!(again.as_ref(), Ok(&tracks));
        // Probar la conexión da lo mismo, y solo lee las pistas si se piden (HU-122).
        let idle = AtomicBool::new(false);
        let answer = local.engine.answers(&local.wanted, true, &idle).unwrap();
        assert_eq!(answer.1, Some(tracks));
        let answer = local.engine.answers(&local.wanted, false, &idle).unwrap();
        assert_eq!(answer.1, None);
        local.finish();
    }
}

#[test]
fn the_bytes_received_by_an_open_torrent_are_reported() {
    let _guard = watchdog(Duration::from_secs(120));
    let local = Local::new("recibidos", 4 * MIB, 64 * 1024, DEFAULT_CACHE_LIMIT);
    assert_eq!(local.engine.received(&local.wanted), None);
    let mut original = File::open(&local.video).unwrap();
    let mut player = local.engine.open(&local.wanted).unwrap();
    check(&mut *player, &mut original, 0, MIB);
    assert!(local.engine.received(&local.wanted).unwrap() >= MIB);
    drop(player);
    local.finish();
}

fn mkv_torrent(name: &str) -> Local {
    Local::with(name, 64 * 1024, 16 * MIB, |video| {
        std::fs::write(video, fixtures::mkv(&noise(32 * MIB))).unwrap();
    })
}

#[test]
fn a_playback_started_during_a_probe_keeps_its_own_window() {
    let _guard = watchdog(Duration::from_secs(120));
    let local = mkv_torrent("sonda-primero");
    let mut original = File::open(&local.video).unwrap();
    let mut player = local
        .engine
        .probe(&local.wanted, &AtomicBool::new(false), |probe, _| {
            probe.tracks().unwrap();
            let mut player = local.engine.open(&local.wanted).unwrap();
            check(&mut *player, &mut original, 0, MIB);
            fills_its_window(&local.engine);
            player
        })
        .unwrap();
    // Soltada la comprobación, el torrent sigue y se lee más allá de la ventana.
    check(&mut *player, &mut original, 0, 32 * MIB);
    drop(player);
    gone(&local.work.join("data"));
    local.finish();
}

#[test]
fn a_probe_during_a_playback_neither_shrinks_it_nor_takes_its_torrent() {
    let _guard = watchdog(Duration::from_secs(120));
    let local = mkv_torrent("reproduccion-primero");
    let mut original = File::open(&local.video).unwrap();
    let mut player = local.engine.open(&local.wanted).unwrap();
    check(&mut *player, &mut original, 0, MIB);
    let pieces = local
        .engine
        .probe(&local.wanted, &AtomicBool::new(false), |probe, probes| {
            probe.tracks().unwrap();
            cached_pieces(&probes.users)
        })
        .unwrap();
    assert!(pieces <= 2, "{pieces} piezas");
    fills_its_window(&local.engine);
    check(&mut *player, &mut original, 0, 32 * MIB);
    drop(player);
    gone(&local.work.join("data"));
    local.finish();
}

#[test]
fn five_probes_at_once_do_not_delay_a_playback_and_a_sixth_waits() {
    let _guard = watchdog(Duration::from_secs(120));
    let local = mkv_torrent("cinco-sondas");
    let held = Barrier::new(MAX_PROBES + 1);
    let release = Barrier::new(MAX_PROBES + 1);
    std::thread::scope(|scope| {
        for _ in 0..MAX_PROBES {
            scope.spawn(|| {
                local
                    .engine
                    .probe(&local.wanted, &AtomicBool::new(false), |probe, _| {
                        probe.tracks().unwrap();
                        held.wait();
                        release.wait();
                    })
                    .unwrap();
            });
        }
        held.wait();
        let cancelled = AtomicBool::new(false);
        std::thread::scope(|sixth| {
            let waiting = sixth.spawn(|| local.engine.tracks(&local.wanted, &cancelled));
            std::thread::sleep(Duration::from_millis(500));
            assert!(!waiting.is_finished(), "la sexta no esperó su turno");
            cancelled.store(true, Ordering::SeqCst);
            assert_eq!(waiting.join().unwrap(), Err(cancelled_probe()));
        });
        let start = Instant::now();
        let mut player = local.engine.open(&local.wanted).unwrap();
        let mut original = File::open(&local.video).unwrap();
        check(&mut *player, &mut original, 0, MIB);
        println!("reproducir con cinco sondas: {:?}", start.elapsed());
        assert!(start.elapsed() < Duration::from_secs(10));
        release.wait();
    });
    gone(&local.work.join("data").join(PROBE_DIR));
    local.finish();
}

#[test]
fn a_probe_of_a_silent_torrent_ends_on_cancel_shutdown_or_deadline() {
    let _guard = watchdog(Duration::from_secs(120));
    // Un par que acepta la conexión y nunca contesta.
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let work = work_dir(&format!("vttvbox-sonda-muda-{}", std::process::id()));
    let mut engine = RqbitEngine::new(work.join("data"));
    engine.test_peers = vec![silent.local_addr().unwrap()];
    engine.turn_on().unwrap();
    let wanted = TorrentFile {
        info_hash: "1".repeat(40),
        file_index: None,
        trackers: Vec::new(),
    };
    let idle = AtomicBool::new(false);
    let soon = Duration::from_millis(500);

    let start = Instant::now();
    assert_eq!(engine.tracks(&wanted, &idle), Err(TorrentError::NotFound));
    let took = start.elapsed();
    println!("plazo agotado en {took:?}");
    // Sin nadie que dé el contenido, la prueba de conexión no agota su plazo largo.
    let start = Instant::now();
    let silent_answer = engine.answers(&wanted, true, &idle);
    assert_eq!(silent_answer, Err(TorrentError::NotFound));
    assert!(start.elapsed() >= ANSWER_LISTING && start.elapsed() < ANSWER_TIMEOUT);
    assert!(
        took >= PROBE_TIMEOUT && took < Duration::from_secs(15),
        "{took:?}"
    );

    let cancelled = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let probe = scope.spawn(|| engine.tracks(&wanted, &cancelled));
        std::thread::sleep(soon);
        let start = Instant::now();
        cancelled.store(true, Ordering::SeqCst);
        assert_eq!(probe.join().unwrap(), Err(cancelled_probe()));
        assert!(start.elapsed() < soon, "{:?}", start.elapsed());
    });

    std::thread::scope(|scope| {
        let probe = scope.spawn(|| engine.tracks(&wanted, &idle));
        std::thread::sleep(soon);
        let start = Instant::now();
        engine.turn_off();
        assert_eq!(probe.join().unwrap(), Err(TorrentError::Off));
        assert!(start.elapsed() < SHUTDOWN_WAIT, "{:?}", start.elapsed());
    });
    assert!(!work.join("data").exists());
    remove_dir(&work);
}

/// Sintel y Big Buck Bunny (Blender Foundation, CC BY), permitidos para esta comprobación.
#[test]
#[ignore = "usa la red de torrents; prueba de HU-65"]
fn free_torrents_list_their_tracks() {
    let _guard = watchdog(Duration::from_secs(60));
    let work = work_dir("vttvbox-sondas-libres");
    let engine = RqbitEngine::new(work.join("data"));
    engine.turn_on().unwrap();
    for (name, hash) in [
        ("Sintel", "08ada5a7a6183aae1e09d831df6748d566095a10"),
        ("Big Buck Bunny", "dd8255ecdc7ca55fb0bbf81323d87062db1f6d1c"),
    ] {
        let wanted = TorrentFile {
            info_hash: hash.into(),
            file_index: None,
            trackers: [
                "udp://tracker.opentrackr.org:1337/announce",
                "udp://explodie.org:6969/announce",
            ]
            .map(String::from)
            .to_vec(),
        };
        let start = Instant::now();
        let result = engine.probe(&wanted, &AtomicBool::new(false), |probe, probes| {
            let tracks = probe.tracks();
            (tracks, cached_pieces(&probes.users), fetched(probes))
        });
        println!("{name}: {:?} {result:?}", start.elapsed());
    }
    engine.turn_off();
    remove_dir(&work);
}
