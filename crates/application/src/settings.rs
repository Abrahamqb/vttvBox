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
    /// Disco para las imágenes de catálogo, en MB; `None` si no se ha elegido (HU-49).
    fn image_mb(&self) -> Result<Option<u32>, SettingsError>;
    fn set_image_mb(&self, mb: u32) -> Result<(), SettingsError>;
    /// Comprobar solo el idioma de las fuentes; `None` si no se ha elegido (HU-59).
    fn check_languages(&self) -> Result<Option<bool>, SettingsError>;
    fn set_check_languages(&self, on: bool) -> Result<(), SettingsError>;
    /// Todo lo del idioma de audio y subtítulos; `None` si no se ha elegido (HU-61).
    fn languages(&self) -> Result<Option<bool>, SettingsError>;
    fn set_languages(&self, on: bool) -> Result<(), SettingsError>;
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

    pub fn image_mb(&self) -> Result<Option<u32>, SettingsError> {
        self.0.image_mb()
    }

    pub fn set_image_mb(&self, mb: u32) -> Result<(), SettingsError> {
        self.0.set_image_mb(mb)
    }

    /// Encendida mientras no se apague (CA-59.8).
    pub fn check_languages(&self) -> Result<bool, SettingsError> {
        Ok(self.0.check_languages()?.unwrap_or(true))
    }

    pub fn set_check_languages(&self, on: bool) -> Result<(), SettingsError> {
        self.0.set_check_languages(on)
    }

    /// Encendido mientras no se apague (CA-61.1).
    pub fn languages(&self) -> Result<bool, SettingsError> {
        Ok(self.0.languages()?.unwrap_or(true))
    }

    pub fn set_languages(&self, on: bool) -> Result<(), SettingsError> {
        self.0.set_languages(on)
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
        image_mb: Mutex<Option<u32>>,
        check: Mutex<Option<bool>>,
        languages: Mutex<Option<bool>>,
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

        fn image_mb(&self) -> Result<Option<u32>, SettingsError> {
            Ok(*self.image_mb.lock().unwrap())
        }

        fn set_image_mb(&self, mb: u32) -> Result<(), SettingsError> {
            if self.fail {
                return Err(SettingsError::Storage("sin acceso".into()));
            }
            *self.image_mb.lock().unwrap() = Some(mb);
            Ok(())
        }

        fn check_languages(&self) -> Result<Option<bool>, SettingsError> {
            if self.fail {
                return Err(SettingsError::Storage("sin acceso".into()));
            }
            Ok(*self.check.lock().unwrap())
        }

        fn set_check_languages(&self, on: bool) -> Result<(), SettingsError> {
            *self.check.lock().unwrap() = Some(on);
            Ok(())
        }

        fn languages(&self) -> Result<Option<bool>, SettingsError> {
            Ok(*self.languages.lock().unwrap())
        }

        fn set_languages(&self, on: bool) -> Result<(), SettingsError> {
            *self.languages.lock().unwrap() = Some(on);
            Ok(())
        }
    }

    #[test]
    fn the_automatic_check_starts_on_and_is_off_if_it_cannot_be_read() {
        use crate::{MediaSource, TorrentEngine, TorrentError, Torrents};
        use domain::TorrentFile;

        struct Engine;
        impl TorrentEngine for Engine {
            fn is_on(&self) -> bool {
                true
            }
            fn turn_on(&self) -> Result<(), TorrentError> {
                Ok(())
            }
            fn turn_off(&self) {}
            fn open(&self, _: &TorrentFile) -> Result<Box<dyn MediaSource>, TorrentError> {
                Err(TorrentError::Off)
            }
        }

        let torrents = |store: MemoryStore| {
            Torrents::new(Arc::new(Engine)).remembering(ManageSettings::new(Arc::new(store)))
        };
        let on = torrents(MemoryStore::default());
        assert!(on.auto_check());
        on.set_auto_check(false).unwrap();
        assert!(!on.auto_check());
        let broken = MemoryStore {
            fail: true,
            ..MemoryStore::default()
        };
        assert!(!torrents(broken).auto_check());
        assert!(!Torrents::new(Arc::new(Engine)).auto_check());
    }

    #[test]
    fn the_image_space_starts_at_512_mb_and_is_remembered_and_applied() {
        use crate::{ImageCache, ImageSpace};

        #[derive(Default)]
        struct Limits(Mutex<Vec<u64>>);
        impl ImageCache for Limits {
            fn get(&self, _: &str) -> Option<Vec<u8>> {
                None
            }
            fn put(&self, _: &str, _: &[u8]) {}
            fn set_limit(&self, bytes: u64) {
                self.0.lock().unwrap().push(bytes);
            }
        }

        let limits = Arc::new(Limits::default());
        let settings = ManageSettings::new(Arc::new(MemoryStore::default()));
        let space = ImageSpace::new(limits.clone(), settings.clone());
        assert_eq!(space.mb(), 512);
        space.set_mb(128).unwrap();
        assert_eq!(ImageSpace::new(limits.clone(), settings.clone()).mb(), 128);
        assert_eq!(*limits.0.lock().unwrap(), [512 << 20, 128 << 20, 128 << 20]);
        // Un valor que no se ofrece no se usa.
        settings.set_image_mb(7).unwrap();
        assert_eq!(space.mb(), 512);

        let broken = Arc::new(Limits::default());
        let space = ImageSpace::new(
            broken.clone(),
            ManageSettings::new(Arc::new(MemoryStore {
                fail: true,
                ..MemoryStore::default()
            })),
        );
        assert!(space.set_mb(128).is_err());
        assert_eq!(*broken.0.lock().unwrap(), [512 << 20]);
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
