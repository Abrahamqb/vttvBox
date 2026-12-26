//! Progreso de reproducción e historial por perfil (HU-25).

use crate::SavedTitle;
use domain::{ProfileId, TitleKind};
use std::sync::Arc;

/// Hasta dónde vio un perfil una película o un episodio.
#[derive(Debug, Clone, PartialEq)]
pub struct ProgressEntry {
    /// Datos de su tarjeta.
    pub title: SavedTitle,
    /// Temporada del episodio; `None` en una película.
    pub season: Option<u16>,
    /// Número del episodio; `None` en una película.
    pub episode: Option<u16>,
    /// Posición guardada, en segundos.
    pub position_secs: f64,
    /// Duración total en segundos, si se conocía.
    pub duration_secs: Option<f64>,
    /// Fecha de la posición guardada, en milisegundos desde el epoch Unix.
    pub updated_at_ms: i64,
    /// Se llegó alguna vez al 90 %. Pegajosa: volver a ver y parar pronto no la quita (AD-56).
    pub watched: bool,
    /// Huella de la fuente con la que se vio (`ReadSource::fingerprint`), no su dirección.
    pub source: Option<String>,
}

impl ProgressEntry {
    /// Si la posición guardada llega al 90 % de la duración. A diferencia de `watched`, mira solo
    /// la última posición.
    pub fn is_watched(&self) -> bool {
        self.duration_secs
            .is_some_and(|duration| self.position_secs >= duration * 0.90)
    }
}

/// Error del progreso de reproducción.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProgressError {
    /// La posición o la duración no son números válidos.
    #[error("la posición o la duración de reproducción no es válida")]
    InvalidTiming,
    /// Falló el almacenamiento del dispositivo. Lleva el motivo.
    #[error("no se pudo leer o guardar el progreso: {0}")]
    Storage(String),
}

/// Puerto de almacenamiento del progreso.
pub trait ProgressStore: Send + Sync {
    /// Guarda una sola entrada por perfil, tipo, título, temporada y episodio.
    /// Una actualización con fecha anterior conserva la entrada más reciente.
    ///
    /// # Errors
    ///
    /// [`ProgressError::Storage`] si falla el almacenamiento.
    fn save(&self, profile: ProfileId, entry: &ProgressEntry) -> Result<(), ProgressError>;

    /// Entradas del perfil, de la fecha más reciente a la más antigua.
    ///
    /// # Errors
    ///
    /// [`ProgressError::Storage`] si falla el almacenamiento.
    fn list(&self, profile: ProfileId) -> Result<Vec<ProgressEntry>, ProgressError>;

    /// Quitar una entrada ausente deja el perfil como está.
    ///
    /// # Errors
    ///
    /// [`ProgressError::Storage`] si falla el almacenamiento.
    fn remove(
        &self,
        profile: ProfileId,
        kind: TitleKind,
        id: u64,
        season: Option<u16>,
        episode: Option<u16>,
    ) -> Result<(), ProgressError>;
}

/// Caso de uso del progreso y del historial (HU-25).
#[derive(Clone)]
pub struct ManageProgress(Arc<dyn ProgressStore>);

impl ManageProgress {
    /// Crea el caso de uso sobre `store`.
    pub fn new(store: Arc<dyn ProgressStore>) -> Self {
        Self(store)
    }

    /// Guarda la entrada y la marca como vista si llega al 90 %.
    ///
    /// # Errors
    ///
    /// [`ProgressError::InvalidTiming`] si la posición es negativa o no finita, o la duración no es
    /// positiva y finita, y [`ProgressError::Storage`] si falla el almacenamiento.
    pub fn save(&self, profile: ProfileId, entry: &ProgressEntry) -> Result<(), ProgressError> {
        if !entry.position_secs.is_finite()
            || entry.position_secs < 0.0
            || entry
                .duration_secs
                .is_some_and(|duration| !duration.is_finite() || duration <= 0.0)
        {
            return Err(ProgressError::InvalidTiming);
        }
        let watched = entry.watched || entry.is_watched();
        self.0.save(
            profile,
            &ProgressEntry {
                watched,
                ..entry.clone()
            },
        )
    }

    /// Entradas a medias, de la más reciente a la más antigua.
    ///
    /// # Errors
    ///
    /// [`ProgressError::Storage`] si falla el almacenamiento.
    pub fn continue_watching(
        &self,
        profile: ProfileId,
    ) -> Result<Vec<ProgressEntry>, ProgressError> {
        let mut entries = self.0.list(profile)?;
        entries.retain(|entry| !entry.is_watched());
        Ok(entries)
    }

    /// Entradas que se llegaron a ver, de la más reciente a la más antigua.
    ///
    /// # Errors
    ///
    /// [`ProgressError::Storage`] si falla el almacenamiento.
    pub fn history(&self, profile: ProfileId) -> Result<Vec<ProgressEntry>, ProgressError> {
        let mut entries = self.0.list(profile)?;
        entries.retain(|entry| entry.watched);
        Ok(entries)
    }

