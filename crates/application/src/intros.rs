//! Tiempos de las intros (HU-101, AD-145).

use crate::{MetadataError, StreamTarget};

/// Una intro dentro del vídeo, en segundos desde su principio.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Intro {
    /// Dónde empieza.
    pub start_secs: f64,
    /// Dónde termina.
    pub end_secs: f64,
}

/// Puerto del servicio que sabe dónde están las intros.
pub trait IntroFinder: Send + Sync {
    /// Intros de `target` en la versión que dura `duration_secs`. Vacío si no se conoce ninguna.
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede consultar el servicio o su respuesta no se entiende.
    fn find(&self, target: &StreamTarget, duration_secs: f64) -> Result<Vec<Intro>, MetadataError>;
}
