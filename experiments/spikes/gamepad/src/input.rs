use std::thread;
use std::time::{Duration, Instant};

use async_channel::Sender;
use windows_sys::Win32::Foundation::{ERROR_DEVICE_NOT_CONNECTED, ERROR_SUCCESS};
use windows_sys::Win32::UI::Input::XboxController::{
    XINPUT_GAMEPAD, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_DPAD_DOWN,
    XINPUT_GAMEPAD_DPAD_LEFT, XINPUT_GAMEPAD_DPAD_RIGHT, XINPUT_GAMEPAD_DPAD_UP,
    XINPUT_GAMEPAD_LEFT_THUMB_DEADZONE, XINPUT_STATE, XInputGetState,
};

const POLL: Duration = Duration::from_millis(8);
const SEARCH: Duration = Duration::from_millis(250);
const REPEAT_DELAY: Duration = Duration::from_millis(320);
const REPEAT_INTERVAL: Duration = Duration::from_millis(120);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Up,
    Down,
    Left,
    Right,
    Activate,
    Back,
}

#[derive(Debug)]
pub enum Event {
    Connection(Option<u32>),
    Input {
        command: Command,
        sampled_at: Instant,
    },
}

#[derive(Default)]
pub struct Input {
    slot: Option<u32>,
    held: Option<Command>,
    repeat_at: Option<Instant>,
    buttons: u16,
}

impl Input {
    pub fn sample(
        &mut self,
        current: Option<(u32, XINPUT_GAMEPAD)>,
        now: Instant,
        mut emit: impl FnMut(Event),
    ) {
        let slot = current.map(|(slot, _)| slot);
        if slot != self.slot {
            self.slot = slot;
            self.held = None;
            self.repeat_at = None;
            self.buttons = 0;
            emit(Event::Connection(slot));
        }
        let Some((_, pad)) = current else { return };

        let direction = dpad_direction(pad.wButtons).or_else(|| stick_direction(pad));
        if direction != self.held {
            self.held = direction;
            self.repeat_at = direction.map(|_| now + REPEAT_DELAY);
            if let Some(command) = direction {
                emit(Event::Input {
                    command,
                    sampled_at: now,
                });
            }
        } else if let (Some(command), Some(deadline)) = (direction, self.repeat_at)
            && now >= deadline
        {
            self.repeat_at = Some(now + REPEAT_INTERVAL);
            emit(Event::Input {
                command,
                sampled_at: now,
            });
        }

        let pressed = pad.wButtons & !self.buttons;
        self.buttons = pad.wButtons;
        for (mask, command) in [
            (XINPUT_GAMEPAD_A, Command::Activate),
            (XINPUT_GAMEPAD_B, Command::Back),
        ] {
            if pressed & mask != 0 {
                emit(Event::Input {
                    command,
                    sampled_at: now,
                });
            }
        }
    }
}

fn dpad_direction(buttons: u16) -> Option<Command> {
    let pressed = |mask| i32::from(buttons & mask != 0);
    let x = pressed(XINPUT_GAMEPAD_DPAD_RIGHT) - pressed(XINPUT_GAMEPAD_DPAD_LEFT);
    let y = pressed(XINPUT_GAMEPAD_DPAD_UP) - pressed(XINPUT_GAMEPAD_DPAD_DOWN);
    dominant_direction(x, y)
}

fn stick_direction(pad: XINPUT_GAMEPAD) -> Option<Command> {
    let x = i32::from(pad.sThumbLX);
    let y = i32::from(pad.sThumbLY);
    let dead_zone = i64::from(XINPUT_GAMEPAD_LEFT_THUMB_DEADZONE);
    (i64::from(x).pow(2) + i64::from(y).pow(2) > dead_zone.pow(2))
        .then(|| dominant_direction(x, y))
        .flatten()
}

fn dominant_direction(x: i32, y: i32) -> Option<Command> {
    if x == 0 && y == 0 {
        None
    } else if x.abs() >= y.abs() {
        Some(if x > 0 { Command::Right } else { Command::Left })
    } else {
        Some(if y > 0 { Command::Up } else { Command::Down })
    }
}

