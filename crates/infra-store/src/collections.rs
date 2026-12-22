//! Adaptador SQLite de colecciones (HU-26).

use crate::{
    SqliteStore,
    library::{kind_key, read_title},
};
use application::{Collection, CollectionError, CollectionId, CollectionStore, SavedTitle};
use domain::{ProfileId, TitleKind};
use rusqlite::{
    Error,
    ffi::{SQLITE_CONSTRAINT_NOTNULL, SQLITE_CONSTRAINT_UNIQUE},
};

impl CollectionStore for SqliteStore {
    fn create(&self, profile: ProfileId, name: &str) -> Result<CollectionId, CollectionError> {
        self.conn()
            .map_err(storage)?
            .query_row(
                "INSERT INTO collections (profile_id, name) VALUES (?1, ?2) RETURNING id",
                (profile.0, name),
                |row| row.get(0).map(CollectionId),
            )
            .map_err(name_error)
    }

    fn rename(
        &self,
        profile: ProfileId,
        id: CollectionId,
        name: &str,
    ) -> Result<(), CollectionError> {
        let changed = self
            .conn()
            .map_err(storage)?
            .execute(
                "UPDATE collections SET name = ?3 WHERE profile_id = ?1 AND id = ?2",
                (profile.0, id.0, name),
            )
            .map_err(name_error)?;
        require_collection(changed)
    }

    fn delete(&self, profile: ProfileId, id: CollectionId) -> Result<(), CollectionError> {
        let changed = self
            .conn()
            .map_err(storage)?
            .execute(
                "DELETE FROM collections WHERE profile_id = ?1 AND id = ?2",
                (profile.0, id.0),
            )
            .map_err(storage)?;
        require_collection(changed)
    }

    fn list(&self, profile: ProfileId) -> Result<Vec<Collection>, CollectionError> {
        let conn = self.conn().map_err(storage)?;
        let mut stmt = conn.prepare(
            "SELECT id, name, (SELECT count(*) FROM collection_titles WHERE collection_id = collections.id)
             FROM collections WHERE profile_id = ?1 ORDER BY id",
        ).map_err(storage)?;
        let rows = stmt
            .query_map([profile.0], |row| {
                Ok(Collection {
                    id: CollectionId(row.get(0)?),
                    name: row.get(1)?,
                    title_count: row.get::<_, i64>(2)? as u64,
                })
            })
            .map_err(storage)?;
        rows.collect::<Result<_, _>>().map_err(storage)
    }

    fn add_title(
        &self,
        profile: ProfileId,
        id: CollectionId,
        title: &SavedTitle,
    ) -> Result<(), CollectionError> {
        self.conn()
            .map_err(storage)?
            .execute(
                "INSERT INTO collection_titles (collection_id, title_kind, title_id, name, poster)
             VALUES ((SELECT id FROM collections WHERE profile_id = ?1 AND id = ?2), ?3, ?4, ?5, ?6)
             ON CONFLICT(collection_id, title_kind, title_id) DO NOTHING",
                (
                    profile.0,
                    id.0,
                    kind_key(title.kind),
                    title.id.to_string(),
                    &title.name,
                    &title.poster,
                ),
            )
            .map_err(|error| match error {
                // Solo la subconsulta del id puede entregar NULL a una columna obligatoria.
                Error::SqliteFailure(code, _)
                    if code.extended_code.get() == SQLITE_CONSTRAINT_NOTNULL =>
                {
                    CollectionError::NotFound
                }
                error => storage(error),
            })?;
        Ok(())
    }

    fn remove_title(
        &self,
        profile: ProfileId,
        id: CollectionId,
        kind: TitleKind,
        title_id: u64,
    ) -> Result<(), CollectionError> {
        self.conn()
            .map_err(storage)?
            .execute(
                "DELETE FROM collection_titles
             WHERE collection_id = (SELECT id FROM collections WHERE profile_id = ?1 AND id = ?2)
               AND title_kind = ?3 AND title_id = ?4",
                (profile.0, id.0, kind_key(kind), title_id.to_string()),
            )
            .map_err(storage)?;
        Ok(())
    }

    fn list_titles(
        &self,
        profile: ProfileId,
        id: CollectionId,
    ) -> Result<Vec<SavedTitle>, CollectionError> {
        let conn = self.conn().map_err(storage)?;
        let mut stmt = conn
            .prepare(
                "SELECT title_kind, title_id, name, poster FROM collection_titles
             WHERE collection_id = (SELECT id FROM collections WHERE profile_id = ?1 AND id = ?2)
             ORDER BY id",
            )
            .map_err(storage)?;
        let rows = stmt
            .query_map((profile.0, id.0), read_title)
            .map_err(storage)?;
        rows.collect::<Result<_, _>>().map_err(storage)
    }
}

fn require_collection(changed: usize) -> Result<(), CollectionError> {
    if changed == 0 {
        return Err(CollectionError::NotFound);
    }
    Ok(())
}

fn name_error(error: Error) -> CollectionError {
    match error {
        Error::SqliteFailure(code, _) if code.extended_code.get() == SQLITE_CONSTRAINT_UNIQUE => {
            CollectionError::DuplicateName
        }
        error => storage(error),
    }
}

