//! Capa FFI de libmpv: carga la biblioteca en ejecución y envuelve las llamadas que usa
//! el reproductor. Junto con `source`, es el único lugar con `unsafe` de este crate
//! (AGENTS.md §3).
//!
//! `Core` no es `Send` (guarda punteros crudos) a propósito: todas las llamadas de
//! cliente y de render salen del hilo que lo creó.

use crate::source::OpenFn;
use libloading::Library;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::path::Path;
use std::sync::Arc;

/// `MPV_ERROR_OPTION_NOT_FOUND` de `client.h`.
const OPTION_NOT_FOUND: c_int = -5;

type Handle = *mut c_void;
type Callback = Option<unsafe extern "C" fn(*mut c_void)>;

/// `mpv_render_param`: pares tipo/dato terminados en un tipo 0.
#[repr(C)]
struct Param {
    kind: c_int,
    data: *mut c_void,
}

const PARAM_API_TYPE: c_int = 1;
const PARAM_SW_SIZE: c_int = 17;
const PARAM_SW_FORMAT: c_int = 18;
const PARAM_SW_STRIDE: c_int = 19;
const PARAM_SW_POINTER: c_int = 20;
const UPDATE_FRAME: u64 = 1;

/// Prefijo de `mpv_event` que se lee.
#[repr(C)]
struct RawEvent {
    id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

/// Prefijo de `mpv_event_end_file` que se lee.
#[repr(C)]
struct RawEndFile {
    reason: c_int,
    error: c_int,
}

/// `mpv_event_hook`.
#[repr(C)]
struct RawHook {
    name: *const c_char,
    id: u64,
}

const EVENT_SHUTDOWN: c_int = 1;
const EVENT_END_FILE: c_int = 7;
const EVENT_FILE_LOADED: c_int = 8;
const EVENT_PLAYBACK_RESTART: c_int = 21;
const EVENT_HOOK: c_int = 25;
const END_FILE_EOF: c_int = 0;
const END_FILE_ERROR: c_int = 4;

/// Funciones de libmpv. Los punteros son válidos mientras viva `_lib`, que es el último
/// campo y por eso se descarta al final.
pub struct Api {
    create: unsafe extern "C" fn() -> Handle,
    set_option_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    initialize: unsafe extern "C" fn(Handle) -> c_int,
    command: unsafe extern "C" fn(Handle, *const *const c_char) -> c_int,
    set_property_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    get_property_string: unsafe extern "C" fn(Handle, *const c_char) -> *mut c_char,
    free: unsafe extern "C" fn(*mut c_void),
    error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    wait_event: unsafe extern "C" fn(Handle, f64) -> *mut RawEvent,
    set_wakeup_callback: unsafe extern "C" fn(Handle, Callback, *mut c_void),
    terminate_destroy: unsafe extern "C" fn(Handle),
    render_create: unsafe extern "C" fn(*mut Handle, Handle, *mut Param) -> c_int,
    render: unsafe extern "C" fn(Handle, *mut Param) -> c_int,
    render_update: unsafe extern "C" fn(Handle) -> u64,
    render_set_update_callback: unsafe extern "C" fn(Handle, Callback, *mut c_void),
    render_free: unsafe extern "C" fn(Handle),
    stream_cb_add_ro: unsafe extern "C" fn(Handle, *const c_char, *mut c_void, OpenFn) -> c_int,
    hook_add: unsafe extern "C" fn(Handle, u64, *const c_char, c_int) -> c_int,
    hook_continue: unsafe extern "C" fn(Handle, u64) -> c_int,
    _lib: Library,
}

impl Api {
    /// Carga libmpv de `path`. Es una ruta, no un nombre, para que Windows no la busque en
    /// el directorio actual ni en `PATH`.
    pub fn load(path: &Path) -> Result<Arc<Self>, String> {
        // SAFETY: cargar una biblioteca ejecuta su código de inicialización; es la que el
        // usuario o el instalador puso en `path` (AD-24). No se hace nada más con ella aquí.
        let lib = unsafe { Library::new(path) }
            .map_err(|e| format!("no se pudo cargar {}: {e}", path.display()))?;
        macro_rules! symbol {
            ($name:literal) => {
                // SAFETY: el tipo de cada campo de `Api` es la firma C de ese símbolo en
                // `mpv/client.h` y `mpv/render.h`; el puntero copiado no sobrevive a
                // `_lib`, que se guarda en la misma estructura.
                *unsafe { lib.get(concat!($name, "\0").as_bytes()) }
                    .map_err(|e| format!("a libmpv le falta {}: {e}", $name))?
            };
        }
        Ok(Arc::new(Self {
            create: symbol!("mpv_create"),
            set_option_string: symbol!("mpv_set_option_string"),
            initialize: symbol!("mpv_initialize"),
            command: symbol!("mpv_command"),
            set_property_string: symbol!("mpv_set_property_string"),
            get_property_string: symbol!("mpv_get_property_string"),
            free: symbol!("mpv_free"),
            error_string: symbol!("mpv_error_string"),
            wait_event: symbol!("mpv_wait_event"),
            set_wakeup_callback: symbol!("mpv_set_wakeup_callback"),
            terminate_destroy: symbol!("mpv_terminate_destroy"),
            render_create: symbol!("mpv_render_context_create"),
            render: symbol!("mpv_render_context_render"),
            render_update: symbol!("mpv_render_context_update"),
            render_set_update_callback: symbol!("mpv_render_context_set_update_callback"),
            render_free: symbol!("mpv_render_context_free"),
            stream_cb_add_ro: symbol!("mpv_stream_cb_add_ro"),
            hook_add: symbol!("mpv_hook_add"),
            hook_continue: symbol!("mpv_hook_continue"),
            _lib: lib,
        }))
    }

