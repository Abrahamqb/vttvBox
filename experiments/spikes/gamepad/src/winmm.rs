use std::io;
use std::mem::size_of;

use windows_sys::Win32::Media::Multimedia::{
    JOY_RETURNBUTTONS, JOY_RETURNPOV, JOY_RETURNX, JOY_RETURNY, JOYCAPS_HASPOV, JOYCAPSW,
    JOYERR_NOERROR, JOYERR_PARMS, JOYERR_UNPLUGGED, JOYINFOEX, joyGetDevCapsW, joyGetNumDevs,
    joyGetPosEx,
};
use windows_sys::Win32::Media::{MMSYSERR_BADDEVICEID, MMSYSERR_NODRIVER};
use windows_sys::Win32::UI::Input::XboxController::{
    XINPUT_GAMEPAD, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_DPAD_DOWN,
    XINPUT_GAMEPAD_DPAD_LEFT, XINPUT_GAMEPAD_DPAD_RIGHT, XINPUT_GAMEPAD_DPAD_UP,
};

pub struct WinMm {
    caps: Option<(u32, Capabilities)>,
    button_masks: [u32; 2],
    log_buttons: bool,
    buttons: u32,
}

impl Default for WinMm {
    fn default() -> Self {
        Self::new([1, 2], false)
    }
}

struct Capabilities {
    x: (u32, u32),
    y: (u32, u32),
    pov: bool,
}

impl WinMm {
    pub fn new(button_masks: [u32; 2], log_buttons: bool) -> Self {
        Self {
            caps: None,
            button_masks,
            log_buttons,
            buttons: 0,
        }
    }

    pub fn slots(&self) -> u32 {
        // SAFETY: this function takes no arguments and reads the system's joystick slot count.
        unsafe { joyGetNumDevs() }
    }

    pub fn read(&mut self, slot: u32) -> io::Result<Option<XINPUT_GAMEPAD>> {
        let mut state = JOYINFOEX {
            dwSize: size_of::<JOYINFOEX>() as u32,
            dwFlags: (JOY_RETURNX | JOY_RETURNY | JOY_RETURNPOV | JOY_RETURNBUTTONS) as u32,
            ..Default::default()
        };
        // SAFETY: state is properly aligned and writable, and dwSize matches its Win32 type.
        let result = unsafe { joyGetPosEx(slot, &mut state) };
        match result {
            JOYERR_NOERROR => {}
            JOYERR_UNPLUGGED | JOYERR_PARMS | MMSYSERR_NODRIVER | MMSYSERR_BADDEVICEID => {
                self.caps = None;
                self.buttons = 0;
                return Ok(None);
            }
            code => return Err(io::Error::other(format!("joyGetPosEx devolvió {code}"))),
        }

        let pressed = state.dwButtons & !self.buttons;
        self.buttons = state.dwButtons;
        if self.log_buttons && pressed != 0 {
            for position in 0..32 {
                if pressed & (1 << position) != 0 {
                    tracing::info!(button = position + 1, "botón WinMM");
                }
            }
        }

        if let Some((cached_slot, caps)) = &self.caps
            && slot == *cached_slot
        {
            return Ok(Some(caps.convert(state, self.button_masks)));
        }

        let mut caps = JOYCAPSW::default();
        // SAFETY: caps is aligned and writable, and the length matches its Win32 type.
        let result =
            unsafe { joyGetDevCapsW(slot as usize, &mut caps, size_of::<JOYCAPSW>() as u32) };
        if result != JOYERR_NOERROR {
            return Ok(None);
        }
        let caps = Capabilities {
            x: (caps.wXmin, caps.wXmax),
            y: (caps.wYmin, caps.wYmax),
            pov: caps.wCaps & JOYCAPS_HASPOV != 0,
        };
        let pad = caps.convert(state, self.button_masks);
        self.caps = Some((slot, caps));
        Ok(Some(pad))
    }
}

impl Capabilities {
    fn convert(&self, state: JOYINFOEX, [activate, back]: [u32; 2]) -> XINPUT_GAMEPAD {
        let mut buttons = 0;
        // WinMM reports button positions. This experimental mapping needs validation per device.
        if state.dwButtons & activate != 0 {
            buttons |= XINPUT_GAMEPAD_A;
        }
        if state.dwButtons & back != 0 {
            buttons |= XINPUT_GAMEPAD_B;
        }
        if self.pov && state.dwPOV < 36_000 {
            buttons |= match (state.dwPOV + 4500) % 36_000 / 9000 {
                0 => XINPUT_GAMEPAD_DPAD_UP,
                1 => XINPUT_GAMEPAD_DPAD_RIGHT,
                2 => XINPUT_GAMEPAD_DPAD_DOWN,
                _ => XINPUT_GAMEPAD_DPAD_LEFT,
            };
        }

        XINPUT_GAMEPAD {
            wButtons: buttons,
            sThumbLX: axis(state.dwXpos, self.x),
            sThumbLY: axis(state.dwYpos, self.y).saturating_neg(),
            ..Default::default()
        }
    }
}

fn axis(raw: u32, (min, max): (u32, u32)) -> i16 {
    if min >= max {
        return 0;
    }
    let range = i64::from(max - min);
    let position = i64::from(raw.clamp(min, max) - min);
    ((position * 65_535 + range / 2) / range - 32_768) as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_xy_and_maps_pov_and_generic_buttons() {
        let caps = Capabilities {
            x: (100, 200),
            y: (10, 30),
            pov: true,
        };
        let pad = caps.convert(
            JOYINFOEX {
                dwXpos: 150,
                dwYpos: 30,
                dwPOV: 27_000,
                dwButtons: 3,
                ..Default::default()
            },
            [1, 2],
        );
        assert_eq!(pad.sThumbLX, 0);
        assert_eq!(pad.sThumbLY, -32_767);
        assert_eq!(
            pad.wButtons,
            XINPUT_GAMEPAD_DPAD_LEFT | XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_B
        );
        let neutral_pov = caps.convert(
            JOYINFOEX {
                dwPOV: 65_535,
                ..Default::default()
            },
            [1, 2],
        );
        assert_eq!(neutral_pov.wButtons, 0);
    }
}
