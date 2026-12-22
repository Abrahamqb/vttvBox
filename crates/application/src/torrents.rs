//! Motor de torrents integrado (HU-07, HU-08, AD-34): puerto y caso de uso.

use crate::{ManageSettings, MediaSource, SettingsError};
use domain::{Language, TorrentFile, is_commentary};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// Tamaños de disco que se ofrecen para ver torrents, en GB (HU-43).
pub const CACHE_CHOICES_GB: [u32; 4] = [2, 4, 8, 16];
const DEFAULT_CACHE_GB: u32 = 4;

/// Aviso que se muestra antes de activar el motor (CA-07.1).
pub const TORRENT_WARNING: &str = "Mientras esté activo, vttvBox se conecta a redes de torrents y comparte con otros equipos las partes que descarga. También se conecta a algunas fuentes que no reproduces, solo para comprobar su idioma. Lo usas bajo tu responsabilidad.";

/// Error del motor, sin detalles de la biblioteca concreta.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TorrentError {
    #[error("el motor de torrents está apagado")]
    Off,
    #[error("no se pudo iniciar el motor de torrents: {0}")]
    Start(String),
    #[error("no se pudo abrir el torrent: {0}")]
    Open(String),
    #[error("no se encontró el torrent a tiempo")]
    NotFound,
    #[error("el torrent no tiene video")]
    NoVideo,
    #[error("no hay espacio para la ventana de caché")]
    NoSpace,
}

/// Pista tal como la declara el archivo (HU-59).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackInfo {
    /// Código de idioma sin traducir (por ejemplo `spa` o `es-419`).
    pub lang: Option<String>,
    pub title: Option<String>,
    /// El archivo la marca como forzada, para personas sordas o de comentarios.
    pub forced: bool,
    pub hearing_impaired: bool,
    pub commentary: bool,
}

/// Las pistas de audio y de subtítulos de un video (HU-62).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tracks {
    pub audio: Vec<TrackInfo>,
    pub subtitles: Vec<TrackInfo>,
}

/// Largo máximo de un código de idioma que se guarda (BCP 47).
const MAX_CODE: usize = 35;

/// Puerto de lo ya comprobado (HU-59): códigos de idioma por torrent y archivo, sin títulos ni
/// direcciones.
pub trait LanguageMemory: Send + Sync {
    /// En el orden de `files`; `None` si ese archivo no se ha comprobado.
    fn codes(&self, files: &[TorrentFile]) -> Result<Vec<Option<Vec<String>>>, SettingsError>;
    /// `codes` ya vienen validados: letras, cifras, `-` y `_`.
    fn remember(&self, file: &TorrentFile, codes: &[String]) -> Result<(), SettingsError>;
}

/// Lo que se guarda de unas pistas: el código tal como lo declara cada una, sin repetir y sin
/// comentarios, para no tener que volver a comprobar cuando se ofrezcan más idiomas. El título
/// solo cuenta si precisa la variante, y entonces va el código de esa variante.
pub fn track_codes(tracks: &[TrackInfo]) -> Vec<String> {
    let mut codes: Vec<String> = Vec::new();
    for track in tracks {
        let title = track.title.as_deref();
        if track.commentary || title.is_some_and(is_commentary) {
            continue;
        }
        let lang = track.lang.as_deref().map(str::trim);
        let found = Language::of_track(lang, title);
        let code = match found {
            Some(variant) if found != Language::of_track(lang, None) => Some(variant.code()),
            _ => lang,
        };
        if let Some(code) = code.filter(|code| is_code(code))
            && !codes.iter().any(|other| other == code)
        {
            codes.push(code.to_owned());
        }
    }
    codes
}