    fn error(&self, code: c_int) -> String {
        // SAFETY: `mpv_error_string` devuelve siempre una cadena C estática.
        let text = unsafe { (self.error_string)(code) };
        if text.is_null() {
            return format!("error {code}");
        }
        // SAFETY: no es nula (arriba) y termina en NUL.
        unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned()
    }
}

/// Lo que le interesa al reproductor de un evento de libmpv.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// No hay ninguno pendiente u ocurrió uno que no interesa.
    None,
    /// mpv se está cerrando.
    Shutdown,
    /// El medio está abierto y mpv espera a `resume_load` para elegir pistas.
    Opened(u64),
    /// El medio se abrió y ya se conocen sus pistas.
    FileLoaded,
    /// Empieza a verse, al abrirlo o tras un salto.
    Shown,
    /// El medio llegó al final.
    Ended,
    /// El medio no se pudo reproducir. Lleva el motivo.
    Failed(String),
    /// Cualquier otro: se ignora, pero se sigue vaciando la cola.
    Other,
}

/// Instancia de mpv, con su contexto de render por software si no pone ella la imagen.
pub struct Core {
    api: Arc<Api>,
    handle: Handle,
    render: Handle,
}

impl Core {
    /// Crea e inicializa mpv. `wakeup` y `render_update` se llaman desde hilos de mpv con
    /// `data` y solo deben avisar al hilo propietario, sin llamar a mpv. Sin `render_update`, mpv
    /// pone la imagen por su cuenta y no hay dibujo por software.
    pub fn new(
        api: Arc<Api>,
        options: &[(&str, &str)],
        wakeup: unsafe extern "C" fn(*mut c_void),
        render_update: Option<unsafe extern "C" fn(*mut c_void)>,
        data: *mut c_void,
    ) -> Result<Self, String> {
        // SAFETY: sin argumentos; devuelve un manejador nuevo o nulo.
        let handle = unsafe { (api.create)() };
        if handle.is_null() {
            return Err("mpv_create falló".into());
        }
        // Desde aquí `core` lo libera si algo falla.
        let mut core = Self {
            api,
            handle,
            render: std::ptr::null_mut(),
        };
        for (name, value) in options {
            core.set_option(name, value)?;
        }
        // SAFETY: `handle` es válido y todavía no se inicializó.
        let code = unsafe { (core.api.initialize)(core.handle) };
        if code < 0 {
            return Err(format!("mpv_initialize: {}", core.api.error(code)));
        }
        // SAFETY: manejador válido; `data` vive hasta que se suelte `Core`, que desregistra.
        unsafe { (core.api.set_wakeup_callback)(core.handle, Some(wakeup), data) };
        let Some(render_update) = render_update else {
            return Ok(core);
        };
        let api_type = c"sw";
        let mut params = [
            Param {
                kind: PARAM_API_TYPE,
                data: api_type.as_ptr().cast_mut().cast(),
            },
            Param {
                kind: 0,
                data: std::ptr::null_mut(),
            },
        ];
        // SAFETY: `params` termina en un tipo 0 y `api_type` vive durante la llamada;
        // `core.render` es donde se escribe el contexto nuevo.
        let code =
            unsafe { (core.api.render_create)(&mut core.render, core.handle, params.as_mut_ptr()) };
        if code < 0 {
            core.render = std::ptr::null_mut();
            return Err(format!("render por software: {}", core.api.error(code)));
        }
        // SAFETY: el contexto es válido; `data` vive más que él porque
        // quien llama lo mantiene hasta soltar `Core` (que desregistra al destruirse).
        unsafe {
            (core.api.render_set_update_callback)(core.render, Some(render_update), data);
        }
        Ok(core)
    }

