use std::thread;
use std::time::{Duration, Instant};

use async_channel::Sender;
use windows_sys::Win32::UI::Input::XboxController::{
    XINPUT_GAMEPAD, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_DPAD_RIGHT,
    XINPUT_GAMEPAD_LEFT_THUMB_DEADZONE,
};

use crate::grid::Observation;
use crate::input::{Command, Event, Input};

pub fn run(sender: Sender<Event>) {
    let neutral = XINPUT_GAMEPAD::default();
    let buttons = |mask| XINPUT_GAMEPAD {
        wButtons: mask,
        ..neutral
    };
    let stick = |x, y| XINPUT_GAMEPAD {
        sThumbLX: x,
        sThumbLY: y,
        ..neutral
    };

    let samples = [
        (100, Some(neutral)),
        (
            100,
            Some(stick(XINPUT_GAMEPAD_LEFT_THUMB_DEADZONE as i16, 0)),
        ),
        (530, Some(buttons(XINPUT_GAMEPAD_DPAD_RIGHT))),
        (100, Some(neutral)),
        (100, Some(stick(0, i16::MIN))),
        (100, Some(stick(i16::MIN, 0))),
        (100, Some(stick(0, i16::MAX))),
        (480, Some(buttons(XINPUT_GAMEPAD_A))),
        (100, Some(buttons(XINPUT_GAMEPAD_B))),
        (350, None),
        (100, Some(neutral)),
        (100, Some(stick(20_000, 0))),
    ];
    let mut input = Input::default();
    for (time_ms, pad) in samples {
        let end = Instant::now() + Duration::from_millis(time_ms);
        while Instant::now() < end && !sender.is_closed() {
            input.sample(pad.map(|pad| (0, pad)), Instant::now(), |event| {
                if let Err(error) = sender.send_blocking(event) {
                    tracing::debug!(%error, "cerrado el receptor de simulación");
                }
            });
            thread::sleep(Duration::from_millis(8));
        }
    }
}

pub fn verify(observed: &[Observation], connections: &[Option<u32>]) -> bool {
    use Command::{Activate, Back, Down, Left, Right, Up};

    let expected = [
        (Right, 1, None),
        (Right, 2, None),
        (Right, 2, None),
        (Down, 5, None),
        (Left, 4, None),
        (Up, 1, None),
        (Activate, 1, Some(1)),
        (Back, 1, None),
        (Right, 2, None),
    ]
    .map(|(command, cell, selection)| Observation {
        command,
        cell,
        selection,
        focused: true,
    });

    if observed == expected && connections == [Some(0), None, Some(0)] {
        tracing::info!(actions = observed.len(), "simulación GPUI completa");
        true
    } else {
        tracing::error!(
            ?observed,
            ?expected,
            ?connections,
            "falló la verificación de la simulación GPUI"
        );
        false
    }
}
