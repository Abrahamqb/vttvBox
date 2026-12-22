//! Medios leídos dentro del proceso (AD-34). libmpv los pide por el protocolo `vttvbox://`
//! con sus llamadas de lectura (`mpv_stream_cb_add_ro`): sin red, sin servidor y sin puertos.
//!
//! Junto con `api`, es el único módulo con `unsafe` de este crate (AGENTS.md §3).

use crate::lock;
use application::MediaSource;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Mutex;

/// Protocolo que se registra en mpv.
pub const PROTOCOL: &str = "vttvbox";

const ERROR_LOADING_FAILED: c_int = -13;
const ERROR_UNSUPPORTED: i64 = -18;
const ERROR_GENERIC: i64 = -20;

/// `mpv_stream_cb_info` de `mpv/stream_cb.h`, que llena `open`.
#[repr(C)]
pub struct StreamInfo {
    cookie: *mut c_void,
    read_fn: Option<unsafe extern "C" fn(*mut c_void, *mut c_char, u64) -> i64>,
    seek_fn: Option<unsafe extern "C" fn(*mut c_void, i64) -> i64>,
    size_fn: Option<unsafe extern "C" fn(*mut c_void) -> i64>,
    close_fn: Option<unsafe extern "C" fn(*mut c_void)>,
    cancel_fn: Option<unsafe extern "C" fn(*mut c_void)>,
}

/// `mpv_stream_cb_open_ro_fn`.
pub type OpenFn = unsafe extern "C" fn(*mut c_void, *mut c_char, *mut StreamInfo) -> c_int;

/// El medio de la última carga, hasta que mpv lo abre. Cada carga tiene su número, para no
/// entregar un medio a una dirección vieja.
#[derive(Default)]
pub struct Pending(Mutex<(u64, Option<Box<dyn MediaSource>>)>);

impl Pending {
    /// Guarda `source` y devuelve la dirección con que mpv debe abrirlo.
    pub fn put(&self, source: Box<dyn MediaSource>) -> String {
        let mut slot = lock(&self.0);
        slot.0 = slot.0.wrapping_add(1);
        slot.1 = Some(source);
        format!("{PROTOCOL}://{}", slot.0)
    }

    /// Descarta el medio que mpv no llegó a abrir.
    pub fn clear(&self) {
        lock(&self.0).1 = None;
    }

    fn take(&self, uri: &str) -> Option<Box<dyn MediaSource>> {
        let id: u64 = uri
            .strip_prefix(PROTOCOL)?
            .strip_prefix("://")?
            .parse()
            .ok()?;
        let mut slot = lock(&self.0);
        if slot.0 == id { slot.1.take() } else { None }
    }
}

/// Lo que mpv guarda como `cookie` mientras el medio está abierto. `read`, `seek`, `size` y
/// `close` llegan desde el mismo hilo de mpv; `cancel` puede llegar desde otro y solo usa
/// `cancel`, sin tomar el candado.
struct Cookie {
    source: Mutex<Box<dyn MediaSource>>,
    cancel: Box<dyn Fn() + Send + Sync>,
}

/// `open_fn`: mpv abre `vttvbox://<n>`.
///
/// # Safety
/// `user_data` es un `Pending` vivo mientras mpv pueda llamar; `uri` es una cadena C y
/// `info` apunta a una estructura que se puede escribir.
pub unsafe extern "C" fn open(
    user_data: *mut c_void,
    uri: *mut c_char,
    info: *mut StreamInfo,
) -> c_int {
    if user_data.is_null() || uri.is_null() || info.is_null() {
        return ERROR_LOADING_FAILED;
    }
    // SAFETY: el reproductor registra el protocolo con un `Pending` que vive en su `Shared`,
    // que dura más que el manejador de mpv (ver `run`).
    let pending = unsafe { &*user_data.cast::<Pending>() };
    // SAFETY: no es nula (arriba) y mpv la pasa terminada en NUL.
    let uri = unsafe { CStr::from_ptr(uri) }.to_string_lossy();
    let Some(source) = pending.take(&uri) else {
        return ERROR_LOADING_FAILED;
    };
    let cancel = source.canceller();
    let cookie = Box::into_raw(Box::new(Cookie {
        source: Mutex::new(source),
        cancel,
    }));
    // SAFETY: `info` no es nula (arriba) y mpv la reserva para que se llene aquí. `cookie`
    // se libera solo en `close`, que mpv llama una vez al terminar.
    unsafe {
        info.write(StreamInfo {
            cookie: cookie.cast(),
            read_fn: Some(read),
            seek_fn: Some(seek),
            size_fn: Some(size),
            close_fn: Some(close),
            cancel_fn: Some(cancel_read),
        });
    }
    0
}