    fn set_option(&self, name: &str, value: &str) -> Result<(), String> {
        let (n, v) = (cstring(name)?, cstring(value)?);
        // SAFETY: manejador válido y dos cadenas C que viven durante la llamada.
        let code = unsafe { (self.api.set_option_string)(self.handle, n.as_ptr(), v.as_ptr()) };
        // Una libmpv compilada sin Lua no tiene `ytdl` ni `osc`: ya están apagados.
        if code == OPTION_NOT_FOUND && matches!(name, "ytdl" | "osc") {
            return Ok(());
        }
        if code < 0 {
            return Err(format!("opción {name}: {}", self.api.error(code)));
        }
        Ok(())
    }

    /// Registra el protocolo `name://`, que mpv abre llamando a `open` con `user_data`.
    /// `user_data` debe seguir vivo mientras exista este `Core`.
    pub fn add_protocol(
        &self,
        name: &str,
        user_data: *mut c_void,
        open: OpenFn,
    ) -> Result<(), String> {
        let name = cstring(name)?;
        // SAFETY: manejador válido; mpv copia el nombre. `open` cumple la firma de
        // `mpv_stream_cb_open_ro_fn` y quien llama mantiene vivo `user_data`.
        let code =
            unsafe { (self.api.stream_cb_add_ro)(self.handle, name.as_ptr(), user_data, open) };
        if code < 0 {
            return Err(self.api.error(code));
        }
        Ok(())
    }

    /// Pide `Event::Opened` en cada carga. Cada uno exige su `resume_load`.
    pub fn pause_before_tracks(&self) -> Result<(), String> {
        // SAFETY: manejador válido y nombre C estático, que mpv copia.
        let code = unsafe { (self.api.hook_add)(self.handle, 0, c"on_preloaded".as_ptr(), 0) };
        if code < 0 {
            return Err(self.api.error(code));
        }
        Ok(())
    }

    /// Deja seguir una carga que mpv detuvo a la espera de respuesta.
    pub fn resume_load(&self, id: u64) {
        // SAFETY: manejador válido; mpv rechaza un `id` que no espera respuesta.
        let code = unsafe { (self.api.hook_continue)(self.handle, id) };
        if code < 0 {
            tracing::warn!(why = self.api.error(code), "mpv no pudo seguir la carga");
        }
    }

    /// Ejecuta una orden de mpv. Devuelve el motivo si la rechaza.
    pub fn command(&self, args: &[&str]) -> Result<(), String> {
        let owned = args
            .iter()
            .map(|a| cstring(a))
            .collect::<Result<Vec<_>, _>>()?;
        let mut argv: Vec<*const c_char> = owned.iter().map(|a| a.as_ptr()).collect();
        argv.push(std::ptr::null());
        // SAFETY: `argv` termina en nulo y sus cadenas (`owned`) viven durante la llamada.
        let code = unsafe { (self.api.command)(self.handle, argv.as_ptr()) };
        if code < 0 {
            return Err(self.api.error(code));
        }
        Ok(())
    }

    /// Cambia una propiedad de mpv. Devuelve el motivo si la rechaza.
    pub fn set_property(&self, name: &str, value: &str) -> Result<(), String> {
        let (n, v) = (cstring(name)?, cstring(value)?);
        // SAFETY: manejador válido y dos cadenas C que viven durante la llamada.
        let code = unsafe { (self.api.set_property_string)(self.handle, n.as_ptr(), v.as_ptr()) };
        if code < 0 {
            return Err(self.api.error(code));
        }
        Ok(())
    }

    /// Valor de una propiedad, o `None` si no existe o no está disponible aún.
    pub fn property(&self, name: &str) -> Option<String> {
        let name = cstring(name).ok()?;
        // SAFETY: manejador válido y cadena C que vive durante la llamada.
        let raw = unsafe { (self.api.get_property_string)(self.handle, name.as_ptr()) };
        if raw.is_null() {
            return None;
        }
        // SAFETY: no es nula y mpv la entrega terminada en NUL.
        let text = unsafe { CStr::from_ptr(raw) }
            .to_string_lossy()
            .into_owned();
        // SAFETY: `raw` lo asignó mpv y se libera una sola vez, con su propia función.
        unsafe { (self.api.free)(raw.cast()) };
        Some(text)
    }

