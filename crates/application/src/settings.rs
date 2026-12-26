//! Preferencias del dispositivo (HU-10) y lo que cada perfil guarda de «Elegir fuente» (HU-66).

use domain::{Language, Preferences, Profile, ProfileId};
use std::sync::Arc;

/// Fuentes que se prueban solas mientras no se elija otra cosa (HU-122).
pub const DEFAULT_TEST_COUNT: u32 = 10;
/// Cuántas se pueden probar solas como mucho (CA-122.10).
pub const MAX_TEST_COUNT: u32 = 99;

/// Modo de pantalla: en televisión todo es más grande (AD-116).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DisplayMode {
    /// Escritorio.
    #[default]
    Desktop,
    /// Televisión.
    Television,
}

/// Dónde va la barra de navegación (HU-73). A los lados es vertical y solo de iconos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NavPlace {
    /// Arriba.
    #[default]
    Top,
    /// A la izquierda.
    Left,
    /// A la derecha.
    Right,
}

/// Cómo llega el vídeo a la pantalla (HU-120).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum VideoPath {
    /// La mejor que admita el equipo.
    #[default]
    Automatic,
    /// Lo dibuja la tarjeta gráfica debajo de la interfaz, en la misma ventana.
    Composed,
    /// Lo dibuja la tarjeta gráfica en otra ventana, debajo de la de la aplicación.
    Window,
    /// Lo dibuja la interfaz, fotograma a fotograma.
    Compatible,
}

/// Los idiomas que se ven en «Elegir fuente».
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceTab {
    /// Todas las fuentes, sin priorizar ningún idioma.
    All,
    /// Uno o varios (AD-110), sin repetir.
    Languages(Vec<Language>),
}

impl SourceTab {
    /// La pestaña de un solo idioma.
    pub fn language(language: Language) -> Self {
        Self::Languages(vec![language])
    }

    /// Los elegidos; ninguno son todas las fuentes.
    pub fn languages(&self) -> &[Language] {
        match self {
            Self::All => &[],
            Self::Languages(languages) => languages,
        }
    }

    /// Con `language` añadido o, si ya estaba, quitado. Sin ninguno, todas.
    pub fn toggled(&self, language: Language) -> Self {
        let mut languages = self.languages().to_vec();
        match languages.iter().position(|&of| of == language) {
            Some(at) => {
                languages.remove(at);
            }
            None => languages.push(language),
        }
        if languages.is_empty() {
            Self::All
        } else {
            Self::Languages(languages)
        }
    }
}

/// Lo que guarda un perfil de «Elegir fuente». Su audio y sus subtítulos van en `Preferences`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourcePrefs {
    /// La pestaña elegida; `None` sigue el audio del perfil.
    pub tab: Option<SourceTab>,
}

impl SourcePrefs {
    /// La pestaña que toca, con `audio` el idioma del perfil (ya resuelto si es el original).
    /// «Español» a secas, de antes o del título, son sus dos variantes (AD-111).
    pub fn shown(self, audio: Option<Language>) -> SourceTab {
        let tab = self
            .tab
            .unwrap_or_else(|| audio.map_or(SourceTab::All, SourceTab::language));
        if !tab.languages().contains(&Language::Spanish) {
            return tab;
        }
        let mut languages = Vec::new();
        for &language in tab.languages() {
            let variants: &[_] = match language {
                Language::Spanish => &Language::SPANISH_VARIANTS,
                _ => &[language],
            };
            for &variant in variants {
                if !languages.contains(&variant) {
                    languages.push(variant);
                }
            }
        }
        SourceTab::Languages(languages)
    }
}

/// Error de las preferencias del dispositivo.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SettingsError {
    /// Falló el almacenamiento del dispositivo. Lleva el motivo.
    #[error("no se pudo leer o guardar la preferencia: {0}")]
    Storage(String),
}

