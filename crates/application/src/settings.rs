//! Preferencias del dispositivo (HU-10).

use std::sync::Arc;

/// Modo de pantalla: barra lateral (escritorio) o barra superior (televisión).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DisplayMode {
    #[default]
    Desktop,
    Television,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingsError {
    #[error("no se pudo leer o guardar la preferencia: {0}")]
    Storage(String),
}

pub trait SettingsStore: Send + Sync {
    /// `None` si no hay preferencia guardada o su valor no se reconoce.
    fn display_mode(&self) -> Result<Option<DisplayMode>, SettingsError>;
    fn set_display_mode(&self, mode: DisplayMode) -> Result<(), SettingsError>;
    /// Disco para ver torrents, en GB; `None` si no se ha elegido (HU-43).
    fn cache_gb(&self) -> Result<Option<u32>, SettingsError>;
    fn set_cache_gb(&self, gb: u32) -> Result<(), SettingsError>;
}

#[derive(Clone)]
pub struct ManageSettings(Arc<dyn SettingsStore>);

impl ManageSettings {
    pub fn new(store: Arc<dyn SettingsStore>) -> Self {
        Self(store)
    }

    /// Modo guardado, o escritorio si no hay ninguno.
    pub fn display_mode(&self) -> Result<DisplayMode, SettingsError> {
        Ok(self.0.display_mode()?.unwrap_or_default())
    }

    pub fn set_display_mode(&self, mode: DisplayMode) -> Result<(), SettingsError> {
        self.0.set_display_mode(mode)
    }

    pub fn cache_gb(&self) -> Result<Option<u32>, SettingsError> {
        self.0.cache_gb()
    }

    pub fn set_cache_gb(&self, gb: u32) -> Result<(), SettingsError> {
        self.0.set_cache_gb(gb)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MemoryStore {
        mode: Mutex<Option<DisplayMode>>,
        cache_gb: Mutex<Option<u32>>,
        fail: bool,
    }

    impl SettingsStore for MemoryStore {
        fn display_mode(&self) -> Result<Option<DisplayMode>, SettingsError> {
            if self.fail {
                return Err(SettingsError::Storage("sin acceso".into()));
            }
            Ok(*self.mode.lock().unwrap())
        }

        fn set_display_mode(&self, mode: DisplayMode) -> Result<(), SettingsError> {
            if self.fail {
                return Err(SettingsError::Storage("sin acceso".into()));
            }
            *self.mode.lock().unwrap() = Some(mode);
            Ok(())
        }

        fn cache_gb(&self) -> Result<Option<u32>, SettingsError> {
            Ok(*self.cache_gb.lock().unwrap())
        }

        fn set_cache_gb(&self, gb: u32) -> Result<(), SettingsError> {
            *self.cache_gb.lock().unwrap() = Some(gb);
            Ok(())
        }
    }

    #[test]
    fn the_streaming_space_is_remembered_and_applied_to_the_engine() {
        use crate::{MediaSource, TorrentEngine, TorrentError, Torrents};
        use domain::TorrentFile;

        #[derive(Default)]
        struct Engine(Mutex<Vec<u64>>);
        impl TorrentEngine for Engine {
            fn is_on(&self) -> bool {
                false
            }
            fn turn_on(&self) -> Result<(), TorrentError> {
                Ok(())
            }
            fn turn_off(&self) {}
            fn set_cache_limit(&self, bytes: u64) {
                self.0.lock().unwrap().push(bytes);
            }
            fn open(&self, _: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError> {
                Err(TorrentError::Off)
            }
        }

        let settings = ManageSettings::new(Arc::new(MemoryStore::default()));
        let first = Torrents::new(Arc::new(Engine::default())).remembering(settings.clone());
        assert_eq!(first.cache_gb(), 4);
        first.set_cache_gb(8).unwrap();
        assert_eq!(first.clone().cache_gb(), 8);

        let engine = Arc::new(Engine::default());
        let again = Torrents::new(engine.clone()).remembering(settings.clone());
        assert_eq!(again.cache_gb(), 8);
        assert_eq!(*engine.0.lock().unwrap(), [8 << 30]);

        // Un valor que no se ofrece no se usa.
        settings.set_cache_gb(1000).unwrap();
        let other = Torrents::new(Arc::new(Engine::default())).remembering(settings);
        assert_eq!(other.cache_gb(), 4);
    }

    #[test]
    fn defaults_to_desktop_and_returns_the_chosen_mode() {
        let settings = ManageSettings::new(Arc::new(MemoryStore::default()));
        assert_eq!(settings.display_mode(), Ok(DisplayMode::Desktop));
        settings.set_display_mode(DisplayMode::Television).unwrap();
        assert_eq!(settings.display_mode(), Ok(DisplayMode::Television));
        settings.set_display_mode(DisplayMode::Desktop).unwrap();
        assert_eq!(settings.display_mode(), Ok(DisplayMode::Desktop));
    }

    #[test]
    fn propagates_storage_errors() {
        let settings = ManageSettings::new(Arc::new(MemoryStore {
            fail: true,
            ..MemoryStore::default()
        }));
        let error = SettingsError::Storage("sin acceso".into());
        assert_eq!(settings.display_mode(), Err(error.clone()));
        assert_eq!(
            settings.set_display_mode(DisplayMode::Television),
            Err(error)
        );
    }
}