    /// Siguiente evento sin esperar.
    pub fn next_event(&self) -> Event {
        // SAFETY: manejador válido; el evento devuelto es válido hasta la siguiente
        // llamada a `mpv_wait_event`, y se copia lo necesario antes.
        let event = unsafe { (self.api.wait_event)(self.handle, 0.0) };
        // SAFETY: mpv nunca devuelve nulo aquí; se comprueba igualmente.
        let Some(event) = (unsafe { event.as_ref() }) else {
            return Event::None;
        };
        match event.id {
            0 => Event::None,
            EVENT_SHUTDOWN => Event::Shutdown,
            EVENT_FILE_LOADED => Event::FileLoaded,
            EVENT_PLAYBACK_RESTART => Event::Shown,
            EVENT_HOOK if !event.data.is_null() => {
                // SAFETY: en `HOOK`, `data` apunta a un `mpv_event_hook`.
                Event::Opened(unsafe { &*event.data.cast::<RawHook>() }.id)
            }
            EVENT_END_FILE if !event.data.is_null() => {
                // SAFETY: en `END_FILE`, `data` apunta a un `mpv_event_end_file`.
                let end = unsafe { &*event.data.cast::<RawEndFile>() };
                match end.reason {
                    END_FILE_EOF => Event::Ended,
                    END_FILE_ERROR => Event::Failed(self.api.error(end.error)),
                    // Parada pedida o reemplazo por otro archivo: lo decide quien la pidió.
                    _ => Event::Other,
                }
            }
            _ => Event::Other,
        }
    }

    /// `true` si hay un fotograma nuevo que dibujar (tras el aviso de actualización).
    pub fn frame_ready(&self) -> bool {
        if self.render.is_null() {
            return false;
        }
        // SAFETY: contexto de render válido, usado solo desde este hilo.
        let flags = unsafe { (self.api.render_update)(self.render) };
        flags & UPDATE_FRAME != 0
    }

    /// Dibuja el fotograma actual en `buf` (`width * height * 4` bytes) y lo deja como BGRA
    /// opaco.
    pub fn render_bgra(&self, width: u32, height: u32, buf: &mut [u8]) -> Result<(), String> {
        let (w, h) = (width as usize, height as usize);
        if buf.len() != w * h * 4 {
            return Err("el búfer no tiene el tamaño del fotograma".into());
        }
        let mut size: [c_int; 2] = [
            c_int::try_from(width).map_err(|e| e.to_string())?,
            c_int::try_from(height).map_err(|e| e.to_string())?,
        ];
        let mut stride = w * 4;
        let format = c"bgr0";
        let mut params = [
            Param {
                kind: PARAM_SW_SIZE,
                data: size.as_mut_ptr().cast(),
            },
            Param {
                kind: PARAM_SW_FORMAT,
                data: format.as_ptr().cast_mut().cast(),
            },
            Param {
                kind: PARAM_SW_STRIDE,
                data: (&raw mut stride).cast(),
            },
            Param {
                kind: PARAM_SW_POINTER,
                data: buf.as_mut_ptr().cast(),
            },
            Param {
                kind: 0,
                data: std::ptr::null_mut(),
            },
        ];
        // SAFETY: `params` termina en un tipo 0; `size`, `stride` y `format` viven durante
        // la llamada, y `buf` tiene exactamente `stride * height` bytes (comprobado arriba),
        // que es lo máximo que mpv escribe con ese tamaño y ese paso.
        let code = unsafe { (self.api.render)(self.render, params.as_mut_ptr()) };
        if code < 0 {
            return Err(self.api.error(code));
        }
        // `bgr0` deja el cuarto byte sin definir; GPUI espera BGRA.
        for pixel in buf.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        Ok(())
    }
}

impl Drop for Core {
    fn drop(&mut self) {
        // SAFETY: el contexto de render se libera antes que el manejador, como exige mpv, y
        // ninguno se usa después. `terminate_destroy` detiene los avisos de `wakeup`.
        unsafe {
            if !self.render.is_null() {
                (self.api.render_free)(self.render);
            }
            (self.api.terminate_destroy)(self.handle);
        }
    }
}

fn cstring(text: &str) -> Result<CString, String> {
    CString::new(text).map_err(|_| "el texto contiene un carácter nulo".into())
}