/// # Safety
/// `cookie` es la que devolvió `open` y no se cerró.
unsafe fn cookie<'a>(cookie: *mut c_void) -> &'a Cookie {
    // SAFETY: lo garantiza quien llama; mpv no usa la cookie después de `close`.
    unsafe { &*cookie.cast::<Cookie>() }
}

/// Una implementación de `MediaSource` que entra en pánico no debe cruzar la frontera C.
fn guarded(cookie: &Cookie, call: impl FnOnce(&mut dyn MediaSource) -> i64) -> i64 {
    catch_unwind(AssertUnwindSafe(|| call(lock(&cookie.source).as_mut()))).unwrap_or(-1)
}

unsafe extern "C" fn read(data: *mut c_void, buf: *mut c_char, nbytes: u64) -> i64 {
    // SAFETY: mpv pasa la cookie de `open` (contrato de `stream_cb.h`).
    let cookie = unsafe { cookie(data) };
    let len = usize::try_from(nbytes.min(i64::MAX as u64)).unwrap_or(usize::MAX);
    if buf.is_null() || len == 0 {
        return 0;
    }
    let buf = buf.cast::<u8>();
    // mpv no garantiza que el búfer venga inicializado y un `&mut [u8]` lo exige.
    // SAFETY: mpv da un búfer escribible de `nbytes` bytes que nadie más usa durante la
    // llamada; `len` no lo supera.
    unsafe { std::ptr::write_bytes(buf, 0, len) };
    // SAFETY: los mismos `len` bytes, ya inicializados.
    let buf = unsafe { std::slice::from_raw_parts_mut(buf, len) };
    guarded(cookie, |source| match source.read(buf) {
        Ok(n) => i64::try_from(n).unwrap_or(-1),
        Err(_) => -1,
    })
}

unsafe extern "C" fn seek(data: *mut c_void, offset: i64) -> i64 {
    // SAFETY: como en `read`.
    let cookie = unsafe { cookie(data) };
    let Ok(offset) = u64::try_from(offset) else {
        return ERROR_GENERIC;
    };
    guarded(cookie, |source| match source.seek(offset) {
        Ok(position) => i64::try_from(position).unwrap_or(ERROR_GENERIC),
        Err(_) => ERROR_GENERIC,
    })
}

unsafe extern "C" fn size(data: *mut c_void) -> i64 {
    // SAFETY: como en `read`.
    let cookie = unsafe { cookie(data) };
    guarded(cookie, |source| {
        source
            .size()
            .and_then(|size| i64::try_from(size).ok())
            .unwrap_or(ERROR_UNSUPPORTED)
    })
}

unsafe extern "C" fn cancel_read(data: *mut c_void) {
    // SAFETY: como en `read`; mpv puede llamarla desde otro hilo y `Cookie` es `Sync`.
    let cookie = unsafe { cookie(data) };
    catch_unwind(AssertUnwindSafe(|| (cookie.cancel)())).ok();
}

