use super::*;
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
}

impl Default for FakePlayer {
    fn default() -> Self {
        Self {
            calls: Mutex::default(),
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
        None
    }

    fn on_frame(&self, _: Box<dyn Fn() + Send + Sync>) {}
}

fn open(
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
fn gamepad_pauses_seeks_changes_volume_and_navigates_the_track_dialog(cx: &mut TestAppContext) {
    use crate::input::gamepad::{Command as Pad, connect_for_test};
    let (view, player, cx) = open(cx);
    with_tracks(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    let mut send = connect_for_test(cx);
    send(Pad::Activate, cx);
    send(Pad::Right, cx);
    send(Pad::Right, cx); // repetición al mantener: no salta otra vez
    send(Pad::Up, cx);
    send(Pad::Down, cx);
    assert_eq!(
        *player.calls.lock().unwrap(),
        [
            Call::Pause(true),
            Call::Jump(10.),
            Call::Volume(85.),
            Call::Volume(80.)
        ]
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
    };
    player.info.lock().unwrap().subtitle_tracks = vec![sub(10, false), sub(11, true)];
    cx.executor().advance_clock(REFRESH_INFO);
    cx.simulate_keystrokes("t");
    assert!(cx.debug_bounds("player-tracks-panel").is_some());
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
    cx.simulate_keystrokes("down down");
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

fn one_audio_track(player: &FakePlayer) {
    let track = Track {
        id: 1,
        lang: None,
        title: None,
        selected: true,
        external: false,
    };
    player.info.lock().unwrap().audio_tracks = vec![track];
}

fn button_focused(view: &gpui::Entity<PlayerView>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| view.read(cx).tracks_focus.is_focused(window))
}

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

/// CA-55.4: con el panel abierto no hay ayudas, y Espacio elige la fila enfocada.
#[gpui::test]
fn the_open_track_panel_hides_the_help_and_space_picks_a_row(cx: &mut TestAppContext) {
    let (view, player, cx) = open(cx);
    with_tracks(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    let keys = [
        "help-Back",
        "help-Mute",
        "help-Rewind",
        "help-Pause",
        "help-Forward",
        "help-Tracks",
        "help-Fullscreen",
    ];
    let shown = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        keys.map(|key| cx.debug_bounds(key).is_some())
    };
    assert_eq!(shown(cx), [true; 7]);
    cx.simulate_keystrokes("t");
    assert_eq!(shown(cx), [false; 7]);
    cx.simulate_keystrokes("down down space");
    assert_eq!(*player.calls.lock().unwrap(), [Call::Audio(2)]);
    cx.simulate_keystrokes("escape");
    assert!(!view.read_with(cx, |v, _| v.tracks.open));
    assert_eq!(shown(cx), [true; 7]);
}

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
    let now = cx.executor().now();
    view.read_with(cx, |view, _| view.status(now))
}

/// Regresión: sin datos la imagen se congelaba, la banda se ocultaba y nada decía por qué.
#[gpui::test]
fn waiting_for_data_is_said_and_brings_the_band_back(cx: &mut TestAppContext) {
    let (view, player, cx) = open(cx);
    cx.executor().advance_clock(HIDE_AFTER * 2);
    assert!(!visible(&view, cx));

    player.info.lock().unwrap().buffering = Some(40);
    cx.executor().advance_clock(REFRESH_INFO);
    assert!(visible(&view, cx), "la espera devuelve la banda");
    assert_eq!(status(&view, cx).as_deref(), Some("Cargando… 40 %"));
    cx.executor().advance_clock(HIDE_AFTER * 3);
    assert!(visible(&view, cx), "la banda no se oculta mientras espera");

    player.info.lock().unwrap().buffering = None;
    cx.executor().advance_clock(REFRESH_INFO);
    assert_eq!(status(&view, cx), None);
    cx.executor().advance_clock(HIDE_AFTER * 2);
    assert!(!visible(&view, cx));
}

#[gpui::test]
fn a_slow_start_counts_the_seconds(cx: &mut TestAppContext) {
    let (view, player, cx) = open(cx);
    view.update(cx, |view, cx| view.wait_for_source(cx));
    cx.executor().advance_clock(Duration::from_secs(12));
    assert_eq!(
        status(&view, cx).as_deref(),
        Some("Buscando la fuente… 12 s")
    );

    player.info.lock().unwrap().state = PlaybackState::Loading;
    view.update(cx, |view, cx| view.source_ready(Ok(()), cx));
    assert_eq!(status(&view, cx).as_deref(), Some("Cargando…"));
    cx.executor().advance_clock(Duration::from_secs(5));
    assert_eq!(status(&view, cx).as_deref(), Some("Cargando… 5 s"));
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

/// CA-50.4: un diálogo que abre con el foco en un botón de solo icono muestra su nombre.
#[gpui::test]
fn a_focused_icon_button_shows_its_name(cx: &mut TestAppContext) {
    let (_, player, cx) = open(cx);
    with_tracks(&player);
    cx.executor().advance_clock(REFRESH_INFO);
    assert!(cx.debug_bounds("hint-Cerrar").is_none());
    cx.simulate_keystrokes("t");
    assert!(cx.debug_bounds("hint-Cerrar").is_some());
    cx.simulate_keystrokes("down");
    assert!(cx.debug_bounds("hint-Cerrar").is_none());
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

/// La pausa queda en el centro de la ventana, con las ayudas debajo de su icono o sin verse, en
/// una sola fila y en los dos tamaños de letra.
#[gpui::test]
fn pause_stays_centred_and_the_help_takes_no_width(cx: &mut TestAppContext) {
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
        let band = cx.debug_bounds("player-band").unwrap();
        for (key, icon) in [
            ("help-Mute", mute),
            ("help-Rewind", back),
            ("help-Pause", pause),
            ("help-Forward", forward),
            ("help-Fullscreen", fullscreen),
        ] {
            let help = cx.debug_bounds(key).unwrap();
            assert!(off(help.center().x, icon.center().x) <= 1., "{key} {rem}");
            // Bajo el dibujo, que mide como mucho 1,5 rem, y dentro de la banda.
            assert!(help.top() >= icon.center().y + px(0.7 * rem), "{key} {rem}");
            assert!(help.bottom() <= band.bottom(), "{key} {rem}");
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
