//! Proveedor elegido y equivalencias entre identificadores de TMDB e IMDb (HU-46).

use crate::{
    SqliteStore,
    library::{kind_key, read_title},
};
use application::{MetadataSource, MetadataStore, SettingsError};
use domain::TitleKind;
use rusqlite::OptionalExtension;

fn storage(error: impl std::fmt::Display) -> SettingsError {
    SettingsError::Storage(error.to_string())
}

impl MetadataStore for SqliteStore {
    fn source(&self) -> Result<MetadataSource, SettingsError> {
        let source: Option<String> = self
            .conn()
            .map_err(storage)?
            .query_row(
                "SELECT value FROM settings WHERE key = 'metadata_source'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(storage)?;
        Ok(match source.as_deref() {
            Some("tmdb") => MetadataSource::Tmdb,
            _ => MetadataSource::Cinemeta,
        })
    }

    fn select(&self, source: MetadataSource) -> Result<(), SettingsError> {
        self.save_setting(
            "metadata_source",
            match source {
                MetadataSource::Cinemeta => "cinemeta",
                MetadataSource::Tmdb => "tmdb",
            },
        )
    }

    fn lookup(&self, kind: TitleKind, id: u64) -> Result<Option<String>, SettingsError> {
        self.conn()
            .map_err(storage)?
            .query_row(
                "SELECT imdb_id FROM metadata_ids WHERE kind=?1 AND title_id=?2",
                (kind_key(kind), id.to_string()),
                |row| row.get(0),
            )
            .optional()
            .map_err(storage)
    }

    fn id_for(&self, kind: TitleKind, imdb: &str) -> Result<Option<u64>, SettingsError> {
        let id: Option<String> = self
            .conn()
            .map_err(storage)?
            .query_row(
                "SELECT title_id FROM metadata_ids WHERE kind=?1 AND imdb_id=?2",
                (kind_key(kind), imdb),
                |row| row.get(0),
            )
            .optional()
            .map_err(storage)?;
        id.map(|id| id.parse().map_err(storage)).transpose()
    }

    fn saved_name(&self, kind: TitleKind, id: u64) -> Result<Option<String>, SettingsError> {
        self.conn()
            .map_err(storage)?
            .query_row(
                "SELECT name FROM library_entries WHERE title_kind=?1 AND title_id=?2
                 UNION ALL SELECT name FROM collection_titles WHERE title_kind=?1 AND title_id=?2
                 UNION ALL SELECT name FROM playback_progress WHERE title_kind=?1 AND title_id=?2
                 LIMIT 1",
                (kind_key(kind), id.to_string()),
                |row| row.get(0),
            )
            .optional()
            .map_err(storage)
    }

    fn saved_by_poster(&self, poster: &str) -> Result<Option<(TitleKind, u64)>, SettingsError> {
        self.conn()
            .map_err(storage)?
            .query_row(
                "SELECT title_kind, title_id, name, poster FROM library_entries WHERE poster=?1
                 UNION ALL SELECT title_kind, title_id, name, poster FROM collection_titles WHERE poster=?1
                 UNION ALL SELECT title_kind, title_id, name, poster FROM playback_progress WHERE poster=?1
                 LIMIT 1",
                [poster],
                read_title,
            )
            .optional()
            .map(|title| title.map(|title| (title.kind, title.id)))
            .map_err(storage)
    }

    fn remember(&self, kind: TitleKind, id: u64, imdb: &str) -> Result<bool, SettingsError> {
        let changed = self
            .conn()
            .map_err(storage)?
            .execute(
                "INSERT INTO metadata_ids VALUES (?1,?2,?3) ON CONFLICT DO NOTHING",
                (kind_key(kind), id.to_string(), imdb),
            )
            .map_err(storage)?;
        Ok(changed == 1 || self.lookup(kind, id)?.as_deref() == Some(imdb))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use application::{LibraryList, LibraryStore, ProfileStore, SavedTitle};
    use domain::TitleKind::{Movie, Series};

    #[test]
    fn a_saved_title_is_found_by_its_identity_and_cover_without_crossing_types() {
        crate::tests::with_temp_db("metadata-saved", |path| {
            let db = SqliteStore::open(path).unwrap();
            let profile = db.insert("Ana").unwrap().id;
            let saved = SavedTitle {
                kind: Movie,
                id: 238,
                name: "El padrino".into(),
                poster: Some("https://image.tmdb.org/t/p/w342/a.jpg".into()),
            };
            db.add(profile, LibraryList::Favorites, &saved).unwrap();
            assert_eq!(db.saved_name(Movie, 238).unwrap(), Some(saved.name.clone()));
            assert_eq!(db.saved_name(Series, 238).unwrap(), None);
            assert_eq!(
                db.saved_by_poster(saved.poster.as_deref().unwrap())
                    .unwrap(),
                Some((Movie, 238))
            );
            assert_eq!(db.saved_by_poster("otra").unwrap(), None);
        });
    }

    #[test]
    fn preference_and_ids_survive_reopening_without_confusing_types_or_episodes() {
        crate::tests::with_temp_db("metadata", |path| {
            let db = SqliteStore::open(path).unwrap();
            assert_eq!(db.source().unwrap(), MetadataSource::Cinemeta);
            db.select(MetadataSource::Tmdb).unwrap();
            assert!(db.remember(Movie, 42, "tt0000001").unwrap());
            assert!(db.remember(Series, 42, "tt0000002").unwrap());
            assert!(!db.remember(Movie, 42, "tt0000003").unwrap());
            assert!(!db.remember(Movie, 43, "tt0000001").unwrap());
            drop(db);
            let db = SqliteStore::open(path).unwrap();
            assert_eq!(db.source().unwrap(), MetadataSource::Tmdb);
            db.select(MetadataSource::Cinemeta).unwrap();
            assert_eq!(db.lookup(Movie, 42).unwrap().as_deref(), Some("tt0000001"));
            assert_eq!(db.lookup(Series, 42).unwrap().as_deref(), Some("tt0000002"));
            assert_eq!(db.lookup(Movie, 43).unwrap(), None);
            assert_eq!(db.id_for(Series, "tt0000002").unwrap(), Some(42));
            assert_eq!(db.id_for(Movie, "tt0000002").unwrap(), None);
        });
    }
}
