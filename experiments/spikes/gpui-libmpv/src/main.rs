// Throwaway spike for AD-11: libmpv software-render frames shown inside a GPUI window.
use gpui::{div, img, prelude::*, px, rgb, size, App, Bounds, Context, RenderImage, Window, WindowBounds, WindowOptions};
use gpui_platform::application;
use image::{Frame, RgbaImage};
use libloading::{Library, Symbol};
use smallvec::SmallVec;
use std::ffi::{c_char, c_int, c_void, CString};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const W: usize = 640;
const H: usize = 360;

static LATEST: Mutex<Option<Vec<u8>>> = Mutex::new(None);
static PRODUCED: AtomicU64 = AtomicU64::new(0);

#[repr(C)]
struct Param { kind: c_int, data: *mut c_void }

fn c(s: &str) -> CString { CString::new(s).unwrap() }

// All libmpv calls stay on this one thread (the render context requires it).
fn mpv_thread(src: String) {
    // SAFETY: symbols are resolved from libmpv-2.dll with the C signatures of mpv/client.h and render.h; `lib` outlives every call, all pointers passed (CStrings, params, buffer of W*H*4 with stride W*4) stay alive across each call, and the render context is used only from this thread.
    unsafe {
        let lib = Library::new("libmpv-2.dll").expect("load libmpv-2.dll");
        let create: Symbol<unsafe extern "C" fn() -> *mut c_void> = lib.get(b"mpv_create").unwrap();
        let set_opt: Symbol<unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int> = lib.get(b"mpv_set_option_string").unwrap();
        let init: Symbol<unsafe extern "C" fn(*mut c_void) -> c_int> = lib.get(b"mpv_initialize").unwrap();
        let command: Symbol<unsafe extern "C" fn(*mut c_void, *const *const c_char) -> c_int> = lib.get(b"mpv_command").unwrap();
        let rcreate: Symbol<unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *mut Param) -> c_int> = lib.get(b"mpv_render_context_create").unwrap();
        let rrender: Symbol<unsafe extern "C" fn(*mut c_void, *mut Param) -> c_int> = lib.get(b"mpv_render_context_render").unwrap();
        let rupdate: Symbol<unsafe extern "C" fn(*mut c_void) -> u64> = lib.get(b"mpv_render_context_update").unwrap();

        let h = create();
        for (k, v) in [("vo", "libmpv"), ("ao", "null"), ("terminal", "no"), ("idle", "yes")] {
            set_opt(h, c(k).as_ptr(), c(v).as_ptr());
        }
        assert!(init(h) >= 0);
        let api = c("sw");
        let mut params = [Param { kind: 1, data: api.as_ptr() as *mut c_void }, Param { kind: 0, data: std::ptr::null_mut() }];
        let mut rctx: *mut c_void = std::ptr::null_mut();
        assert!(rcreate(&mut rctx, h, params.as_mut_ptr()) >= 0);
        let args = [c("loadfile"), c(&src)];
        let argv = [args[0].as_ptr(), args[1].as_ptr(), std::ptr::null()];
        command(h, argv.as_ptr());

        let fmt = c("bgr0");
        let mut size = [W as c_int, H as c_int];
        let mut stride: usize = W * 4;
        let mut buf = vec![0u8; W * H * 4];
        loop {
            if rupdate(rctx) & 1 != 0 {
                let mut p = [
                    Param { kind: 17, data: size.as_mut_ptr() as *mut c_void },
                    Param { kind: 18, data: fmt.as_ptr() as *mut c_void },
                    Param { kind: 19, data: &mut stride as *mut usize as *mut c_void },
                    Param { kind: 20, data: buf.as_mut_ptr() as *mut c_void },
                    Param { kind: 0, data: std::ptr::null_mut() },
                ];
                if rrender(rctx, p.as_mut_ptr()) >= 0 {
                    let mut out = buf.clone();
                    for px4 in out.chunks_exact_mut(4) { px4[3] = 255; } // bgr0 -> BGRA opaque
                    *LATEST.lock().unwrap() = Some(out);
                    PRODUCED.fetch_add(1, Ordering::Relaxed);
                }
            }
            std::thread::sleep(Duration::from_millis(4));
        }
    }
}

struct PlayerView { image: Option<Arc<RenderImage>>, shown: u64 }

impl Render for PlayerView {
    fn render(&mut self, _w: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let picture = match &self.image {
            Some(i) => img(i.clone()).w(px(W as f32)).h(px(H as f32)).into_any_element(),
            None => div().child("sin fotogramas todavia").into_any_element(),
        };
        div().flex().flex_col().size_full().bg(rgb(0x101010)).text_color(rgb(0xffffff))
            .child(format!("GPUI + libmpv (software render) | fotogramas mostrados: {}", self.shown))
            .child(picture)
    }
}

fn main() {
    let src = std::env::args().nth(1).unwrap_or_else(|| "av://lavfi:testsrc2=size=640x360:rate=30".into());
    std::thread::spawn(move || mpv_thread(src));

    application().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(700.), px(440.)), cx);
        let view = cx.new(|_| PlayerView { image: None, shown: 0 });
        let root = view.clone();
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            move |_, _| root.clone(),
        ).detach_and_log_err(cx);
        let v = view.clone();
        cx.spawn(async move |cx| {
            let mut ticks = 0u32;
            loop {
                cx.background_executor().timer(Duration::from_millis(33)).await;
                ticks += 1;
                let frame = LATEST.lock().unwrap().take();
                if let Some(bytes) = frame {
                    let rgba = RgbaImage::from_raw(W as u32, H as u32, bytes).unwrap();
                    let ri = Arc::new(RenderImage::new(SmallVec::<[Frame; 1]>::from_elem(Frame::new(rgba), 1)));
                    let _ = v.update(cx, |this, cx| { this.image = Some(ri); this.shown += 1; cx.notify(); });
                }
                if ticks >= 270 { // ~9 s
                    let shown = v.read_with(cx, |this, _| this.shown);
                    println!("RESULT produced_by_mpv={} shown_in_gpui={}", PRODUCED.load(Ordering::Relaxed), shown);
                    let _ = cx.update(|cx| cx.quit());
                    break;
                }
            }
        }).detach();
        cx.activate(true);
    });
}
