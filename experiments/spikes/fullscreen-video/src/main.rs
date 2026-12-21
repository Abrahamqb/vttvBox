// Spike V2 (HU-18): video de libmpv (render por software) a pantalla completa en GPUI, con banda
// de cristal, panel flotante (`deferred`) y desenfoque local. Desechable; no es codigo del producto.
use gpui::{
    App, Bounds, Context, FocusHandle, ObjectFit, RenderImage, Window, WindowBounds, WindowOptions, deferred, div,
    img, prelude::*, px, relative, rgb, rgba, size,
};
use gpui_platform::application;
use image::{Frame, RgbaImage};
use libloading::{Library, Symbol};
use smallvec::SmallVec;
use std::ffi::{CString, c_char, c_int, c_void};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

const BAND_FRAC: f32 = 96.0 / 1080.0; // banda de 96 px a 1080p
const TINT: [f64; 3] = [17.0, 19.0, 21.0]; // #111315
const ALPHA: f64 = 0.72;
const DOWN: usize = 8; // factor de reduccion del desenfoque

struct Cfg {
    src: String,
    w: usize,
    h: usize,
    secs: u32,
    controls: bool,
    blur: bool,
    fs_seq: Vec<bool>,
    opts: String,
}

type Strip = (u32, u32, Vec<u8>);
static LATEST: Mutex<Option<(Vec<u8>, Option<Strip>)>> = Mutex::new(None);
static CMD: OnceLock<Mutex<Sender<Vec<String>>>> = OnceLock::new();
static PRODUCED: AtomicU64 = AtomicU64::new(0);
static RENDER_US: AtomicU64 = AtomicU64::new(0);
static CONV_US: AtomicU64 = AtomicU64::new(0);
static BLUR_US: AtomicU64 = AtomicU64::new(0);
static MIN_CONTRAST_RAW: AtomicU64 = AtomicU64::new(u64::MAX); // contraste x1000
static MIN_CONTRAST_BLUR: AtomicU64 = AtomicU64::new(u64::MAX);

#[repr(C)]
struct Param {
    kind: c_int,
    data: *mut c_void,
}
fn c(s: &str) -> CString {
    CString::new(s).unwrap_or_default()
}

fn lin(v: f64) -> f64 {
    let v = v / 255.0;
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

// Peor contraste del texto blanco sobre la banda (72 % de #111315 sobre el pixel). `px` es BGRA/BGR0.
fn worst_contrast(px: &[u8], dst: &AtomicU64) {
    let lut: Vec<f64> = (0..256).map(|v| lin(v as f64)).collect();
    let mut max_l = 0.0f64;
    for p in px.chunks_exact(4) {
        let mix = |t: f64, v: u8| ALPHA * t + (1.0 - ALPHA) * v as f64;
        let (b, g, r) = (mix(TINT[2], p[0]), mix(TINT[1], p[1]), mix(TINT[0], p[2]));
        let l = 0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b);
        max_l = max_l.max(l);
    }
    let _ = lut;
    dst.fetch_min(((1.05 / (max_l + 0.05)) * 1000.0) as u64, Relaxed);
}

// Reduce por DOWN con promedio y aplica dos pasadas de caja 3x3 (aprox. gaussiana).
fn blur_strip(px: &[u8], w: usize, h: usize) -> Strip {
    let (sw, sh) = (w / DOWN, (h / DOWN).max(1));
    let mut s = vec![0u8; sw * sh * 4];
    for y in 0..sh {
        for x in 0..sw {
            let mut acc = [0u32; 3];
            for dy in 0..DOWN.min(h - y * DOWN) {
                for dx in 0..DOWN {
                    let i = ((y * DOWN + dy) * w + x * DOWN + dx) * 4;
                    for k in 0..3 {
                        acc[k] += px[i + k] as u32;
                    }
                }
            }
            let n = (DOWN * DOWN) as u32;
            let o = (y * sw + x) * 4;
            for k in 0..3 {
                s[o + k] = (acc[k] / n) as u8;
            }
            s[o + 3] = 255;
        }
    }
    for _ in 0..2 {
        let src = s.clone();
        for y in 0..sh {
            for x in 0..sw {
                let mut acc = [0u32; 3];
                let mut n = 0;
                for yy in y.saturating_sub(1)..(y + 2).min(sh) {
                    for xx in x.saturating_sub(1)..(x + 2).min(sw) {
                        for k in 0..3 {
                            acc[k] += src[(yy * sw + xx) * 4 + k] as u32;
                        }
                        n += 1;
                    }
                }
                for k in 0..3 {
                    s[(y * sw + x) * 4 + k] = (acc[k] / n) as u8;
                }
            }
        }
    }
    (sw as u32, sh as u32, s)
}

