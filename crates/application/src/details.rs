use crate::browse::{BrowseCatalog, has_card_metadata};
use domain::{Episode, Season, Title, TitleDetails, TitleKind};

/// Error de un proveedor de metadatos, sin detalles del proveedor concreto.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MetadataError {
    #[error("el proveedor de metadatos rechazó la clave de acceso")]
    Unauthorized,
    #[error("no se pudo contactar al proveedor de metadatos: {0}")]
    Unavailable(String),
    #[error("respuesta inválida del proveedor de metadatos: {0}")]
    InvalidResponse(String),
}

/// Puerto de metadatos de películas y series (AD-07).
pub trait MetadataProvider: Send + Sync {
    /// Títulos que llenan la lista de `kind`.
    fn list(&self, kind: TitleKind) -> Result<Vec<Title>, MetadataError>;
    /// Bytes de la imagen de un póster, a partir de `Title::poster`.
    fn poster(&self, poster: &str) -> Result<Vec<u8>, MetadataError>;
    /// Identificador de IMDb del título `kind` con `tmdb_id`, que es el que entienden los
    /// addons (AD-23, AD-32). `None` si el proveedor no lo tiene.
    fn imdb_id(&self, kind: TitleKind, tmdb_id: u64) -> Result<Option<String>, MetadataError>;
    /// Ficha del título. Las secciones que faltan se devuelven vacías.
    fn details(&self, kind: TitleKind, id: u64) -> Result<TitleDetails, MetadataError>;
    /// Temporadas de la serie `series_id`, en el orden del proveedor (AD-32).
    fn seasons(&self, series_id: u64) -> Result<Vec<Season>, MetadataError>;
    /// Episodios de la temporada `season` de la serie `series_id` (AD-32).
    fn episodes(&self, series_id: u64, season: u16) -> Result<Vec<Episode>, MetadataError>;
}

impl BrowseCatalog {
    /// Carga una ficha con las temporadas disponibles y las recomendaciones con tarjeta.
    pub fn details(&self, kind: TitleKind, id: u64) -> Result<TitleDetails, MetadataError> {
        let mut details = self.provider.details(kind, id)?;
        prepare_seasons(&mut details.seasons);
        details.recommendations.retain(has_card_metadata);
        Ok(details)
    }

    /// Temporadas con episodios, en orden y con los especiales al final (AD-32).
    pub fn seasons(&self, series: &Title) -> Result<Vec<Season>, MetadataError> {
        let mut seasons = self.provider.seasons(series.id)?;
        prepare_seasons(&mut seasons);
        Ok(seasons)
    }

    /// Episodios de una temporada, por número. Un episodio sin nombre se llama
    /// "Episodio <n>" (AD-32).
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
}

fn prepare_seasons(seasons: &mut Vec<Season>) {
    seasons.retain(|season| season.episode_count > 0);
    seasons.sort_by_key(|season| (season.number == 0, season.number));
}
