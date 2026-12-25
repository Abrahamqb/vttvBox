//! Sondeo nativo del mando y traducción a las acciones de navegación (AD-41).
#![cfg(target_os = "windows")]

use super::Family;
use super::actions::{Activate, GoBack, MoveDown, MoveLeft, MoveRight, MoveUp};
use futures::{StreamExt, channel::mpsc};
use gpui::{Action, App, Window};
use std::mem::size_of;
use std::thread;
use std::time::{Duration, Instant};
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HID_USAGE_GENERIC_GAMEPAD, HID_USAGE_GENERIC_JOYSTICK, HID_USAGE_PAGE_GENERIC,
};
use windows_sys::Win32::Foundation::ERROR_SUCCESS;
use windows_sys::Win32::Media::Multimedia::{
    JOY_RETURNBUTTONS, JOY_RETURNPOV, JOY_RETURNPOVCTS, JOY_RETURNX, JOY_RETURNY, JOYCAPS_HASPOV,
    JOYCAPS_POVCTS, JOYCAPSW, JOYINFOEX, joyGetDevCapsW, joyGetNumDevs, joyGetPosEx,
};
use windows_sys::Win32::UI::Input::XboxController::{
    XINPUT_GAMEPAD, XINPUT_GAMEPAD_A, XINPUT_GAMEPAD_B, XINPUT_GAMEPAD_BACK,
    XINPUT_GAMEPAD_DPAD_DOWN, XINPUT_GAMEPAD_DPAD_LEFT, XINPUT_GAMEPAD_DPAD_RIGHT,
    XINPUT_GAMEPAD_DPAD_UP, XINPUT_GAMEPAD_LEFT_SHOULDER, XINPUT_GAMEPAD_LEFT_THUMB_DEADZONE,
    XINPUT_GAMEPAD_RIGHT_SHOULDER, XINPUT_GAMEPAD_START, XINPUT_GAMEPAD_X, XINPUT_GAMEPAD_Y,
    XINPUT_STATE, XInputGetState, XUSER_MAX_COUNT,
};
use windows_sys::Win32::UI::Input::{
    GetRawInputDeviceInfoW, GetRawInputDeviceList, RAWINPUTDEVICELIST, RID_DEVICE_INFO,
    RIDI_DEVICEINFO, RIM_TYPEHID,
};

const POLL: Duration = Duration::from_millis(8);
const SEARCH: Duration = Duration::from_millis(250);
const REPEAT_DELAY: Duration = Duration::from_millis(320);
const REPEAT_INTERVAL: Duration = Duration::from_millis(120);
/// A, B, X, Y, Menú, LB, RB y Atrás en WinMM. Aceptar y volver están verificados con un mando (AD-41); Y,
/// Menú, LB, RB y Atrás suponen el orden más común (A, B, X, Y, LB, RB, Atrás, Menú), sin verificar.
const WINMM_BUTTONS: [u32; 8] = [1, 2, 4, 8, 128, 16, 32, 64];
/// Fabricante de Sony en `JOYCAPSW::wMid`.
const SONY: u16 = 0x054C;
/// Los mismos en un DualShock o DualSense: cruz, círculo, cuadrado, triángulo, Options, L1, R1 y
/// Share.
/// Comprobado con un DualShock 4 (AD-94).
const SONY_BUTTONS: [u32; 8] = [2, 4, 1, 8, 512, 16, 32, 256];

/// Fabricante de Nintendo, y sus mandos Pro y de SNES para Switch, que comparten orden (AD-163).
const NINTENDO: u16 = 0x057E;
const SWITCH_PADS: [u16; 2] = [0x2009, 0x2017];
/// A, B, Y, X, +, L, R y −. Orden de la base de datos de SDL, sin verificar con un mando.
const SWITCH_BUTTONS: [u32; 8] = [2, 1, 4, 8, 512, 16, 32, 256];

/// Lo que pide un botón o una palanca del mando.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    /// Mover el foco arriba.
    Up,
    /// Mover el foco abajo.
    Down,
    /// Mover el foco a la izquierda.
    Left,
    /// Mover el foco a la derecha.
    Right,
    /// Activar lo que tiene el foco.
    Activate,
    /// Volver.
    Back,
    /// Abre el panel de pistas del reproductor (HU-19); fuera de él no hace nada.
    Tracks,
    /// Silenciar y pantalla completa del reproductor (CA-50.6); fuera de él no hacen nada.
    Mute,
    /// Entrar o salir de pantalla completa.
    Fullscreen,
    /// Episodio anterior y siguiente (CA-78.5); fuera del reproductor, la sección (CA-121.1).
    Previous,
    /// Ir al episodio siguiente.
    Next,
    /// Abre o cierra el monitor de recursos (CA-119.2); fuera del reproductor no hace nada.
    Monitor,
}

