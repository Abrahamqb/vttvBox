//! Persistencia local del progreso de reproducción (HU-25).

use crate::{
    SqliteStore,
    library::{kind_key, read_title},
};
use application::{ProgressEntry, ProgressError, ProgressStore};
use domain::{ProfileId, TitleKind};

impl ProgressStore for SqliteStore {
    fn save(&self, profile: ProfileId, entry: &ProgressEntry) -> Result<(), ProgressError> {
        self.conn()
            .map_err(storage)?
            .execute(
                "INSERT INTO playback_progress (
                     profile_id, title_kind, title_id, name, poster, season, episode,
                     position_secs, duration_secs, updated_at_ms, watched, source
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
                 ON CONFLICT DO UPDATE SET
                     name = excluded.name, poster = excluded.poster,
                     position_secs = excluded.position_secs, duration_secs = excluded.duration_secs,
                     updated_at_ms = excluded.updated_at_ms,
                     watched = watched OR excluded.watched, source = excluded.source
                 WHERE excluded.updated_at_ms >= playback_progress.updated_at_ms",
                (
                    profile.0,
                    kind_key(entry.title.kind),
                    entry.title.id.to_string(),
                    &entry.title.name,
                    &entry.title.poster,
                    entry.season,
                    entry.episode,
                    entry.position_secs,
                    entry.duration_secs,
                    entry.updated_at_ms,
                    entry.watched,
                    &entry.source,
                ),
            )
            .map_err(storage)?;
        Ok(())
    }

    fn list(&self, profile: ProfileId) -> Result<Vec<ProgressEntry>, ProgressError> {
        let conn = self.conn().map_err(storage)?;
        let mut stmt = conn
            .prepare(
                "SELECT title_kind, title_id, name, poster, season, episode,
                        position_secs, duration_secs, updated_at_ms, watched, source
                 FROM playback_progress WHERE profile_id = ?1
                 ORDER BY updated_at_ms DESC, rowid DESC",
            )
            .map_err(storage)?;
        let rows = stmt
            .query_map([profile.0], |row| {
                Ok(ProgressEntry {
                    title: read_title(row)?,
                    season: row.get(4)?,
                    episode: row.get(5)?,
                    position_secs: row.get(6)?,
                    duration_secs: row.get(7)?,
                    updated_at_ms: row.get(8)?,
                    watched: row.get(9)?,
                    source: row.get(10)?,
                })
            })
            .map_err(storage)?;
        rows.collect::<Result<_, _>>().map_err(storage)
    }

    fn remove(
        &self,
        profile: ProfileId,
        kind: TitleKind,
        id: u64,
        season: Option<u16>,
        episode: Option<u16>,
    ) -> Result<(), ProgressError> {
        self.conn()
            .map_err(storage)?
            .execute(
                "DELETE FROM playback_progress
                 WHERE profile_id = ?1 AND title_kind = ?2 AND title_id = ?3
                   AND coalesce(season, -1) = coalesce(?4, -1)
                   AND coalesce(episode, -1) = coalesce(?5, -1)",
                (profile.0, kind_key(kind), id.to_string(), season, episode),
            )
            .map_err(storage)?;
        Ok(())
    }
}

