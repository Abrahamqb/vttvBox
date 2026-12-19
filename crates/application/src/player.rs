//! Puerto del reproductor (HU-03, AD-11). Sin dependencias de interfaz ni de libmpv.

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

#[derive(Debug, Clone, PartialEq, Default)]
pub struct PlaybackInfo {
    pub state: PlaybackState,
    pub position_secs: Option<f64>,
    pub duration_secs: Option<f64>,
    /// `None` si el medio no tiene audio o la salida aún no se abrió.
    pub audio: Option<AudioInfo>,
}

/// Reproductor de un stream a la vez. Los métodos no bloquean.
pub trait Player: Send + Sync {
    /// Empieza a reproducir `url` (`http` o `https`), reemplazando lo que hubiera.
    fn load(&self, url: &str) -> Result<(), PlayerError>;
    /// Pausa o reanuda. No hace nada si no hay reproducción.
    fn set_paused(&self, paused: bool);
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
