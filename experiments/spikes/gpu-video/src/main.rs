//! Prototipo descartable de HU-115: tres formas de poner vídeo por GPU debajo de controles de GPUI.
//!   spike-gpu-video <textura|composicion|ventana> <vídeo> [opción-mpv=valor…]
//! No es código del producto. Teclas: espacio, F, izquierda, derecha y Esc.
#![cfg_attr(not(feature = "gpui-modificado"), allow(dead_code, unused_mut, unused_variables))]
use gpui::{
    App, Bounds, Context, FocusHandle, Window, WindowBackgroundAppearance, WindowBounds, WindowOptions,
    div, point, prelude::*, px, relative, rgb, rgba, size,
};
use gpui_platform::application;
use libloading::Library;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::*};
use futures::{StreamExt, channel::mpsc::{UnboundedSender, unbounded}};
use std::sync::{OnceLock, mpsc};
use std::time::Duration;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{BLACK_BRUSH, ClientToScreen, GetStockObject, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

#[derive(Clone, Copy, PartialEq)]
enum Via {
    Textura,
    Composicion,
    Ventana,
}

#[repr(C)]
struct Param {
    kind: c_int,
    data: *mut c_void,
}
type H = *mut c_void;

struct Mpv {
    h: H,
    command: unsafe extern "C" fn(H, *const *const c_char) -> c_int,
    get: unsafe extern "C" fn(H, *const c_char) -> *mut c_char,
    set: unsafe extern "C" fn(H, *const c_char, *const c_char) -> c_int,
    free: unsafe extern "C" fn(*mut c_void),
    render_create: unsafe extern "C" fn(*mut H, H, *mut Param) -> c_int,
    render: unsafe extern "C" fn(H, *mut Param) -> c_int,
    render_update: unsafe extern "C" fn(H) -> u64,
    render_notify: unsafe extern "C" fn(H, extern "C" fn(*mut c_void), *mut c_void),
}
// SAFETY: la API de cliente de mpv se puede llamar desde cualquier hilo.
unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

static MPV: OnceLock<Mpv> = OnceLock::new();
/// Hay un fotograma nuevo (vía textura).
static DIRTY: AtomicBool = AtomicBool::new(false);
static WAKE: OnceLock<UnboundedSender<()>> = OnceLock::new();
static VIDEO_WINDOW: AtomicIsize = AtomicIsize::new(0);

fn c(s: &str) -> CString {
    CString::new(s).unwrap()
}

impl Mpv {
    fn load(options: &[(String, String)]) -> Mpv {
        // SAFETY: firmas de client.h y render.h; la biblioteca se filtra y vive todo el proceso.
        unsafe {
            let lib = Box::leak(Box::new(Library::new("libmpv-2.dll").expect("libmpv-2.dll")));
            macro_rules! s {
                ($n:literal) => {
                    *lib.get($n).unwrap()
                };
            }
            let create: unsafe extern "C" fn() -> H = s!(b"mpv_create");
            let option: unsafe extern "C" fn(H, *const c_char, *const c_char) -> c_int =
                s!(b"mpv_set_option_string");
            let init: unsafe extern "C" fn(H) -> c_int = s!(b"mpv_initialize");
            let h = create();
            for (k, v) in options {
                let code = option(h, c(k).as_ptr(), c(v).as_ptr());
                if code < 0 {
                    eprintln!("mpv rechaza {k}={v}: {code}");
                }
            }
            assert!(init(h) >= 0);
            Mpv {
                h,
                command: s!(b"mpv_command"),
                get: s!(b"mpv_get_property_string"),
                set: s!(b"mpv_set_property_string"),
                free: s!(b"mpv_free"),
                render_create: s!(b"mpv_render_context_create"),
                render: s!(b"mpv_render_context_render"),
                render_update: s!(b"mpv_render_context_update"),
                render_notify: s!(b"mpv_render_context_set_update_callback"),
            }
        }
    }
    fn command(&self, args: &[&str]) {
        let own: Vec<_> = args.iter().map(|a| c(a)).collect();
        let mut raw: Vec<_> = own.iter().map(|a| a.as_ptr()).collect();
        raw.push(std::ptr::null());
        // SAFETY: lista terminada en nulo que vive durante la llamada.
        unsafe { (self.command)(self.h, raw.as_ptr()) };
    }
    fn get(&self, name: &str) -> Option<String> {
        // SAFETY: mpv devuelve una cadena propia o nulo, y se libera con su función.
        unsafe {
            let p = (self.get)(self.h, c(name).as_ptr());
            if p.is_null() {
                return None;
            }
            let text = CStr::from_ptr(p).to_string_lossy().into_owned();
            (self.free)(p.cast());
            Some(text)
        }
    }
    fn set(&self, name: &str, value: &str) {
        // SAFETY: cadenas C vivas durante la llamada.
        unsafe { (self.set)(self.h, c(name).as_ptr(), c(value).as_ptr()) };
    }
}

#[cfg(feature = "gpui-modificado")]
extern "C" fn frame_ready(_: *mut c_void) {
    if !DIRTY.swap(true, AcqRel)
        && let Some(wake) = WAKE.get()
    {
        let _ = wake.unbounded_send(());
    }
}

#[cfg(feature = "gpui-modificado")]
/// Vía textura: mpv dibuja en la propia textura de la ventana, antes que la interfaz.
fn paint_texture(source: String) -> gpui_renderer_d3d11::Backdrop {
    struct Context(H);
    // SAFETY: solo lo usa el hilo que pinta la ventana.
    unsafe impl Send for Context {}
    let mut context: Option<Context> = None;
    Box::new(move |device, texture, _, _| {
        let Some(mpv) = MPV.get() else { return };
        // SAFETY: estructuras de render.h y render_d3d11.h, vivas durante cada llamada.
        unsafe {
            if context.is_none() {
                let (api, renderer) = (c("d3d11"), c("gpu-next"));
                let mut init = [device];
                let mut params = [
                    Param { kind: 1, data: api.as_ptr() as _ },
                    Param { kind: 21, data: init.as_mut_ptr().cast() },
                    Param { kind: 23, data: renderer.as_ptr() as _ },
                    Param { kind: 0, data: std::ptr::null_mut() },
                ];
                let mut created: H = std::ptr::null_mut();
                let code = (mpv.render_create)(&mut created, mpv.h, params.as_mut_ptr());
                assert!(code >= 0, "render_context_create: {code}");
                (mpv.render_notify)(created, frame_ready, std::ptr::null_mut());
                context = Some(Context(created));
                mpv.command(&["loadfile", &source]);
            }
            let context = context.as_ref().unwrap();
            DIRTY.store(false, Release);
            (mpv.render_update)(context.0);
            let mut target = [texture];
            let mut wait: c_int = 0;
            let mut params = [
                Param { kind: 22, data: target.as_mut_ptr().cast() },
                Param { kind: 12, data: (&raw mut wait).cast() },
                Param { kind: 0, data: std::ptr::null_mut() },
            ];
            (mpv.render)(context.0, params.as_mut_ptr());
        }
    })
}

/// Vía ventana: coloca la ventana de vídeo justo debajo de la de GPUI.
fn follow(ui: HWND) {
    let video = HWND(VIDEO_WINDOW.load(Acquire) as *mut c_void);
    if video.is_invalid() {
        return;
    }
    // SAFETY: las dos ventanas son de este proceso y de este hilo.
    unsafe {
        if IsIconic(ui).as_bool() || !IsWindowVisible(ui).as_bool() {
            let _ = ShowWindow(video, SW_HIDE);
            return;
        }
        let (mut area, mut origin) = (RECT::default(), POINT::default());
        let _ = GetClientRect(ui, &mut area);
        let _ = ClientToScreen(ui, &mut origin);
        let flags = SWP_NOACTIVATE | SWP_SHOWWINDOW;
        let _ = SetWindowPos(video, Some(ui), origin.x, origin.y, area.right, area.bottom, flags);
    }
}

unsafe extern "system" fn ui_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    // SAFETY: reenvío normal de una subclase de ventana.
    let result = unsafe { DefSubclassProc(h, m, w, l) };
    if matches!(m, WM_WINDOWPOSCHANGED | WM_SHOWWINDOW | WM_SIZE) {
        follow(h);
    }
    result
}

