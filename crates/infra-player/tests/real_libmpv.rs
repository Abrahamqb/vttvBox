//! Prueba contra la libmpv real. Solo corre si `VTTVBOX_TEST_STREAM_URLS` (direcciones
//! separadas por espacios, servidas por el addon de prueba) está definida y la DLL está
//! en `VTTVBOX_LIBMPV` o junto al ejecutable de la prueba; si no, no hace nada, para que el
//! CI no necesite la biblioteca. No sustituye a la observación en la aplicación.
#![allow(clippy::unwrap_used)] // archivo de pruebas: unwrap es la aserción.

use application::{PlaybackState, Player};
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
