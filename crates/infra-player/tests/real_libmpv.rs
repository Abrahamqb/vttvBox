//! Pruebas contra libmpv real. Configuración en experiments/test-addon/README.md.
#![allow(clippy::unwrap_used)] // archivo de pruebas: unwrap es la aserción.

use application::{ExternalSubtitle, PlaybackInfo, PlaybackState, Player};
use infra_player::MpvPlayer;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

fn wait_for(
    player: &dyn Player,
    what: &str,
    ready: impl Fn(&PlaybackInfo) -> bool,
) -> PlaybackInfo {
    let started = Instant::now();
    loop {
        let info = player.info();
        if ready(&info) {
            return info;
        }
        assert!(
            started.elapsed() < Duration::from_secs(15),
            "{what}: {info:?}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
#[ignore = "necesita libmpv y VTTVBOX_TEST_STREAM_URLS"]
fn plays_every_test_stream_with_picture_and_audio() {
    let urls = std::env::var("VTTVBOX_TEST_STREAM_URLS").unwrap();
    assert!(!urls.trim().is_empty());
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

/// B3 con los medios sintéticos de 30 s de `VTTVBOX_TEST_STREAM_URLS`.
#[test]
#[ignore = "necesita libmpv y VTTVBOX_TEST_STREAM_URLS"]
fn seeks_and_reads_back_volume_and_mute() {
    let urls = std::env::var("VTTVBOX_TEST_STREAM_URLS").unwrap();
    assert!(!urls.trim().is_empty());
    let player = MpvPlayer::open_default().unwrap();
    player.seek_to(1.0);
    player.set_volume(-10.0);
    let idle = wait_for(&player, "volumen limitado", |i| {
        i.volume_percent == Some(0.0)
    });
    assert_eq!(idle.state, PlaybackState::Idle);

    for url in urls.split_whitespace() {
        let format = url.rsplit('/').next().unwrap();
        player.load(url).unwrap();
        let playing = wait_for(&player, format, |i| {
            i.state == PlaybackState::Playing && i.duration_secs.is_some()
        });
        let duration = playing.duration_secs.unwrap();
        assert!((duration - 30.0).abs() <= 1.0, "{format}: {duration:.3} s");
        player.set_paused(true);
        wait_for(&player, "pausa", |i| i.state == PlaybackState::Paused);

        let position_at = |target: f64| {
            wait_for(&player, "posición tras el salto", |i| {
                i.position_secs
                    .is_some_and(|position| (position - target).abs() <= 1.0)
            })
            .position_secs
            .unwrap()
        };
        player.seek_to(7.5);
        let absolute = position_at(7.5);
        player.seek_by(10.0);
        let forward = position_at(absolute + 10.0);
        player.seek_by(-10.0);
        let backward = position_at(forward - 10.0);
        eprintln!(
            "{format}: duración {duration:.3} s, absoluto {absolute:.3} s, avance {:+.3} s, retroceso {:+.3} s",
            forward - absolute,
            backward - forward
        );

        player.set_volume(35.5);
        let volume = wait_for(&player, "volumen", |i| i.volume_percent == Some(35.5));
        for muted in [true, false] {
            player.set_muted(muted);
            let info = wait_for(&player, "silencio", |i| i.muted == muted);
            assert_eq!(info.volume_percent, volume.volume_percent);
            eprintln!(
                "{format}: volumen {:?} %, silencio {}",
                info.volume_percent, info.muted
            );
        }
        player.set_volume(150.0);
        wait_for(&player, "volumen limitado al máximo", |i| {
            i.volume_percent == Some(100.0)
        });
        let position = player.info().position_secs;
        player.set_volume(f64::NAN);
        player.seek_to(-1.0);
        // El cambio de silencio confirma que el hilo procesó las órdenes anteriores.
        player.set_muted(true);
        let info = wait_for(&player, "silencio tras valores inválidos", |i| i.muted);
        assert_eq!(info.volume_percent, Some(100.0));
        assert_eq!(info.position_secs, position);
        player.set_muted(false);
        wait_for(&player, "silencio desactivado", |i| !i.muted);
    }
}

/// HU-04 y HU-05 contra la libmpv real, con `multi.mkv` (dos audios y dos subtítulos
/// embebidos) y un `.srt` externo. Requiere `VTTVBOX_TEST_MULTI_URL` (dirección del
/// MKV) y `VTTVBOX_TEST_SUB_FILE` (ruta del `.srt`).
#[test]
#[ignore = "necesita libmpv y VTTVBOX_TEST_STREAM_URLS"]
fn lists_and_switches_audio_and_subtitle_tracks() {
    let video = std::env::var("VTTVBOX_TEST_MULTI_URL").unwrap();
    let sub_file = std::env::var("VTTVBOX_TEST_SUB_FILE").unwrap();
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
    let info = wait_for(&player, "pistas", |i| {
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
    let info = wait_for(&player, "audio 2", |i| {
        i.audio_tracks.iter().any(|t| t.id == 2 && t.selected)
    });
    let after = info.position_secs.unwrap();
    eprintln!("posición {before:.1} -> {after:.1}");
    assert!(
        after >= before && after < before + 3.0,
        "la película no debe volver al inicio"
    );

    player.select_subtitle(Some(2));
    wait_for(&player, "sub 2", |i| {
        i.subtitle_tracks.iter().any(|t| t.id == 2 && t.selected)
    });
    player.select_subtitle(Some(3));
    let info = wait_for(&player, "sub 3", |i| {
        i.subtitle_tracks.iter().any(|t| t.id == 3 && t.selected)
    });
    assert_eq!(
        info.subtitle_tracks.iter().filter(|t| t.selected).count(),
        1
    );
    player.select_subtitle(None);
    wait_for(&player, "sin subtítulos", |i| {
        i.subtitle_tracks.iter().all(|t| !t.selected)
    });

    // Regresión: la pausa y las pistas elegidas no pasan al medio siguiente.
    player.set_paused(true);
    wait_for(&player, "pausa antes de la segunda carga", |i| {
        i.state == PlaybackState::Paused
    });
    player.select_audio(2);
    player.select_subtitle(Some(1));
    player.load(&video).unwrap();
    let info = wait_for(&player, "segunda carga", |i| {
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
struct FileSource(std::fs::File, Option<String>);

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
    fn warning(&self) -> Option<String> {
        self.1.clone()
    }
}

/// `load_source` contra la libmpv real: mpv lee el medio por el protocolo `vttvbox://`, sin
/// red. Requiere `VTTVBOX_TEST_MEDIA_FILE` (ruta de un video con audio).
#[test]
#[ignore = "necesita libmpv y VTTVBOX_TEST_STREAM_URLS"]
fn plays_a_source_read_inside_the_process() {
    let path = std::env::var("VTTVBOX_TEST_MEDIA_FILE").unwrap();
    let player = MpvPlayer::open_default().unwrap();
    let file = std::fs::File::open(path).unwrap();
    player
        .load_source(Box::new(FileSource(file, None)))
        .unwrap();
    let first = wait_for(&player, "reproducción con audio", |i| {
        i.state == PlaybackState::Playing
            && i.audio.is_some()
            && i.position_secs.is_some_and(|position| position > 0.0)
    })
    .position_secs
    .unwrap();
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

/// Una fuente con aviso espera al usuario, y la pausa no pasa a la carga siguiente. Requiere
/// `VTTVBOX_TEST_MEDIA_FILE`.
#[test]
#[ignore = "necesita libmpv y VTTVBOX_TEST_STREAM_URLS"]
fn a_source_with_a_warning_starts_paused_and_the_next_one_does_not() {
    let path = std::env::var("VTTVBOX_TEST_MEDIA_FILE").unwrap();
    let player = MpvPlayer::open_default().unwrap();
    let source = |warning| {
        let file = std::fs::File::open(&path).unwrap();
        Box::new(FileSource(file, warning))
    };
    player.load_source(source(Some("aviso".into()))).unwrap();
    wait_for(&player, "pausa por el aviso", |i| {
        i.state == PlaybackState::Paused && i.warning.as_deref() == Some("aviso")
    });
    std::thread::sleep(Duration::from_secs(1));
    assert!(player.info().position_secs.unwrap_or(0.0) < 0.5);
    player.load_source(source(None)).unwrap();
    wait_for(&player, "segunda carga sin aviso", |i| {
        i.state == PlaybackState::Playing
            && i.warning.is_none()
            && i.position_secs.is_some_and(|position| position > 0.5)
    });
    player.stop();
}