impl Command {
    fn action(self) -> Box<dyn Action> {
        match self {
            Self::Up => Box::new(MoveUp),
            Self::Down => Box::new(MoveDown),
            Self::Left => Box::new(MoveLeft),
            Self::Right => Box::new(MoveRight),
            Self::Activate => Box::new(Activate),
            Self::Back => Box::new(GoBack),
            Self::Tracks => Box::new(crate::player::controls::ChooseTracks),
            Self::Mute => Box::new(crate::player::controls::Mute),
            Self::Fullscreen => Box::new(crate::player::controls::Fullscreen),
            Self::Previous => Box::new(crate::player::controls::PreviousEpisode),
            Self::Next => Box::new(crate::player::controls::NextEpisode),
            Self::Monitor => Box::new(crate::player::controls::ToggleMonitor),
        }
    }
}

type Commands = [Option<Command>; 9];
/// Una muestra viaja con la familia del mando que la dio.
type Sample = (Family, Commands);

fn winmm_family(caps: &JOYCAPSW) -> Family {
    if caps.wMid == SONY {
        Family::PlayStation
    } else if caps.wMid == NINTENDO && SWITCH_PADS.contains(&{ caps.wPid }) {
        Family::Nintendo
    } else {
        Family::Generic
    }
}

/// Empieza a leer los mandos en un hilo aparte y lleva sus órdenes a la ventana.
pub(crate) fn start(window: &Window, cx: &App) {
    // Un único emisor tiene una ranura reservada. Cada muestra viaja como un lote.
    let (sender, receiver) = mpsc::channel(0);
    match thread::Builder::new()
        .name("gamepad".into())
        .spawn(move || poll(sender))
    {
        Ok(_) => listen(window, cx, receiver),
        Err(error) => tracing::warn!(%error, "no se pudo iniciar el hilo del mando"),
    }
}

fn listen(window: &Window, cx: &App, mut receiver: mpsc::Receiver<Sample>) {
    let mut task = Some(window.spawn(cx, async move |cx| {
        while let Some((family, commands)) = receiver.next().await {
            for command in commands.into_iter().flatten() {
                if cx
                    .update(|window, cx| {
                        if window.is_window_active() {
                            super::pad_used(family, window, cx);
                            window.dispatch_action(command.action(), cx);
                            super::pad_done(cx);
                        }
                    })
                    .is_err()
                {
                    return;
                }
            }
        }
    }));
    let id = window.window_handle().window_id();
    cx.on_window_closed(move |_, closed| {
        if closed == id {
            drop(task.take());
        }
    })
    .detach();
}

#[cfg(test)]
pub(crate) fn connect_for_test(
    cx: &mut gpui::VisualTestContext,
) -> impl FnMut(Command, &mut gpui::VisualTestContext) + use<> {
    let (mut sender, receiver) = mpsc::channel(0);
    cx.update(|window, cx| {
        window.activate_window();
        listen(window, cx, receiver);
    });
    move |command, cx| {
        let mut sample = [None; 9];
        sample[0] = Some(command);
        sender.try_send((Family::Xbox, sample)).unwrap();
        cx.run_until_parked();
    }
}

fn poll(mut sender: mpsc::Sender<Sample>) {
    let mut input = Input::default();
    let mut winmm = WinMm::default();
    let mut pending = [None; 9];
    while !sender.is_closed() {
        let commands = input.sample(Instant::now(), winmm_slots, |slot| match slot {
            Slot::XInput(id) => xinput(id),
            Slot::WinMm(id) => winmm.read(id),
        });
        let family = match (input.slot, &winmm.caps) {
            (Some(Slot::XInput(_)), _) => Family::Xbox,
            (Some(Slot::WinMm(_)), Some((_, caps))) => winmm_family(caps),
            _ => Family::Generic,
        };
        pending = send_sample(&mut sender, family, commands, pending);
        thread::sleep(if input.slot.is_some() { POLL } else { SEARCH });
    }
}

fn send_sample(
    sender: &mut mpsc::Sender<Sample>,
    family: Family,
    sample: Commands,
    pending: Commands,
) -> Commands {
    let commands = std::array::from_fn(|i| sample[i].or(pending[i]));
    if commands.iter().any(Option::is_some)
        && let Err(error) = sender.try_send((family, commands))
    {
        return error.into_inner().1;
    }
    [None; 9]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    XInput(u32),
    WinMm(u32),
}

#[derive(Default)]
struct Input {
    slot: Option<Slot>,
    held: Option<(Command, Instant)>,
    buttons: u16,
}

