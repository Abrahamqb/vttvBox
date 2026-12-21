//! Prueba contra la libmpv real. Solo corre si `VTTVBOX_TEST_STREAM_URLS` (direcciones
//! separadas por espacios, servidas por el addon de prueba) está definida y la DLL está
//! en `VTTVBOX_LIBMPV` o junto al ejecutable de la prueba; si no, no hace nada, para que el
//! CI no necesite la biblioteca. No sustituye a la observación en la aplicación.
#![allow(clippy::unwrap_used)] // archivo de pruebas: unwrap es la aserción.

use application::{ExternalSubtitle, PlaybackInfo, PlaybackState, Player};
use infra_player::MpvPlayer;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

#[test]
fn plays_every_test_stream_with_picture_and_audio() {
    let Some(urls) = std::env::var("VTTVBOX_TEST_STREAM_URLS").ok() else {
        return;
    };
    let player = MpvPlayer::open_default().unwrap();
    let notified = Arc::new(AtomicU64::new(0));
    let counter = notified.clone();
    player.on_frame(Box::new(move || {
        counter.fetch_add(1, Ordering::Relaxed);
    }));
    for url in urls.split_whitespace() {
        notified.store(0, Ordering::Relaxed);
        player.load(url).unwrap();
        let started = Instant::now();
        while player.info().state != PlaybackState::Playing {
            assert!(
                started.elapsed() < Duration::from_secs(15),
                "{:?}",
                player.info()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(Duration::from_secs(2));
        let first = player.info();
        let frames_a = notified.load(Ordering::Relaxed);
        std::thread::sleep(Duration::from_secs(3));
        let second = player.info();
        let frames_b = notified.load(Ordering::Relaxed);
        let (a1, a2) = (first.audio.clone().unwrap(), second.audio.clone().unwrap());
        eprintln!(
            "{}: frames {frames_a}->{frames_b} pos {:?}->{:?} audio {} pts {:?}->{:?}",
            url.rsplit('/').next().unwrap(),
            first.position_secs,
            second.position_secs,
            a2.output,
            a1.clock_secs,
            a2.clock_secs
        );
        assert!(
            frames_b - frames_a > 60,
            "se esperaban ~90 fotogramas en 3 s"
        );
        assert!(second.position_secs.unwrap() > first.position_secs.unwrap() + 2.0);
        assert!(a2.clock_secs.unwrap() > a1.clock_secs.unwrap() + 2.0);
        let frame = player.take_frame().unwrap();
        assert!(
            frame.bgra.chunks(4).any(|p| p[..3] != [0, 0, 0]),
            "fotograma negro"
        );
        player.stop();
    }
}

/// HU-04 y HU-05 contra la libmpv real, con `multi.mkv` (dos audios y dos subtítulos
/// embebidos) y un `.srt` externo. Solo corre si `VTTVBOX_TEST_MULTI_URL` (dirección del
/// MKV) y `VTTVBOX_TEST_SUB_FILE` (ruta del `.srt`) están definidas.
#[test]
fn lists_and_switches_audio_and_subtitle_tracks() {
    let (Some(video), Some(sub_file)) = (
        std::env::var("VTTVBOX_TEST_MULTI_URL").ok(),
        std::env::var("VTTVBOX_TEST_SUB_FILE").ok(),
    ) else {
        return;
    };
    let sub = std::fs::read_to_string(sub_file).unwrap();
    let player = MpvPlayer::open_default().unwrap();
    let external = ExternalSubtitle {
        text: sub,
        lang: Some("fra".into()),
        title: None,
    };
    player.load(&video).unwrap();
    // Llega antes de que el medio termine de cargar: espera en la cola del reproductor.
    player.add_subtitle(external);
    let wait_for = |what: &str, ok: &dyn Fn(&PlaybackInfo) -> bool| {
        let started = Instant::now();
        loop {
            let info = player.info();
            if ok(&info) {
                return info;
            }
            assert!(
                started.elapsed() < Duration::from_secs(15),
                "{what}: {info:?}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    let info = wait_for("pistas", &|i| {
        i.audio_tracks.len() == 2 && i.subtitle_tracks.len() == 3
    });
    eprintln!(
        "audio {:?}\nsubs {:?}",
        info.audio_tracks, info.subtitle_tracks
    );
    assert!(info.audio_tracks[0].selected && !info.audio_tracks[1].selected);
    assert!(
        info.subtitle_tracks.iter().all(|t| !t.selected),
        "ningún subtítulo por defecto"
    );
    assert!(info.subtitle_tracks[2].external && !info.subtitle_tracks[0].external);

    std::thread::sleep(Duration::from_secs(3));
    let before = player.info().position_secs.unwrap();
    player.select_audio(2);
    let info = wait_for("audio 2", &|i| {
        i.audio_tracks.iter().any(|t| t.id == 2 && t.selected)
    });
    let after = info.position_secs.unwrap();
    eprintln!("posición {before:.1} -> {after:.1}");
    assert!(
        after >= before && after < before + 3.0,
        "la película no debe volver al inicio"
    );

    player.select_subtitle(Some(2));
    wait_for("sub 2", &|i| {
        i.subtitle_tracks.iter().any(|t| t.id == 2 && t.selected)
    });
    player.select_subtitle(Some(3));
    let info = wait_for("sub 3", &|i| {
        i.subtitle_tracks.iter().any(|t| t.id == 3 && t.selected)
    });
    assert_eq!(
        info.subtitle_tracks.iter().filter(|t| t.selected).count(),
        1
    );
    player.select_subtitle(None);
    wait_for("sin subtítulos", &|i| {
        i.subtitle_tracks.iter().all(|t| !t.selected)
    });

    // Regresión: la pista y el subtítulo elegidos no pasan al medio siguiente.
    player.select_audio(2);
    player.select_subtitle(Some(1));
    player.load(&video).unwrap();
    let info = wait_for("segunda carga", &|i| {
        i.audio_tracks.len() == 2 && i.state == PlaybackState::Playing
    });
    assert!(
        info.audio_tracks[0].selected && !info.audio_tracks[1].selected,
        "{info:?}"
    );
    assert!(info.subtitle_tracks.iter().all(|t| !t.selected), "{info:?}");
    player.stop();
}

/// Archivo local leído por partes, como lo entrega el motor de torrents (AD-34).
struct FileSource(std::fs::File);

impl application::MediaSource for FileSource {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        std::io::Read::read(&mut self.0, buf)
    }
    fn seek(&mut self, offset: u64) -> std::io::Result<u64> {
        std::io::Seek::seek(&mut self.0, std::io::SeekFrom::Start(offset))
    }
    fn size(&self) -> Option<u64> {
        self.0.metadata().ok().map(|m| m.len())
    }
    fn canceller(&self) -> Box<dyn Fn() + Send + Sync> {
        Box::new(|| {})
    }
}

/// `load_source` contra la libmpv real: mpv lee el medio por el protocolo `vttvbox://`, sin
/// red. Solo corre si `VTTVBOX_TEST_MEDIA_FILE` (ruta de un video con audio) está definida.
#[test]
fn plays_a_source_read_inside_the_process() {
    let Some(path) = std::env::var("VTTVBOX_TEST_MEDIA_FILE").ok() else {
        return;
    };
    let player = MpvPlayer::open_default().unwrap();
    let file = std::fs::File::open(path).unwrap();
    player.load_source(Box::new(FileSource(file))).unwrap();
    let started = Instant::now();
    while player.info().state != PlaybackState::Playing {
        assert!(
            started.elapsed() < Duration::from_secs(15),
            "{:?}",
            player.info()
        );
        std::thread::sleep(Duration::from_millis(50));
    }
    let first = player.info().position_secs.unwrap_or(0.0);
    std::thread::sleep(Duration::from_secs(3));
    let info = player.info();
    eprintln!(
        "pos {first:?}->{:?} audio {:?}",
        info.position_secs, info.audio
    );
    assert!(info.position_secs.unwrap() > first + 2.0);
    assert!(info.audio.is_some());
    let frame = player.take_frame().unwrap();
    assert!(
        frame.bgra.chunks(4).any(|p| p[..3] != [0, 0, 0]),
        "fotograma negro"
    );
    player.stop();
}