fn read_slot(slot: u32) -> std::io::Result<Option<XINPUT_GAMEPAD>> {
    let mut state = XINPUT_STATE::default();
    // SAFETY: slot is in 0..4 and state is writable and aligned for the duration of the call.
    let result = unsafe { XInputGetState(slot, &mut state) };
    match result {
        ERROR_SUCCESS => Ok(Some(state.Gamepad)),
        ERROR_DEVICE_NOT_CONNECTED => Ok(None),
        code => Err(std::io::Error::from_raw_os_error(code as i32)),
    }
}

#[derive(Default)]
pub enum Backend {
    #[default]
    XInput,
    WinMm(crate::winmm::WinMm),
}

impl Backend {
    pub fn slots(&self) -> u32 {
        match self {
            Self::XInput => 4,
            Self::WinMm(winmm) => winmm.slots(),
        }
    }

    fn read(&mut self, slot: u32) -> std::io::Result<Option<XINPUT_GAMEPAD>> {
        match self {
            Self::XInput => read_slot(slot),
            Self::WinMm(winmm) => winmm.read(slot),
        }
    }
}

pub fn poll(mut backend: Backend, sender: Sender<Event>) -> std::io::Result<()> {
    let mut input = Input::default();
    let mut search_at = Instant::now();
    while !sender.is_closed() {
        let mut current = None;
        if let Some(slot) = input.slot {
            current = backend.read(slot)?.map(|pad| (slot, pad));
        } else if Instant::now() >= search_at {
            for slot in 0..backend.slots() {
                if let Some(pad) = backend.read(slot)? {
                    current = Some((slot, pad));
                    break;
                }
            }
            search_at = Instant::now() + SEARCH;
        }
        input.sample(current, Instant::now(), |event| {
            if let Err(async_channel::TrySendError::Full(_)) = sender.try_send(event) {
                tracing::warn!("cola de mando llena");
            }
        });
        thread::sleep(POLL);
    }
    Ok(())
}

pub fn connected_count(mut backend: Backend) -> std::io::Result<usize> {
    let mut count = 0;
    for slot in 0..backend.slots() {
        count += usize::from(backend.read(slot)?.is_some());
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stick_filters_center_and_handles_both_axes_at_the_minimum() {
        let mut pad = XINPUT_GAMEPAD {
            sThumbLX: XINPUT_GAMEPAD_LEFT_THUMB_DEADZONE as i16,
            ..Default::default()
        };
        assert_eq!(stick_direction(pad), None);
        pad.sThumbLX += 1;
        assert_eq!(stick_direction(pad), Some(Command::Right));
        pad.sThumbLX = i16::MIN;
        pad.sThumbLY = i16::MIN;
        assert_eq!(stick_direction(pad), Some(Command::Left));
    }

    #[test]
    fn held_direction_repeats_without_catching_up_and_buttons_fire_on_press() {
        let mut input = Input::default();
        let mut commands = Vec::new();
        let start = Instant::now();
        let pad = XINPUT_GAMEPAD {
            wButtons: XINPUT_GAMEPAD_DPAD_RIGHT | XINPUT_GAMEPAD_A,
            sThumbLX: i16::MIN,
            ..Default::default()
        };
        let mut emit = |event| {
            if let Event::Input { command, .. } = event {
                commands.push(command);
            }
        };

        input.sample(Some((0, pad)), start, &mut emit);
        input.sample(Some((0, pad)), start + REPEAT_DELAY - POLL, &mut emit);
        input.sample(Some((0, pad)), start + REPEAT_DELAY, &mut emit);
        input.sample(
            Some((0, pad)),
            start + REPEAT_DELAY + REPEAT_INTERVAL * 4,
            &mut emit,
        );
        input.sample(None, start + Duration::from_secs(1), &mut emit);
        input.sample(Some((0, pad)), start + Duration::from_secs(2), emit);
        assert_eq!(
            commands,
            [
                Command::Right,
                Command::Activate,
                Command::Right,
                Command::Right,
                Command::Right,
                Command::Activate
            ]
        );
    }
}
