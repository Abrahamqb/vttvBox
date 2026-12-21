use super::*;
use application::{ExternalSubtitle, MediaSource, PlayerError, VideoFrame};
use gpui::{Modifiers, TestAppContext, VisualTestContext, point, px};
use std::sync::Mutex;

#[derive(Debug, PartialEq)]
pub(crate) enum Call {
    Load,
    Pause(bool),
    Seek(f64),
    Jump(f64),
    Volume(f64),
    Mute(bool),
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

    fn add_subtitle(&self, _: ExternalSubtitle) {}
    fn select_audio(&self, _: u32) {}
    fn select_subtitle(&self, _: Option<u32>) {}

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
    cx.simulate_keystrokes("space space left right down down up m m");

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
