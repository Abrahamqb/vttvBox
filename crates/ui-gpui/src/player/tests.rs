use super::*;
use crate::player::monitor::Monitor;
use application::Track;
use application::{ExternalSubtitle, MediaSource, PlayerError, VideoFrame};
use gpui::{Modifiers, Pixels, TestAppContext, VisualTestContext, point, px, size};
use std::sync::Mutex;

#[derive(Debug, PartialEq)]
pub(crate) enum Call {
    Load,
    Pause(bool),
    Seek(f64),
    Jump(f64),
    Volume(f64),
    Mute(bool),
    Audio(u32),
    Subtitle(Option<u32>),
    /// Idioma y título.
    AddSubtitle(Option<String>, Option<String>),
    Stop,
}

pub(crate) struct FakePlayer {
    pub(crate) calls: Mutex<Vec<Call>>,
    pub(crate) info: Mutex<PlaybackInfo>,
    /// Aparte de `calls`: cada idioma preferido y cuántas llamadas llevaba el reproductor.
    pub(crate) preferred: Mutex<Vec<(Option<domain::Language>, usize)>>,
    frame: Mutex<Option<VideoFrame>>,
    /// Pone la imagen debajo de la ventana, sin dar fotogramas.
    itself: std::sync::atomic::AtomicBool,
    size: Mutex<Option<(u32, u32)>>,
    /// Se pidieron los datos del monitor de recursos.
    watched: std::sync::atomic::AtomicBool,
    stats: Mutex<Option<application::VideoStats>>,
}

impl Default for FakePlayer {
    fn default() -> Self {
        Self {
            calls: Mutex::default(),
            preferred: Mutex::default(),
            frame: Mutex::default(),
            itself: false.into(),
            size: Mutex::default(),
            watched: false.into(),
            stats: Mutex::default(),
            info: Mutex::new(PlaybackInfo {
                state: PlaybackState::Playing,
                position_secs: Some(20.),
                duration_secs: Some(60.),
                volume_percent: Some(80.),
                ..PlaybackInfo::default()
            }),
        }
    }
}

impl FakePlayer {
    fn record(&self, call: Call) {
        self.calls.lock().unwrap().push(call);
    }
}

impl Player for FakePlayer {
    fn prefer_audio(&self, language: Option<domain::Language>) {
        let calls = self.calls.lock().unwrap().len();
        self.preferred.lock().unwrap().push((language, calls));
    }

    fn load(&self, _: &str) -> Result<(), PlayerError> {
        self.record(Call::Load);
        self.info.lock().unwrap().state = PlaybackState::Loading;
        Ok(())
    }

    fn load_source(&self, _: Box<dyn MediaSource>) -> Result<(), PlayerError> {
        self.load("")
    }

    fn add_subtitle(&self, subtitle: ExternalSubtitle) {
        self.record(Call::AddSubtitle(subtitle.lang, subtitle.title));
    }
    fn select_audio(&self, id: u32) {
        self.record(Call::Audio(id));
    }
    fn select_subtitle(&self, id: Option<u32>) {
        self.record(Call::Subtitle(id));
    }

    fn set_paused(&self, paused: bool) {
        self.record(Call::Pause(paused));
        self.info.lock().unwrap().state = if paused {
            PlaybackState::Paused
        } else {
            PlaybackState::Playing
        };
    }

    fn seek_to(&self, secs: f64) {
        self.record(Call::Seek(secs));
    }

    fn seek_by(&self, offset: f64) {
        self.record(Call::Jump(offset));
    }

    fn set_volume(&self, percent: f64) {
        // El puerto confirma de forma asíncrona. La lectura se queda en el valor anterior.
        self.record(Call::Volume(percent));
    }

    fn set_muted(&self, muted: bool) {
        self.record(Call::Mute(muted));
    }

    fn stop(&self) {
        self.record(Call::Stop);
        self.info.lock().unwrap().state = PlaybackState::Idle;
    }

    fn info(&self) -> PlaybackInfo {
        self.info.lock().unwrap().clone()
    }

    fn take_frame(&self) -> Option<VideoFrame> {
        self.frame.lock().unwrap().take()
    }

    fn on_frame(&self, _: Box<dyn Fn() + Send + Sync>) {}

    fn watch_stats(&self, on: bool) {
        self.watched.store(on, std::sync::atomic::Ordering::Relaxed);
    }

    fn stats(&self) -> Option<application::VideoStats> {
        self.stats.lock().unwrap().clone()
    }

    fn shows_itself(&self) -> bool {
        self.itself.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn resize(&self, width: u32, height: u32) {
        *self.size.lock().unwrap() = Some((width, height));
    }
}

/// Llega un fotograma.
pub(crate) fn frame(
    view: &gpui::Entity<PlayerView>,
    player: &FakePlayer,
    cx: &mut VisualTestContext,
) {
    *player.frame.lock().unwrap() = Some(VideoFrame {
        width: 1,
        height: 1,
        bgra: vec![0; 4],
    });
    view.update_in(cx, |view, window, cx| view.show_frame(window, cx));
    cx.run_until_parked();
}

/// El reproductor con el vídeo ya en pantalla.
fn open(
    cx: &mut TestAppContext,
) -> (
    gpui::Entity<PlayerView>,
    Arc<FakePlayer>,
    &mut VisualTestContext,
) {
    let (view, player, cx) = opening(cx);
    frame(&view, &player, cx);
    (view, player, cx)
}

/// El reproductor antes del primer fotograma.
fn opening(
    cx: &mut TestAppContext,
) -> (
    gpui::Entity<PlayerView>,
    Arc<FakePlayer>,
    &mut VisualTestContext,
) {
    let player = Arc::new(FakePlayer::default());
    cx.update(|cx| {
        cx.bind_keys(input::actions::bindings());
        cx.bind_keys(controls::bindings());
    });
    let (view, cx) = cx
        .add_window_view(|window, cx| PlayerView::new("Prueba".into(), player.clone(), window, cx));
    (view, player, cx)
}

/// HU-118: en una ventana que no tiene la forma del vídeo, el fotograma no se sale por abajo.
#[gpui::test]
fn the_frame_stays_inside_a_window_of_another_shape(cx: &mut TestAppContext) {
    let (view, player, cx) = opening(cx);
    cx.simulate_resize(size(px(1000.), px(600.)));
    // Mide 1×1: con el ancho de la ventana, a su proporción tendría 1000 de alto.
    frame(&view, &player, cx);
    let bounds = cx.debug_bounds("player-frame").expect("fotograma");
    assert_eq!(bounds.size, size(px(1000.), px(600.)));
}

/// HU-116: sin fotogramas que dibujar, el aviso del reproductor quita la pantalla de apertura.
#[gpui::test]
fn a_player_that_shows_itself_ends_the_opening_without_frames(cx: &mut TestAppContext) {
    let (view, player, cx) = opening(cx);
    cx.simulate_resize(size(px(1000.), px(600.)));
    let scale = cx.update(|window, _| window.scale_factor());
    assert_eq!(
        *player.size.lock().unwrap(),
        Some(((1000. * scale) as u32, (600. * scale) as u32))
    );

    // Un aviso suelto, sin imagen todavía, no la quita.
    view.update_in(cx, |view, window, cx| view.show_frame(window, cx));
    assert!(view.read_with(cx, |view, _| view.loading()));

    player
        .itself
        .store(true, std::sync::atomic::Ordering::Relaxed);
    view.update_in(cx, |view, window, cx| view.show_frame(window, cx));
    cx.run_until_parked();
    view.read_with(cx, |view, _| {
        assert!(!view.loading());
        assert!(view.frame.is_none());
    });
}

#[gpui::test]
fn shortcuts_pause_seek_and_accumulate_volume_even_before_the_player_confirms(
    cx: &mut TestAppContext,
) {
    let (_, player, cx) = open(cx);
    cx.simulate_keystrokes("space space left");
    cx.executor().advance_clock(SEEK_COOLDOWN);
    cx.simulate_keystrokes("right down down up m m");

    assert_eq!(
        *player.calls.lock().unwrap(),
        [
            Call::Pause(true),
            Call::Pause(false),
            Call::Jump(-10.),
            Call::Jump(10.),
            Call::Volume(75.),
            Call::Volume(70.),
            Call::Volume(75.),
            Call::Mute(true),
            Call::Mute(false),
        ]
    );
    cx.simulate_keystrokes("f");
    cx.update(|window, _| assert!(window.is_fullscreen()));
    cx.simulate_keystrokes("f");
    cx.update(|window, _| assert!(!window.is_fullscreen()));
}

/// CA-74.2.
#[gpui::test]
fn f11_before_playing_survives_the_player(cx: &mut TestAppContext) {
    for before in [false, true] {
        let (view, _, cx) = open(cx);
        // Lo que recuerda el reproductor al abrirse.
        view.update(cx, |view, _| view.was_fullscreen = before);
        cx.simulate_keystrokes("f11");
        cx.update(|window, cx| {
            assert!(window.is_fullscreen());
            view.update(cx, |view, cx| view.stop(window, cx));
            assert_eq!(window.is_fullscreen(), before);
        });
    }
}

#[gpui::test]
fn controls_hide_after_four_seconds_and_return_for_mouse_key_and_gamepad(cx: &mut TestAppContext) {
    let (view, player, cx) = open(cx);
    let visible = |cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.visible);
    cx.executor().advance_clock(Duration::from_millis(3999));
    assert!(visible(cx));
    cx.executor().advance_clock(Duration::from_millis(1));
    assert!(!visible(cx));

