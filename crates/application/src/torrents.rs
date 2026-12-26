//! Motor de torrents integrado (HU-07, HU-08, AD-34): puerto y caso de uso.

use crate::{ManageSettings, MediaSource, SettingsError};
use domain::{Language, TorrentFile, is_commentary, is_forced};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

/// Tamaños de disco que se ofrecen para ver torrents, en GB (HU-43).
pub const CACHE_CHOICES_GB: [u32; 4] = [2, 4, 8, 16];
const DEFAULT_CACHE_GB: u32 = 4;

/// Aviso que se muestra antes de activar el motor (CA-07.1).
pub const TORRENT_WARNING: &str = "Mientras esté activo, vttvBox se conecta a redes de torrents y comparte con otros equipos las partes que descarga. También se conecta a algunas fuentes que no reproduces, solo para comprobar su idioma o si responden. Lo usas bajo tu responsabilidad.";

/// Error del motor, sin detalles de la biblioteca concreta.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TorrentError {
    /// El motor está apagado y no se enciende solo.
    #[error("el motor de torrents está apagado")]
    Off,
    /// El motor no arrancó. Lleva el motivo.
    #[error("no se pudo iniciar el motor de torrents: {0}")]
    Start(String),
    /// No se pudo abrir o leer el torrent. Lleva el motivo.
    #[error("no se pudo abrir el torrent: {0}")]
    Open(String),
    /// Ningún equipo dio el contenido del torrent a tiempo.
    #[error("no se encontró el torrent a tiempo")]
    NotFound,
    /// El torrent no contiene ningún vídeo.
    #[error("el torrent no tiene video")]
    NoVideo,
    /// El disco no tiene sitio para la caché.
    #[error("no hay espacio para la ventana de caché")]
    NoSpace,
}

/// Pista tal como la declara el archivo (HU-65).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrackInfo {
    /// Código de idioma sin traducir (por ejemplo `spa` o `es-419`).
    pub lang: Option<String>,
    /// Título de la pista, si lo declara.
    pub title: Option<String>,
    /// El archivo la marca como forzada, para personas sordas o de comentarios.
    pub forced: bool,
    /// El archivo la marca como para personas sordas.
    pub hearing_impaired: bool,
    /// El archivo la marca como de comentarios.
    pub commentary: bool,
}

/// Las pistas de audio y de subtítulos de un video (HU-62).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tracks {
    /// Pistas de audio, en el orden del archivo.
    pub audio: Vec<TrackInfo>,
    /// Pistas de subtítulos, en el orden del archivo.
    pub subtitles: Vec<TrackInfo>,
}

/// Largo máximo de un código de idioma que se guarda (BCP 47).
const MAX_CODE: usize = 35;

/// Lo que se guarda de un video: los códigos de su audio y de sus subtítulos completos.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceCodes {
    /// Códigos de idioma del audio, sin repetir.
    pub audio: Vec<String>,
    /// `None` si no se miraron; vacío si no trae ninguno completo.
    pub subtitles: Option<Vec<String>>,
}

/// Los idiomas de unos `SourceCodes`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceLanguages {
    /// Idiomas del audio, sin repetir.
    pub audio: Vec<Language>,
    /// Como en `SourceCodes`; `Language::OTHER` solo si hay alguno y no se sabe en qué idioma.
    pub subtitles: Option<Vec<Language>>,
}

impl From<&SourceCodes> for SourceLanguages {
    fn from(codes: &SourceCodes) -> Self {
        Self {
            audio: code_languages(&codes.audio),
            subtitles: codes.subtitles.as_ref().map(|codes| {
                let mut found = code_languages(codes);
                if found.is_empty() && !codes.is_empty() {
                    found.push(Language::OTHER);
                }
                found
            }),
        }
    }
}

/// Puerto de lo ya comprobado (HU-65): códigos de idioma por torrent y archivo, sin títulos ni
/// direcciones.
pub trait LanguageMemory: Send + Sync {
    /// En el orden de `files`; `None` si ese archivo no se ha comprobado.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn codes(&self, files: &[TorrentFile]) -> Result<Vec<Option<SourceCodes>>, SettingsError>;
    /// `codes` ya vienen validados: letras, cifras, `-` y `_`.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn remember(&self, file: &TorrentFile, codes: &SourceCodes) -> Result<(), SettingsError>;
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
        if let Some(code) = track_code(track) {
            add(&mut codes, code);
        }
    }
    codes
}

