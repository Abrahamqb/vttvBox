//! Puerto del reproductor (HU-03, HU-18). Sin dependencias de interfaz ni de libmpv.

use domain::Language;

/// Error del reproductor, sin detalles del backend concreto.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlayerError {
    #[error("el reproductor no está disponible: {0}")]
    Unavailable(String),
    #[error("no se encontró la biblioteca del reproductor")]
    MissingLibrary,
    #[error("dirección no admitida: {0}")]
    UnsupportedUrl(String),
    #[error("el reproductor rechazó la orden: {0}")]
    Rejected(String),
}

/// Fotograma listo para dibujar: píxeles BGRA opacos, `width * height * 4` bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFrame {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum PlaybackState {
    #[default]
    Idle,
    Loading,
    Playing,
    Paused,
    Ended,
    Failed(String),
}

/// Salida de audio en uso y su reloj, para comprobar que suena (CA-03.2 a CA-03.4).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AudioInfo {
    /// Nombre del controlador de salida (por ejemplo `wasapi`).
    pub output: String,
    /// Posición del audio entregado a la salida, en segundos.
    pub clock_secs: Option<f64>,
}

/// Pista de audio o de subtítulos del medio en reproducción (HU-04, HU-05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    /// Identificador que se pasa a `select_audio` o `select_subtitle`.
    pub id: u32,
    /// Idioma que declara el medio (por ejemplo `spa`).
    pub lang: Option<String>,
    pub title: Option<String>,
    /// Es la pista que suena o que se muestra ahora.
    pub selected: bool,
    /// Viene de un archivo aparte (subtítulo de un addon) y no del medio.
    pub external: bool,
}

/// Pista con la que empezar en `lang` (HU-59); `None` si el medio no la trae o ya es la que
/// suena. A igualdad manda la que ya suena y después el orden.
pub fn starting_audio(tracks: &[Track], lang: Language) -> Option<u32> {
    let best = tracks
        .iter()
        .filter_map(|track| {
            let rank = lang.track_rank(track.lang.as_deref(), track.title.as_deref())?;
            Some((rank, !track.selected, track))
        })
        .min_by_key(|&(rank, other, _)| (rank, other))?
        .2;
    (!best.selected).then_some(best.id)
}

/// Subtítulo externo ya descargado (por ejemplo, el de un addon), que se añade al medio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalSubtitle {
    /// Contenido del archivo de subtítulos (SRT, WebVTT…), en UTF-8.
    pub text: String,
    pub lang: Option<String>,
    pub title: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlaybackInfo {
    pub state: PlaybackState,
    pub position_secs: Option<f64>,
    pub duration_secs: Option<f64>,
    /// Volumen de 0 a 100, independiente del silencio. `None` hasta conocerlo.
    pub volume_percent: Option<f64>,
    pub muted: bool,
    /// `None` si el medio no tiene audio o la salida aún no se abrió.
    pub audio: Option<AudioInfo>,
    /// Pistas de audio del medio, vacío mientras no se sepan.
    pub audio_tracks: Vec<Track>,
    /// Pistas de subtítulos, las del medio y las externas añadidas. Ninguna seleccionada
    /// quiere decir que no se muestra texto.
    pub subtitle_tracks: Vec<Track>,
    /// `Some` mientras el reproductor espera datos, a mitad de la reproducción o tras un salto:
    /// porcentaje (0 a 100) del búfer que necesita para seguir. `state` no cambia.
    pub buffering: Option<u8>,
}

/// Medio que se lee por partes desde la propia aplicación, sin dirección de red: por ejemplo,
/// el archivo de un torrent (AD-34). Los métodos pueden bloquear mientras faltan datos.
pub trait MediaSource: Send {
    /// Lee hasta `buf.len()` bytes desde la posición actual; `0` es el final.
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize>;
    /// Va a la posición absoluta `offset` y la devuelve.
    fn seek(&mut self, offset: u64) -> std::io::Result<u64>;
    /// Tamaño total en bytes, si se conoce.
    fn size(&self) -> Option<u64>;
    /// Función que dice si algún dato de la fuente llegó dañado y se descartó (HU-42).
    fn damage_probe(&self) -> Box<dyn Fn() -> bool + Send + Sync> {
        Box::new(|| false)
    }
    /// Función que, llamada desde otro hilo, hace que una lectura en espera termine con error.
    fn canceller(&self) -> Box<dyn Fn() + Send + Sync>;
}

