//! Cuánto usa la aplicación del equipo, para el monitor de recursos (HU-119, AD-161). Solo en
//! Windows: en los demás sistemas no hay lectura y el panel enseña lo que dice el reproductor.

/// Una lectura. Lo que el sistema no da es `None` y no se enseña (CA-119.6).
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Usage {
    /// Procesador de todo el equipo que usa la aplicación, de 0 a 100.
    pub cpu: Option<f64>,
    /// Lo mismo de la gráfica: la parte más ocupada, como hace el Administrador de tareas.
    pub gpu: Option<f64>,
    /// Memoria en uso, en bytes.
    pub memory: Option<u64>,
    /// Nombre del procesador.
    pub processor: Option<String>,
    /// Nombre de la gráfica que decodifica vídeo para la aplicación.
    pub video_adapter: Option<String>,
}

#[cfg(windows)]
pub(crate) use windows::Meter;

/// Donde no se sabe medir.
#[cfg(not(windows))]
pub(crate) struct Meter;

#[cfg(not(windows))]
impl Meter {
    /// Nada que preparar.
    pub(crate) fn new() -> Self {
        Self
    }

    /// Ningún dato.
    pub(crate) fn read(&mut self) -> Usage {
        Usage::default()
    }
}

/// Quita del nombre las marcas y la frecuencia: `Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz` es
/// `Intel Core i5-10300H`.
#[cfg_attr(not(windows), allow(dead_code))]
fn plain_name(name: &str) -> Option<String> {
    let name = name.replace("(R)", "").replace("(TM)", "");
    let name = name.split(" @").next().unwrap_or_default();
    let words: Vec<_> = (name.split_whitespace())
        .filter(|word| *word != "CPU")
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// Parte de la gráfica a la que se refiere un contador, por ejemplo
/// `pid_1_luid_0x00000000_0x0000C2A3_phys_0_eng_5_engtype_VideoDecode`: el identificador de la
/// tarjeta y si decodifica vídeo.
#[cfg_attr(not(windows), allow(dead_code))]
fn engine(name: &str) -> Option<((i32, u32), bool)> {
    let (_, rest) = name.split_once("luid_0x")?;
    let mut parts = rest.split('_');
    let high = u32::from_str_radix(parts.next()?, 16).ok()?;
    let low = u32::from_str_radix(parts.next()?.strip_prefix("0x")?, 16).ok()?;
    let (_, kind) = name.split_once("engtype_")?;
    let kind = kind.to_ascii_lowercase().replace(' ', "");
    // AMD tiene una sola parte para codificar y decodificar.
    let decodes = kind.starts_with("videodecode") || kind.starts_with("videocodec");
    Some(((high.cast_signed(), low), decodes))
}

#[cfg(windows)]
mod windows {
    use super::{Usage, engine, plain_name};
    use std::mem::{size_of, zeroed};
    use std::ptr::{null, null_mut};
    use std::time::Instant;
    use windows_sys::Wdk::Graphics::Direct3D::{
        D3DKMT_ADAPTERREGISTRYINFO, D3DKMT_CLOSEADAPTER, D3DKMT_OPENADAPTERFROMLUID,
        D3DKMT_QUERYADAPTERINFO, D3DKMTCloseAdapter, D3DKMTOpenAdapterFromLuid,
        D3DKMTQueryAdapterInfo, KMTQAITYPE_ADAPTERREGISTRYINFO,
    };
    use windows_sys::Win32::Foundation::{ERROR_SUCCESS, FILETIME, LUID};
    use windows_sys::Win32::System::Performance::{
        PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
        PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
        PdhOpenQueryW,
    };
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS,
    };
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RegGetValueW};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessTimes};
    use windows_sys::core::w;

    /// Mide entre una lectura y la siguiente.
    pub(crate) struct Meter {
        processor: Option<String>,
        /// Cuándo fue la última lectura y cuánto procesador se había usado, en segundos.
        last: Option<(Instant, f64)>,
        gpu: Option<Counters>,
        /// La última gráfica que decodificó y su nombre: en pausa sigue siendo esa.
        video: Option<((i32, u32), Option<String>)>,
    }

    impl Meter {
        /// Abre los contadores. La primera vez tarda unas décimas de segundo: fuera del hilo de la
        /// interfaz.
        pub(crate) fn new() -> Self {
            let mut meter = Self {
                processor: processor(),
                last: None,
                gpu: Counters::open(),
                video: None,
            };
            meter.read();
            meter
        }

        /// Lo usado desde la lectura anterior.
        pub(crate) fn read(&mut self) -> Usage {
            let now = Instant::now();
            let used = processor_time();
            let cpu = self.last.zip(used).and_then(|((at, before), used)| {
                let cores = std::thread::available_parallelism().map_or(1, usize::from);
                let wall = (now - at).as_secs_f64() * cores as f64;
                (wall > 0.).then(|| (100. * (used - before) / wall).clamp(0., 100.))
            });
            self.last = used.map(|used| (now, used));

            let (now, ever) = self.gpu.as_mut().and_then(Counters::read).unzip();
            let busiest = |engines: &Option<Vec<Engine>>, only_video: bool| {
                (engines.iter().flatten())
                    .filter(|(_, decodes, _)| *decodes || !only_video)
                    .max_by(|a, b| a.2.total_cmp(&b.2))
                    .copied()
            };
            let decoding = |engines| busiest(engines, true).filter(|(_, _, used)| *used > 0.);
            // Abierto en pausa nadie decodifica: vale la que más lo hizo hasta ahora.
            let video = decoding(&now).or_else(|| match self.video {
                None => decoding(&ever),
                Some(_) => None,
            });
            if let Some((luid, _, _)) = video
                && self.video.as_ref().is_none_or(|(known, _)| *known != luid)
            {
                self.video = Some((luid, adapter_name(luid)));
            }
            Usage {
                cpu,
                gpu: busiest(&now, false).map(|(_, _, share)| share.clamp(0., 100.)),
                memory: memory(),
                processor: self.processor.clone(),
                video_adapter: self.video.as_ref().and_then(|(_, name)| name.clone()),
            }
        }
    }

    /// La tarjeta, si decodifica vídeo y cuánto se usó una parte de la gráfica.
    type Engine = ((i32, u32), bool, f64);

    /// Los contadores de la gráfica de este proceso.
    struct Counters {
        query: PDH_HQUERY,
        /// Uso desde la lectura anterior, de 0 a 100.
        now: PDH_HCOUNTER,
        /// Tiempo de uso desde que se abrió la aplicación.
        ever: PDH_HCOUNTER,
    }

    // SAFETY: PDH admite usar una consulta desde cualquier hilo y `Counters` es su único dueño: con
    // `&mut` en `read`, nunca la usan dos a la vez.
    unsafe impl Send for Counters {}

    impl Drop for Counters {
        fn drop(&mut self) {
            // SAFETY: la consulta la abrió `open` y se cierra una sola vez.
            unsafe { PdhCloseQuery(self.query) };
        }
    }

    impl Counters {
        fn open() -> Option<Self> {
            let mut query = null_mut();
            // SAFETY: `query` es escribible; sin origen, los datos son los del equipo.
            if unsafe { PdhOpenQueryW(null(), 0, &mut query) } != ERROR_SUCCESS {
                return None;
            }
            let mut opened = Self {
                query,
                now: null_mut(),
                ever: null_mut(),
            };
            let add = |name: &str, counter: &mut PDH_HCOUNTER| {
                let path = format!("\\GPU Engine(pid_{}_*)\\{name}\0", std::process::id());
                let path: Vec<u16> = path.encode_utf16().collect();
                // SAFETY: la consulta está abierta, `path` termina en cero y `counter` es escribible.
                unsafe { PdhAddEnglishCounterW(query, path.as_ptr(), 0, counter) == ERROR_SUCCESS }
            };
            let added = add("Utilization Percentage", &mut opened.now)
                && add("Running Time", &mut opened.ever);
            added.then_some(opened)
        }

        /// Lo usado desde la lectura anterior y desde el principio. La primera vez no hay con qué
        /// comparar y lo primero va vacío.
        fn read(&mut self) -> Option<(Vec<Engine>, Vec<Engine>)> {
            // SAFETY: la consulta está abierta.
            if unsafe { PdhCollectQueryData(self.query) } != ERROR_SUCCESS {
                return None;
            }
            // SAFETY: los dos contadores los añadió `open` a esta consulta.
            unsafe { Some((values(self.now), values(self.ever))) }
        }
    }

    /// Lo último que recogió un contador, por cada parte de las gráficas; vacío si no hay.
    ///
    /// # Safety
    ///
    /// `counter` es de una consulta abierta.
    unsafe fn values(counter: PDH_HCOUNTER) -> Vec<Engine> {
        let (mut bytes, mut count) = (0, 0);
        // SAFETY: sin búfer, solo escribe cuántos bytes hacen falta.
        unsafe {
            PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                null_mut(),
            )
        };
        let size = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        // SAFETY: cero es un valor válido de esta estructura de C.
        let empty: PDH_FMT_COUNTERVALUE_ITEM_W = unsafe { zeroed() };
        // Con el tipo de la estructura, para que quede bien alineado; detrás van los nombres.
        let mut items = vec![empty; (bytes as usize).div_ceil(size)];
        // SAFETY: `items` tiene al menos `bytes` bytes escribibles.
        let status = unsafe {
            PdhGetFormattedCounterArrayW(
                counter,
                PDH_FMT_DOUBLE,
                &mut bytes,
                &mut count,
                items.as_mut_ptr(),
            )
        };
        if status != ERROR_SUCCESS || items.is_empty() {
            return Vec::new();
        }
        let read = items.iter().take(count as usize).filter_map(|item| {
            if item.FmtValue.CStatus > 1 {
                return None;
            }
            // SAFETY: con `CStatus` 0 o 1 (dato nuevo o válido) y `PDH_FMT_DOUBLE`, el valor es
            // `doubleValue`; el nombre apunta dentro de `items`, que sigue vivo, y acaba en
            // cero.
            let (share, name) = unsafe { (item.FmtValue.Anonymous.doubleValue, text(item.szName)) };
            let (luid, decodes) = engine(&name)?;
            Some((luid, decodes, share))
        });
        read.collect()
    }

    /// Copia un texto de Windows.
    ///
    /// # Safety
    ///
    /// `from` apunta a un texto legible que termina en cero.
    unsafe fn text(from: *const u16) -> String {
        // SAFETY: lo garantiza quien llama.
        let length = (0..)
            .take_while(|&at| unsafe { *from.add(at) } != 0)
            .count();
        // SAFETY: esos `length` valores se acaban de leer.
        String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(from, length) })
    }

    /// Procesador usado por la aplicación desde que se abrió, en segundos.
    fn processor_time() -> Option<f64> {
        // SAFETY: cero es un valor válido de `FILETIME`.
        let mut times: [FILETIME; 4] = unsafe { zeroed() };
        let [made, ended, kernel, user] = &mut times;
        // SAFETY: los cuatro son escribibles y el proceso es el propio.
        let read = unsafe { GetProcessTimes(GetCurrentProcess(), made, ended, kernel, user) };
        // En unidades de 100 ns.
        let secs = |time: &FILETIME| {
            (f64::from(time.dwHighDateTime) * 4_294_967_296. + f64::from(time.dwLowDateTime)) / 1e7
        };
        (read != 0).then(|| secs(&times[2]) + secs(&times[3]))
    }

    fn memory() -> Option<u64> {
        // SAFETY: cero es un valor válido de esta estructura de C.
        let mut counters: PROCESS_MEMORY_COUNTERS = unsafe { zeroed() };
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        // SAFETY: `counters` es escribible, mide `size` y el proceso es el propio.
        let read = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut counters, size) };
        (read != 0).then_some(counters.WorkingSetSize as u64)
    }

    fn processor() -> Option<String> {
        let mut name = [0u16; 128];
        let mut bytes = size_of_val(&name) as u32;
        // SAFETY: `name` tiene `bytes` bytes escribibles; Windows garantiza el cero final.
        let status = unsafe {
            RegGetValueW(
                HKEY_LOCAL_MACHINE,
                w!("HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0"),
                w!("ProcessorNameString"),
                RRF_RT_REG_SZ,
                null_mut(),
                name.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        (status == ERROR_SUCCESS).then(|| until_zero(&name))?
    }

    /// El texto hasta el primer cero, sin marcas.
    fn until_zero(name: &[u16]) -> Option<String> {
        let name = name.split(|&unit| unit == 0).next()?;
        plain_name(&String::from_utf16_lossy(name))
    }

    /// Nombre de la tarjeta con ese identificador.
    fn adapter_name((high, low): (i32, u32)) -> Option<String> {
        let mut opened = D3DKMT_OPENADAPTERFROMLUID {
            AdapterLuid: LUID {
                LowPart: low,
                HighPart: high,
            },
            hAdapter: 0,
        };
        // SAFETY: `opened` es escribible.
        if unsafe { D3DKMTOpenAdapterFromLuid(&mut opened) } != 0 {
            return None;
        }
        let mut info = D3DKMT_ADAPTERREGISTRYINFO::default();
        let mut query = D3DKMT_QUERYADAPTERINFO {
            hAdapter: opened.hAdapter,
            Type: KMTQAITYPE_ADAPTERREGISTRYINFO,
            pPrivateDriverData: (&raw mut info).cast(),
            PrivateDriverDataSize: size_of::<D3DKMT_ADAPTERREGISTRYINFO>() as u32,
        };
        let close = D3DKMT_CLOSEADAPTER {
            hAdapter: opened.hAdapter,
        };
        // SAFETY: la tarjeta está abierta, `query` apunta a `info`, que mide lo que dice, y se
        // cierra una sola vez.
        let status = unsafe {
            let status = D3DKMTQueryAdapterInfo(&mut query);
            D3DKMTCloseAdapter(&close);
            status
        };
        (status == 0).then(|| until_zero(&info.AdapterString))?
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn windows_gives_the_processor_and_the_memory_of_this_process() {
            let mut meter = Meter::new();
            std::thread::sleep(std::time::Duration::from_millis(20));
            let usage = meter.read();
            assert!(usage.cpu.is_some_and(|cpu| (0. ..=100.).contains(&cpu)));
            assert!(usage.memory.is_some_and(|bytes| bytes > 1_000_000));
            assert!(usage.processor.is_some());
            // Una prueba no decodifica vídeo.
            assert_eq!(usage.video_adapter, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_lose_marks_and_frequency() {
        for (raw, plain) in [
            (
                "Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz",
                Some("Intel Core i5-10300H"),
            ),
            ("Intel(R) UHD Graphics", Some("Intel UHD Graphics")),
            (
                "NVIDIA GeForce GTX 1650 Ti",
                Some("NVIDIA GeForce GTX 1650 Ti"),
            ),
            ("  ", None),
        ] {
            assert_eq!(plain_name(raw).as_deref(), plain);
        }
    }

    #[test]
    fn the_counter_says_which_card_and_whether_it_decodes() {
        let name = |kind| format!("pid_1_luid_0x00000000_0x0000C2A3_phys_0_eng_5_engtype_{kind}");
        for (kind, decodes) in [
            ("VideoDecode", true),
            ("Video Codec 0", true),
            ("VideoProcessing", false),
            ("3D", false),
        ] {
            assert_eq!(engine(&name(kind)), Some(((0, 0xC2A3), decodes)));
        }
        assert_eq!(engine("pid_1"), None);
    }
}