impl Input {
    fn sample(
        &mut self,
        now: Instant,
        winmm_slots: impl FnOnce() -> u32,
        mut read: impl FnMut(Slot) -> Option<XINPUT_GAMEPAD>,
    ) -> Commands {
        let pad = self.read(winmm_slots, &mut read).unwrap_or_default();
        self.commands(pad, now)
    }

    fn read(
        &mut self,
        winmm_slots: impl FnOnce() -> u32,
        mut read: impl FnMut(Slot) -> Option<XINPUT_GAMEPAD>,
    ) -> Option<XINPUT_GAMEPAD> {
        if let Some(slot) = self.slot {
            let pad = read(slot);
            if pad.is_none() {
                tracing::debug!(?slot, "mando desconectado o sin lectura");
                self.slot = None;
            }
            return pad;
        }

        // Con un solo mando activo, la misma pulsación solo puede llegar por una API.
        // En la búsqueda, XInput conserva el mapa estándar si el mando lo expone.
        let mut probe = |slot| read(slot).map(|pad| (slot, pad));
        let (slot, pad) = (0..XUSER_MAX_COUNT)
            .map(Slot::XInput)
            .find_map(&mut probe)
            .or_else(|| (0..winmm_slots()).map(Slot::WinMm).find_map(probe))?;
        tracing::debug!(?slot, "mando conectado");
        self.slot = Some(slot);
        self.buttons = pad.wButtons;
        Some(pad)
    }

