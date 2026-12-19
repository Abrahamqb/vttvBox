use libloading::{Library, Symbol};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::time::{Duration, Instant};

#[repr(C)]
struct Param { kind: c_int, data: *mut c_void }

type Create = unsafe extern "C" fn() -> *mut c_void;
type SetOpt = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int;
type Init = unsafe extern "C" fn(*mut c_void) -> c_int;
type Command = unsafe extern "C" fn(*mut c_void, *const *const c_char) -> c_int;
type RCreate = unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *mut Param) -> c_int;
type RRender = unsafe extern "C" fn(*mut c_void, *mut Param) -> c_int;
type RUpdate = unsafe extern "C" fn(*mut c_void) -> u64;
type GetStr = unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_char;
type Free = unsafe extern "C" fn(*mut c_void);
type Destroy = unsafe extern "C" fn(*mut c_void);

fn c(s: &str) -> CString { CString::new(s).unwrap() }

fn main() {
    let src = std::env::args().nth(1).unwrap_or_else(|| "av://lavfi:testsrc2=size=640x360:rate=30".into());
    unsafe {
        let lib = Library::new("libmpv-2.dll").expect("load libmpv-2.dll");
        let create: Symbol<Create> = lib.get(b"mpv_create").unwrap();
        let set_opt: Symbol<SetOpt> = lib.get(b"mpv_set_option_string").unwrap();
        let init: Symbol<Init> = lib.get(b"mpv_initialize").unwrap();
        let command: Symbol<Command> = lib.get(b"mpv_command").unwrap();
        let rcreate: Symbol<RCreate> = lib.get(b"mpv_render_context_create").unwrap();
        let rrender: Symbol<RRender> = lib.get(b"mpv_render_context_render").unwrap();
        let rupdate: Symbol<RUpdate> = lib.get(b"mpv_render_context_update").unwrap();
        let getstr: Symbol<GetStr> = lib.get(b"mpv_get_property_string").unwrap();
        let mfree: Symbol<Free> = lib.get(b"mpv_free").unwrap();
        let rfree: Symbol<Free> = lib.get(b"mpv_render_context_free").unwrap();
        let destroy: Symbol<Destroy> = lib.get(b"mpv_terminate_destroy").unwrap();

        let h = create();
        assert!(!h.is_null(), "mpv_create");
        for (k, v) in [("vo", "libmpv"), ("ao", "null"), ("terminal", "no"), ("idle", "yes"), ("audio-display", "no")] {
            let r = set_opt(h, c(k).as_ptr(), c(v).as_ptr());
            if r < 0 { println!("set_option {k}={v} -> {r}"); }
        }
        assert!(init(h) >= 0, "mpv_initialize");

        let api = c("sw");
        let mut params = [Param { kind: 1, data: api.as_ptr() as *mut c_void }, Param { kind: 0, data: std::ptr::null_mut() }];
        let mut rctx: *mut c_void = std::ptr::null_mut();
        let r = rcreate(&mut rctx, h, params.as_mut_ptr());
        println!("render_context_create(sw) -> {r}");
        assert!(r >= 0 && !rctx.is_null());

        let args = [c("loadfile"), c(&src)];
        let argv = [args[0].as_ptr(), args[1].as_ptr(), std::ptr::null()];
        println!("loadfile -> {}", command(h, argv.as_ptr()));

        let (w, hh) = (640usize, 360usize);
        let stride = w * 4;
        let mut buf = vec![0u8; stride * hh];
        let fmt = c("rgb0");
        let mut size = [w as c_int, hh as c_int];
        let mut stride_v: usize = stride;

        let mut sums = std::collections::HashSet::new();
        let (mut frames, mut non_blank) = (0u32, 0u32);
        let start = Instant::now();
        let mut first_frame_at = None;
        while start.elapsed() < Duration::from_secs(6) {
            let flags = rupdate(rctx);
            if flags & 1 != 0 {
                let mut p = [
                    Param { kind: 17, data: size.as_mut_ptr() as *mut c_void },
                    Param { kind: 18, data: fmt.as_ptr() as *mut c_void },
                    Param { kind: 19, data: &mut stride_v as *mut usize as *mut c_void },
                    Param { kind: 20, data: buf.as_mut_ptr() as *mut c_void },
                    Param { kind: 0, data: std::ptr::null_mut() },
                ];
                let rr = rrender(rctx, p.as_mut_ptr());
                if rr >= 0 {
                    frames += 1;
                    first_frame_at.get_or_insert(start.elapsed());
                    let sum = buf.iter().fold(0u64, |a, &b| a.wrapping_mul(31).wrapping_add(b as u64));
                    if buf.iter().any(|&b| b != 0) { non_blank += 1; }
                    sums.insert(sum);
                } else { println!("render error {rr}"); break; }
            }
            std::thread::sleep(Duration::from_millis(4));
        }
        let el = start.elapsed().as_secs_f64();
        println!("frames_rendered={frames} non_blank={non_blank} distinct_frames={} first_frame_after={:?} avg_fps={:.1}", sums.len(), first_frame_at, frames as f64 / el);
        for prop in ["video-format", "video-params/w", "video-params/h", "current-vo", "track-list/count", "demuxer", "hwdec-current"] {
            let p = getstr(h, c(prop).as_ptr());
            if p.is_null() { println!("{prop} = <null>"); } else { println!("{prop} = {}", CStr::from_ptr(p).to_string_lossy()); mfree(p as *mut c_void); }
        }
        rfree(rctx);
        destroy(h);
    }
}
