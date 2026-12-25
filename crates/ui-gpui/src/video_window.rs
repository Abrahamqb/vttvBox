//! La ventana aparte donde mpv dibuja el vídeo (HU-120, AD-157): sin bordes y justo debajo de la
//! ventana de la aplicación, a la que sigue. Solo en Windows.
#![allow(unsafe_code)]

use gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{BLACK_BRUSH, ClientToScreen, GetStockObject};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetClientRect, IsIconic, IsWindowVisible, PostMessageW,
    RegisterClassW, SW_HIDE, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetWindowPos, ShowWindow, WM_APP,
    WM_SHOWWINDOW, WM_SIZE, WM_WINDOWPOSCHANGED, WNDCLASSW, WS_CLIPCHILDREN, WS_EX_NOACTIVATE,
    WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows_sys::w;

/// La ventana del vídeo, y la de la aplicación a la que sigue.
static VIDEO: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
static APP: AtomicPtr<c_void> = AtomicPtr::new(null_mut());
/// Hay vídeo que mostrar.
static SHOWING: AtomicBool = AtomicBool::new(false);
/// Aviso de que cambió `SHOWING`, para atenderlo en el hilo de la ventana.
const CHANGED: u32 = WM_APP + 1;

/// Crea la ventana, oculta, y devuelve su identificador para mpv. Se llama desde el hilo de la
/// interfaz, que es quien atiende sus mensajes. `None` si Windows no la crea.
pub(crate) fn create() -> Option<isize> {
    // SAFETY: registro y creación normales de una ventana; la clase y su nombre viven siempre.
    let video = unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = WNDCLASSW {
            lpfnWndProc: Some(video_proc),
            hInstance: instance,
            lpszClassName: w!("vttvBoxVideo"),
            hbrBackground: GetStockObject(BLACK_BRUSH),
            ..std::mem::zeroed()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            // Ni en la barra de tareas, ni en Alt+Tab, ni con el foco.
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.lpszClassName,
            w!(""),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            1280,
            720,
            null_mut(),
            null_mut(),
            instance,
            std::ptr::null(),
        )
    };
    VIDEO.store(video, Ordering::Release);
    (!video.is_null()).then_some(video as isize)
}

/// Sigue a la ventana de la aplicación. No hace nada si no se creó la del vídeo.
pub(crate) fn attach(window: &Window) {
    if VIDEO.load(Ordering::Acquire).is_null() {
        return;
    }
    let Ok(RawWindowHandle::Win32(handle)) = HasWindowHandle::window_handle(window)
        .map(|handle| handle.as_raw())
        .inspect_err(|error| tracing::warn!(%error, "el vídeo no puede seguir a la ventana"))
    else {
        return;
    };
    let app = handle.hwnd.get() as HWND;
    APP.store(app, Ordering::Release);
    // SAFETY: `app` es de este hilo y `app_proc` vive tanto como el programa.
    unsafe { SetWindowSubclass(app, Some(app_proc), 1, 0) };
}

/// Muestra u oculta el vídeo. Se puede llamar desde cualquier hilo.
pub(crate) fn show(on: bool) {
    SHOWING.store(on, Ordering::Release);
    // SAFETY: solo deja un aviso en la cola; con una ventana ya cerrada falla sin más.
    unsafe { PostMessageW(VIDEO.load(Ordering::Acquire), CHANGED, 0, 0) };
}

/// Coloca el vídeo justo debajo de la aplicación, sobre su misma zona.
fn follow() {
    let (video, app) = (VIDEO.load(Ordering::Acquire), APP.load(Ordering::Acquire));
    if video.is_null() || app.is_null() {
        return;
    }
    // SAFETY: las dos ventanas son de este proceso y de este hilo, y los punteros son locales.
    unsafe {
        let hidden = IsIconic(app) != 0 || IsWindowVisible(app) == 0;
        if hidden || !SHOWING.load(Ordering::Acquire) {
            ShowWindow(video, SW_HIDE);
            return;
        }
        let mut area: RECT = std::mem::zeroed();
        let mut origin = POINT { x: 0, y: 0 };
        GetClientRect(app, &mut area);
        ClientToScreen(app, &mut origin);
        SetWindowPos(
            video,
            app,
            origin.x,
            origin.y,
            area.right,
            area.bottom,
            SWP_NOACTIVATE | SWP_SHOWWINDOW,
        );
    }
}

unsafe extern "system" fn app_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: reenvía el mensaje tal como llegó.
    let result = unsafe { DefSubclassProc(window, message, wparam, lparam) };
    if matches!(message, WM_WINDOWPOSCHANGED | WM_SHOWWINDOW | WM_SIZE) {
        follow();
    }
    result
}

unsafe extern "system" fn video_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == CHANGED {
        follow();
        return 0;
    }
    // SAFETY: reenvía el mensaje tal como llegó.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}
