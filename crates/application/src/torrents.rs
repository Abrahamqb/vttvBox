//! Motor de torrents integrado (HU-07, HU-08, AD-34): puerto y caso de uso.

use crate::MediaSource;
use domain::TorrentFile;
use std::sync::Arc;

/// Aviso que se muestra antes de activar el motor (CA-07.1).
pub const TORRENT_WARNING: &str = "El motor de torrents se conectará a redes de torrents y, mientras \
esté activo, compartirá con otros equipos las partes que descargue. Se usa bajo tu responsabilidad.";

/// Error del motor, sin detalles de la biblioteca concreta.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TorrentError {
    #[error("el motor de torrents está apagado")]
    Off,
    #[error("no se pudo iniciar el motor de torrents: {0}")]
    Start(String),
    #[error("no se pudo abrir el torrent: {0}")]
    Open(String),
}

/// Puerto del motor de torrents. Apagado al crearse (CA-07.5).
pub trait TorrentEngine: Send + Sync {
    fn is_on(&self) -> bool;
    /// Lo enciende; no hace nada si ya lo está. Puede tardar unos segundos.
    fn turn_on(&self) -> Result<(), TorrentError>;
    /// Lo apaga: cierra todas las conexiones y borra los datos descargados (CA-07.3).
    fn turn_off(&self);
    /// Abre un archivo del torrent para leerlo mientras se descarga. Bloquea hasta conocer
    /// el contenido del torrent.
    fn open(&self, file: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError>;
}

/// Caso de uso de HU-07 y HU-08: encender, apagar y abrir torrents.
#[derive(Clone)]
pub struct Torrents {
    engine: Arc<dyn TorrentEngine>,
}

impl Torrents {
    pub fn new(engine: Arc<dyn TorrentEngine>) -> Self {
        Self { engine }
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