unsafe extern "system" fn video_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: comportamiento por defecto de Windows.
    unsafe { DefWindowProcW(h, m, w, l) }
}

fn video_window(ui: HWND) -> HWND {
    // SAFETY: registro y creación normales de una ventana en el hilo de la interfaz.
    unsafe {
        let instance = GetModuleHandleW(None).unwrap();
        let class = WNDCLASSW {
            lpfnWndProc: Some(video_proc),
            hInstance: instance.into(),
            lpszClassName: w!("SpikeVideo"),
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            ..Default::default()
        };
        RegisterClassW(&class);
        let ex = WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let video =
            CreateWindowExW(ex, w!("SpikeVideo"), w!(""), WS_POPUP, 0, 0, 64, 64, None, None, Some(instance.into()), None)
                .unwrap();
        VIDEO_WINDOW.store(video.0 as isize, Release);
        let _ = SetWindowSubclass(ui, Some(ui_proc), 1, 0);
        follow(ui);
        video
    }
}

struct View {
    via: Via,
    name: String,
    focus: FocusHandle,
    size: (i32, i32),
    resize: mpsc::Sender<(i32, i32)>,
    info: String,
    progress: f32,
}

impl Render for View {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (view, scale) = (window.viewport_size(), window.scale_factor());
        let now = ((view.width.as_f32() * scale) as i32, (view.height.as_f32() * scale) as i32);
        if self.via == Via::Composicion && now != self.size && now.0 > 0 && now.1 > 0 {
            self.size = now;
            let _ = self.resize.send(now);
        }
        let button = |id: &'static str, label: &'static str, args: &'static [&'static str]| {
            div().id(id).px_4().py_2().rounded_full().bg(rgba(0xffffff22)).hover(|s| s.bg(rgba(0xffffff44)))
                .child(label)
                .on_click(move |_, window, _| match args {
                    [] => window.toggle_fullscreen(),
                    _ => MPV.get().unwrap().command(args),
                })
        };
        let glass = rgba(0x111315b8);
        div().relative().size_full().text_color(rgb(0xffffff)).track_focus(&self.focus)
            .on_key_down(|event: &gpui::KeyDownEvent, window, cx| {
                let mpv = MPV.get().unwrap();
                match event.keystroke.key.as_str() {
                    "space" => mpv.command(&["cycle", "pause"]),
                    "left" => mpv.command(&["seek", "-10"]),
                    "right" => mpv.command(&["seek", "10"]),
                    "f" => window.toggle_fullscreen(),
                    "escape" => cx.quit(),
                    _ => {}
                }
            })
            .child(
                div().absolute().top_0().left_0().w_full().h(px(64.)).px_6().flex().items_center().justify_between()
                    .bg(glass).child(format!("Vía: {}", self.name)).child(self.info.clone()),
            )
            .child(
                div().absolute().bottom_0().left_0().w_full().px_6().py_4().flex().flex_col().gap_3().bg(glass)
                    .child(
                        div().w_full().h(px(4.)).rounded_full().bg(rgba(0xffffff33))
                            .child(div().h_full().rounded_full().bg(rgb(0xf8f1de)).w(relative(self.progress))),
                    )
                    .child(
                        div().flex().gap_3()
                            .child(button("menos", "-10 s", &["seek", "-10"]))
                            .child(button("pausa", "Pausa", &["cycle", "pause"]))
                            .child(button("mas", "+10 s", &["seek", "10"]))
                            .child(button("completa", "Pantalla completa", &[])),
                    ),
            )
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (Some(name), Some(source)) = (args.first().cloned(), args.get(1).cloned()) else {
        eprintln!("spike-gpu-video <textura|composicion|ventana> <vídeo> [opción=valor…]");
        return;
    };
    let via = match name.as_str() {
        "textura" => Via::Textura,
        "ventana" => Via::Ventana,
        _ => Via::Composicion,
    };
    application().run(move |cx: &mut App| {
        // Se abre en un monitor secundario, si lo hay, para no tapar el principal.
        let main = cx.primary_display().map(|d| d.id());
        let display = cx.displays().into_iter().find(|d| Some(d.id()) != main);
        let corner = display.as_ref().map(|d| d.bounds().origin).unwrap_or_default();
        let bounds = Bounds { origin: corner + point(px(20.), px(40.)), size: size(px(1600.), px(900.)) };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            display_id: display.map(|d| d.id()),
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        let extra: Vec<(String, String)> =
            args[2..].iter().filter_map(|a| a.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect();
        cx.open_window(options, move |window, cx| {
            let ui = match HasWindowHandle::window_handle(window).unwrap().as_raw() {
                RawWindowHandle::Win32(h) => HWND(h.hwnd.get() as *mut c_void),
                _ => unreachable!(),
            };
            let mut mpv: Vec<(String, String)> = [
                ("config", "no"), ("ao", "null"), ("terminal", "no"), ("loop", "inf"), ("hwdec", "d3d11va"),
                ("osc", "no"), ("input-default-bindings", "no"), ("cache", "yes"),
            ].map(|(k, v)| (k.to_string(), v.to_string())).into();
            let mut add = |k: &str, v: String| mpv.push((k.into(), v));
            match via {
                Via::Textura => add("vo", "libmpv".into()),
                Via::Composicion => {
                    add("vo", "gpu-next".into());
                    add("gpu-context", "d3d11".into());
                    add("d3d11-output-mode", "composition".into());
                    add("d3d11-composition-size", "1600x900".into());
                }
                Via::Ventana => {
                    add("vo", "gpu-next".into());
                    add("gpu-context", "d3d11".into());
                    add("wid", (video_window(ui).0 as isize).to_string());
                }
            }
            mpv.extend(extra);
            let _ = MPV.set(Mpv::load(&mpv));
            #[cfg(feature = "gpui-modificado")]
            if via == Via::Textura {
                *gpui_renderer_d3d11::BACKDROP.lock() = Some(paint_texture(source.clone()));
            }
            if via != Via::Textura {
                MPV.get().unwrap().command(&["loadfile", &source]);
            }
            // Cambiar el tamaño puede esperar a mpv: va en su propio hilo, y solo el último cuenta.
            let (resize, sizes) = mpsc::channel::<(i32, i32)>();
            std::thread::spawn(move || {
                while let Ok(mut last) = sizes.recv() {
                    while let Ok(newer) = sizes.try_recv() {
                        last = newer;
                    }
                    MPV.get().unwrap().set("d3d11-composition-size", &format!("{}x{}", last.0, last.1));
                }
            });
            cx.new(|cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                let (wake, mut frames) = unbounded();
                let _ = WAKE.set(wake);
                cx.spawn(async move |view: gpui::WeakEntity<View>, cx| {
                    while frames.next().await.is_some() && view.update(cx, |_, cx| cx.notify()).is_ok() {}
                }).detach();
                cx.spawn(async move |view: gpui::WeakEntity<View>, cx| {
                    let mut turn = 0u32;
                    loop {
                        cx.background_executor().timer(Duration::from_millis(100)).await;
                        turn += 1;
                        let mpv = MPV.get().unwrap();
                        let mut redraw = false;
                        #[cfg(feature = "gpui-modificado")]
                        if via == Via::Composicion {
                            let chain = mpv.get("display-swapchain").and_then(|v| v.parse().ok()).unwrap_or(0);
                            redraw |= gpui_renderer_d3d11::BACKDROP_CHAIN.swap(chain, AcqRel) != chain;
                        }
                        let slow = turn.is_multiple_of(5);
                        let alive = view.update(cx, |view, cx| {
                            if slow {
                                let get = |n: &str| mpv.get(n).unwrap_or_else(|| "-".into());
                                view.progress = get("percent-pos").parse::<f32>().unwrap_or(0.) / 100.;
                                view.info = format!(
                                    "{}×{} · {} fps · {} · perdidos {}",
                                    get("video-params/w"), get("video-params/h"),
                                    get("container-fps").trim_end_matches('0').trim_end_matches('.'),
                                    get("hwdec-current"), get("frame-drop-count"),
                                );
                                println!("{} | dibujo {}×{} | {} | monitor {} | tarde {} | {}", view.info, get("osd-width"), get("osd-height"), get("time-pos"), get("display-fps"), get("vo-delayed-frame-count"), get("current-gpu-context"));
                            }
                            if redraw || slow {
                                cx.notify();
                            }
                        });
                        if alive.is_err() {
                            break;
                        }
                    }
                }).detach();
                View { via, name: name.clone(), focus, size: (1600, 900), resize, info: String::new(), progress: 0. }
            })
        })
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
