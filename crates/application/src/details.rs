//! Metadatos de los títulos: el puerto del proveedor, las fichas y los episodios.

use crate::browse::{BrowseCatalog, has_card_metadata};
use domain::{Episode, Season, Title, TitleDetails, TitleKind};

/// Error de un proveedor de metadatos, sin detalles del proveedor concreto.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MetadataError {
    /// La clave no vale o falta.
    #[error("el proveedor de metadatos rechazó la clave de acceso")]
    Unauthorized,
    /// No hay conexión con el proveedor. Lleva el motivo.
    #[error("sin conexión con el proveedor de metadatos: {0}")]
    Offline(String),
    /// El proveedor respondió con un error o no se pudo completar la consulta. Lleva el motivo.
    #[error("no se pudo contactar al proveedor de metadatos: {0}")]
    Unavailable(String),
    /// La respuesta no tiene la forma esperada. Lleva el motivo.
    #[error("respuesta inválida del proveedor de metadatos: {0}")]
    InvalidResponse(String),
    /// Lo pedido no existe (404 o 410): repetirlo no sirve. Solo lo dan las imágenes.
    #[error("el proveedor de metadatos ya no tiene lo pedido")]
    NotFound,
}

/// Puerto de metadatos de películas y series (AD-07).
pub trait MetadataProvider: Send + Sync {
    /// Títulos que llenan la lista de `kind`.
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede consultar al proveedor o su respuesta no se entiende.
    fn list(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError>;
    /// Bytes de la imagen de un póster, a partir de `Title::poster`.
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede consultar al proveedor o su respuesta no se entiende.
    fn poster(&self, poster: &str) -> Result<Vec<u8>, MetadataError>;
    /// Identificador de IMDb del título `kind` con `tmdb_id`, que es el que entienden los
    /// addons (AD-23, AD-32). `None` si el proveedor no lo tiene.
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede consultar al proveedor o su respuesta no se entiende.
    fn imdb_id(&self, kind: TitleKind, tmdb_id: u64) -> Result<Option<String>, MetadataError>;
    /// Ficha del título. Las secciones que faltan se devuelven vacías.
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede consultar al proveedor o su respuesta no se entiende.
    fn details(&self, kind: TitleKind, id: u64) -> Result<TitleDetails, MetadataError>;
    /// Episodios de la temporada `season` de la serie `series_id` (AD-32).
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede consultar al proveedor o su respuesta no se entiende.
    fn episodes(&self, series_id: u64, season: u16) -> Result<Vec<Episode>, MetadataError>;
}

impl BrowseCatalog {
    /// Carga una ficha con las temporadas disponibles y las recomendaciones con tarjeta.
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede consultar al proveedor o su respuesta no se entiende.
    pub fn details(&self, kind: TitleKind, id: u64) -> Result<TitleDetails, MetadataError> {
        let mut details = self.provider.details(kind, id)?;
        prepare_seasons(&mut details.seasons);
        details.recommendations.retain(has_card_metadata);
        Ok(details)
    }

    /// Episodios de una temporada, por número. Un episodio sin nombre se llama
    /// «Episodio 3», con su número (AD-32).
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se puede consultar al proveedor o su respuesta no se entiende.
    pub fn episodes(&self, series: &Title, season: u16) -> Result<Vec<Episode>, MetadataError> {
        let mut episodes = self.provider.episodes(series.id, season)?;
        for episode in &mut episodes {
            let name = episode.name.trim();
            episode.name = if name.is_empty() {
                format!("Episodio {}", episode.number)
            } else {
                name.to_owned()
            };
        }
        episodes.sort_by_key(|e| e.number);
        Ok(episodes)
    }

