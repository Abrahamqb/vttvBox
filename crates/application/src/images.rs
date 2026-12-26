//! Imágenes de catálogo guardadas en el dispositivo (HU-49, AD-84).

use crate::{ManageSettings, SettingsError};
use std::sync::Arc;

/// Espacios que se ofrecen para las imágenes, en MB.
pub const IMAGE_CHOICES_MB: [u32; 4] = [128, 256, 512, 1024];
const DEFAULT_IMAGE_MB: u32 = 512;

/// Puerto de las imágenes guardadas. No da errores: sin ella, la imagen se descarga.
pub trait ImageCache: Send + Sync {
    /// Bytes de la imagen de esa dirección, o `None` si no está guardada.
    fn get(&self, url: &str) -> Option<Vec<u8>>;
    /// Si está guardada, sin leerla.
    fn has(&self, _url: &str) -> bool {
        false
    }
    /// Guarda la imagen de esa dirección.
    fn put(&self, url: &str, bytes: &[u8]);
    /// Cambia el tope y borra en el momento lo que sobre. Puede tardar: toca el disco.
    fn set_limit(&self, bytes: u64);
}

/// Espacio elegido para las imágenes, recordado en las preferencias del dispositivo.
#[derive(Clone)]
pub struct ImageSpace {
    cache: Arc<dyn ImageCache>,
    settings: ManageSettings,
}

impl ImageSpace {
    /// Aplica a `cache` el espacio recordado en `settings`. Toca el disco.
    pub fn new(cache: Arc<dyn ImageCache>, settings: ManageSettings) -> Self {
        let space = Self { cache, settings };
        space.apply();
        space
    }

    /// Las imágenes guardadas, para pasárselas a quien las usa.
    pub fn cache(&self) -> Arc<dyn ImageCache> {
        self.cache.clone()
    }

    /// Borra las guardadas y no guarda más hasta [`ImageSpace::apply`].
    pub(crate) fn clear(&self) {
        self.cache.set_limit(0);
    }

    /// Aplica el espacio elegido.
    pub(crate) fn apply(&self) {
        self.cache.set_limit(bytes(self.mb()));
    }

    /// El espacio guardado, o el inicial si no hay ninguno que se ofrezca.
    pub fn mb(&self) -> u32 {
        self.settings
            .image_mb()
            .ok()
            .flatten()
            .filter(|mb| IMAGE_CHOICES_MB.contains(mb))
            .unwrap_or(DEFAULT_IMAGE_MB)
    }

    /// Si no se puede guardar, no cambia nada.
    ///
    /// # Errors
    ///
    /// [`SettingsError::Storage`] si no se puede guardar la preferencia.
    pub fn set_mb(&self, mb: u32) -> Result<(), SettingsError> {
        self.settings.set_image_mb(mb)?;
        self.cache.set_limit(bytes(mb));
        Ok(())
    }
}

fn bytes(mb: u32) -> u64 {
    u64::from(mb) << 20
}