/// Los archivos los escribe cualquiera: nada que no parezca un código se guarda.
fn is_code(code: &str) -> bool {
    !code.is_empty()
        && code.len() <= MAX_CODE
        && code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Los idiomas de unos códigos, sin repetir: lo que no se conoce es «otro», y «und» y
/// parecidos no dicen ninguno.
pub fn code_languages(codes: &[String]) -> Vec<Language> {
    let mut found = Vec::new();
    for code in codes {
        if let Some(language) = Language::of_track(Some(code), None)
            && !found.contains(&language)
        {
            found.push(language);
        }
    }
    found
}

/// Puerto del motor de torrents. Apagado al crearse (CA-07.5).
pub trait TorrentEngine: Send + Sync {
    fn is_on(&self) -> bool;
    /// Lo enciende; no hace nada si ya lo está. Puede tardar unos segundos.
    fn turn_on(&self) -> Result<(), TorrentError>;
    /// Lo apaga: cierra todas las conexiones y borra los datos descargados (CA-07.3).
    fn turn_off(&self);
    /// Disco que puede ocupar cada torrent que se abra después.
    fn set_cache_limit(&self, _bytes: u64) {}
    /// Abre un archivo del torrent para leerlo mientras se descarga. Bloquea hasta conocer
    /// el contenido del torrent.
    fn open(&self, file: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError>;
    /// Las pistas de audio y subtítulos de un archivo del torrent, leyendo solo su cabecera y
    /// sin dejarlo abierto (HU-59). Bloquea como mucho 15 s y antes si `cancelled` pasa a `true`.
    fn tracks(&self, _file: &TorrentFile, _cancelled: &AtomicBool) -> Result<Tracks, TorrentError> {
        Err(TorrentError::Open("no se pueden leer las pistas".into()))
    }
}

/// Caso de uso de HU-07 y HU-08: encender, apagar y abrir torrents.
#[derive(Clone)]
pub struct Torrents {
    engine: Arc<dyn TorrentEngine>,
    /// Espacio elegido, en GB; lo comparten las copias.
    space: Arc<AtomicU32>,
    settings: Option<ManageSettings>,
    memory: Option<Arc<dyn LanguageMemory>>,
}

impl Torrents {
    pub fn new(engine: Arc<dyn TorrentEngine>) -> Self {
        Self {
            engine,
            space: Arc::new(AtomicU32::new(DEFAULT_CACHE_GB)),
            settings: None,
            memory: None,
        }
    }

    /// Recuerda los idiomas comprobados (CA-59.6).
    pub fn with_memory(mut self, memory: Arc<dyn LanguageMemory>) -> Self {
        self.memory = Some(memory);
        self
    }

    /// Lo recordado de `files`, en su orden.
    pub fn known_languages(
        &self,
        files: &[TorrentFile],
    ) -> Result<Vec<Option<Vec<Language>>>, SettingsError> {
        match &self.memory {
            Some(memory) => Ok(memory
                .codes(files)?
                .into_iter()
                .map(|codes| codes.map(|codes| code_languages(&codes)))
                .collect()),
            None => Ok(vec![None; files.len()]),
        }
    }

    /// Recuerda lo que dicen las pistas de `file`, también que no dicen nada.
    pub fn remember_languages(
        &self,
        file: &TorrentFile,
        tracks: &[TrackInfo],
    ) -> Result<(), SettingsError> {
        self.memory
            .as_ref()
            .map_or(Ok(()), |memory| memory.remember(file, &track_codes(tracks)))
    }

    /// Si se comprueba sola al abrir las fuentes (CA-59.8). Sin poder leerlo, no.
    pub fn auto_check(&self) -> bool {
        self.settings
            .as_ref()
            .is_some_and(|settings| settings.check_languages().unwrap_or(false))
    }

    pub fn set_auto_check(&self, on: bool) -> Result<(), SettingsError> {
        self.settings
            .as_ref()
            .map_or(Ok(()), |settings| settings.set_check_languages(on))
    }

    /// Los idiomas de `file` leyendo su cabecera, que quedan recordados. Un fallo no se guarda.
    /// Bloquea como `TorrentEngine::tracks`.
    pub fn check_languages(
        &self,
        file: &TorrentFile,
        cancelled: &AtomicBool,
    ) -> Result<Vec<Language>, TorrentError> {
        let tracks = self.tracks(file, cancelled)?.audio;
        // Si no se puede guardar, el resultado sigue valiendo ahora.
        let _ = self.remember_languages(file, &tracks);
        Ok(code_languages(&track_codes(&tracks)))
    }

    /// Guarda el espacio elegido en las preferencias del dispositivo y aplica el guardado.
    pub fn remembering(mut self, settings: ManageSettings) -> Self {
        if let Ok(Some(gb)) = settings.cache_gb()
            && CACHE_CHOICES_GB.contains(&gb)
        {
            self.apply_space(gb);
        }
        self.settings = Some(settings);
        self
    }

    pub fn cache_gb(&self) -> u32 {
        self.space.load(Ordering::Relaxed)
    }

    /// Vale para lo que se abra después, aunque no se pueda guardar.
    pub fn set_cache_gb(&self, gb: u32) -> Result<(), SettingsError> {
        self.apply_space(gb);
        self.settings
            .as_ref()
            .map_or(Ok(()), |settings| settings.set_cache_gb(gb))
    }

    fn apply_space(&self, gb: u32) {
        self.space.store(gb, Ordering::Relaxed);
        self.engine.set_cache_limit(u64::from(gb) << 30);
    }

    pub fn is_on(&self) -> bool {
        self.engine.is_on()
    }

    /// Se llama solo después de que el usuario aceptó `TORRENT_WARNING`.
    pub fn turn_on(&self) -> Result<(), TorrentError> {
        self.engine.turn_on()
    }

    pub fn turn_off(&self) {
        self.engine.turn_off();
    }

    /// Abre `file` si el motor está encendido. Nunca lo enciende por su cuenta: eso exige
    /// el consentimiento del usuario (CA-08.3).
    pub fn open(&self, file: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError> {
        if !self.engine.is_on() {
            return Err(TorrentError::Off);
        }
        self.engine.open(file)
    }

    /// Como `open`: con el motor apagado no lo enciende (CA-59.1).
    pub fn tracks(
        &self,
        file: &TorrentFile,
        cancelled: &AtomicBool,
    ) -> Result<Tracks, TorrentError> {
        if !self.engine.is_on() {
            return Err(TorrentError::Off);
        }
        self.engine.tracks(file, cancelled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct FakeEngine {
        on: Mutex<bool>,
        opened: Mutex<Vec<String>>,
    }

    struct Empty;

    impl MediaSource for Empty {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Ok(0)
        }
        fn seek(&mut self, offset: u64) -> std::io::Result<u64> {
            Ok(offset)
        }
        fn size(&self) -> Option<u64> {
            Some(0)
        }
        fn canceller(&self) -> Box<dyn Fn() + Send + Sync> {
            Box::new(|| {})
        }
    }

    impl TorrentEngine for FakeEngine {
        fn is_on(&self) -> bool {
            *self.on.lock().unwrap()
        }
        fn turn_on(&self) -> Result<(), TorrentError> {
            *self.on.lock().unwrap() = true;
            Ok(())
        }
        fn turn_off(&self) {
            *self.on.lock().unwrap() = false;
        }
        fn open(&self, file: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError> {
            self.opened.lock().unwrap().push(file.info_hash.clone());
            Ok(Box::new(Empty))
        }
    }

    fn file() -> TorrentFile {
        TorrentFile {
            info_hash: "a".repeat(40),
            file_index: Some(0),
            trackers: vec![],
        }
    }

    #[test]
    fn a_torrent_is_not_opened_while_the_engine_is_off() {
        let engine = Arc::new(FakeEngine::default());
        let torrents = Torrents::new(engine.clone());
        assert!(!torrents.is_on());
        assert_eq!(torrents.open(&file()).err(), Some(TorrentError::Off));
        assert!(engine.opened.lock().unwrap().is_empty());
    }

    #[test]
    fn the_declared_codes_are_kept_without_commentary_repeats_or_garbage() {
        let track = |lang: Option<&str>, title: &str| TrackInfo {
            lang: lang.map(Into::into),
            title: Some(title.into()),
            ..TrackInfo::default()
        };
        let codes = track_codes(&[
            track(Some("spa"), "Latino"),
            track(Some("es-419"), "5.1"),
            track(Some(" jpn "), ""),
            track(Some("fre"), ""),
            track(Some("spa"), "Castellano"),
            track(None, "Audio LATAM"),
            track(Some("eng"), "Director's commentary"),
            track(Some("und"), ""),
            track(Some("eng"), "Original"),
            track(Some("eng"), "Latino"),
            track(Some("a,b"), ""),
            track(Some(&"a".repeat(36)), ""),
            track(None, "Surround"),
            TrackInfo {
                lang: Some("kor".into()),
                commentary: true,
                ..TrackInfo::default()
            },
        ]);
        assert_eq!(codes, ["es-419", "jpn", "fre", "es-ES", "und", "eng"]);
        assert_eq!(
            code_languages(&codes),
            [
                Language::SpanishLatam,
                Language::Japanese,
                Language::of_track(Some("fre"), None).unwrap(),
                Language::SpanishSpain,
                Language::English
            ]
        );
    }

    #[test]
    fn tracks_are_not_read_while_the_engine_is_off() {
        let torrents = Torrents::new(Arc::new(FakeEngine::default()));
        let cancelled = AtomicBool::new(false);
        assert_eq!(torrents.tracks(&file(), &cancelled), Err(TorrentError::Off));
        torrents.turn_on().unwrap();
        // Un motor que no sabe leerlas lo dice.
        assert!(matches!(
            torrents.tracks(&file(), &cancelled),
            Err(TorrentError::Open(_))
        ));
    }

    #[test]
    fn turning_on_lets_torrents_open_and_turning_off_stops_them() {
        let engine = Arc::new(FakeEngine::default());
        let torrents = Torrents::new(engine.clone());
        torrents.turn_on().unwrap();
        assert!(torrents.open(&file()).is_ok());
        torrents.turn_off();
        assert_eq!(torrents.open(&file()).err(), Some(TorrentError::Off));
        assert_eq!(engine.opened.lock().unwrap().len(), 1);
    }
}