/// Como `track_codes`, de los subtítulos completos: ni forzados ni comentarios. Uno sin idioma
/// cuenta como «und», para no decir que no trae ninguno.
fn subtitle_codes(tracks: &[TrackInfo]) -> Vec<String> {
    let mut codes = Vec::new();
    for track in tracks {
        let title = track.title.as_deref().unwrap_or_default();
        if !(track.forced || track.commentary || is_forced(title) || is_commentary(title)) {
            add(&mut codes, track_code(track).unwrap_or("und"));
        }
    }
    codes
}

/// Lo que se guarda de las pistas de un video.
pub fn source_codes(tracks: &Tracks) -> SourceCodes {
    SourceCodes {
        audio: track_codes(&tracks.audio),
        subtitles: Some(subtitle_codes(&tracks.subtitles)),
    }
}

fn track_code(track: &TrackInfo) -> Option<&str> {
    let lang = track.lang.as_deref().map(str::trim);
    let found = Language::of_track(lang, track.title.as_deref());
    let code = match found {
        Some(variant) if found != Language::of_track(lang, None) => Some(variant.code()),
        _ => lang,
    };
    code.filter(|code| is_code(code))
}

fn add(codes: &mut Vec<String>, code: &str) {
    if !codes.iter().any(|other| other == code) {
        codes.push(code.to_owned());
    }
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
    /// Si está encendido.
    fn is_on(&self) -> bool;
    /// Lo enciende; no hace nada si ya lo está. Puede tardar unos segundos.
    ///
    /// # Errors
    ///
    /// [`TorrentError::Start`] si no arranca.
    fn turn_on(&self) -> Result<(), TorrentError>;
    /// Lo apaga: cierra todas las conexiones y borra los datos descargados (CA-07.3).
    fn turn_off(&self);
    /// Disco que puede ocupar cada torrent que se abra después.
    fn set_cache_limit(&self, _bytes: u64) {}
    /// Bytes recibidos del torrent de `file` desde que se abrió (HU-63). `None` mientras no se
    /// sabe: apagado o todavía sin su lista de archivos. No bloquea.
    fn received(&self, _file: &TorrentFile) -> Option<u64> {
        None
    }
    /// Abre un archivo del torrent para leerlo mientras se descarga. Bloquea hasta conocer
    /// el contenido del torrent.
    ///
    /// # Errors
    ///
    /// [`TorrentError`] si está apagado, no se encuentra el torrent, no tiene vídeo o no hay
    /// espacio.
    fn open(&self, file: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError>;
    /// Como `open`, pero adelanta el principio del archivo y no deja ninguna lectura abierta: la
    /// primera abre el flujo (HU-81). Con `stop` en `true` deja de adelantar y entrega lo abierto.
    /// Bloquea.
    ///
    /// # Errors
    ///
    /// Los de [`TorrentEngine::open`]. Un motor que no sabe preparar devuelve siempre
    /// [`TorrentError::Open`].
    fn prepare(
        &self,
        _file: &TorrentFile,
        _stop: &AtomicBool,
    ) -> Result<Box<dyn MediaSource>, TorrentError> {
        Err(TorrentError::Open("no se puede preparar el video".into()))
    }
    /// Las pistas de audio y subtítulos de un archivo del torrent, leyendo solo su cabecera y
    /// sin dejarlo abierto (HU-65). Bloquea como mucho 15 s y antes si `cancelled` pasa a `true`.
    ///
    /// # Errors
    ///
    /// [`TorrentError`] si está apagado, no llega la cabecera a tiempo o no se entiende. Un motor
    /// que no sabe leer pistas devuelve siempre [`TorrentError::Open`].
    fn tracks(&self, _file: &TorrentFile, _cancelled: &AtomicBool) -> Result<Tracks, TorrentError> {
        Err(TorrentError::Open("no se pueden leer las pistas".into()))
    }
    /// Lo que tarda el archivo en entregar sus primeros datos y, con `read_tracks`, sus pistas si
    /// se entienden (HU-122). Bloquea unos 20 s si nadie da el contenido del torrent, 45 s como mucho
    /// si es lento, y antes si `cancelled` pasa a `true`.
    ///
    /// # Errors
    ///
    /// [`TorrentError`] si está apagado o no llega nada a tiempo. Un motor que no sabe probar
    /// devuelve siempre [`TorrentError::Open`].
    fn answers(
        &self,
        _file: &TorrentFile,
        _read_tracks: bool,
        _cancelled: &AtomicBool,
    ) -> Result<(Duration, Option<Tracks>), TorrentError> {
        Err(TorrentError::Open("no se puede probar la fuente".into()))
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
    /// Crea el caso de uso sobre `engine`, con 4 GB de disco y sin recordar nada.
    pub fn new(engine: Arc<dyn TorrentEngine>) -> Self {
        Self {
            engine,
            space: Arc::new(AtomicU32::new(DEFAULT_CACHE_GB)),
            settings: None,
            memory: None,
        }
    }

    /// Recuerda los idiomas comprobados (CA-65.6).
    pub fn with_memory(mut self, memory: Arc<dyn LanguageMemory>) -> Self {
        self.memory = Some(memory);
        self
    }

    /// Lo recordado de `files`, en su orden.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn known_languages(
        &self,
        files: &[TorrentFile],
    ) -> Result<Vec<Option<SourceLanguages>>, SettingsError> {
        match &self.memory {
            Some(memory) => Ok(memory
                .codes(files)?
                .into_iter()
                .map(|codes| codes.as_ref().map(SourceLanguages::from))
                .collect()),
            None => Ok(vec![None; files.len()]),
        }
    }

    /// Recuerda lo que dicen las pistas de `file`, también que no dicen nada.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn remember_languages(
        &self,
        file: &TorrentFile,
        tracks: &Tracks,
    ) -> Result<(), SettingsError> {
        self.memory.as_ref().map_or(Ok(()), |memory| {
            memory.remember(file, &source_codes(tracks))
        })
    }

    /// Si se comprueba sola al abrir las fuentes (CA-65.8). Sin poder leerlo, no.
    pub fn auto_check(&self) -> bool {
        self.settings
            .as_ref()
            .is_some_and(|settings| settings.check_languages().unwrap_or(false))
    }

    /// Guarda si se comprueba sola al abrir las fuentes.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_auto_check(&self, on: bool) -> Result<(), SettingsError> {
        self.settings
            .as_ref()
            .map_or(Ok(()), |settings| settings.set_check_languages(on))
    }

    /// Los idiomas de `file` leyendo su cabecera, que quedan recordados. Un fallo no se guarda.
    /// Bloquea como `TorrentEngine::tracks`.
    ///
    /// # Errors
    ///
    /// Los de [`Torrents::tracks`].
    pub fn check_languages(
        &self,
        file: &TorrentFile,
        cancelled: &AtomicBool,
    ) -> Result<SourceLanguages, TorrentError> {
        let tracks = self.tracks(file, cancelled)?;
        // Si no se puede guardar, el resultado sigue valiendo ahora.
        let _ = self.remember_languages(file, &tracks);
        Ok(SourceLanguages::from(&source_codes(&tracks)))
    }

    /// Lo que tarda `file` en entregar sus primeros datos (HU-122). Con `languages` da también sus
    /// idiomas, que quedan recordados; `None` si no se pudieron leer.
    ///
    /// # Errors
    ///
    /// Los de [`TorrentEngine::answers`].
    pub fn answers(
        &self,
        file: &TorrentFile,
        languages: bool,
        cancelled: &AtomicBool,
    ) -> Result<(Duration, Option<SourceLanguages>), TorrentError> {
        let (after, tracks) = self.engine.answers(file, languages, cancelled)?;
        let found = tracks.map(|tracks| {
            // Si no se puede guardar, el resultado sigue valiendo ahora.
            let _ = self.remember_languages(file, &tracks);
            SourceLanguages::from(&source_codes(&tracks))
        });
        Ok((after, found))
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

    /// Disco elegido para ver torrents, en GB.
    pub fn cache_gb(&self) -> u32 {
        self.space.load(Ordering::Relaxed)
    }

    /// Vale para lo que se abra después, aunque no se pueda guardar.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si no se puede guardar; el espacio cambia igual.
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

    /// Si el motor está encendido.
    pub fn is_on(&self) -> bool {
        self.engine.is_on()
    }

    /// Si la persona pidió, al aceptar el aviso, que se encienda solo (CA-07.6). Sin poder
    /// leerlo, no.
    pub fn always_on(&self) -> bool {
        self.settings
            .as_ref()
            .is_some_and(|settings| settings.torrents_always_on().unwrap_or(false))
    }

    /// Guarda si el motor se enciende solo al abrir la aplicación.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_always_on(&self, on: bool) -> Result<(), SettingsError> {
        self.settings
            .as_ref()
            .map_or(Ok(()), |settings| settings.set_torrents_always_on(on))
    }

    /// Se llama solo después de que el usuario aceptó `TORRENT_WARNING`, ahora o con
    /// `always_on`.
    ///
    /// # Errors
    ///
    /// [`TorrentError::Start`] si el motor no arranca.
    pub fn turn_on(&self) -> Result<(), TorrentError> {
        self.engine.turn_on()
    }

    /// Apaga el motor, cierra sus conexiones y borra lo descargado.
    pub fn turn_off(&self) {
        self.engine.turn_off();
    }

    /// Abre `file` si el motor está encendido. Nunca lo enciende por su cuenta: eso exige
    /// el consentimiento del usuario (CA-08.3).
    ///
    /// # Errors
    ///
    /// [`TorrentError::Off`] con el motor apagado y los de [`TorrentEngine::open`].
    pub fn open(&self, file: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError> {
        if !self.engine.is_on() {
            return Err(TorrentError::Off);
        }
        self.engine.open(file)
    }

    /// Como `open`: con el motor apagado no lo enciende (CA-81.2).
    ///
    /// # Errors
    ///
    /// [`TorrentError::Off`] con el motor apagado y los de [`TorrentEngine::prepare`].
    pub fn prepare(
        &self,
        file: &TorrentFile,
        stop: &AtomicBool,
    ) -> Result<Box<dyn MediaSource>, TorrentError> {
        if !self.engine.is_on() {
            return Err(TorrentError::Off);
        }
        self.engine.prepare(file, stop)
    }

    /// Lo que va recibiendo lo que se abre; se puede preguntar desde la interfaz.
    pub fn received(&self, file: &TorrentFile) -> Option<u64> {
        self.engine.received(file)
    }

    /// Como `open`: con el motor apagado no lo enciende (CA-65.1).
    ///
    /// # Errors
    ///
    /// [`TorrentError::Off`] con el motor apagado y los de [`TorrentEngine::tracks`].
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
    fn forced_and_commentary_subtitles_do_not_count() {
        let track = |lang: Option<&str>, title: &str| TrackInfo {
            lang: lang.map(Into::into),
            title: Some(title.into()),
            ..TrackInfo::default()
        };
        let flagged = |forced, commentary| TrackInfo {
            forced,
            commentary,
            ..track(Some("fre"), "")
        };
        let skipped = vec![
            flagged(true, false),
            flagged(false, true),
            track(Some("eng"), "Forced"),
            track(Some("eng"), "Commentary"),
        ];
        let codes = |subtitles| {
            source_codes(&Tracks {
                audio: vec![],
                subtitles,
            })
        };
        assert_eq!(codes(skipped.clone()).subtitles, Some(vec![]));
        let mut full = skipped;
        full.extend([track(Some("spa"), "Latino"), track(None, "SDH")]);
        assert_eq!(codes(full).subtitles.unwrap(), ["es-419", "und"]);

        // Uno completo sin idioma no es «ninguno».
        let unknown = codes(vec![track(None, "")]);
        assert_eq!(
            SourceLanguages::from(&unknown).subtitles,
            Some(vec![Language::OTHER])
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