    fn commands(&mut self, pad: XINPUT_GAMEPAD, now: Instant) -> Commands {
        let direction = dpad_direction(pad.wButtons).or_else(|| stick_direction(pad));
        let movement = match (direction, self.held) {
            (None, _) => {
                self.held = None;
                None
            }
            (Some(dir), Some((held, at))) if dir == held => (now >= at).then(|| {
                self.held = Some((dir, now + REPEAT_INTERVAL));
                dir
            }),
            (Some(dir), _) => {
                self.held = Some((dir, now + REPEAT_DELAY));
                Some(dir)
            }
        };

        let pressed = pad.wButtons & !self.buttons;
        self.buttons = pad.wButtons;
        [
            movement,
            (pressed & XINPUT_GAMEPAD_A != 0).then_some(Command::Activate),
            (pressed & XINPUT_GAMEPAD_B != 0).then_some(Command::Back),
            (pressed & XINPUT_GAMEPAD_X != 0).then_some(Command::Tracks),
            (pressed & XINPUT_GAMEPAD_Y != 0).then_some(Command::Mute),
            (pressed & XINPUT_GAMEPAD_START != 0).then_some(Command::Fullscreen),
            (pressed & XINPUT_GAMEPAD_LEFT_SHOULDER != 0).then_some(Command::Previous),
            (pressed & XINPUT_GAMEPAD_RIGHT_SHOULDER != 0).then_some(Command::Next),
            (pressed & XINPUT_GAMEPAD_BACK != 0).then_some(Command::Monitor),
        ]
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

fn read_if_ok<T>(status: u32, value: T) -> Option<T> {
    // XInput y WinMM devuelven cero en caso de éxito; cualquier error pierde la muestra.
    (status == ERROR_SUCCESS).then_some(value)
}

fn xinput(slot: u32) -> Option<XINPUT_GAMEPAD> {
    let mut state = XINPUT_STATE::default();
    // SAFETY: slot está en 0..XUSER_MAX_COUNT y state es escribible y está alineado.
    let status = unsafe { XInputGetState(slot, &mut state) };
    read_if_ok(status, state.Gamepad)
}

/// Cuántas posiciones de WinMM mirar: ninguna si Windows no ve un mando. Sin mando, cada consulta
/// de WinMM a la primera posición deja abiertas varias claves del registro que nadie cierra.
fn winmm_slots() -> u32 {
    if !raw_devices().into_iter().any(is_pad) {
        return 0;
    }
    // SAFETY: la consulta no recibe argumentos ni usa memoria del llamador.
    unsafe { joyGetNumDevs() }
}

fn raw_devices() -> Vec<RAWINPUTDEVICELIST> {
    let size = size_of::<RAWINPUTDEVICELIST>() as u32;
    let mut count = 0;
    // SAFETY: sin lista, la llamada solo escribe en count cuántos dispositivos hay.
    unsafe { GetRawInputDeviceList(std::ptr::null_mut(), &mut count, size) };
    let mut devices = vec![RAWINPUTDEVICELIST::default(); count as usize];
    // SAFETY: devices tiene sitio para count elementos y size es el tamaño de cada uno.
    let read = unsafe { GetRawInputDeviceList(devices.as_mut_ptr(), &mut count, size) };
    // Si falla porque acaba de conectarse otro dispositivo, la próxima búsqueda lo ve.
    devices.truncate(if read == u32::MAX { 0 } else { read as usize });
    devices
}

fn is_pad(device: RAWINPUTDEVICELIST) -> bool {
    if device.dwType != RIM_TYPEHID {
        return false;
    }
    let mut size = size_of::<RID_DEVICE_INFO>() as u32;
    let mut info = RID_DEVICE_INFO {
        cbSize: size,
        ..Default::default()
    };
    // SAFETY: info es escribible, está alineado y size es su tamaño real.
    let read = unsafe {
        GetRawInputDeviceInfoW(
            device.hDevice,
            RIDI_DEVICEINFO,
            (&raw mut info).cast(),
            &mut size,
        )
    };
    if read == u32::MAX || info.dwType != RIM_TYPEHID {
        return false;
    }
    // SAFETY: con el tipo RIM_TYPEHID, el campo que rellena Windows es hid.
    let hid = unsafe { info.Anonymous.hid };
    hid.usUsagePage == HID_USAGE_PAGE_GENERIC
        && [HID_USAGE_GENERIC_JOYSTICK, HID_USAGE_GENERIC_GAMEPAD].contains(&hid.usUsage)
}

#[derive(Default)]
struct WinMm {
    caps: Option<(u32, JOYCAPSW)>,
}

impl WinMm {
    fn read(&mut self, slot: u32) -> Option<XINPUT_GAMEPAD> {
        // Si cualquier consulta falla, la próxima búsqueda volverá a pedir las capacidades.
        let caps = match self.caps.take() {
            Some((id, caps)) if id == slot => caps,
            _ => {
                let mut caps = JOYCAPSW::default();
                // SAFETY: caps es escribible, está alineado y se pasa su tamaño real.
                let status = unsafe {
                    joyGetDevCapsW(slot as usize, &mut caps, size_of::<JOYCAPSW>() as u32)
                };
                read_if_ok(status, caps)?
            }
        };
        let pov = if caps.wCaps & JOYCAPS_POVCTS != 0 {
            JOY_RETURNPOVCTS
        } else {
            JOY_RETURNPOV
        };
        let mut state = JOYINFOEX {
            dwSize: size_of::<JOYINFOEX>() as u32,
            dwFlags: (JOY_RETURNX | JOY_RETURNY | pov | JOY_RETURNBUTTONS) as u32,
            dwPOV: u32::MAX,
            ..Default::default()
        };
        // SAFETY: state es escribible, está alineado y dwSize coincide con su tipo Win32.
        let status = unsafe { joyGetPosEx(slot, &mut state) };
        let state = read_if_ok(status, state)?;
        self.caps = Some((slot, caps));
        Some(winmm_pad(&caps, state))
    }
}

fn winmm_pad(caps: &JOYCAPSW, state: JOYINFOEX) -> XINPUT_GAMEPAD {
    let map = match winmm_family(caps) {
        Family::PlayStation => SONY_BUTTONS,
        Family::Nintendo => SWITCH_BUTTONS,
        _ => WINMM_BUTTONS,
    };
    let [
        activate,
        back,
        tracks,
        mute,
        fullscreen,
        previous,
        next,
        monitor,
    ] = map;
    let mut buttons = 0;
    if state.dwButtons & activate != 0 {
        buttons |= XINPUT_GAMEPAD_A;
    }
    if state.dwButtons & back != 0 {
        buttons |= XINPUT_GAMEPAD_B;
    }
    if state.dwButtons & tracks != 0 {
        buttons |= XINPUT_GAMEPAD_X;
    }
    if state.dwButtons & mute != 0 {
        buttons |= XINPUT_GAMEPAD_Y;
    }
    if state.dwButtons & fullscreen != 0 {
        buttons |= XINPUT_GAMEPAD_START;
    }
    if state.dwButtons & previous != 0 {
        buttons |= XINPUT_GAMEPAD_LEFT_SHOULDER;
    }
    if state.dwButtons & next != 0 {
        buttons |= XINPUT_GAMEPAD_RIGHT_SHOULDER;
    }
    if state.dwButtons & monitor != 0 {
        buttons |= XINPUT_GAMEPAD_BACK;
    }
    if caps.wCaps & JOYCAPS_HASPOV != 0 {
        // El empate exacto de los dos ejes favorece la horizontal, igual que en XInput.
        buttons |= match state.dwPOV {
            0..=4499 | 31_501..=35_999 => XINPUT_GAMEPAD_DPAD_UP,
            4500..=13_500 => XINPUT_GAMEPAD_DPAD_RIGHT,
            13_501..=22_499 => XINPUT_GAMEPAD_DPAD_DOWN,
            22_500..=31_500 => XINPUT_GAMEPAD_DPAD_LEFT,
            _ => 0,
        };
    }
    XINPUT_GAMEPAD {
        wButtons: buttons,
        sThumbLX: axis(state.dwXpos, caps.wXmin, caps.wXmax),
        sThumbLY: axis(state.dwYpos, caps.wYmin, caps.wYmax).saturating_neg(),
        ..Default::default()
    }
}

fn axis(raw: u32, min: u32, max: u32) -> i16 {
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
    use crate::input::{self, Spot, actions};
    use gpui::{Context, IntoElement, Render, TestAppContext, div, prelude::*, px};
    use windows_sys::Win32::Foundation::ERROR_DEVICE_NOT_CONNECTED;
    use windows_sys::Win32::Media::Multimedia::{JOYERR_NOCANDO, JOYERR_UNPLUGGED};
    use windows_sys::Win32::Media::{MMSYSERR_INVALPARAM, MMSYSERR_NODRIVER};

    #[test]
    fn searching_for_a_pad_does_not_leak_handles() {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessHandleCount};
        let handles = || {
            let mut count = 0;
            // SAFETY: el proceso actual siempre es válido y count es escribible.
            unsafe { GetProcessHandleCount(GetCurrentProcess(), &mut count) };
            count
        };
        let mut winmm = WinMm::default();
        let mut search = || {
            Input::default().read(winmm_slots, |slot| match slot {
                Slot::XInput(id) => xinput(id),
                Slot::WinMm(id) => winmm.read(id),
            })
        };
        search();
        let before = handles();
        for _ in 0..200 {
            search();
        }
        // La fuga sumaba 11 por búsqueda; el margen es para las pruebas que corren a la vez.
        let leaked = handles().saturating_sub(before);
        assert!(leaked < 1000, "{leaked} identificadores sin cerrar");
    }

    #[test]
    fn stick_filters_the_circular_dead_zone_and_dpad_takes_priority() {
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
        pad.wButtons = XINPUT_GAMEPAD_DPAD_UP;
        assert_eq!(
            Input::default().commands(pad, Instant::now()),
            [
                Some(Command::Up),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None
            ]
        );
    }

    #[test]
    fn both_dpad_apis_resolve_diagonals_symmetrically() {
        let caps = JOYCAPSW {
            wCaps: JOYCAPS_HASPOV,
            ..Default::default()
        };
        for (angle, horizontal, vertical, expected) in [
            (
                4500,
                XINPUT_GAMEPAD_DPAD_RIGHT,
                XINPUT_GAMEPAD_DPAD_UP,
                Command::Right,
            ),
            (
                13_500,
                XINPUT_GAMEPAD_DPAD_RIGHT,
                XINPUT_GAMEPAD_DPAD_DOWN,
                Command::Right,
            ),
            (
                22_500,
                XINPUT_GAMEPAD_DPAD_LEFT,
                XINPUT_GAMEPAD_DPAD_DOWN,
                Command::Left,
            ),
            (
                31_500,
                XINPUT_GAMEPAD_DPAD_LEFT,
                XINPUT_GAMEPAD_DPAD_UP,
                Command::Left,
            ),
        ] {
            let state = JOYINFOEX {
                dwPOV: angle,
                ..Default::default()
            };
            assert_eq!(
                dpad_direction(winmm_pad(&caps, state).wButtons),
                Some(expected)
            );
            assert_eq!(dpad_direction(horizontal | vertical), Some(expected));
        }
        let centered = JOYINFOEX {
            dwPOV: 65_535,
            ..Default::default()
        };
        assert_eq!(dpad_direction(winmm_pad(&caps, centered).wButtons), None);
    }

    #[test]
    fn the_third_button_opens_the_track_panel_in_both_apis() {
        let pad = XINPUT_GAMEPAD {
            wButtons: XINPUT_GAMEPAD_X,
            ..Default::default()
        };
        assert_eq!(
            Input::default().commands(pad, Instant::now()),
            [
                None,
                None,
                None,
                Some(Command::Tracks),
                None,
                None,
                None,
                None,
                None
            ]
        );
        let state = JOYINFOEX {
            dwButtons: WINMM_BUTTONS[2],
            ..Default::default()
        };
        let caps = JOYCAPSW::default();
        assert_eq!(winmm_pad(&caps, state).wButtons, XINPUT_GAMEPAD_X);
    }

    #[test]
    fn the_player_buttons_act_once_per_press_in_both_apis() {
        let pad = XINPUT_GAMEPAD {
            wButtons: XINPUT_GAMEPAD_Y
                | XINPUT_GAMEPAD_START
                | XINPUT_GAMEPAD_LEFT_SHOULDER
                | XINPUT_GAMEPAD_RIGHT_SHOULDER
                | XINPUT_GAMEPAD_BACK,
            ..Default::default()
        };
        let mut input = Input::default();
        let now = Instant::now();
        let both = [
            None,
            None,
            None,
            None,
            Some(Command::Mute),
            Some(Command::Fullscreen),
            Some(Command::Previous),
            Some(Command::Next),
            Some(Command::Monitor),
        ];
        assert_eq!(input.commands(pad, now), both);
        assert_eq!(input.commands(pad, now + REPEAT_DELAY * 2), [None; 9]);
        let state = JOYINFOEX {
            dwButtons: WINMM_BUTTONS[3..].iter().sum(),
            ..Default::default()
        };
        let caps = JOYCAPSW::default();
        assert_eq!(winmm_pad(&caps, state).wButtons, pad.wButtons);
    }

    #[test]
    fn winmm_normalizes_axes_and_maps_the_first_button() {
        let caps = JOYCAPSW {
            wXmin: 100,
            wXmax: 200,
            wYmin: 10,
            wYmax: 30,
            ..Default::default()
        };
        let state = JOYINFOEX {
            dwXpos: 150,
            dwYpos: 30,
            dwButtons: 1,
            ..Default::default()
        };
        let pad = winmm_pad(&caps, state);
        assert_eq!(pad.sThumbLX, 0);
        assert_eq!(pad.sThumbLY, -32_767);
        assert_eq!(pad.wButtons, XINPUT_GAMEPAD_A);
    }

    #[test]
    fn a_full_channel_preserves_activate_and_merges_the_next_sample() {
        let (mut sender, mut receiver) = mpsc::channel(0);
        let right = [
            Some(Command::Right),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ];
        let activate = [
            None,
            Some(Command::Activate),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ];
        let left_and_back = [
            Some(Command::Left),
            None,
            Some(Command::Back),
            None,
            None,
            None,
            None,
            None,
            None,
        ];
        let pad = Family::Xbox;
        assert_eq!(send_sample(&mut sender, pad, right, [None; 9]), [None; 9]);
        let pending = send_sample(&mut sender, pad, activate, [None; 9]);
        assert_eq!(pending, activate);
        assert_eq!(receiver.try_recv(), Ok((pad, right)));
        assert_eq!(
            send_sample(&mut sender, pad, left_and_back, pending),
            [None; 9]
        );
        assert_eq!(
            receiver.try_recv(),
            Ok((
                pad,
                [
                    Some(Command::Left),
                    Some(Command::Activate),
                    Some(Command::Back),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None
                ]
            ))
        );
    }

    #[test]
    fn repeats_follow_the_clock_without_catching_up_and_buttons_use_edges() {
        let mut input = Input::default();
        let start = Instant::now();
        let pad = XINPUT_GAMEPAD {
            wButtons: XINPUT_GAMEPAD_DPAD_RIGHT | XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_B,
            ..Default::default()
        };
        let right = [
            Some(Command::Right),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ];
        assert_eq!(
            input.commands(pad, start),
            [
                Some(Command::Right),
                Some(Command::Activate),
                Some(Command::Back),
                None,
                None,
                None,
                None,
                None,
                None
            ]
        );
        assert_eq!(input.commands(pad, start + REPEAT_DELAY - POLL), [None; 9]);
        assert_eq!(input.commands(pad, start + REPEAT_DELAY), right);
        assert_eq!(
            input.commands(pad, start + REPEAT_DELAY + REPEAT_INTERVAL - POLL),
            [None; 9]
        );
        let late = start + REPEAT_DELAY + REPEAT_INTERVAL * 4;
        assert_eq!(input.commands(pad, late), right);
        assert_eq!(input.commands(pad, late + POLL), [None; 9]);
        assert_eq!(input.commands(pad, late + REPEAT_INTERVAL), right);
    }

    #[test]
    fn a_controller_visible_in_both_apis_has_one_source() {
        let mut input = Input::default();
        let start = Instant::now();
        let pad = XINPUT_GAMEPAD {
            wButtons: XINPUT_GAMEPAD_A,
            ..Default::default()
        };
        let mut reads = Vec::new();
        let mut read = |slot| {
            reads.push(slot);
            Some(pad)
        };
        assert_eq!(input.sample(start, || 1, &mut read), [None; 9]);
        assert_eq!(input.sample(start + POLL, || 1, read), [None; 9]);
        assert_eq!(reads, [Slot::XInput(0), Slot::XInput(0)]);
    }

    #[test]
    fn read_errors_are_disconnections_and_the_next_search_can_reconnect() {
        let pad = XINPUT_GAMEPAD {
            wButtons: XINPUT_GAMEPAD_DPAD_DOWN,
            ..Default::default()
        };
        for status in [
            MMSYSERR_INVALPARAM,
            JOYERR_NOCANDO,
            JOYERR_UNPLUGGED,
            MMSYSERR_NODRIVER,
            ERROR_DEVICE_NOT_CONNECTED,
            u32::MAX,
        ] {
            let mut input = Input::default();
            let start = Instant::now();
            let mut read = |slot| (slot == Slot::WinMm(0)).then_some(pad);
            let actions = [
                Some(Command::Down),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            ];
            assert_eq!(input.sample(start, || 1, &mut read), actions);
            assert_eq!(input.slot, Some(Slot::WinMm(0)));
            assert_eq!(
                input.sample(start + POLL, || 1, |_| read_if_ok(status, pad)),
                [None; 9]
            );
            assert_eq!(input.slot, None);
            assert_eq!(input.sample(start + SEARCH, || 1, |_| None), [None; 9]);
            assert_eq!(input.sample(start + SEARCH * 2, || 1, read), actions);
            assert_eq!(
                input.sample(start + SEARCH * 2 + POLL, || 1, read),
                [None; 9]
            );
        }
    }

    #[test]
    fn reconnecting_with_buttons_held_requires_a_new_press() {
        let mut input = Input::default();
        let now = Instant::now();
        let released = XINPUT_GAMEPAD::default();
        let held = XINPUT_GAMEPAD {
            wButtons: XINPUT_GAMEPAD_A | XINPUT_GAMEPAD_B,
            ..released
        };
        input.sample(now, || 0, |_| Some(released));
        input.sample(now + POLL, || 0, |_| None);
        assert_eq!(input.sample(now + SEARCH, || 0, |_| Some(held)), [None; 9]);
        input.sample(now + SEARCH + POLL, || 0, |_| Some(released));
        assert_eq!(
            input.sample(now + SEARCH + POLL * 2, || 0, |_| Some(held)),
            [
                None,
                Some(Command::Activate),
                Some(Command::Back),
                None,
                None,
                None,
                None,
                None,
                None
            ]
        );
    }

    struct Pair;

    impl Render for Pair {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let first = input::clickable(
                div().id("first").size(px(50.)),
                Spot::new("first").initial(),
                cx,
                |_, _, _, _| {},
            );
            let second = input::clickable(
                div().id("second").size(px(50.)),
                Spot::new("second"),
                cx,
                |_, _, _, _| {},
            );
            input::root(div().size_full().flex().child(first).child(second), cx)
        }
    }