unsafe extern "C" fn close(data: *mut c_void) {
    if !data.is_null() {
        // SAFETY: `data` salió de `Box::into_raw` en `open` y mpv llama a `close` una vez.
        drop(unsafe { Box::from_raw(data.cast::<Cookie>()) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Arc, Mutex};

    struct Bytes {
        data: Vec<u8>,
        at: usize,
        cancelled: Arc<AtomicBool>,
    }

    impl MediaSource for Bytes {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let rest = &self.data[self.at.min(self.data.len())..];
            let n = rest.len().min(buf.len());
            buf[..n].copy_from_slice(&rest[..n]);
            self.at += n;
            Ok(n)
        }
        fn seek(&mut self, offset: u64) -> std::io::Result<u64> {
            self.at = usize::try_from(offset).unwrap();
            Ok(offset)
        }
        fn size(&self) -> Option<u64> {
            Some(self.data.len() as u64)
        }
        fn canceller(&self) -> Box<dyn Fn() + Send + Sync> {
            let cancelled = self.cancelled.clone();
            Box::new(move || cancelled.store(true, Ordering::SeqCst))
        }
    }

    fn source(cancelled: &Arc<AtomicBool>) -> Box<dyn MediaSource> {
        Box::new(Bytes {
            data: b"hola mundo".to_vec(),
            at: 0,
            cancelled: cancelled.clone(),
        })
    }

    fn empty_info() -> StreamInfo {
        StreamInfo {
            cookie: std::ptr::null_mut(),
            read_fn: None,
            seek_fn: None,
            size_fn: None,
            close_fn: None,
            cancel_fn: None,
        }
    }

    fn open_uri(pending: &Pending, uri: &str, info: &mut StreamInfo) -> c_int {
        let uri = CString::new(uri).unwrap();
        // SAFETY: `pending`, `uri` e `info` viven durante la llamada.
        unsafe {
            open(
                std::ptr::from_ref(pending).cast_mut().cast(),
                uri.as_ptr().cast_mut(),
                info,
            )
        }
    }

    #[test]
    fn only_the_latest_load_is_opened_and_only_once() {
        let pending = Pending::default();
        let cancelled = Arc::new(AtomicBool::new(false));
        let old = pending.put(source(&cancelled));
        let new = pending.put(source(&cancelled));
        assert_eq!(new, "vttvbox://2");
        let mut info = empty_info();
        assert_eq!(open_uri(&pending, &old, &mut info), ERROR_LOADING_FAILED);
        assert_eq!(
            open_uri(&pending, "vttvbox://x", &mut info),
            ERROR_LOADING_FAILED
        );
        assert_eq!(open_uri(&pending, &new, &mut info), 0);
        let mut again = empty_info();
        assert_eq!(open_uri(&pending, &new, &mut again), ERROR_LOADING_FAILED);
        // SAFETY: cookie de un `open` correcto, cerrada una sola vez.
        unsafe { (info.close_fn.unwrap())(info.cookie) };
    }

    #[test]
    fn mpv_reads_seeks_sizes_and_cancels_through_the_callbacks() {
        let pending = Pending::default();
        let cancelled = Arc::new(AtomicBool::new(false));
        let uri = pending.put(source(&cancelled));
        let mut info = empty_info();
        assert_eq!(open_uri(&pending, &uri, &mut info), 0);
        let mut buf = [0u8; 4];
        // SAFETY: cookie abierta y búfer de 4 bytes; se cierra una sola vez al final.
        unsafe {
            assert_eq!((info.size_fn.unwrap())(info.cookie), 10);
            assert_eq!(
                (info.read_fn.unwrap())(info.cookie, buf.as_mut_ptr().cast(), 4),
                4
            );
            assert_eq!(&buf, b"hola");
            assert_eq!((info.seek_fn.unwrap())(info.cookie, 5), 5);
            assert_eq!((info.seek_fn.unwrap())(info.cookie, -1), ERROR_GENERIC);
            assert_eq!(
                (info.read_fn.unwrap())(info.cookie, buf.as_mut_ptr().cast(), 4),
                4
            );
            assert_eq!(&buf, b"mund");
            (info.cancel_fn.unwrap())(info.cookie);
            assert!(cancelled.load(Ordering::SeqCst));
            (info.close_fn.unwrap())(info.cookie);
        }
    }

    /// Fuente que mira el búfer antes de escribir; o que no entrega nada hasta que la cancelan.
    struct Probe {
        seen: Arc<Mutex<Vec<u8>>>,
        wait: Option<(Sender<()>, Receiver<()>)>,
        cancel: Sender<()>,
    }

    impl MediaSource for Probe {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.seen.lock().unwrap().extend_from_slice(buf);
            if let Some((reading, cancelled)) = &self.wait {
                reading.send(()).unwrap();
                cancelled.recv().unwrap();
                return Err(std::io::ErrorKind::Interrupted.into());
            }
            Ok(0)
        }
        fn seek(&mut self, offset: u64) -> std::io::Result<u64> {
            Ok(offset)
        }
        fn size(&self) -> Option<u64> {
            None
        }
        fn canceller(&self) -> Box<dyn Fn() + Send + Sync> {
            let cancel = self.cancel.clone();
            Box::new(move || {
                let _ = cancel.send(());
            })
        }
    }

    #[test]
    fn the_source_never_sees_uninitialised_memory() {
        let pending = Pending::default();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let uri = pending.put(Box::new(Probe {
            seen: seen.clone(),
            wait: None,
            cancel: channel().0,
        }));
        let mut info = empty_info();
        assert_eq!(open_uri(&pending, &uri, &mut info), 0);
        // Basura reconocible en el búfer que presta mpv.
        let mut buf = [0xAAu8; 8];
        // SAFETY: cookie abierta y búfer de 8 bytes; se cierra una sola vez.
        unsafe {
            (info.read_fn.unwrap())(info.cookie, buf.as_mut_ptr().cast(), 8);
            (info.close_fn.unwrap())(info.cookie);
        }
        assert_eq!(*seen.lock().unwrap(), [0; 8]);
    }

    /// «Volver» mientras se esperan datos: mpv cancela desde otro hilo y nada queda colgado.
    #[test]
    fn a_read_waiting_for_data_is_cancelled_from_another_thread() {
        let pending = Pending::default();
        let (reading, started) = channel();
        let (cancel, cancelled) = channel();
        let uri = pending.put(Box::new(Probe {
            seen: Arc::default(),
            wait: Some((reading, cancelled)),
            cancel,
        }));
        let mut info = empty_info();
        assert_eq!(open_uri(&pending, &uri, &mut info), 0);
        let cookie = info.cookie as usize;
        let read = info.read_fn.unwrap();
        let (done, finished) = channel();
        let reader = std::thread::spawn(move || {
            let mut buf = [0u8; 8];
            // SAFETY: la cookie sigue abierta hasta que este hilo termina.
            let result = unsafe { read(cookie as *mut c_void, buf.as_mut_ptr().cast(), 8) };
            done.send(result).unwrap();
        });
        // Solo detectan un cuelgue; no miden tiempos.
        let hung = std::time::Duration::from_secs(30);
        started.recv_timeout(hung).unwrap();
        // SAFETY: mpv llama a `cancel` desde otro hilo mientras `read` espera.
        unsafe { (info.cancel_fn.unwrap())(info.cookie) };
        assert_eq!(finished.recv_timeout(hung), Ok(-1));
        reader.join().unwrap();
        // SAFETY: la lectura terminó; se cierra una sola vez.
        unsafe { (info.close_fn.unwrap())(info.cookie) };
    }

    #[test]
    fn a_cleared_source_is_not_opened() {
        let pending = Pending::default();
        let uri = pending.put(source(&Arc::new(AtomicBool::new(false))));
        pending.clear();
        let mut info = empty_info();
        assert_eq!(open_uri(&pending, &uri, &mut info), ERROR_LOADING_FAILED);
    }
}