    cx.simulate_event(MouseMoveEvent {
        position: point(px(40.), px(20.)),
        pressed_button: None,
        modifiers: Modifiers::default(),
    });
    assert!(visible(cx));
    cx.executor().advance_clock(HIDE_AFTER);
    assert!(!visible(cx));

    cx.simulate_keystrokes("x");
    assert!(visible(cx));
    cx.executor().advance_clock(HIDE_AFTER);
    assert!(!visible(cx));

    cx.dispatch_action(Activate);
    assert!(visible(cx));
    cx.dispatch_action(MoveLeft);
    cx.executor().advance_clock(SEEK_COOLDOWN);
    cx.dispatch_action(MoveRight);
    assert_eq!(
        *player.calls.lock().unwrap(),
        [Call::Pause(true), Call::Jump(-10.), Call::Jump(10.)]
    );
}

#[gpui::test]
fn progress_accepts_clicks_and_drags_past_the_track(cx: &mut TestAppContext) {
    let (_, player, cx) = open(cx);
    let bar = cx.debug_bounds("player-progress").unwrap();
    let start = bar.center();
    cx.simulate_click(start, Modifiers::default());

    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: start,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    });
    let end = point(bar.right() + px(20.), px(100.));
    cx.simulate_event(MouseMoveEvent {
        position: end,
        pressed_button: Some(MouseButton::Left),
        modifiers: Modifiers::default(),
    });
    cx.simulate_event(MouseUpEvent {
        button: MouseButton::Left,
        position: end,
        modifiers: Modifiers::default(),
        click_count: 1,
    });

    assert_eq!(
        *player.calls.lock().unwrap(),
        [Call::Seek(30.), Call::Seek(60.)]
    );
}

#[gpui::test]
fn completed_video_keeps_its_duration_when_the_player_discards_it(cx: &mut TestAppContext) {
    let (view, player, cx) = open(cx);
    *player.info.lock().unwrap() = PlaybackInfo {
        state: PlaybackState::Ended,
        ..PlaybackInfo::default()
    };
    cx.executor().advance_clock(REFRESH_INFO);

    view.read_with(cx, |view, _| {
        assert_eq!(view.duration(), Some(60.));
        assert_eq!(view.info.position_secs, Some(60.));
        assert!(!view.can_seek());
    });
}

fn visible(view: &gpui::Entity<PlayerView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, _| view.visible)
}

fn with_tracks(player: &FakePlayer) {
    let track = |id| Track {
        id,
        lang: None,
        title: None,
        selected: id == 1,
        external: false,
        forced: false,
        hearing_impaired: false,
        visual_impaired: false,
    };
    player.info.lock().unwrap().audio_tracks = vec![track(1), track(2)];
}

#[gpui::test]
fn waiting_and_errors_keep_the_band_and_a_new_failure_brings_it_back(cx: &mut TestAppContext) {
    let (view, player, cx) = open(cx);
    player.info.lock().unwrap().state = PlaybackState::Loading;
    cx.executor().advance_clock(REFRESH_INFO);
    cx.executor().advance_clock(HIDE_AFTER * 3);
    assert!(visible(&view, cx), "la espera no debe ocultar la banda");

    player.info.lock().unwrap().state = PlaybackState::Playing;
    cx.executor().advance_clock(REFRESH_INFO);
    cx.executor().advance_clock(HIDE_AFTER * 2);
    assert!(!visible(&view, cx));

    player.info.lock().unwrap().state = PlaybackState::Failed("sin red".into());
    cx.executor().advance_clock(REFRESH_INFO);
    assert!(visible(&view, cx), "el error devuelve la banda");
    cx.executor().advance_clock(HIDE_AFTER * 3);
    assert!(visible(&view, cx), "el error no se oculta");
}