fn storage(error: impl std::fmt::Display) -> ProgressError {
    ProgressError::Storage(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::with_temp_db;
    use application::{ManageProgress, ProfileStore, SavedTitle};
    use std::sync::Arc;

    #[test]
    fn saves_latest_position_and_lists_both_views_by_date_after_reopening() {
        with_temp_db("progress-order", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            let profile = store.insert("Ana").unwrap().id;
            let progress = ManageProgress::new(store.clone());
            let movie = ProgressEntry {
                title: SavedTitle {
                    kind: TitleKind::Movie,
                    id: u64::MAX,
                    name: "Película".into(),
                    poster: Some("https://example.com/poster.jpg".into()),
                },
                season: None,
                episode: None,
                position_secs: 30.0,
                duration_secs: Some(100.0),
                updated_at_ms: 300,
                watched: false,
                source: None,
            };
            let first = ProgressEntry {
                title: SavedTitle {
                    kind: TitleKind::Series,
                    name: "Serie".into(),
                    poster: None,
                    ..movie.title.clone()
                },
                season: Some(0),
                episode: Some(1),
                updated_at_ms: 100,
                ..movie.clone()
            };
            let second = ProgressEntry {
                episode: Some(2),
                position_secs: 90.0,
                updated_at_ms: 250,
                watched: true,
                ..first.clone()
            };
            let third = ProgressEntry {
                season: Some(1),
                position_secs: 95.0,
                updated_at_ms: 350,
                watched: true,
                ..first.clone()
            };
            let updated_movie = ProgressEntry {
                position_secs: 40.0,
                source: Some("huella".into()),
                updated_at_ms: 400,
                ..movie.clone()
            };
            assert!(progress.continue_watching(profile).unwrap().is_empty());
            assert!(progress.history(profile).unwrap().is_empty());
            for entry in [&movie, &third, &second, &first, &updated_movie, &movie] {
                progress.save(profile, entry).unwrap();
            }
            let conn = store.conn().unwrap();
            let stmt = conn.prepare("SELECT * FROM playback_progress").unwrap();
            assert_eq!(
                stmt.column_names().collect::<Vec<_>>(),
                [
                    "profile_id",
                    "title_kind",
                    "title_id",
                    "name",
                    "poster",
                    "season",
                    "episode",
                    "position_secs",
                    "duration_secs",
                    "updated_at_ms",
                    "watched",
                    "source",
                ]
            );
            drop(stmt);
            drop(conn);
            drop(progress);
            drop(store);

            let progress = ManageProgress::new(Arc::new(SqliteStore::open(path).unwrap()));
            assert_eq!(
                progress.continue_watching(profile).unwrap(),
                [updated_movie, first.clone()]
            );
            assert_eq!(progress.history(profile).unwrap(), [third.clone(), second]);
            progress
                .remove(profile, TitleKind::Movie, movie.title.id, None, None)
                .unwrap();
            progress
                .remove(profile, TitleKind::Series, third.title.id, Some(0), Some(2))
                .unwrap();
            assert_eq!(progress.continue_watching(profile).unwrap(), [first]);
            assert_eq!(progress.history(profile).unwrap(), [third]);
        });
    }

    #[test]
    fn rewatching_and_stopping_early_keeps_the_title_in_history() {
        with_temp_db("progress-rewatch", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            let profile = store.insert("Ana").unwrap().id;
            let progress = ManageProgress::new(store);
            let seen = ProgressEntry {
                title: SavedTitle {
                    kind: TitleKind::Movie,
                    id: 1,
                    name: "Película".into(),
                    poster: None,
                },
                season: None,
                episode: None,
                position_secs: 95.0,
                duration_secs: Some(100.0),
                updated_at_ms: 1,
                watched: false,
                source: None,
            };
            let rewatch = ProgressEntry {
                position_secs: 10.0,
                updated_at_ms: 2,
                ..seen.clone()
            };
            progress.save(profile, &seen).unwrap();
            progress.save(profile, &rewatch).unwrap();
            let expected = ProgressEntry {
                watched: true,
                ..rewatch
            };
            assert_eq!(
                progress.history(profile).unwrap().as_slice(),
                std::slice::from_ref(&expected)
            );
            assert_eq!(progress.continue_watching(profile).unwrap(), [expected]);
        });
    }

    #[test]
    fn isolates_progress_by_profile_and_cascades_only_the_deleted_profile() {
        with_temp_db("progress-profiles", |path| {
            let store = SqliteStore::open(path).unwrap();
            let ana = store.insert("Ana").unwrap().id;
            let luis = store.insert("Luis").unwrap().id;
            let entry = ProgressEntry {
                title: SavedTitle {
                    kind: TitleKind::Movie,
                    id: 1,
                    name: "Película".into(),
                    poster: None,
                },
                season: None,
                episode: None,
                position_secs: 50.0,
                duration_secs: None,
                updated_at_ms: 100,
                watched: false,
                source: None,
            };
            store.save(ana, &entry).unwrap();
            assert!(ProgressStore::list(&store, luis).unwrap().is_empty());
            store.save(luis, &entry).unwrap();
            ProgressStore::remove(&store, ana, entry.title.kind, entry.title.id, None, None)
                .unwrap();
            assert!(ProgressStore::list(&store, ana).unwrap().is_empty());
            assert_eq!(
                ProgressStore::list(&store, luis).unwrap().as_slice(),
                std::slice::from_ref(&entry)
            );
            store.save(ana, &entry).unwrap();
            drop(store);

            let store = SqliteStore::open(path).unwrap();
            store.delete(ana).unwrap();
            assert!(ProgressStore::list(&store, ana).unwrap().is_empty());
            assert!(matches!(
                store.save(ana, &entry),
                Err(ProgressError::Storage(_))
            ));
            assert_eq!(ProgressStore::list(&store, luis).unwrap(), [entry]);
        });
    }
}