    #[gpui::test]
    fn gamepad_moves_focus_like_the_keyboard(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(actions::bindings()));
        let (_, cx) = cx.add_window_view(|_, _| Pair);
        let (mut sender, receiver) = mpsc::channel(0);
        cx.update(|window, cx| {
            window.activate_window();
            listen(window, cx, receiver);
            assert!(input::is_focused("first", window, cx));
        });
        cx.simulate_keystrokes("right");
        cx.update(|window, cx| assert!(input::is_focused("second", window, cx)));
        cx.simulate_keystrokes("left");
        cx.update(|window, cx| assert!(input::is_focused("first", window, cx)));

        let pad = XINPUT_GAMEPAD {
            wButtons: XINPUT_GAMEPAD_DPAD_RIGHT,
            ..Default::default()
        };
        let sample = Input::default().commands(pad, Instant::now());
        sender.try_send((Family::Xbox, sample)).unwrap();
        cx.run_until_parked();
        cx.update(|window, cx| assert!(input::is_focused("second", window, cx)));
    }

    #[gpui::test]
    fn gamepad_ignores_samples_while_the_window_is_inactive(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Pair);
        let (mut sender, receiver) = mpsc::channel(0);
        cx.update(|window, cx| {
            window.activate_window();
            listen(window, cx, receiver);
            assert!(input::is_focused("first", window, cx));
        });
        cx.deactivate_window();
        let right = [
            Some(Command::Right),
            None,
            None,
            None,
            None,
            None,
            None,
            None,
            None,
        ];
        sender.try_send((Family::Xbox, right)).unwrap();
        cx.run_until_parked();
        cx.update(|window, cx| {
            assert!(!window.is_window_active());
            assert!(input::is_focused("first", window, cx));
            window.activate_window();
        });
        sender.try_send((Family::Xbox, right)).unwrap();
        cx.run_until_parked();
        cx.update(|window, cx| assert!(input::is_focused("second", window, cx)));
    }

    /// CA-55.3: en un DualShock o DualSense cruz acepta y círculo vuelve; el genérico no cambia.
    #[test]
    fn a_sony_pad_has_its_own_map_and_family() {
        let sony = JOYCAPSW {
            wMid: SONY,
            ..Default::default()
        };
        let generic = JOYCAPSW::default();
        assert_eq!(winmm_family(&sony), Family::PlayStation);
        assert_eq!(winmm_family(&generic), Family::Generic);
        let press = |caps: &JOYCAPSW, dw: u32| {
            let state = JOYINFOEX {
                dwButtons: dw,
                ..Default::default()
            };
            winmm_pad(caps, state).wButtons
        };
        for (sony_bit, generic_bit, expected) in [
            (2, 1, XINPUT_GAMEPAD_A),
            (4, 2, XINPUT_GAMEPAD_B),
            (1, 4, XINPUT_GAMEPAD_X),
            (8, 8, XINPUT_GAMEPAD_Y),
            (512, 128, XINPUT_GAMEPAD_START),
            (16, 16, XINPUT_GAMEPAD_LEFT_SHOULDER),
            (32, 32, XINPUT_GAMEPAD_RIGHT_SHOULDER),
        ] {
            assert_eq!(press(&sony, sony_bit), expected, "Sony {sony_bit}");
            assert_eq!(press(&generic, generic_bit), expected, "{generic_bit}");
        }
    }

    /// CA-55.3: en un mando de Switch manda la letra; otro de Nintendo sigue como genérico.
    #[test]
    fn a_nintendo_pad_accepts_with_a_and_goes_back_with_b() {
        let pad = |product| JOYCAPSW {
            wMid: NINTENDO,
            wPid: product,
            ..Default::default()
        };
        for id in SWITCH_PADS {
            assert_eq!(winmm_family(&pad(id)), Family::Nintendo);
        }
        assert_eq!(winmm_family(&pad(0x2069)), Family::Generic, "Switch 2");
        for (bit, expected) in [
            (1, XINPUT_GAMEPAD_B),
            (2, XINPUT_GAMEPAD_A),
            (4, XINPUT_GAMEPAD_X),
            (8, XINPUT_GAMEPAD_Y),
            (16, XINPUT_GAMEPAD_LEFT_SHOULDER),
            (32, XINPUT_GAMEPAD_RIGHT_SHOULDER),
            (256, XINPUT_GAMEPAD_BACK),
            (512, XINPUT_GAMEPAD_START),
        ] {
            let state = JOYINFOEX {
                dwButtons: bit,
                ..Default::default()
            };
            let pressed = winmm_pad(&pad(SWITCH_PADS[0]), state).wButtons;
            assert_eq!(pressed, expected, "{bit}");
        }
    }

    /// CA-55.1 y CA-55.5: las ayudas siguen a lo último que se usó, aunque mando y teclado
    /// den las mismas acciones.
    #[gpui::test]
    fn the_help_follows_the_last_device_used(cx: &mut TestAppContext) {
        cx.update(|cx| cx.bind_keys(actions::bindings()));
        let (_, cx) = cx.add_window_view(|_, _| Pair);
        let (mut sender, receiver) = mpsc::channel(0);
        cx.update(|window, cx| {
            window.activate_window();
            listen(window, cx, receiver);
        });
        let mut pad = |family, cx: &mut gpui::VisualTestContext| {
            let right = [
                Some(Command::Right),
                None,
                None,
                None,
                None,
                None,
                None,
                None,
                None,
            ];
            sender.try_send((family, right)).unwrap();
            cx.run_until_parked();
            cx.update(|_, cx| input::help_state(cx))
        };
        for family in [Family::PlayStation, Family::Xbox, Family::Generic] {
            assert_eq!(pad(family, cx), (Some(family), true));
        }
        cx.simulate_keystrokes("left");
        assert_eq!(cx.update(|_, cx| input::help_state(cx)), (None, true));
        assert_eq!(pad(Family::Xbox, cx), (Some(Family::Xbox), true));
        for x in [1., 9.] {
            cx.simulate_mouse_move(gpui::point(px(x), px(1.)), None, Default::default());
        }
        assert_eq!(
            cx.update(|_, cx| input::help_state(cx)),
            (Some(Family::Xbox), false)
        );
    }

    #[gpui::test]
    fn closing_the_window_closes_the_poll_channel(cx: &mut TestAppContext) {
        let (_, cx) = cx.add_window_view(|_, _| Pair);
        let (sender, receiver) = mpsc::channel(0);
        cx.update(|window, cx| listen(window, cx, receiver));
        cx.run_until_parked();
        assert!(!sender.is_closed());
        cx.update(|window, _| window.remove_window());
        cx.run_until_parked();
        assert!(sender.is_closed());
    }
}