    /// Entradas de un título: la de la película o las de sus episodios.
    ///
    /// # Errors
    ///
    /// [`ProgressError::Storage`] si falla el almacenamiento.
    pub fn for_title(
        &self,
        profile: ProfileId,
        kind: TitleKind,
        id: u64,
    ) -> Result<Vec<ProgressEntry>, ProgressError> {
        let mut entries = self.0.list(profile)?;
        entries.retain(|entry| entry.title.kind == kind && entry.title.id == id);
        Ok(entries)
    }

    /// Quita una entrada. Si no estaba, no cambia nada.
    ///
    /// # Errors
    ///
    /// [`ProgressError::Storage`] si falla el almacenamiento.
    pub fn remove(
        &self,
        profile: ProfileId,
        kind: TitleKind,
        id: u64,
        season: Option<u16>,
        episode: Option<u16>,
    ) -> Result<(), ProgressError> {
        self.0.remove(profile, kind, id, season, episode)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct StoreDouble(Mutex<Vec<(ProfileId, ProgressEntry)>>);

    impl ProgressStore for StoreDouble {
        fn save(&self, profile: ProfileId, entry: &ProgressEntry) -> Result<(), ProgressError> {
            let mut rows = self.0.lock().unwrap();
            if let Some((_, previous)) = rows.iter_mut().find(|(owner, previous)| {
                *owner == profile
                    && previous.title.kind == entry.title.kind
                    && previous.title.id == entry.title.id
                    && previous.season == entry.season
                    && previous.episode == entry.episode
            }) {
                if previous.updated_at_ms <= entry.updated_at_ms {
                    *previous = entry.clone();
                }
            } else {
                rows.push((profile, entry.clone()));
            }
            Ok(())
        }

        fn list(&self, profile: ProfileId) -> Result<Vec<ProgressEntry>, ProgressError> {
            let mut entries: Vec<_> = self
                .0
                .lock()
                .unwrap()
                .iter()
                .filter(|(owner, _)| *owner == profile)
                .map(|(_, entry)| entry.clone())
                .collect();
            entries.sort_by_key(|entry| std::cmp::Reverse(entry.updated_at_ms));
            Ok(entries)
        }

        fn remove(
            &self,
            profile: ProfileId,
            kind: TitleKind,
            id: u64,
            season: Option<u16>,
            episode: Option<u16>,
        ) -> Result<(), ProgressError> {
            self.0.lock().unwrap().retain(|(owner, entry)| {
                (
                    *owner,
                    entry.title.kind,
                    entry.title.id,
                    entry.season,
                    entry.episode,
                ) != (profile, kind, id, season, episode)
            });
            Ok(())
        }
    }

    fn episode() -> ProgressEntry {
        ProgressEntry {
            title: SavedTitle {
                kind: TitleKind::Series,
                id: 42,
                name: "Serie".into(),
                poster: None,
            },
            season: Some(0),
            episode: Some(1),
            position_secs: 90.0_f64.next_down(),
            duration_secs: Some(100.0),
            updated_at_ms: 1,
            watched: false,
            source: None,
        }
    }

    #[test]
    fn moves_an_episode_to_history_at_exactly_ninety_percent() {
        let progress = ManageProgress::new(Arc::new(StoreDouble::default()));
        let profile = ProfileId(1);
        let mut first = episode();
        let second = ProgressEntry {
            episode: Some(2),
            updated_at_ms: 2,
            ..first.clone()
        };
        progress.save(profile, &first).unwrap();
        progress.save(profile, &second).unwrap();
        assert_eq!(
            progress.continue_watching(profile).unwrap(),
            [second.clone(), first.clone()]
        );
        assert!(progress.history(profile).unwrap().is_empty());

        for (time, position) in [(3, 90.0), (4, 90.0_f64.next_up())] {
            first.position_secs = position;
            first.updated_at_ms = time;
            progress.save(profile, &first).unwrap();
            first.watched = true;
            assert_eq!(progress.history(profile).unwrap(), [first.clone()]);
            assert_eq!(
                progress.continue_watching(profile).unwrap().as_slice(),
                std::slice::from_ref(&second)
            );
        }

        progress
            .remove(
                profile,
                first.title.kind,
                first.title.id,
                first.season,
                first.episode,
            )
            .unwrap();
        assert!(progress.history(profile).unwrap().is_empty());
        assert_eq!(progress.continue_watching(profile).unwrap(), [second]);
    }

    #[test]
    fn accepts_unknown_duration_and_rejects_invalid_times() {
        let progress = ManageProgress::new(Arc::new(StoreDouble::default()));
        let profile = ProfileId(1);
        let entry = ProgressEntry {
            duration_secs: None,
            ..episode()
        };
        progress.save(profile, &entry).unwrap();
        for (position_secs, duration_secs) in [
            (f64::NAN, Some(100.0)),
            (f64::INFINITY, Some(100.0)),
            (-1.0, Some(100.0)),
            (5.0, Some(0.0)),
            (5.0, Some(f64::INFINITY)),
        ] {
            let invalid = ProgressEntry {
                position_secs,
                duration_secs,
                ..entry.clone()
            };
            assert_eq!(
                progress.save(profile, &invalid),
                Err(ProgressError::InvalidTiming)
            );
        }
        assert!(progress.history(profile).unwrap().is_empty());
        assert_eq!(progress.continue_watching(profile).unwrap(), [entry]);
    }
}