/// Puerto de almacenamiento de las preferencias. Devuelve lo guardado tal cual; los valores por
/// defecto los pone [`ManageSettings`].
pub trait SettingsStore: Send + Sync {
    /// `None` si no hay preferencia guardada o su valor no se reconoce.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn display_mode(&self) -> Result<Option<DisplayMode>, SettingsError>;
    /// Guarda el modo de pantalla.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn set_display_mode(&self, mode: DisplayMode) -> Result<(), SettingsError>;
    /// `None` si no se ha elegido o su valor no se reconoce.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn nav_place(&self) -> Result<Option<NavPlace>, SettingsError>;
    /// Guarda dónde va la barra de navegación.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn set_nav_place(&self, place: NavPlace) -> Result<(), SettingsError>;
    /// Disco para ver torrents, en GB; `None` si no se ha elegido (HU-43).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn cache_gb(&self) -> Result<Option<u32>, SettingsError>;
    /// Guarda el disco para ver torrents, en GB.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn set_cache_gb(&self, gb: u32) -> Result<(), SettingsError>;
    /// Disco para las imágenes de catálogo, en MB; `None` si no se ha elegido (HU-49).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn image_mb(&self) -> Result<Option<u32>, SettingsError>;
    /// Guarda el disco para las imágenes de catálogo, en MB.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn set_image_mb(&self, mb: u32) -> Result<(), SettingsError>;
    /// Comprobar solo el idioma de las fuentes; `None` si no se ha elegido (HU-65).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn check_languages(&self) -> Result<Option<bool>, SettingsError>;
    /// Guarda si se comprueba solo el idioma de las fuentes.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn set_check_languages(&self, on: bool) -> Result<(), SettingsError>;
    /// Probar solas las primeras fuentes; `None` si no se ha elegido (HU-122).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn test_sources(&self) -> Result<Option<bool>, SettingsError>;
    /// Guarda si se prueban solas las primeras fuentes.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn set_test_sources(&self, on: bool) -> Result<(), SettingsError>;
    /// Dejar al final de la lista las que no cargan; `None` si no se ha elegido (HU-124).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn discard_silent(&self) -> Result<Option<bool>, SettingsError>;
    /// Guarda si las que no cargan van al final de la lista.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn set_discard_silent(&self, on: bool) -> Result<(), SettingsError>;
    /// Cuántas fuentes se prueban solas; `None` si no se ha elegido (CA-122.10).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn test_count(&self) -> Result<Option<u32>, SettingsError>;
    /// Guarda cuántas fuentes se prueban solas.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn set_test_count(&self, count: u32) -> Result<(), SettingsError>;
    /// Encender solo el motor de torrents al abrir; `None` si no se ha elegido (CA-07.6).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn torrents_always_on(&self) -> Result<Option<bool>, SettingsError>;
    /// Guarda si el motor de torrents se enciende solo al abrir.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn set_torrents_always_on(&self, on: bool) -> Result<(), SettingsError>;
    /// Todo lo del idioma de audio y subtítulos; `None` si no se ha elegido (HU-61).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn languages(&self) -> Result<Option<bool>, SettingsError>;
    /// Guarda si se usa todo lo del idioma de audio y subtítulos.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn set_languages(&self, on: bool) -> Result<(), SettingsError>;
    /// Ofrecer omitir las intros; `None` si no se ha elegido (HU-102).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn skip_intros(&self) -> Result<Option<bool>, SettingsError>;
    /// Guarda si se ofrece omitir las intros.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn set_skip_intros(&self, on: bool) -> Result<(), SettingsError>;
    /// Animar el avatar de la barra; `None` si no se ha elegido (HU-107).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn live_avatar(&self) -> Result<Option<bool>, SettingsError>;
    /// Guarda si se anima el avatar de la barra.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn set_live_avatar(&self, on: bool) -> Result<(), SettingsError>;
    /// Si el reproductor ofrece el monitor de recursos; `None` si no se ha elegido (HU-119).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn resource_monitor(&self) -> Result<Option<bool>, SettingsError>;
    /// Guarda si el reproductor ofrece el monitor de recursos.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn set_resource_monitor(&self, on: bool) -> Result<(), SettingsError>;
    /// Cómo se muestra el vídeo; `None` si no se ha elegido (HU-120).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn video_path(&self) -> Result<Option<VideoPath>, SettingsError>;
    /// Guarda cómo se muestra el vídeo.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn set_video_path(&self, path: VideoPath) -> Result<(), SettingsError>;
    /// `None` si el perfil no ha guardado nada aquí.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn source_prefs(&self, profile: ProfileId) -> Result<Option<SourcePrefs>, SettingsError>;
    /// Guarda lo que el perfil eligió en «Elegir fuente».
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    fn set_source_prefs(&self, profile: ProfileId, prefs: SourcePrefs)
    -> Result<(), SettingsError>;
}