fn mpv_thread(cfg: Arc<Cfg>) {
    let (tx, rx) = channel::<Vec<String>>();
    let _ = CMD.set(Mutex::new(tx));
    // SAFETY: los simbolos se resuelven de libmpv-2.dll con las firmas C de mpv/client.h y render.h; `lib`
    // vive mientras dure el bucle, los punteros pasados (CString, parametros, buffer de w*h*4 con stride w*4)
    // viven durante cada llamada y el contexto de render solo se usa desde este hilo.
    unsafe {
        let lib = Library::new("libmpv-2.dll").expect("cargar libmpv-2.dll");
        let create: Symbol<unsafe extern "C" fn() -> *mut c_void> = lib.get(b"mpv_create").unwrap();
        let set_opt: Symbol<unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int> =
            lib.get(b"mpv_set_option_string").unwrap();
        let init: Symbol<unsafe extern "C" fn(*mut c_void) -> c_int> = lib.get(b"mpv_initialize").unwrap();
        let command: Symbol<unsafe extern "C" fn(*mut c_void, *const *const c_char) -> c_int> =
            lib.get(b"mpv_command").unwrap();
        let rcreate: Symbol<unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *mut Param) -> c_int> =
            lib.get(b"mpv_render_context_create").unwrap();
        let rrender: Symbol<unsafe extern "C" fn(*mut c_void, *mut Param) -> c_int> =
            lib.get(b"mpv_render_context_render").unwrap();
        let rupdate: Symbol<unsafe extern "C" fn(*mut c_void) -> u64> = lib.get(b"mpv_render_context_update").unwrap();

        let h = create();
        // ao=null: el sonido no se mide aqui y no se toca el volumen del sistema.
        for (k, v) in [("vo", "libmpv"), ("ao", "null"), ("terminal", "no"), ("idle", "yes"), ("loop-file", "inf")] {
            set_opt(h, c(k).as_ptr(), c(v).as_ptr());
        }
        // --opt k=v,k=v: opciones extra de mpv (p. ej. untimed=yes para medir el techo de render).
        for kv in cfg.opts.split(',').filter(|s| !s.is_empty()) {
            if let Some((k, v)) = kv.split_once('=') {
                set_opt(h, c(k).as_ptr(), c(v).as_ptr());
            }
        }
        assert!(init(h) >= 0);
        let api = c("sw");
        let mut params = [Param { kind: 1, data: api.as_ptr() as *mut c_void }, Param { kind: 0, data: std::ptr::null_mut() }];
        let mut rctx: *mut c_void = std::ptr::null_mut();
        assert!(rcreate(&mut rctx, h, params.as_mut_ptr()) >= 0);
        let run = |args: &[String]| {
            let cs: Vec<CString> = args.iter().map(|a| c(a)).collect();
            let mut v: Vec<*const c_char> = cs.iter().map(|a| a.as_ptr()).collect();
            v.push(std::ptr::null());
            command(h, v.as_ptr())
        };
        run(&["loadfile".into(), cfg.src.clone()]);

        let fmt = c("bgr0");
        let mut dim = [cfg.w as c_int, cfg.h as c_int];
        let mut stride: usize = cfg.w * 4;
        let n = cfg.w * cfg.h * 4;
        let mut buf = vec![0u8; n];
        let band_rows = ((cfg.h as f32 * BAND_FRAC).round() as usize).max(DOWN);
        let mut count = 0u64;
        loop {
            while let Ok(a) = rx.try_recv() {
                run(&a);
            }
            if rupdate(rctx) & 1 != 0 {
                let mut p = [
                    Param { kind: 17, data: dim.as_mut_ptr() as *mut c_void },
                    Param { kind: 18, data: fmt.as_ptr() as *mut c_void },
                    Param { kind: 19, data: &mut stride as *mut usize as *mut c_void },
                    Param { kind: 20, data: buf.as_mut_ptr() as *mut c_void },
                    Param { kind: 0, data: std::ptr::null_mut() },
                ];
                let t0 = Instant::now();
                if rrender(rctx, p.as_mut_ptr()) >= 0 {
                    RENDER_US.fetch_add(t0.elapsed().as_micros() as u64, Relaxed);
                    let t1 = Instant::now();
                    for q in buf.chunks_exact_mut(4) {
                        q[3] = 255; // bgr0 -> BGRA opaco
                    }
                    CONV_US.fetch_add(t1.elapsed().as_micros() as u64, Relaxed);
                    count += 1;
                    let strip_px = &buf[(cfg.h - band_rows) * cfg.w * 4..];
                    if count % 15 == 1 {
                        worst_contrast(strip_px, &MIN_CONTRAST_RAW);
                    }
                    let strip = if cfg.blur {
                        let t2 = Instant::now();
                        let s = blur_strip(strip_px, cfg.w, band_rows);
                        BLUR_US.fetch_add(t2.elapsed().as_micros() as u64, Relaxed);
                        if count % 15 == 1 {
                            worst_contrast(&s.2, &MIN_CONTRAST_BLUR);
                        }
                        Some(s)
                    } else {
                        None
                    };
                    let mut g = LATEST.lock().unwrap();
                    let old = g.take().map(|o| o.0);
                    let fresh = std::mem::replace(&mut buf, old.unwrap_or_else(|| vec![0u8; n]));
                    *g = Some((fresh, strip));
                    PRODUCED.fetch_add(1, Relaxed);
                }
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

fn send(args: &[&str]) {
    if let Some(tx) = CMD.get() {
        let _ = tx.lock().unwrap().send(args.iter().map(|s| s.to_string()).collect());
    }
}

struct View {
    cfg: Arc<Cfg>,
    image: Option<Arc<RenderImage>>,
    strip: Option<Arc<RenderImage>>,
    focus: FocusHandle,
    shown: u64,
    clicks_band: u32,
    clicks_panel: u32,
    clicks_panel_bg: u32,
    clicks_video: u32,
    keys_space: u32,
    keys_f: u32,
}

fn to_image(w: u32, h: u32, bytes: Vec<u8>) -> Option<Arc<RenderImage>> {
    let rgba = RgbaImage::from_raw(w, h, bytes)?;
    Some(Arc::new(RenderImage::new(SmallVec::<[Frame; 1]>::from_elem(Frame::new(rgba), 1))))
}

impl Render for View {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let glass = rgba(0x111315b8); // #111315 al 72 %
        let btn = |id: &'static str, label: &'static str| {
            div().id(id).px_3().py_1().rounded_md().bg(rgb(0x2a2d31)).text_color(rgb(0xffffff)).child(label)
        };
        let mut root = div()
            .relative()
            .size_full()
            .bg(rgb(0x000000))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, w, cx| {
                match e.keystroke.key.as_str() {
                    "space" => {
                        this.keys_space += 1;
                        send(&["cycle", "pause"]);
                    }
                    "f" => {
                        this.keys_f += 1;
                        w.toggle_fullscreen();
                    }
                    _ => {}
                }
                cx.notify();
            }))
            .on_mouse_down(gpui::MouseButton::Left, cx.listener(|this, _, _, cx| {
                this.clicks_video += 1;
                cx.notify();
            }));
        if let Some(i) = &self.image {
            root = root.child(img(i.clone()).size_full().object_fit(ObjectFit::Fill));
        }
        if self.cfg.controls {
            let mut band = div()
                .absolute()
                .bottom_0()
                .left_0()
                .w_full()
                .h(relative(BAND_FRAC))
                .occlude()
                .flex()
                .items_center()
                .gap_3()
                .px_6()
                .bg(glass)
                .text_color(rgb(0xffffff));
            if let Some(s) = &self.strip {
                // El desenfoque se pinta bajo el tinte: misma zona del fotograma, ya difuminada.
                root = root.child(
                    div().absolute().bottom_0().left_0().w_full().h(relative(BAND_FRAC)).child(
                        img(s.clone()).size_full().object_fit(ObjectFit::Fill),
                    ),
                );
            }
            band = band
                .child(btn("pause", "Pausa").on_click(cx.listener(|this, _, _, cx| {
                    this.clicks_band += 1;
                    send(&["cycle", "pause"]);
                    cx.notify();
                })))
                .child(btn("back10", "-10 s").on_click(cx.listener(|this, _, _, cx| {
                    this.clicks_band += 1;
                    cx.notify();
                })))
                .child(format!(
                    "fotogramas {} | band {} panel {} fondo-panel {} video {} | espacio {} f {} | {}x{}{}",
                    self.shown,
                    self.clicks_band,
                    self.clicks_panel,
                    self.clicks_panel_bg,
                    self.clicks_video,
                    self.keys_space,
                    self.keys_f,
                    w.viewport_size().width.as_f32() as i32,
                    w.viewport_size().height.as_f32() as i32,
                    if w.is_fullscreen() { " FS" } else { "" }
                ));
            let top = div()
                .absolute()
                .top_0()
                .left_0()
                .w_full()
                .h(px(64.0))
                .bg(glass)
                .occlude()
                .flex()
                .items_center()
                .px_6()
                .text_color(rgb(0xffffff))
                .child("< Volver   |   Titulo de prueba");
            let panel = div()
                .id("panel")
                .absolute()
                .right(px(24.0))
                .bottom(px(120.0))
                .w(px(320.0))
                .h(px(200.0))
                .occlude()
                .bg(glass)
                .rounded_lg()
                .p_4()
                .text_color(rgb(0xffffff))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.clicks_panel_bg += 1;
                    cx.notify();
                }))
                .child("Panel flotante (deferred)")
                .child(btn("choose", "Elegir").on_click(cx.listener(|this, _, _, cx| {
                    this.clicks_panel += 1;
                    cx.notify();
                })));
            root = root.child(top).child(band).child(deferred(panel).with_priority(1));
        }
        root
    }
}

