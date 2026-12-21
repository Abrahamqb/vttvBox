//! Puerto del reproductor (HU-03, HU-18). Sin dependencias de interfaz ni de libmpv.

/// Error del reproductor, sin detalles del backend concreto.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlayerError {
    #[error("el reproductor no está disponible: {0}")]
    Unavailable(String),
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
    /// Cambia a la pista de audio `id` sin reiniciar la reproducción.
    fn select_audio(&self, id: u32);
    /// Muestra el subtítulo `id`, o no muestra ninguno con `None`.
    fn select_subtitle(&self, id: Option<u32>);
    /// Pausa o reanuda. No hace nada si no hay reproducción.
    fn set_paused(&self, paused: bool);
    /// Salta a `position_secs` desde el inicio, si el medio admite saltos.
    /// Ignora valores negativos o no finitos.
    fn seek_to(&self, position_secs: f64);
    /// Salta desde la posición actual del reproductor, si el medio lo admite.
    /// Un valor negativo retrocede. Ignora valores no finitos.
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
    use std::sync::Mutex;

    struct PlayerDouble(Mutex<PlaybackInfo>);

    impl Player for PlayerDouble {
        fn load(&self, _: &str) -> Result<(), PlayerError> {
            unimplemented!()
        }

        fn load_source(&self, _: Box<dyn MediaSource>) -> Result<(), PlayerError> {
            unimplemented!()
        }

        fn add_subtitle(&self, _: ExternalSubtitle) {}
        fn select_audio(&self, _: u32) {}
        fn select_subtitle(&self, _: Option<u32>) {}
        fn set_paused(&self, _: bool) {}

        fn seek_to(&self, position_secs: f64) {
            self.0.lock().unwrap().position_secs = Some(position_secs);
        }

        fn seek_by(&self, offset_secs: f64) {
            let mut info = self.0.lock().unwrap();
            info.position_secs = info.position_secs.map(|position| position + offset_secs);
        }

        fn set_volume(&self, percent: f64) {
            self.0.lock().unwrap().volume_percent = Some(percent);
        }

        fn set_muted(&self, muted: bool) {
            self.0.lock().unwrap().muted = muted;
        }

        fn stop(&self) {}

        fn info(&self) -> PlaybackInfo {
            self.0.lock().unwrap().clone()
        }

        fn take_frame(&self) -> Option<VideoFrame> {
            None
        }

        fn on_frame(&self, _: Box<dyn Fn() + Send + Sync>) {}
    }

    #[test]
    fn controls_and_reads_playback_through_the_port() {
        let double = PlayerDouble(Mutex::new(PlaybackInfo {
            duration_secs: Some(30.0),
            ..PlaybackInfo::default()
        }));
        let player: &dyn Player = &double;
        player.seek_to(12.5);
        let info = player.info();
        assert_eq!(info.position_secs, Some(12.5));
        assert_eq!(info.duration_secs, Some(30.0));
        player.seek_by(10.0);
        assert_eq!(player.info().position_secs, Some(22.5));
        player.seek_by(-10.0);
        assert_eq!(player.info().position_secs, Some(12.5));

        player.set_volume(35.0);
        for muted in [true, false] {
            player.set_muted(muted);
            let info = player.info();
            assert_eq!(info.volume_percent, Some(35.0));
            assert_eq!(info.muted, muted);
        }
    }
}