fn storage(error: impl std::fmt::Display) -> CollectionError {
    CollectionError::Storage(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::with_temp_db;
    use application::{
        LibraryList::{Favorites, Watchlist},
        LibraryStore, ManageCollections, ProfileStore,
    };
    use std::sync::Arc;

    #[test]
    fn names_are_unique_per_profile_using_unicode_case_folding() {
        with_temp_db("collection-names", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            let ana = store.insert("Ana").unwrap().id;
            let luis = store.insert("Luis").unwrap().id;
            let manage = ManageCollections::new(store);

            let first = manage.create(ana, "  Álbum ").unwrap();
            let second = manage.create(ana, "Cine").unwrap();
            let other = manage.create(luis, "álbum").unwrap();
            assert_eq!(
                manage.create(ana, "álbum"),
                Err(CollectionError::DuplicateName)
            );
            assert_eq!(
                manage.rename(ana, second, "ÁLBUM"),
                Err(CollectionError::DuplicateName)
            );
            manage.rename(ana, first, " ÁLBUM ").unwrap();
            assert_eq!(
                manage.list(ana).unwrap(),
                [
                    Collection {
                        id: first,
                        name: "ÁLBUM".into(),
                        title_count: 0
                    },
                    Collection {
                        id: second,
                        name: "Cine".into(),
                        title_count: 0
                    },
                ]
            );
            assert_eq!(manage.list(luis).unwrap()[0].id, other);
            manage.delete(ana, second).unwrap();
            assert_ne!(manage.create(ana, "Cine").unwrap(), second);
        });
    }

    #[test]
    fn titles_persist_in_insertion_order_and_are_isolated_from_other_lists() {
        with_temp_db("collection-titles", |path| {
            let store = SqliteStore::open(path).unwrap();
            let ana = store.insert("Ana").unwrap().id;
            let luis = store.insert("Luis").unwrap().id;
            let first = store.create(ana, "Estrenos").unwrap();
            let second = store.create(ana, "Clásicos").unwrap();
            let other = store.create(luis, "Estrenos").unwrap();
            let movie = SavedTitle {
                kind: TitleKind::Movie,
                id: u64::MAX,
                name: "Película".into(),
                poster: Some("https://example.com/poster.jpg".into()),
            };
            let series = SavedTitle {
                kind: TitleKind::Series,
                name: "Serie".into(),
                poster: None,
                ..movie.clone()
            };
            for collection in [first, second] {
                store.add_title(ana, collection, &movie).unwrap();
            }
            store.add_title(ana, first, &series).unwrap();
            store
                .add_title(
                    ana,
                    first,
                    &SavedTitle {
                        name: "Otro nombre".into(),
                        ..movie.clone()
                    },
                )
                .unwrap();
            store.add_title(luis, other, &movie).unwrap();
            for list in [Favorites, Watchlist] {
                LibraryStore::add(&store, ana, list, &movie).unwrap();
            }
            drop(store);

            let store = SqliteStore::open(path).unwrap();
            assert_eq!(
                CollectionStore::list(&store, ana).unwrap()[0].title_count,
                2
            );
            assert_eq!(
                store.list_titles(ana, first).unwrap(),
                [movie.clone(), series.clone()]
            );
            assert!(store.list_titles(luis, first).unwrap().is_empty());
            assert_eq!(
                CollectionStore::rename(&store, luis, first, "Privada"),
                Err(CollectionError::NotFound)
            );
            assert_eq!(
                store.add_title(luis, first, &movie),
                Err(CollectionError::NotFound)
            );
            assert_eq!(
                CollectionStore::delete(&store, luis, first),
                Err(CollectionError::NotFound)
            );
            store
                .remove_title(luis, first, movie.kind, movie.id)
                .unwrap();
            assert_eq!(
                store.list_titles(ana, first).unwrap(),
                [movie.clone(), series.clone()]
            );

            for _ in 0..2 {
                store
                    .remove_title(ana, first, movie.kind, movie.id)
                    .unwrap();
            }
            assert_eq!(store.list_titles(ana, first).unwrap(), [series]);
            assert_eq!(
                store.list_titles(ana, second).unwrap().as_slice(),
                std::slice::from_ref(&movie)
            );
            CollectionStore::delete(&store, ana, first).unwrap();
            for list in [Favorites, Watchlist] {
                assert_eq!(
                    LibraryStore::list(&store, ana, list).unwrap().as_slice(),
                    std::slice::from_ref(&movie)
                );
            }

            let title_rows = |id: CollectionId| {
                store
                    .conn()
                    .unwrap()
                    .query_row(
                        "SELECT count(*) FROM collection_titles WHERE collection_id = ?1",
                        [id.0],
                        |row| row.get::<_, i64>(0),
                    )
                    .unwrap()
            };
            assert_eq!(title_rows(first), 0);
            ProfileStore::delete(&store, ana).unwrap();
            assert!(CollectionStore::list(&store, ana).unwrap().is_empty());
            assert_eq!(title_rows(second), 0);
            assert_eq!(store.list_titles(luis, other).unwrap(), [movie]);
        });
    }
}
