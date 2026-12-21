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
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MemoryStore {
        mode: Mutex<Option<DisplayMode>>,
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
