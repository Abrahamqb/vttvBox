//! Inicio guardado en el dispositivo, para verlo al abrir sin esperar a la red (HU-49, AD-112).

use crate::browse::{BrowseCatalog, Catalog, Home, has_card_metadata};
use domain::TitleDetails;
use std::sync::Arc;

/// Lo último que mostró Inicio. De cada ficha solo se conserva lo que pinta Inicio: título, foto
/// de fondo, géneros y duración; lo demás vuelve vacío.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedHome {
    /// Listas de populares.
    pub popular: Catalog,
    /// Fichas de las que Inicio usa la foto de fondo y los datos.
    pub art: Vec<TitleDetails>,
}

/// Puerto del Inicio guardado. No da errores: sin él, Inicio espera a la red.
pub trait HomeCache: Send + Sync {
    /// Lo guardado, o `None` si no hay nada o no se puede leer.
    fn get(&self) -> Option<SavedHome>;
    /// Sustituye lo guardado por `home`.
    fn put(&self, home: &SavedHome);
}

impl BrowseCatalog {
    /// Guarda en `home` el último Inicio y lo ofrece al abrir.
    pub fn with_home(mut self, home: Arc<dyn HomeCache>) -> Self {
        self.home = Some(home);
        self
    }

    /// El último Inicio y sus fichas, sin usar la red. Toca el disco.
    pub fn saved_home(&self) -> Option<(Home, Vec<TitleDetails>)> {
        let SavedHome { mut popular, art } = self.home.as_ref()?.get()?;
        popular.movies.retain(has_card_metadata);
        popular.series.retain(has_card_metadata);
        let empty = popular.movies.is_empty() && popular.series.is_empty();
        (!empty).then(|| (Home::new(popular), art))
    }

    /// Reemplaza el Inicio guardado. Toca el disco.
    pub fn save_home(&self, home: &SavedHome) {
        if let Some(cache) = &self.home {
            cache.put(home);
        }
    }
}