/// Reproductor de un stream a la vez. Los métodos no bloquean.
pub trait Player: Send + Sync {
    /// Empieza a reproducir `url` (`http` o `https`), reemplazando lo que hubiera. Ningún
    /// subtítulo se muestra hasta que `select_subtitle` lo pida.
    fn load(&self, url: &str) -> Result<(), PlayerError>;
    /// Como `load`, pero leyendo de `source` dentro del proceso, sin red ni puertos (AD-34).
    fn load_source(&self, source: Box<dyn MediaSource>) -> Result<(), PlayerError>;
    /// Añade un subtítulo al medio en reproducción, sin seleccionarlo. Si el medio aún no
    /// terminó de cargar, se añade al terminar. El reproductor no accede a la red por él.
    fn add_subtitle(&self, subtitle: ExternalSubtitle);
    /// Idioma con el que empieza cada medio que se cargue después, si lo trae; `None` deja la
    /// pista que marque el medio. No cambia el que ya suena.
    fn prefer_audio(&self, lang: Option<Language>);
    /// Cambia a la pista de audio `id` sin reiniciar la reproducción.
    fn select_audio(&self, id: u32);
    /// Muestra el subtítulo `id`, o no muestra ninguno con `None`.
    fn select_subtitle(&self, id: Option<u32>);
    /// Pausa o reanuda. No hace nada si no hay reproducción.
    fn set_paused(&self, paused: bool);
    /// Salta a `position_secs` desde el inicio, si el medio admite saltos.
    /// Ignora valores negativos o no finitos. También ignora el salto si no hay medio
    /// activo, mientras carga o en `PlaybackState::Ended`.
    fn seek_to(&self, position_secs: f64);
    /// Salta desde la posición actual del reproductor, si el medio lo admite.
    /// Un valor negativo retrocede. Ignora valores no finitos y aplica las mismas
    /// restricciones de estado que `seek_to`.
    fn seek_by(&self, offset_secs: f64);
    /// Ajusta el volumen entre 0 y 100. Limita los valores finitos al rango e ignora el resto.
    fn set_volume(&self, percent: f64);
    /// Activa o desactiva el silencio conservando el volumen.
    fn set_muted(&self, muted: bool);
    /// Detiene y descarta el medio actual.
    fn stop(&self);
    fn info(&self) -> PlaybackInfo;
    /// Último fotograma dibujado desde la anterior llamada, si hay uno nuevo.
    fn take_frame(&self) -> Option<VideoFrame>;
    /// Registra el aviso de que hay un fotograma nuevo. Se llama desde un hilo del
    /// reproductor y debe ser rápido; el dibujo se sincroniza con él, no con un
    /// temporizador (AD-11).
    fn on_frame(&self, notify: Box<dyn Fn() + Send + Sync>);
}

#[cfg(test)]
mod tests {
    use super::*;
    use Language::{English, Japanese, LatinSpanish};

    #[test]
    fn playback_starts_in_the_best_dub_and_leaves_the_rest_alone() {
        let track = |id, lang: &str, title: &str, selected| Track {
            id,
            lang: Some(lang.into()),
            title: Some(title.into()),
            selected,
            external: false,
        };
        let tracks = [
            track(1, "eng", "Original", true),
            track(2, "spa", "Castellano", false),
            track(3, "spa", "Latino", false),
            track(4, "spa", "Latino 2.0", false),
            track(5, "eng", "Stereo", false),
        ];
        assert_eq!(starting_audio(&tracks, LatinSpanish), Some(3));
        assert_eq!(starting_audio(&tracks[..2], LatinSpanish), Some(2));
        assert_eq!(starting_audio(&tracks, English), None, "ya suena");
        assert_eq!(starting_audio(&tracks, Japanese), None, "no la trae");
        assert_eq!(starting_audio(&[], English), None);
    }
}