fn arg(name: &str) -> Option<String> {
    let a: Vec<String> = std::env::args().collect();
    a.iter().position(|x| x == name).and_then(|i| a.get(i + 1).cloned())
}

fn main() {
    let cfg = Arc::new(Cfg {
        src: arg("--src").unwrap_or_else(|| "av://lavfi:testsrc2=size=854x480:rate=30".into()),
        w: arg("--w").and_then(|v| v.parse().ok()).unwrap_or(960),
        h: arg("--h").and_then(|v| v.parse().ok()).unwrap_or(540),
        secs: arg("--secs").and_then(|v| v.parse().ok()).unwrap_or(20),
        controls: arg("--controls").as_deref() == Some("on"),
        blur: arg("--blur").as_deref() == Some("on"),
        opts: arg("--opt").unwrap_or_default(),
        fs_seq: arg("--fs").unwrap_or_else(|| "1".into()).split(',').map(|s| s == "1").collect(),
    });
    let c2 = cfg.clone();
    std::thread::spawn(move || mpv_thread(c2));

    application().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(1280.), px(720.)), cx);
        let cfg2 = cfg.clone();
        let opening = cx
            .open_window(
                WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
                move |w, cx| {
                    let focus = cx.focus_handle();
                    focus.focus(w, cx);
                    cx.new(|_| View {
                        cfg: cfg2.clone(),
                        image: None,
                        strip: None,
                        focus,
                        shown: 0,
                        clicks_band: 0,
                        clicks_panel: 0,
                        clicks_panel_bg: 0,
                        clicks_video: 0,
                        keys_space: 0,
                        keys_f: 0,
                    })
                },
            );
        cx.spawn(async move |cx| {
            let Ok(handle) = opening.await else { return };
            let Ok(view) = handle.entity(cx) else { return };
            let start = Instant::now();
            let mut per_sec: Vec<u64> = vec![];
            let mut last_shown = 0u64;
            let mut next_sec = 1u64;
            let mut fs_i = 0usize;
            let mut fs_log: Vec<String> = vec![];
            let mut next_fs = 1u64; // cada 2 s desde el segundo 1
            loop {
                cx.background_executor().timer(Duration::from_millis(4)).await;
                let frame = LATEST.lock().unwrap().take();
                if let Some((bytes, strip)) = frame {
                    let (w, h) = (cfg.w as u32, cfg.h as u32);
                    let ri = to_image(w, h, bytes);
                    let si = strip.and_then(|(sw, sh, b)| to_image(sw, sh, b));
                    let _ = view.update(cx, |this, cx| {
                        if let Some(old) = std::mem::replace(&mut this.image, ri) {
                            cx.drop_image(old, None);
                        }
                        if let Some(old) = std::mem::replace(&mut this.strip, si) {
                            cx.drop_image(old, None);
                        }
                        this.shown += 1;
                        cx.notify();
                    });
                }
                let t = start.elapsed().as_secs();
                if t >= next_sec {
                    let shown = view.read_with(cx, |v, _| v.shown);
                    per_sec.push(shown - last_shown);
                    last_shown = shown;
                    next_sec += 1;
                }
                if t >= next_fs && fs_i < cfg.fs_seq.len() {
                    let want = cfg.fs_seq[fs_i];
                    let _ = handle.update(cx, |_, w, _| {
                        if w.is_fullscreen() != want {
                            w.toggle_fullscreen();
                        }
                    });
                    fs_i += 1;
                    next_fs += 2;
                    // estado un poco despues: se anota en la siguiente iteracion de 2 s
                    cx.background_executor().timer(Duration::from_millis(600)).await;
                    let st = handle
                        .update(cx, |_, w, _| {
                            format!("want={} is_fullscreen={} viewport={}x{}", want, w.is_fullscreen(), w.viewport_size().width.as_f32() as i32, w.viewport_size().height.as_f32() as i32)
                        })
                        .unwrap_or_default();
                    println!("FS {st}");
                    fs_log.push(st);
                }
                if t >= cfg.secs as u64 {
                    let v = view.read_with(cx, |v, _| (v.shown, v.clicks_band, v.clicks_panel, v.clicks_panel_bg, v.clicks_video, v.keys_space, v.keys_f));
                    let produced = PRODUCED.load(Relaxed).max(1);
                    let secs = start.elapsed().as_secs_f64();
                    // se descarta el primer segundo (carga y entrada a pantalla completa)
                    let steady: Vec<u64> = per_sec.iter().skip(2).cloned().collect();
                    let min_s = steady.iter().min().cloned().unwrap_or(0);
                    let avg_s = if steady.is_empty() { 0.0 } else { steady.iter().sum::<u64>() as f64 / steady.len() as f64 };
                    println!("PERSEC {:?}", per_sec);
                    println!(
                        "RESULT buf={}x{} controls={} blur={} secs={:.1} produced={} shown={} shown_fps_avg={:.1} steady_avg_fps={:.1} steady_min_fps={} render_ms={:.2} conv_ms={:.2} blur_ms={:.2} contrast_raw_min={:.2} contrast_blur_min={:.2} clicks_band={} clicks_panel={} clicks_panel_bg={} clicks_video={} keys_space={} keys_f={}",
                        cfg.w, cfg.h, cfg.controls, cfg.blur, secs, produced, v.0, v.0 as f64 / secs, avg_s, min_s,
                        RENDER_US.load(Relaxed) as f64 / produced as f64 / 1000.0,
                        CONV_US.load(Relaxed) as f64 / produced as f64 / 1000.0,
                        BLUR_US.load(Relaxed) as f64 / produced as f64 / 1000.0,
                        MIN_CONTRAST_RAW.load(Relaxed) as f64 / 1000.0,
                        MIN_CONTRAST_BLUR.load(Relaxed) as f64 / 1000.0,
                        v.1, v.2, v.3, v.4, v.5, v.6
                    );
                    let _ = cx.update(|cx| cx.quit());
                    break;
                }
            }
        })
        .detach();
        cx.activate(true);
    });
}