#[gpui::test]
fn open_track_dialog_and_dragging_keep_the_band(cx: &mut TestAppContext) {
    let (view, player, cx) = open(cx);
    with_tracks(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    cx.simulate_keystrokes("t");
    cx.executor().advance_clock(HIDE_AFTER * 3);
    assert!(
        visible(&view, &mut *cx),
        "con Pistas abierto la banda se queda"
    );
    cx.simulate_keystrokes("escape");
    cx.executor().advance_clock(HIDE_AFTER * 2);
    assert!(!visible(&view, cx));

    cx.simulate_event(MouseMoveEvent {
        position: point(px(1.), px(1.)),
        pressed_button: None,
        modifiers: Modifiers::default(),
    });
    let at = cx.debug_bounds("player-progress").unwrap().center();
    cx.simulate_event(MouseDownEvent {
        button: MouseButton::Left,
        position: at,
        modifiers: Modifiers::default(),
        click_count: 1,
        first_mouse: false,
    });
    cx.executor().advance_clock(HIDE_AFTER * 3);
    assert!(visible(&view, cx), "arrastrar la barra mantiene la banda");
}

#[gpui::test]
fn volume_stops_at_zero_and_one_hundred(cx: &mut TestAppContext) {
    let (view, player, cx) = open(cx);
    cx.simulate_keystrokes("down");
    for _ in 0..20 {
        cx.simulate_keystrokes("down");
    }
    assert_eq!(view.read_with(cx, |view, _| view.volume()), 0.);
    for _ in 0..25 {
        cx.simulate_keystrokes("up");
    }
    assert_eq!(view.read_with(cx, |view, _| view.volume()), 100.);
    let calls = player.calls.lock().unwrap();
    let mut volumes = calls.iter().filter_map(|call| match call {
        Call::Volume(v) => Some(*v),
        _ => None,
    });
    assert!(volumes.clone().all(|v| (0. ..=100.).contains(&v)));
    assert_eq!(volumes.next_back(), Some(100.));
}

#[gpui::test]
fn track_panel_stays_above_a_band_that_wraps_into_two_rows(cx: &mut TestAppContext) {
    let (_, player, cx) = open(cx);
    with_tracks(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    for width in [1100., 360.] {
        cx.simulate_resize(size(px(width), px(700.)));
        cx.simulate_keystrokes("t");
        let band = cx.debug_bounds("player-band").unwrap();
        let tracks = cx.debug_bounds("player-tracks").unwrap();
        assert!(tracks.left() >= px(0.) && tracks.right() <= px(width));
        let panel = cx.debug_bounds("player-tracks-panel").unwrap();
        assert!(
            panel.bottom() <= band.top(),
            "{width}: {panel:?} sobre {band:?}"
        );
        cx.simulate_keystrokes("escape");
    }
    let narrow = cx.debug_bounds("player-band").unwrap().size.height;
    cx.simulate_resize(size(px(1200.), px(700.)));
    assert!(narrow > cx.debug_bounds("player-band").unwrap().size.height);
}

#[gpui::test]
fn holding_left_or_right_jumps_once_per_cooldown_but_the_track_dialog_still_moves(
    cx: &mut TestAppContext,
) {
    let (_, player, cx) = open(cx);
    with_tracks(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    cx.simulate_keystrokes("right right right");
    cx.executor().advance_clock(SEEK_COOLDOWN);
    cx.simulate_keystrokes("right right");
    assert_eq!(
        *player.calls.lock().unwrap(),
        [Call::Jump(10.), Call::Jump(10.)]
    );
    player.calls.lock().unwrap().clear();
    cx.simulate_keystrokes("t right left");
    assert!(player.calls.lock().unwrap().is_empty());
}

#[cfg(target_os = "windows")]
#[gpui::test]
fn gamepad_pauses_seeks_and_navigates_the_track_dialog(cx: &mut TestAppContext) {
    use crate::input::gamepad::{Command as Pad, connect_for_test};
    let (view, player, cx) = open(cx);
    with_tracks(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    let mut send = connect_for_test(cx);
    send(Pad::Activate, cx);
    send(Pad::Right, cx);
    send(Pad::Right, cx); // repetición al mantener: no salta otra vez
    assert_eq!(
        *player.calls.lock().unwrap(),
        [Call::Pause(true), Call::Jump(10.)]
    );
    player.calls.lock().unwrap().clear();
    cx.simulate_keystrokes("t");
    send(Pad::Right, cx); // con el diálogo abierto no salta
    send(Pad::Down, cx);
    send(Pad::Activate, cx); // elige una pista, no pausa ni salta
    assert_eq!(*player.calls.lock().unwrap(), [Call::Audio(1)]);
    assert!(view.read_with(cx, |view, _| view.tracks.open));
    send(Pad::Back, cx);
    assert!(!view.read_with(cx, |view, _| view.tracks.open));
}

#[cfg(target_os = "windows")]
#[gpui::test]
fn the_gamepad_chooses_the_buttons_and_volume_never_traps_it(cx: &mut TestAppContext) {
    use crate::input::gamepad::{Command as Pad, connect_for_test};
    let (view, player, cx) = open(cx);
    with_tracks(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    let mut send = connect_for_test(cx);
    let chosen = |cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.chosen);
    let calls = |player: &FakePlayer| std::mem::take(&mut *player.calls.lock().unwrap());

    // En la línea de tiempo, arriba no hace nada y abajo entra por la pausa.
    send(Pad::Up, cx);
    assert_eq!(chosen(cx), None);
    send(Pad::Down, cx);
    assert_eq!(chosen(cx), Some(controls::PAUSE));
    assert!(shown("player-chosen", cx), "se dice qué está elegido");
    send(Pad::Down, cx);
    assert_eq!(chosen(cx), Some(controls::PAUSE));
    assert_eq!(calls(&player), []);
    send(Pad::Activate, cx);
    assert_eq!(calls(&player), [Call::Pause(true)]);

    // Los lados recorren la fila sin saltar, y en el altavoz arriba y abajo son el volumen.
    send(Pad::Left, cx);
    assert_eq!(chosen(cx), Some("player-back-10"));
    send(Pad::Activate, cx);
    send(Pad::Left, cx);
    send(Pad::Left, cx);
    assert_eq!(chosen(cx), Some(controls::MUTE));
    assert!(view.read_with(cx, |view, _| view.volume_shown()));
    send(Pad::Up, cx);
    send(Pad::Down, cx);
    send(Pad::Activate, cx);
    assert_eq!(
        calls(&player),
        [
            Call::Jump(-10.),
            Call::Volume(85.),
            Call::Volume(80.),
            Call::Mute(true)
        ]
    );
    send(Pad::Right, cx);
    assert_eq!(chosen(cx), Some("player-back-10"));
    send(Pad::Up, cx);
    assert_eq!(chosen(cx), None);

    // El panel de pistas se abre desde su botón y la elección sigue ahí al cerrarlo.
    send(Pad::Down, cx);
    send(Pad::Right, cx);
    send(Pad::Right, cx);
    assert_eq!(chosen(cx), Some("player-tracks"));
    send(Pad::Activate, cx);
    assert!(view.read_with(cx, |view, _| view.tracks.open));
    send(Pad::Back, cx);
    assert_eq!(chosen(cx), Some("player-tracks"));

    // El teclado conserva lo suyo y quita la elección; ocultar la banda también.
    cx.simulate_keystrokes("up");
    assert_eq!(calls(&player), [Call::Mute(false), Call::Volume(85.)]);
    assert_eq!(chosen(cx), None);
    send(Pad::Down, cx);
    cx.executor().advance_clock(HIDE_AFTER);
    cx.run_until_parked();
    assert_eq!(chosen(cx), None);
}

#[gpui::test]
fn track_panel_lists_marks_switches_and_closes_without_pausing(cx: &mut TestAppContext) {
    let (view, player, cx) = open(cx);
    with_tracks(&player);
    let sub = |id, selected| Track {
        id,
        lang: Some("spa".into()),
        title: None,
        selected,
        external: false,
        forced: false,
        hearing_impaired: false,
        visual_impaired: false,
    };
    player.info.lock().unwrap().subtitle_tracks = vec![sub(10, false), sub(11, true)];
    cx.executor().advance_clock(REFRESH_INFO);
    cx.simulate_keystrokes("t");
    cx.run_until_parked();
    assert!(cx.debug_bounds("player-tracks-panel").is_some());
    // Un solo botón de cerrar, y el foco en la pista que suena.
    assert!(cx.update(|window, cx| input::is_focused("player/audio/1", window, cx)));
    cx.update(|window, cx| input::focus_for_test("player/tracks/close", window, cx));
    cx.run_until_parked();
    assert!(cx.debug_bounds("hint-Cerrar").is_none());
    cx.update(|window, cx| input::focus_for_test("player/audio/1", window, cx));
    let marked = |cx: &mut VisualTestContext| {
        view.read_with(cx, |v, _| {
            let ids = |tracks: &[Track]| {
                tracks
                    .iter()
                    .filter(|t| t.selected)
                    .map(|t| t.id)
                    .collect::<Vec<_>>()
            };
            (ids(&v.info.audio_tracks), ids(&v.info.subtitle_tracks))
        })
    };
    assert_eq!(marked(cx), (vec![1], vec![11]));
    // El foco recorre las filas sin cambiar la pista activa.
    cx.simulate_keystrokes("down");
    assert_eq!(marked(cx), (vec![1], vec![11]));
    assert!(player.calls.lock().unwrap().is_empty());
    cx.simulate_keystrokes("enter");
    cx.simulate_keystrokes("down enter"); // «Desactivados»
    cx.simulate_keystrokes("down enter");
    assert_eq!(
        *player.calls.lock().unwrap(),
        [
            Call::Audio(2),
            Call::Subtitle(None),
            Call::Subtitle(Some(10))
        ]
    );
    assert_eq!(marked(cx), (vec![2], vec![10]));
    cx.simulate_keystrokes("escape");
    assert!(!view.read_with(cx, |v, _| v.tracks.open));
    // El foco volvió al reproductor: espacio pausa.
    cx.simulate_keystrokes("space");
    assert_eq!(
        player.calls.lock().unwrap().last(),
        Some(&Call::Pause(true))
    );
}

#[cfg(target_os = "windows")]
fn one_audio_track(player: &FakePlayer) {
    let track = Track {
        id: 1,
        lang: None,
        title: None,
        selected: true,
        external: false,
        forced: false,
        hearing_impaired: false,
        visual_impaired: false,
    };
    player.info.lock().unwrap().audio_tracks = vec![track];
}

#[cfg(target_os = "windows")]
fn button_focused(view: &gpui::Entity<PlayerView>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| view.read(cx).tracks_focus.is_focused(window))
}

#[cfg(target_os = "windows")]
#[gpui::test]
fn a_lone_audio_track_still_offers_the_panel_and_the_button_gets_focus_back(
    cx: &mut TestAppContext,
) {
    let (view, player, cx) = open(cx);
    one_audio_track(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    let button = cx.debug_bounds("player-tracks").expect("el botón Pistas");

    cx.simulate_click(button.center(), Modifiers::default());
    assert!(cx.debug_bounds("player-tracks-panel").is_some());
    cx.simulate_keystrokes("escape");
    assert!(!view.read_with(cx, |v, _| v.tracks.open));
    assert!(button_focused(&view, cx), "cerrar vuelve al botón");

    // Enter pulsa el botón enfocado en lugar de pausar.
    cx.simulate_keystrokes("enter");
    assert!(view.read_with(cx, |v, _| v.tracks.open));
    assert!(player.calls.lock().unwrap().is_empty());
    cx.simulate_keystrokes("escape");

    // Espacio y el botón principal del mando pausan aunque el icono tenga el foco.
    assert!(button_focused(&view, cx));
    cx.simulate_keystrokes("space");
    let mut send = crate::input::gamepad::connect_for_test(cx);
    send(crate::input::gamepad::Command::Activate, cx);
    assert!(!view.read_with(cx, |v, _| v.tracks.open));
    assert_eq!(
        *player.calls.lock().unwrap(),
        [Call::Pause(true), Call::Pause(false)]
    );
}

/// CA-18.8 y CA-55.4: en el panel, Espacio elige la fila; el reproductor no muestra ayudas.
#[gpui::test]
fn space_picks_a_row_and_the_player_shows_no_help(cx: &mut TestAppContext) {
    let (view, player, cx) = open(cx);
    with_tracks(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    cx.simulate_keystrokes("t down space");
    assert_eq!(*player.calls.lock().unwrap(), [Call::Audio(2)]);
    cx.simulate_keystrokes("escape");
    assert!(!view.read_with(cx, |v, _| v.tracks.open));
    cx.run_until_parked();
    assert!(cx.debug_bounds("help-Back").is_none());
}

#[cfg(target_os = "windows")]
#[gpui::test]
fn the_gamepad_opens_the_track_panel(cx: &mut TestAppContext) {
    use crate::input::gamepad::{Command as Pad, connect_for_test};
    let (view, player, cx) = open(cx);
    one_audio_track(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    let mut send = connect_for_test(cx);
    send(Pad::Tracks, cx);
    assert!(view.read_with(cx, |v, _| v.tracks.open));
    send(Pad::Back, cx);
    assert!(!view.read_with(cx, |v, _| v.tracks.open));
    assert!(
        !button_focused(&view, cx),
        "el mando lo abrió: vuelve al reproductor"
    );
}

/// HU-42: el aviso se ve sin controles, se quita solo y no pasa a la siguiente reproducción.
#[gpui::test]
fn the_damaged_source_warning_hides_itself(cx: &mut TestAppContext) {
    let (view, _, cx) = open(cx);
    let shown = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        cx.debug_bounds("player-damaged-source").is_some()
    };
    assert!(!shown(cx));
    view.update(cx, PlayerView::warn_damaged_source);
    assert!(shown(cx));
    cx.executor().advance_clock(NOTICE_TIME);
    assert!(!shown(cx));
    view.update(cx, PlayerView::warn_damaged_source);
    cx.update(|window, cx| view.update(cx, |view, cx| view.restart(window, cx)));
    assert!(!shown(cx));
}

fn status(view: &gpui::Entity<PlayerView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, _| view.status())
}

fn shown(selector: &'static str, cx: &mut VisualTestContext) -> bool {
    cx.run_until_parked();
    cx.debug_bounds(selector).is_some()
}

fn buffering(player: &FakePlayer, percent: Option<u8>, ms: u64, cx: &mut VisualTestContext) {
    player.info.lock().unwrap().buffering = percent;
    cx.executor().advance_clock(Duration::from_millis(ms));
}

/// CA-63.6, y la regresión de la banda que se ocultaba sin datos.
#[gpui::test]
fn waiting_for_data_shows_small_waves_after_a_moment_and_brings_the_band_back(
    cx: &mut TestAppContext,
) {
    let (view, player, cx) = open(cx);
    cx.executor().advance_clock(HIDE_AFTER * 2);
    assert!(!visible(&view, cx));

    buffering(&player, Some(40), 200, cx);
    assert!(visible(&view, cx), "la espera devuelve la banda");
    assert!(!shown("player-stall", cx), "una espera corta no se ve");
    buffering(&player, Some(40), 400, cx);
    assert!(shown("player-stall", cx));
    assert_eq!(status(&view, cx), None, "sin texto ni porcentaje");
    cx.executor().advance_clock(HIDE_AFTER * 3);
    assert!(visible(&view, cx), "la banda no se oculta mientras espera");
    // El clic en el centro sigue pausando.
    let center = cx.update(|window, _| {
        let size = window.viewport_size();
        point(size.width / 2., size.height / 2.)
    });
    cx.simulate_click(center, Modifiers::default());
    assert_eq!(*player.calls.lock().unwrap(), [Call::Pause(true)]);

    // Entre dos saltos hay un instante con datos: no parpadea.
    buffering(&player, None, 200, cx);
    assert!(shown("player-stall", cx));
    buffering(&player, Some(0), 200, cx);
    assert!(shown("player-stall", cx));
    buffering(&player, None, 600, cx);
    assert!(!shown("player-stall", cx));
    buffering(&player, Some(0), 200, cx);
    buffering(&player, None, 600, cx);
    assert!(!shown("player-stall", cx), "menos de 300 ms no se ve");
}

/// CA-63.1, 63.5: antes del primer fotograma solo hay «volver» sobre la pantalla de apertura.
#[gpui::test]
fn the_opening_screen_replaces_the_controls_until_the_first_frame(cx: &mut TestAppContext) {
    let (view, player, cx) = opening(cx);
    with_tracks(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    assert!(shown("player-loading", cx) && shown("player-back", cx));
    assert!(!shown("player-band", cx) && !shown("player-choose", cx));
    // Sin foto queda el fondo neutro; el volumen sigue y el panel de pistas no se abre.
    cx.simulate_keystrokes("t down");
    assert!(!view.read_with(cx, |view, _| view.tracks.open));
    assert_eq!(*player.calls.lock().unwrap(), [Call::Volume(75.)]);

    // Un fotograma en negro antes de abrir el medio no la quita.
    player.info.lock().unwrap().state = PlaybackState::Loading;
    cx.executor().advance_clock(REFRESH_INFO);
    frame(&view, &player, cx);
    assert!(shown("player-loading", cx));
    player.info.lock().unwrap().state = PlaybackState::Playing;
    frame(&view, &player, cx);
    cx.executor().advance_clock(loading::FADE);
    assert!(!shown("player-loading", cx) && shown("player-band", cx));

    // Reintentar la vuelve a mostrar, y un fallo la quita.
    player.info.lock().unwrap().state = PlaybackState::Loading;
    view.update_in(cx, |view, window, cx| view.restart(window, cx));
    assert!(shown("player-loading", cx));
    player.info.lock().unwrap().state = PlaybackState::Failed("sin red".into());
    cx.executor().advance_clock(REFRESH_INFO);
    assert!(!shown("player-loading", cx));
    assert_eq!(status(&view, cx).as_deref(), Some(crate::messages::PLAY));
}

/// CA-63.4: a los 20 s sin datos se ofrece otra fuente; si llegan, el aviso se va.
#[gpui::test]
fn a_late_source_offers_another_one_until_data_arrives(cx: &mut TestAppContext) {
    let (view, player, cx) = opening(cx);
    let bytes = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let read = bytes.clone();
    view.update(cx, |view, cx| {
        view.wait_for_source(cx);
        view.count_received(Box::new(move || {
            Some(read.load(std::sync::atomic::Ordering::Relaxed))
        }));
    });
    let chosen = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = chosen.clone();
    cx.update(|_, cx| {
        cx.subscribe(&view, move |_, action, _| {
            if matches!(action, PlayerAction::ChooseSource) {
                count.set(count.get() + 1);
            }
        })
        .detach();
    });
    cx.executor().advance_clock(Duration::from_millis(19_800));
    assert!(!shown("player-choose", cx));
    cx.executor().advance_clock(REFRESH_INFO);
    assert!(shown("player-choose", cx));
    cx.run_until_parked();
    assert!(view.update_in(cx, |view, window, _| view.retry_focus.is_focused(window)));
    cx.simulate_keystrokes("enter");
    assert_eq!(chosen.get(), 1);
    cx.simulate_keystrokes("space");
    assert_eq!(chosen.get(), 1, "Espacio sigue siendo pausa");
    cx.dispatch_action(Activate);
    assert_eq!(chosen.get(), 2);

    bytes.store(1, std::sync::atomic::Ordering::Relaxed);
    cx.executor().advance_clock(REFRESH_INFO);
    assert!(!shown("player-choose", cx));
    cx.run_until_parked();
    assert!(view.update_in(cx, |view, window, _| view.focus.is_focused(window)));
    assert!(player.calls.lock().unwrap().is_empty());
}

/// CA-44.1: un fallo ofrece elegir otra fuente, con el foco puesto.
#[gpui::test]
fn a_failed_source_offers_to_choose_another(cx: &mut TestAppContext) {
    let (view, player, cx) = open(cx);
    let chosen = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = chosen.clone();
    cx.update(|_, cx| {
        cx.subscribe(&view, move |_, action, _| {
            if matches!(action, PlayerAction::ChooseSource) {
                count.set(count.get() + 1);
            }
        })
        .detach();
    });
    cx.simulate_accessibility_activation();
    assert!(!shown("player-failed-choose", cx));
    player.info.lock().unwrap().state = PlaybackState::Failed("sin red".into());
    cx.executor().advance_clock(REFRESH_INFO);
    assert!(shown("player-failed-choose", cx));
    let (_, focused) = cx.update(|window, _| input::accessible_for_test(window));
    assert_eq!(focused.as_deref(), Some("Button Elegir otra fuente"));

    cx.simulate_keystrokes("enter");
    assert_eq!(chosen.get(), 1);
    // El botón principal del mando.
    cx.dispatch_action(Activate);
    assert_eq!(chosen.get(), 2);
    let at = cx.debug_bounds("player-failed-choose").unwrap().center();
    cx.simulate_click(at, gpui::Modifiers::default());
    assert_eq!(chosen.get(), 3);
    assert!(player.calls.lock().unwrap().is_empty());
}

/// En los dos modos: el de televisión escala un 25 %.
#[gpui::test]
fn the_opening_screen_fits_the_smallest_window_with_a_long_title_and_a_photo(
    cx: &mut TestAppContext,
) {
    let (view, player, cx) = opening(cx);
    let window = size(px(960.), px(600.));
    cx.simulate_resize(window);
    player.info.lock().unwrap().state = PlaybackState::Loading;
    let photo = image::DynamicImage::ImageRgb8(image::RgbImage::from_pixel(
        64,
        36,
        image::Rgb([255, 255, 255]),
    ));
    let mut jpeg = std::io::Cursor::new(Vec::new());
    photo.write_to(&mut jpeg, image::ImageFormat::Jpeg).unwrap();
    view.update(cx, |view, _| {
        view.describe(loading::Cover {
            title: "Un título larguísimo que no acaba nunca ".repeat(4).into(),
            detail: Some("Temporada 1 · Episodio 1".into()),
            art: Some(Arc::new(crate::widgets::picture(jpeg.into_inner()))),
            episode: true,
        });
    });
    cx.executor().advance_clock(Duration::from_secs(20));
    for scale in [1., 1.25] {
        cx.update(|window, _| window.set_rem_size(px(crate::theme::BASE_REM * scale)));
        cx.update(|window, _| window.refresh());
        assert!(shown("player-loading-veil", cx), "{scale}");
        let veil = cx.debug_bounds("player-loading-veil").unwrap();
        assert_eq!(veil.size, window, "el velo cubre la foto entera");
        for selector in [
            "player-loading-title",
            "player-status",
            "player-choose",
            "player-back",
        ] {
            assert!(shown(selector, cx), "{selector}");
            let bounds = cx.debug_bounds(selector).unwrap();
            assert!(
                bounds.left() >= px(0.)
                    && bounds.top() >= px(0.)
                    && bounds.right() <= window.width
                    && bounds.bottom() <= window.height,
                "{scale} {selector}: {bounds:?}"
            );
        }
    }
}

/// CA-50.6: Y y Menú llegan al reproductor como silenciar y pantalla completa.
#[cfg(target_os = "windows")]
#[gpui::test]
fn the_gamepad_mutes_and_toggles_fullscreen(cx: &mut TestAppContext) {
    use crate::input::gamepad::{Command as Pad, connect_for_test};
    let (_, player, cx) = open(cx);
    let mut send = connect_for_test(cx);
    send(Pad::Mute, cx);
    assert_eq!(*player.calls.lock().unwrap(), [Call::Mute(true)]);
    send(Pad::Fullscreen, cx);
    cx.update(|window, _| assert!(window.is_fullscreen()));
}

#[gpui::test]
fn raising_the_volume_unmutes_and_lowering_it_does_not(cx: &mut TestAppContext) {
    let (_, player, cx) = open(cx);
    cx.simulate_keystrokes("m down up");
    assert_eq!(
        *player.calls.lock().unwrap(),
        [
            Call::Mute(true),
            Call::Volume(75.),
            Call::Mute(false),
            Call::Volume(80.),
        ]
    );
}

/// La barra de volumen se ve al pasar el ratón y un momento tras cambiarlo, sin mover la banda.
#[gpui::test]
fn the_volume_bar_appears_without_moving_the_band(cx: &mut TestAppContext) {
    let (_, _, cx) = open(cx);
    let measure = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        [
            "player-band",
            "player-mute",
            "player-pause",
            "player-fullscreen",
        ]
        .map(|key| cx.debug_bounds(key).unwrap())
    };
    let resting = measure(cx);
    assert!(cx.debug_bounds("player-volume").is_none());

    cx.simulate_mouse_move(resting[1].center(), None, Modifiers::default());
    assert_eq!(measure(cx), resting);
    let bar = cx.debug_bounds("player-volume").unwrap();
    cx.simulate_mouse_move(bar.center(), None, Modifiers::default());
    assert_eq!(measure(cx), resting);
    assert!(cx.debug_bounds("player-volume").is_some(), "sobre la barra");
    cx.simulate_mouse_move(resting[2].center(), None, Modifiers::default());
    cx.run_until_parked();
    assert!(cx.debug_bounds("player-volume").is_none());

    cx.simulate_keystrokes("up");
    cx.run_until_parked();
    assert!(cx.debug_bounds("player-volume").is_some());
    cx.executor().advance_clock(VOLUME_FLASH);
    cx.run_until_parked();
    assert!(cx.debug_bounds("player-volume").is_none());
}

/// CA-50.4: un botón de solo icono con el foco muestra su nombre.
#[gpui::test]
fn a_focused_icon_button_shows_its_name(cx: &mut TestAppContext) {
    let (_, player, cx) = open(cx);
    with_tracks(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    let button = cx.debug_bounds("player-tracks").unwrap();
    cx.simulate_click(button.center(), Modifiers::default());
    assert!(cx.debug_bounds("hint-Audio y subtítulos").is_none());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("hint-Audio y subtítulos").is_some());
}

/// CA-19.2: la pista en uso se marca además del color.
#[gpui::test]
fn the_active_track_has_a_check_mark(cx: &mut TestAppContext) {
    let (_, player, cx) = open(cx);
    with_tracks(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    cx.simulate_keystrokes("t");
    assert!(cx.debug_bounds("check").is_some());
}

/// CA-18.12: el centro pausa con un clic y cada lado salta con dos.
#[gpui::test]
fn clicking_the_video_pauses_and_double_clicking_a_side_jumps(cx: &mut TestAppContext) {
    let (_, player, cx) = open(cx);
    with_tracks(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    cx.simulate_resize(size(px(1280.), px(720.)));
    let click = |x: f32, count: usize, cx: &mut VisualTestContext| {
        let (position, button) = (point(px(x), px(300.)), MouseButton::Left);
        for click_count in 1..=count {
            cx.simulate_event(MouseDownEvent {
                position,
                button,
                click_count,
                ..Default::default()
            });
            cx.simulate_event(MouseUpEvent {
                position,
                button,
                click_count,
                ..Default::default()
            });
        }
        std::mem::take(&mut *player.calls.lock().unwrap())
    };
    assert_eq!(click(640., 1, cx), [Call::Pause(true)]);
    assert_eq!(click(640., 1, cx), [Call::Pause(false)]);
    assert_eq!(click(100., 1, cx), []);
    assert_eq!(click(1180., 1, cx), []);
    assert_eq!(click(100., 2, cx), [Call::Jump(-10.)]);
    assert_eq!(click(1180., 3, cx), [Call::Jump(10.), Call::Jump(10.)]);
    // Con el panel de pistas abierto, el vídeo no responde.
    cx.simulate_keystrokes("t");
    assert_eq!(click(640., 1, cx), []);
    assert_eq!(click(100., 2, cx), []);
}

/// La pausa queda en el centro de la ventana, en una sola fila y en los dos tamaños de letra.
#[gpui::test]
fn pause_stays_centred(cx: &mut TestAppContext) {
    let (_, player, cx) = open(cx);
    with_tracks(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    cx.simulate_resize(size(px(1280.), px(720.)));
    for rem in [16., 20.] {
        cx.update(|window, _| {
            window.set_rem_size(px(rem));
            window.refresh();
        });
        let keys = [
            "player-mute",
            "player-back-10",
            "player-pause",
            "player-forward-10",
            "player-fullscreen",
        ];
        let measure = |cx: &mut VisualTestContext| {
            cx.run_until_parked();
            keys.map(|key| cx.debug_bounds(key).unwrap())
        };
        cx.simulate_keystrokes("x");
        let [mute, back, pause, forward, fullscreen] = measure(cx);
        let off = |a: Pixels, b: Pixels| f32::from(a - b).abs();
        assert!(off(pause.center().x, px(640.)) <= 1., "{rem}: {pause:?}");
        let sides = (px(640.) - back.center().x, forward.center().x - px(640.));
        assert!(off(sides.0, sides.1) <= 1., "{rem}: {sides:?}");
        for other in [mute, fullscreen] {
            assert!(off(other.center().y, pause.center().y) <= 1., "una fila");
        }
        cx.simulate_mouse_move(pause.center(), None, Modifiers::default());
        assert_eq!(measure(cx), [mute, back, pause, forward, fullscreen]);
    }
}

#[gpui::test]
fn the_speaker_name_sits_above_the_band(cx: &mut TestAppContext) {
    let (_, _, cx) = open(cx);
    let at = cx.debug_bounds("player-mute").unwrap().center();
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.run_until_parked();
    let name = cx.debug_bounds("player-mute-hint").unwrap();
    assert!(name.bottom() <= cx.debug_bounds("player-band").unwrap().top());
}

/// Subtítulo de pista `id`; el del respaldo si `external`.
fn subtitle(id: u32, lang: &str, forced: bool, external: bool) -> Track {
    Track {
        id,
        lang: Some(lang.into()),
        title: external.then(|| application::FALLBACK_ORIGIN.into()),
        selected: false,
        external,
        forced,
        hearing_impaired: false,
        visual_impaired: false,
    }
}

/// Pasa `secs` segundos leyendo el reproductor como lo hace la pantalla.
fn pass(secs: u32, cx: &mut VisualTestContext) {
    for _ in 0..secs * 5 {
        cx.executor().advance_clock(REFRESH_INFO);
        cx.run_until_parked();
    }
}

fn open_with_subtitles(
    cx: &mut TestAppContext,
    language: Option<domain::Language>,
) -> (
    gpui::Entity<PlayerView>,
    Arc<FakePlayer>,
    &mut VisualTestContext,
) {
    let (view, player, cx) = open(cx);
    view.update(cx, |view, _| view.prefer_subtitles(language));
    (view, player, cx)
}

fn have(player: &FakePlayer, tracks: Vec<Track>, cx: &mut VisualTestContext) {
    player.info.lock().unwrap().subtitle_tracks = tracks;
    pass(1, cx);
}

fn selected(player: &FakePlayer) -> Vec<Option<u32>> {
    let calls = player.calls.lock().unwrap();
    calls
        .iter()
        .filter_map(|call| match call {
            Call::Subtitle(id) => Some(*id),
            _ => None,
        })
        .collect()
}

const LATINO: Option<domain::Language> = Some(domain::Language::SpanishLatam);

/// CA-60.3 y 60.5: entra la primera que sirve y una mejor la sustituye solo al principio.
#[gpui::test]
fn a_better_subtitle_replaces_the_first_only_in_the_first_seconds(cx: &mut TestAppContext) {
    let (_, player, cx) = open_with_subtitles(cx, LATINO);
    let unspecified = subtitle(1, "spa", false, false);
    let latin = subtitle(2, "es-419", false, true);
    have(&player, vec![unspecified.clone()], cx);
    assert_eq!(selected(&player), [Some(1)]);
    have(&player, vec![unspecified, latin], cx);
    assert_eq!(selected(&player), [Some(1), Some(2)]);
}

#[gpui::test]
fn a_better_subtitle_that_arrives_after_five_seconds_waits(cx: &mut TestAppContext) {
    let (_, player, cx) = open_with_subtitles(cx, LATINO);
    let unspecified = subtitle(1, "spa", false, false);
    have(&player, vec![unspecified.clone()], cx);
    pass(5, cx);
    have(
        &player,
        vec![unspecified, subtitle(2, "es-419", false, true)],
        cx,
    );
    assert_eq!(selected(&player), [Some(1)]);
}

#[gpui::test]
fn once_some_text_was_shown_the_subtitle_is_not_replaced(cx: &mut TestAppContext) {
    let (_, player, cx) = open_with_subtitles(cx, LATINO);
    let unspecified = subtitle(1, "spa", false, false);
    have(&player, vec![unspecified.clone()], cx);
    player.info.lock().unwrap().subtitle_shown = true;
    have(
        &player,
        vec![unspecified, subtitle(2, "es-419", false, true)],
        cx,
    );
    assert_eq!(selected(&player), [Some(1)]);
}

#[gpui::test]
fn without_any_the_first_that_serves_enters_however_late(cx: &mut TestAppContext) {
    let (_, player, cx) = open_with_subtitles(cx, LATINO);
    pass(20, cx);
    have(&player, vec![subtitle(3, "spa", false, true)], cx);
    assert_eq!(selected(&player), [Some(3)]);
}

/// CA-60.6: lo que elija la persona, también «Desactivados», manda hasta el siguiente vídeo.
#[gpui::test]
fn a_choice_made_before_the_automatic_one_arrives_wins(cx: &mut TestAppContext) {
    let (view, player, cx) = open_with_subtitles(cx, LATINO);
    view.update(cx, |view, cx| view.pick_subtitle(None, cx));
    have(&player, vec![subtitle(1, "spa", false, false)], cx);
    assert_eq!(selected(&player), [None]);

    view.update_in(cx, |view, window, cx| view.restart(window, cx));
    pass(1, cx);
    assert_eq!(selected(&player), [None, Some(1)]);
}

/// CA-60.8: con «Ninguno» nada se activa ni se avisa.
#[gpui::test]
fn without_a_subtitle_preference_nothing_is_turned_on(cx: &mut TestAppContext) {
    let (view, player, cx) = open_with_subtitles(cx, None);
    have(&player, vec![subtitle(1, "spa", false, false)], cx);
    view.update(cx, |view, cx| view.subtitles_searched(cx));
    pass(3, cx);
    assert!(selected(&player).is_empty());
    assert!(cx.debug_bounds("player-notice").is_none());
}

/// CA-60.3 y 60.4: los forzados no cuentan, y que no haya se dice una vez y solo al final.
#[gpui::test]
fn the_lack_of_subtitles_is_said_once_after_looking_everywhere(cx: &mut TestAppContext) {
    let (view, player, cx) = open_with_subtitles(cx, LATINO);
    have(&player, vec![subtitle(1, "spa", true, false)], cx);
    pass(10, cx);
    assert!(cx.debug_bounds("player-notice").is_none(), "aún se busca");
    view.update(cx, |view, cx| view.subtitles_searched(cx));
    pass(2, cx);
    assert!(cx.debug_bounds("player-notice").is_some());
    pass(10, cx);
    assert!(cx.debug_bounds("player-notice").is_none(), "una sola vez");
    assert!(selected(&player).is_empty());
}

/// CA-80.4: con el aviso a la vista, el botón de pistas y su panel conservan sus teclas.
#[gpui::test]
fn with_the_notice_the_tracks_button_and_panel_keep_their_keys(cx: &mut TestAppContext) {
    let (view, player, cx) = open(cx);
    with_tracks(&player);
    player.info.lock().unwrap().position_secs = Some(50.);
    let next = super::super::next::NextUp {
        series: "Serie".into(),
        name: "3. Tercero".into(),
        art: None,
        ready: true,
        stayed: false,
    };
    view.update(cx, |view, cx| {
        let episodes = Episodes {
            previous: false,
            next: true,
        };
        view.offer_episodes(episodes, Some(next), cx);
    });
    cx.executor().advance_clock(REFRESH_INFO);
    cx.run_until_parked();
    assert!(shown("player-next-go", cx));

    view.update_in(cx, |view, window, cx| {
        window.focus(&view.tracks_focus, cx);
    });
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| view.tracks.open));
    assert!(!shown("player-next-go", cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!view.read_with(cx, |view, _| view.tracks.open));
    assert!(
        shown("player-next-go", cx),
        "Esc cerró el panel, no el aviso"
    );
}

/// El reproductor con una intro de 10 a 30 s en un vídeo de 600, y la posición en `at`.
fn with_intro(
    at: f64,
    cx: &mut TestAppContext,
) -> (
    gpui::Entity<PlayerView>,
    Arc<FakePlayer>,
    &mut VisualTestContext,
) {
    let (view, player, cx) = open(cx);
    player.info.lock().unwrap().duration_secs = Some(600.);
    let intro = application::Intro {
        start_secs: 10.,
        end_secs: 30.,
    };
    view.update(cx, |view, cx| view.offer_intros(vec![intro], cx));
    move_to(&player, at, cx);
    (view, player, cx)
}

fn move_to(player: &FakePlayer, at: f64, cx: &mut VisualTestContext) {
    player.info.lock().unwrap().position_secs = Some(at);
    cx.executor().advance_clock(REFRESH_INFO);
    cx.run_until_parked();
}

/// CA-101.1: solo durante la intro, también con los controles ocultos, y el clic la salta.
#[gpui::test]
fn the_intro_button_shows_only_during_the_intro_and_jumps_to_its_end(cx: &mut TestAppContext) {
    let (view, player, cx) = with_intro(5., cx);
    cx.executor().advance_clock(HIDE_AFTER);
    cx.run_until_parked();
    assert!(!visible(&view, cx));
    for (at, on) in [(5., false), (10., true), (29.9, true), (30., false)] {
        move_to(&player, at, cx);
        assert_eq!(shown("player-skip-intro", cx), on, "{at}");
    }
    move_to(&player, 12., cx);
    assert!(!visible(&view, cx), "sale sin traer los controles");
    let place = cx.debug_bounds("player-skip-intro").unwrap();
    cx.simulate_click(place.center(), Modifiers::default());
    assert_eq!(*player.calls.lock().unwrap(), [Call::Seek(30.)]);
    assert!(visible(&view, cx));
}

/// Deja pasar `ms` y pinta: el paso de un sitio a otro va por fotogramas.
fn settle(ms: u64, cx: &mut VisualTestContext) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
}

/// CA-101.1: en la esquina sin controles y encima de la banda con ellos; el clic donde estaba
/// sigue valiendo aunque el ratón los haga salir.
#[gpui::test]
fn the_intro_button_follows_the_band_and_a_click_on_the_way_still_counts(cx: &mut TestAppContext) {
    let (view, player, cx) = with_intro(12., cx);
    let edge = cx.update(|window, _| window.rem_size() * super::super::next::EDGE);
    let bottom = cx.update(|window, _| window.viewport_size().height);
    let place = |cx: &mut VisualTestContext| cx.debug_bounds("player-skip-intro").unwrap();
    settle(300, cx);
    let band = cx.debug_bounds("player-band").unwrap();
    assert_eq!(place(cx).bottom(), band.top() - edge);
    settle(4000, cx);
    settle(300, cx);
    assert!(!visible(&view, cx));
    let low = place(cx);
    assert_eq!(low.bottom(), bottom - edge);

    cx.simulate_event(MouseMoveEvent {
        position: low.center(),
        pressed_button: None,
        modifiers: Modifiers::default(),
    });
    settle(300, cx);
    assert_eq!(place(cx).bottom(), band.top() - edge);
    assert!(player.calls.lock().unwrap().is_empty());
    cx.simulate_click(low.center(), Modifiers::default());
    assert_eq!(*player.calls.lock().unwrap(), [Call::Seek(30.)]);
}

/// CA-101.3.
#[gpui::test]
fn enter_skips_the_intro_space_pauses_and_escape_only_removes_the_button(cx: &mut TestAppContext) {
    let (view, player, cx) = with_intro(12., cx);
    let left = std::rc::Rc::new(std::cell::Cell::new(false));
    let leaving = left.clone();
    cx.update(|_, cx| {
        cx.subscribe(&view, move |_, action, _| {
            if matches!(action, PlayerAction::Back) {
                leaving.set(true);
            }
        })
        .detach();
    });
    cx.simulate_keystrokes("space space enter");
    assert_eq!(
        *player.calls.lock().unwrap(),
        [Call::Pause(true), Call::Pause(false), Call::Seek(30.)]
    );
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!shown("player-skip-intro", cx) && !left.get());
    cx.simulate_keystrokes("enter escape");
    assert_eq!(
        player.calls.lock().unwrap().last(),
        Some(&Call::Pause(true))
    );
    assert!(left.get(), "sin el botón, Esc sale como siempre");
}

/// CA-101.3 y CA-101.6.
#[gpui::test]
fn the_track_panel_hides_the_intro_button_and_another_media_forgets_it(cx: &mut TestAppContext) {
    let (view, player, cx) = with_intro(12., cx);
    with_tracks(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    cx.simulate_keystrokes("t");
    cx.run_until_parked();
    assert!(!shown("player-skip-intro", cx));
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(shown("player-skip-intro", cx));
    view.update_in(cx, |view, window, cx| view.restart(window, cx));
    frame(&view, &player, cx);
    move_to(&player, 13., cx);
    assert!(!shown("player-skip-intro", cx));
}

/// Una intro de una versión más larga llevaría al final del vídeo.
#[gpui::test]
fn an_intro_that_ends_after_the_video_is_not_offered(cx: &mut TestAppContext) {
    let (_, player, cx) = with_intro(12., cx);
    player.info.lock().unwrap().duration_secs = Some(29.);
    move_to(&player, 13., cx);
    assert!(!shown("player-skip-intro", cx));
}

/// CA-119.1: apagado en Configuración, ni botón, ni panel, ni medida.
#[gpui::test]
fn without_the_setting_there_is_no_resource_monitor(cx: &mut TestAppContext) {
    let (_, player, cx) = open(cx);
    cx.simulate_resize(size(px(960.), px(600.)));
    cx.simulate_keystrokes("i");
    cx.run_until_parked();
    assert!(!player.watched.load(std::sync::atomic::Ordering::Relaxed));
    for place in ["player-monitor", "player-monitor-panel"] {
        assert!(cx.debug_bounds(place).is_none(), "{place}");
    }
}

/// CA-119.2, CA-119.3 y CA-119.7: ratón, teclado y mando abren y cierran el panel, que cuenta lo
/// perdido desde antes de abrirlo y no llega a los controles.
#[cfg(target_os = "windows")]
#[gpui::test]
fn the_resource_monitor_opens_from_every_input(cx: &mut TestAppContext) {
    cx.update(|cx| Monitor::offer(true, cx));
    let (view, player, cx) = open(cx);
    cx.simulate_resize(size(px(960.), px(600.)));
    assert!(player.watched.load(std::sync::atomic::Ordering::Relaxed));
    *player.stats.lock().unwrap() = Some(application::VideoStats {
        width: 1920,
        height: 1080,
        lost: 4,
        ..Default::default()
    });
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(1));
    cx.run_until_parked();
    assert!(cx.debug_bounds("player-monitor-panel").is_none());

    let button = cx.debug_bounds("player-monitor").expect("el botón");
    cx.simulate_click(button.center(), Modifiers::default());
    let panel = cx.debug_bounds("player-monitor-panel").expect("el panel");
    assert!(cx.debug_bounds("player-monitor-strip").is_some());
    assert!(panel.bottom() < button.top());

    let shown = |cx: &mut VisualTestContext| cx.debug_bounds("player-monitor-panel").is_some();
    cx.simulate_keystrokes("i");
    assert!(!shown(cx));
    let mut send = crate::input::gamepad::connect_for_test(cx);
    send(crate::input::gamepad::Command::Monitor, cx);
    assert!(shown(cx));

    // Enter pulsa el botón enfocado en lugar de pausar.
    view.update_in(cx, |view, window, cx| {
        window.focus(&view.monitor_focus, cx);
    });
    cx.simulate_keystrokes("enter");
    assert!(!shown(cx));
    assert!(player.calls.lock().unwrap().is_empty());
}

/// CA-119.4 y CA-119.7: con pérdidas y un nombre de dos líneas, el panel no llega a la banda ni a
/// la columna de los avisos, tampoco en Televisión con la ventana más pequeña.
#[gpui::test]
fn the_resource_monitor_leaves_the_controls_and_notices_clear(cx: &mut TestAppContext) {
    cx.update(|cx| Monitor::offer(true, cx));
    let (view, player, cx) = open(cx);
    for mode in [
        application::DisplayMode::Desktop,
        application::DisplayMode::Television,
    ] {
        let rem = crate::theme::BASE_REM * crate::theme::scale(mode);
        cx.update(|window, _| window.set_rem_size(px(rem)));
        cx.simulate_resize(size(px(960.), px(600.)));
        *player.stats.lock().unwrap() = Some(application::VideoStats {
            width: 3840,
            height: 2160,
            decoder: Some("d3d11va".into()),
            lost: 4,
            ..Default::default()
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(1));
        cx.run_until_parked();
        view.update(cx, |view, cx| {
            view.readings.usage = crate::system::Usage {
                cpu: Some(100.),
                gpu: Some(100.),
                memory: Some(1 << 31),
                processor: None,
                video_adapter: Some("NVIDIA GeForce GTX 1650 Ti".into()),
            };
            cx.notify();
        });
        if cx.debug_bounds("player-monitor-panel").is_none() {
            cx.simulate_keystrokes("i");
        }
        let panel = cx.debug_bounds("player-monitor-panel").expect("el panel");
        let band = cx.debug_bounds("player-band").expect("la banda");
        assert!(panel.bottom() <= band.top(), "{mode:?}: {panel:?} {band:?}");
        // La tarjeta del siguiente episodio, abajo a la derecha, es lo que más se acerca.
        use super::super::next::{EDGE, Shape};
        let card = Shape::card(
            size(960. / rem, 600. / rem),
            f32::from(band.size.height) / rem,
        );
        let card = px(960. - (EDGE + card.width) * rem);
        assert!(panel.right() <= card, "{mode:?}: {panel:?} {card:?}");
    }
}