/// Caso de uso de las preferencias, con sus valores por defecto.
#[derive(Clone)]
pub struct ManageSettings(Arc<dyn SettingsStore>);

impl ManageSettings {
    /// Crea el caso de uso sobre `store`.
    pub fn new(store: Arc<dyn SettingsStore>) -> Self {
        Self(store)
    }

    /// Modo guardado, o escritorio si no hay ninguno.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn display_mode(&self) -> Result<DisplayMode, SettingsError> {
        Ok(self.0.display_mode()?.unwrap_or_default())
    }

    /// Guarda el modo de pantalla.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_display_mode(&self, mode: DisplayMode) -> Result<(), SettingsError> {
        self.0.set_display_mode(mode)
    }

    /// Arriba mientras no se elija otro sitio.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn nav_place(&self) -> Result<NavPlace, SettingsError> {
        Ok(self.0.nav_place()?.unwrap_or_default())
    }

    /// Guarda dónde va la barra de navegación.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_nav_place(&self, place: NavPlace) -> Result<(), SettingsError> {
        self.0.set_nav_place(place)
    }

    /// Disco para ver torrents, en GB; `None` si no se ha elegido.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn cache_gb(&self) -> Result<Option<u32>, SettingsError> {
        self.0.cache_gb()
    }

    /// Guarda el disco para ver torrents, en GB.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_cache_gb(&self, gb: u32) -> Result<(), SettingsError> {
        self.0.set_cache_gb(gb)
    }

    /// Disco para las imágenes de catálogo, en MB; `None` si no se ha elegido.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn image_mb(&self) -> Result<Option<u32>, SettingsError> {
        self.0.image_mb()
    }

    /// Guarda el disco para las imágenes de catálogo, en MB.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_image_mb(&self, mb: u32) -> Result<(), SettingsError> {
        self.0.set_image_mb(mb)
    }

    /// Encendida mientras no se apague (CA-65.8).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn check_languages(&self) -> Result<bool, SettingsError> {
        Ok(self.0.check_languages()?.unwrap_or(true))
    }

    /// Guarda si se comprueba solo el idioma de las fuentes.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_check_languages(&self, on: bool) -> Result<(), SettingsError> {
        self.0.set_check_languages(on)
    }

    /// Si se prueban solas las primeras fuentes. Apagado mientras no se pida (CA-122.1).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn test_sources(&self) -> Result<bool, SettingsError> {
        Ok(self.0.test_sources()?.unwrap_or(false))
    }

    /// Guarda si se prueban solas las primeras fuentes.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_test_sources(&self, on: bool) -> Result<(), SettingsError> {
        self.0.set_test_sources(on)
    }

    /// Si las que no cargan van al final de la lista. Encendido mientras no se apague (CA-124.1).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn discard_silent(&self) -> Result<bool, SettingsError> {
        Ok(self.0.discard_silent()?.unwrap_or(true))
    }

    /// Guarda si las que no cargan van al final de la lista.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_discard_silent(&self, on: bool) -> Result<(), SettingsError> {
        self.0.set_discard_silent(on)
    }

    /// Cuántas fuentes se prueban solas, de 1 a [`MAX_TEST_COUNT`] (CA-122.10).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn test_count(&self) -> Result<u32, SettingsError> {
        let count = self.0.test_count()?.unwrap_or(DEFAULT_TEST_COUNT);
        Ok(count.clamp(1, MAX_TEST_COUNT))
    }

    /// Guarda cuántas fuentes se prueban solas.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_test_count(&self, count: u32) -> Result<(), SettingsError> {
        self.0.set_test_count(count.clamp(1, MAX_TEST_COUNT))
    }

    /// Apagado mientras la persona no lo pida (CA-07.5).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn torrents_always_on(&self) -> Result<bool, SettingsError> {
        Ok(self.0.torrents_always_on()?.unwrap_or(false))
    }

    /// Guarda si el motor de torrents se enciende solo al abrir.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_torrents_always_on(&self, on: bool) -> Result<(), SettingsError> {
        self.0.set_torrents_always_on(on)
    }

    /// Encendido mientras no se apague (CA-61.1).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn languages(&self) -> Result<bool, SettingsError> {
        Ok(self.0.languages()?.unwrap_or(true))
    }

    /// Guarda si se usa todo lo del idioma de audio y subtítulos.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_languages(&self, on: bool) -> Result<(), SettingsError> {
        self.0.set_languages(on)
    }

    /// Encendido mientras no se apague (CA-102.1).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn skip_intros(&self) -> Result<bool, SettingsError> {
        Ok(self.0.skip_intros()?.unwrap_or(true))
    }

    /// Guarda si se ofrece omitir las intros.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_skip_intros(&self, on: bool) -> Result<(), SettingsError> {
        self.0.set_skip_intros(on)
    }

    /// Encendido mientras no se apague (CA-107.2).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn live_avatar(&self) -> Result<bool, SettingsError> {
        Ok(self.0.live_avatar()?.unwrap_or(true))
    }

    /// Guarda si se anima el avatar de la barra.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_live_avatar(&self, on: bool) -> Result<(), SettingsError> {
        self.0.set_live_avatar(on)
    }

    /// Si el reproductor ofrece el monitor de recursos (HU-119). Apagado mientras no se encienda.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn resource_monitor(&self) -> Result<bool, SettingsError> {
        Ok(self.0.resource_monitor()?.unwrap_or(false))
    }

    /// Guarda si el reproductor ofrece el monitor de recursos.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_resource_monitor(&self, on: bool) -> Result<(), SettingsError> {
        self.0.set_resource_monitor(on)
    }

    /// Cómo se muestra el vídeo desde que se abra la aplicación (HU-120).
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn video_path(&self) -> Result<VideoPath, SettingsError> {
        Ok(self.0.video_path()?.unwrap_or_default())
    }

    /// Guarda cómo se muestra el vídeo.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_video_path(&self, path: VideoPath) -> Result<(), SettingsError> {
        self.0.set_video_path(path)
    }

    /// Lo que el perfil eligió en «Elegir fuente»; `None` si no ha guardado nada.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn source_prefs(&self, profile: ProfileId) -> Result<Option<SourcePrefs>, SettingsError> {
        self.0.source_prefs(profile)
    }

    /// Guarda lo que el perfil eligió en «Elegir fuente».
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn set_source_prefs(
        &self,
        profile: ProfileId,
        prefs: SourcePrefs,
    ) -> Result<(), SettingsError> {
        self.0.set_source_prefs(profile, prefs)
    }

    /// Si a `profile` hay que preguntarle su idioma (CA-66.7): no tiene audio ni subtítulos y no
    /// ha guardado nada de las fuentes. Quien conteste «Sin preferencia» queda anotado con
    /// `set_source_prefs`.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si falla el almacenamiento.
    pub fn never_chose(&self, profile: &Profile) -> Result<bool, SettingsError> {
        Ok(profile.preferences == Preferences::default()
            && self.0.source_prefs(profile.id)?.is_none())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    pub(crate) struct MemoryStore {
        mode: Mutex<Option<DisplayMode>>,
        cache_gb: Mutex<Option<u32>>,
        image_mb: Mutex<Option<u32>>,
        check: Mutex<Option<bool>>,
        always_on: Mutex<Option<bool>>,
        languages: Mutex<Option<bool>>,
        sources: Mutex<Vec<(ProfileId, SourcePrefs)>>,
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

        // Lo prueba el adaptador, en `infra-store`.
        fn nav_place(&self) -> Result<Option<NavPlace>, SettingsError> {
            Ok(None)
        }

        fn set_nav_place(&self, _: NavPlace) -> Result<(), SettingsError> {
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

        fn torrents_always_on(&self) -> Result<Option<bool>, SettingsError> {
            if self.fail {
                return Err(SettingsError::Storage("sin acceso".into()));
            }
            Ok(*self.always_on.lock().unwrap())
        }

        fn set_torrents_always_on(&self, on: bool) -> Result<(), SettingsError> {
            *self.always_on.lock().unwrap() = Some(on);
            Ok(())
        }

        fn languages(&self) -> Result<Option<bool>, SettingsError> {
            Ok(*self.languages.lock().unwrap())
        }

        fn set_languages(&self, on: bool) -> Result<(), SettingsError> {
            *self.languages.lock().unwrap() = Some(on);
            Ok(())
        }

        // Lo prueba el adaptador, en `infra-store`.
        fn skip_intros(&self) -> Result<Option<bool>, SettingsError> {
            Ok(None)
        }

        fn set_skip_intros(&self, _: bool) -> Result<(), SettingsError> {
            Ok(())
        }

        // También.
        fn test_sources(&self) -> Result<Option<bool>, SettingsError> {
            Ok(None)
        }

        fn set_test_sources(&self, _: bool) -> Result<(), SettingsError> {
            Ok(())
        }

        // También.
        fn discard_silent(&self) -> Result<Option<bool>, SettingsError> {
            Ok(None)
        }

        fn set_discard_silent(&self, _: bool) -> Result<(), SettingsError> {
            Ok(())
        }

        // También.
        fn test_count(&self) -> Result<Option<u32>, SettingsError> {
            Ok(None)
        }

        fn set_test_count(&self, _: u32) -> Result<(), SettingsError> {
            Ok(())
        }

        // También.
        fn live_avatar(&self) -> Result<Option<bool>, SettingsError> {
            Ok(None)
        }

        fn set_live_avatar(&self, _: bool) -> Result<(), SettingsError> {
            Ok(())
        }

        // También.
        fn resource_monitor(&self) -> Result<Option<bool>, SettingsError> {
            Ok(None)
        }

        fn set_resource_monitor(&self, _: bool) -> Result<(), SettingsError> {
            Ok(())
        }

        // También.
        fn video_path(&self) -> Result<Option<VideoPath>, SettingsError> {
            Ok(None)
        }

        fn set_video_path(&self, _: VideoPath) -> Result<(), SettingsError> {
            Ok(())
        }

        fn source_prefs(&self, profile: ProfileId) -> Result<Option<SourcePrefs>, SettingsError> {
            Ok(self
                .sources
                .lock()
                .unwrap()
                .iter()
                .rfind(|(id, _)| *id == profile)
                .map(|(_, prefs)| prefs.clone()))
        }

        fn set_source_prefs(
            &self,
            profile: ProfileId,
            prefs: SourcePrefs,
        ) -> Result<(), SettingsError> {
            self.sources.lock().unwrap().push((profile, prefs));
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
        let broken = torrents(broken);
        assert!(!broken.auto_check());
        // Sin poder leer el consentimiento guardado, se vuelve a preguntar (CA-07.6).
        assert!(!broken.always_on());
        assert!(!on.always_on());
        on.set_always_on(true).unwrap();
        assert!(on.always_on());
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
    fn only_a_profile_that_chose_nothing_is_asked_for_its_language() {
        use domain::AudioPreference;
        let settings = ManageSettings::new(Arc::new(MemoryStore::default()));
        let profile = |id, preferences| Profile {
            id: ProfileId(id),
            name: "Ana".into(),
            preferences,
        };
        let fresh = profile(1, Preferences::default());
        assert_eq!(settings.never_chose(&fresh), Ok(true));
        for preferences in [
            Preferences {
                audio: Some(AudioPreference::Original),
                subtitles: None,
            },
            Preferences {
                audio: None,
                subtitles: Some(Language::English),
            },
        ] {
            assert_eq!(settings.never_chose(&profile(1, preferences)), Ok(false));
        }
        // «Sin preferencia» también es contestar.
        settings
            .set_source_prefs(fresh.id, SourcePrefs::default())
            .unwrap();
        assert_eq!(settings.never_chose(&fresh), Ok(false));
        let other = profile(2, Preferences::default());
        assert_eq!(settings.never_chose(&other), Ok(true));
    }

    #[test]
    fn without_a_chosen_tab_the_audio_of_the_profile_rules() {
        let french = Language::Other(*b"fra");
        let follows = SourcePrefs::default();
        assert_eq!(follows.clone().shown(None), SourceTab::All);
        assert_eq!(
            follows.clone().shown(Some(french)),
            SourceTab::language(french)
        );
        let all = SourcePrefs {
            tab: Some(SourceTab::All),
        };
        assert_eq!(all.shown(Some(french)), SourceTab::All);
        let spanish = SourcePrefs {
            tab: Some(SourceTab::Languages(vec![
                Language::SpanishSpain,
                Language::Spanish,
                french,
            ])),
        };
        assert_eq!(
            spanish.shown(None).languages(),
            [Language::SpanishSpain, Language::SpanishLatam, french]
        );
        assert_eq!(
            follows.shown(Some(Language::Spanish)).languages(),
            Language::SPANISH_VARIANTS
        );
        let both = SourceTab::language(french).toggled(Language::English);
        assert_eq!(both.languages(), [french, Language::English]);
        assert_eq!(both.toggled(french), SourceTab::language(Language::English));
        assert_eq!(
            both.toggled(french).toggled(Language::English),
            SourceTab::All
        );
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