    /// Los episodios anterior y siguiente a ese, si ya se emitieron. Pasan de una temporada
    /// regular a otra; los especiales (temporada 0) no salen de la suya.
    ///
    /// # Errors
    ///
    /// [`MetadataError`] si no se pueden leer los episodios de esa temporada. Un fallo al leer otra
    /// no es un error: falta ese vecino.
    pub fn around(
        &self,
        series: &Title,
        season: u16,
        number: u16,
    ) -> Result<(Option<Episode>, Option<Episode>), MetadataError> {
        let listed = self.episodes(series, season)?;
        if listed.is_empty() {
            return Ok((None, None));
        }
        let mut previous = listed.iter().rfind(|e| e.number < number).cloned();
        let mut next = listed.iter().find(|e| e.number > number).cloned();
        if season > 0 && (previous.is_none() || next.is_none()) {
            // Si falla lo de otra temporada, queda el vecino que ya se conoce.
            let regular: Vec<u16> = (self.details(series.kind, series.id).ok())
                .map(|details| details.seasons.iter().map(|s| s.number).collect())
                .unwrap_or_default();
            let beside = |number: Option<&u16>| {
                let number = *number.filter(|&&number| number > 0)?;
                self.episodes(series, number).ok()
            };
            if let Some(at) = regular.iter().position(|&n| n == season) {
                previous = previous.or_else(|| beside(regular.get(at.checked_sub(1)?))?.pop());
                next = next.or_else(|| beside(regular.get(at + 1))?.into_iter().next());
            }
        }
        let aired = |episode: &Episode| episode.aired;
        Ok((previous.filter(aired), next.filter(aired)))
    }
}

fn prepare_seasons(seasons: &mut Vec<Season>) {
    seasons.retain(|season| season.episode_count > 0);
    seasons.sort_by_key(|season| (season.number == 0, season.number));
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// Dos temporadas de dos episodios, un especial y una tercera sin emitir. Con `sheet` en
    /// falso la ficha falla.
    struct Show {
        sheet: bool,
    }

    impl MetadataProvider for Show {
        fn list(&self, _: TitleKind) -> Result<Vec<Title>, MetadataError> {
            Ok(vec![])
        }
        fn poster(&self, _: &str) -> Result<Vec<u8>, MetadataError> {
            Ok(vec![])
        }
        fn imdb_id(&self, _: TitleKind, _: u64) -> Result<Option<String>, MetadataError> {
            Ok(None)
        }
        fn details(&self, _: TitleKind, _: u64) -> Result<TitleDetails, MetadataError> {
            if !self.sheet {
                return Err(MetadataError::Unauthorized);
            }
            Ok(TitleDetails {
                title: series(),
                backdrop: None,
                genres: vec![],
                runtime_minutes: None,
                directors: vec![],
                cast: vec![],
                recommendations: vec![],
                season_count: None,
                seasons: (0..=3)
                    .map(|number| Season {
                        number,
                        name: String::new(),
                        episode_count: 2,
                    })
                    .collect(),
            })
        }
        fn episodes(&self, _: u64, season: u16) -> Result<Vec<Episode>, MetadataError> {
            Ok((1..=2)
                .map(|number| Episode {
                    season,
                    number,
                    name: String::new(),
                    runtime_minutes: None,
                    thumbnail: None,
                    aired: season < 3,
                })
                .collect())
        }
    }

    fn series() -> Title {
        Title {
            id: 1,
            kind: TitleKind::Series,
            name: "Serie".into(),
            year: None,
            synopsis: String::new(),
            poster: None,
            original_language: None,
        }
    }

    #[test]
    fn the_episodes_around_cross_regular_seasons_and_stop_at_what_has_not_aired() {
        let around = |sheet, season, number| {
            let catalog = BrowseCatalog::new(Arc::new(Show { sheet }));
            let (previous, next) = catalog.around(&series(), season, number).unwrap();
            let at = |episode: Option<Episode>| episode.map(|e| (e.season, e.number));
            (at(previous), at(next))
        };
        assert_eq!(around(true, 1, 1), (None, Some((1, 2))));
        assert_eq!(around(true, 1, 2), (Some((1, 1)), Some((2, 1))));
        assert_eq!(around(true, 2, 1), (Some((1, 2)), Some((2, 2))));
        assert_eq!(around(true, 2, 2), (Some((2, 1)), None));
        assert_eq!(around(true, 0, 2), (Some((0, 1)), None));
        assert_eq!(around(false, 1, 2), (Some((1, 1)), None));
    }
}
