//! Adaptador SQLite de Favoritos y Pendientes (HU-24).

use crate::SqliteStore;
use application::{LibraryError, LibraryList, LibraryStore, SavedTitle};
use domain::{ProfileId, TitleKind};
use rusqlite::{Error, Row, types::Type};

impl LibraryStore for SqliteStore {
    fn add(
        &self,
        profile: ProfileId,
        list: LibraryList,
        title: &SavedTitle,
    ) -> Result<(), LibraryError> {
        self.conn()
            .map_err(storage)?
            .execute(
                "INSERT INTO library_entries (profile_id, list, title_kind, title_id, name, poster)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(profile_id, list, title_kind, title_id) DO NOTHING",
                (
                    profile.0,
                    list_key(list),
                    kind_key(title.kind),
                    title.id.to_string(),
                    &title.name,
                    &title.poster,
                ),
            )
            .map_err(storage)?;
        Ok(())
    }

    fn remove(
        &self,
        profile: ProfileId,
        list: LibraryList,
        kind: TitleKind,
        id: u64,
    ) -> Result<(), LibraryError> {
        self.conn()
            .map_err(storage)?
            .execute(
                "DELETE FROM library_entries
                 WHERE profile_id = ?1 AND list = ?2 AND title_kind = ?3 AND title_id = ?4",
                (profile.0, list_key(list), kind_key(kind), id.to_string()),
            )
            .map_err(storage)?;
        Ok(())
    }

    fn contains(
        &self,
        profile: ProfileId,
        list: LibraryList,
        kind: TitleKind,
        id: u64,
    ) -> Result<bool, LibraryError> {
        self.conn()
            .map_err(storage)?
            .query_row(
                "SELECT EXISTS (
                     SELECT 1 FROM library_entries
                     WHERE profile_id = ?1 AND list = ?2 AND title_kind = ?3 AND title_id = ?4
                 )",
                (profile.0, list_key(list), kind_key(kind), id.to_string()),
                |row| row.get(0),
            )
            .map_err(storage)
    }

    fn list(&self, profile: ProfileId, list: LibraryList) -> Result<Vec<SavedTitle>, LibraryError> {
        let conn = self.conn().map_err(storage)?;
        let mut stmt = conn
            .prepare(
                "SELECT title_kind, title_id, name, poster FROM library_entries
                 WHERE profile_id = ?1 AND list = ?2 ORDER BY id",
            )
            .map_err(storage)?;
        let rows = stmt
            .query_map((profile.0, list_key(list)), read_title)
            .map_err(storage)?;
        rows.collect::<Result<_, _>>().map_err(storage)
    }
}

fn list_key(list: LibraryList) -> &'static str {
    match list {
        LibraryList::Favorites => "favorites",
        LibraryList::Watchlist => "watchlist",
    }
}

/// Texto con que se guarda el tipo de título.
pub(super) fn kind_key(kind: TitleKind) -> &'static str {
    match kind {
        TitleKind::Movie => "movie",
        TitleKind::Series => "series",
    }
}

/// Lee una fila de tipo, id, nombre y póster, en ese orden.
pub(super) fn read_title(row: &Row<'_>) -> rusqlite::Result<SavedTitle> {
    let kind = match row.get_ref(0)?.as_str()? {
        "movie" => TitleKind::Movie,
        "series" => TitleKind::Series,
        _ => {
            return Err(Error::FromSqlConversionFailure(
                0,
                Type::Text,
                "tipo de título desconocido".into(),
            ));
        }
    };
    let id = row
        .get::<_, String>(1)?
        .parse()
        .map_err(|error| Error::FromSqlConversionFailure(1, Type::Text, Box::new(error)))?;
    Ok(SavedTitle {
        kind,
        id,
        name: row.get(2)?,
        poster: row.get(3)?,
    })
}

fn storage(error: impl std::fmt::Display) -> LibraryError {
    LibraryError::Storage(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::with_temp_db;
    use application::{
        LibraryList::{Favorites, Watchlist},
        ProfileStore,
    };

    #[test]
    fn list_survives_reopening_in_insertion_order_without_duplicates() {
        with_temp_db("library-order", |path| {
            let store = SqliteStore::open(path).unwrap();
            let profile = store.insert("Ana").unwrap().id;
            let movie = SavedTitle {
                kind: TitleKind::Movie,
                id: u64::MAX,
                name: "Película".into(),
                poster: Some("https://example.com/poster.jpg".into()),
            };
            let another_movie = SavedTitle {
                id: 2,
                name: "Otra película".into(),
                poster: None,
                ..movie.clone()
            };
            let series = SavedTitle {
                kind: TitleKind::Series,
                name: "Serie".into(),
                poster: None,
                ..movie.clone()
            };
            assert!(
                LibraryStore::list(&store, profile, Favorites)
                    .unwrap()
                    .is_empty()
            );
            for title in [&movie, &another_movie, &series] {
                store.add(profile, Favorites, title).unwrap();
            }
            let duplicate = SavedTitle {
                name: "Otro nombre".into(),
                ..movie.clone()
            };
            store.add(profile, Favorites, &duplicate).unwrap();
            drop(store);

            let store = SqliteStore::open(path).unwrap();
            assert_eq!(
                LibraryStore::list(&store, profile, Favorites).unwrap(),
                [movie.clone(), another_movie.clone(), series.clone()]
            );
            for _ in 0..2 {
                store
                    .remove(profile, Favorites, movie.kind, movie.id)
                    .unwrap();
            }
            assert!(
                !store
                    .contains(profile, Favorites, movie.kind, movie.id)
                    .unwrap()
            );
            assert!(
                store
                    .contains(profile, Favorites, series.kind, series.id)
                    .unwrap()
            );
            store.add(profile, Favorites, &movie).unwrap();
            assert_eq!(
                LibraryStore::list(&store, profile, Favorites).unwrap(),
                [another_movie, series, movie]
            );
        });
    }

    #[test]
    fn isolates_lists_and_profiles_and_cascades_on_profile_deletion() {
        with_temp_db("library-profiles", |path| {
            let store = SqliteStore::open(path).unwrap();
            let ana = store.insert("Ana").unwrap().id;
            let luis = store.insert("Luis").unwrap().id;
            let movie = SavedTitle {
                kind: TitleKind::Movie,
                id: 1,
                name: "Película".into(),
                poster: None,
            };
            store.add(ana, Favorites, &movie).unwrap();
            assert!(
                !store
                    .contains(ana, Watchlist, movie.kind, movie.id)
                    .unwrap()
            );
            assert!(
                !store
                    .contains(luis, Favorites, movie.kind, movie.id)
                    .unwrap()
            );
            assert!(
                LibraryStore::list(&store, luis, Favorites)
                    .unwrap()
                    .is_empty()
            );
            store.add(ana, Watchlist, &movie).unwrap();
            store.add(luis, Favorites, &movie).unwrap();
            store.remove(ana, Favorites, movie.kind, movie.id).unwrap();
            assert!(
                !store
                    .contains(ana, Favorites, movie.kind, movie.id)
                    .unwrap()
            );
            assert!(
                store
                    .contains(ana, Watchlist, movie.kind, movie.id)
                    .unwrap()
            );
            assert!(
                store
                    .contains(luis, Favorites, movie.kind, movie.id)
                    .unwrap()
            );
            store.add(ana, Favorites, &movie).unwrap();
            drop(store);

            let store = SqliteStore::open(path).unwrap();
            store.delete(ana).unwrap();
            for list in [Favorites, Watchlist] {
                assert!(LibraryStore::list(&store, ana, list).unwrap().is_empty());
            }
            assert!(matches!(
                store.add(ana, Favorites, &movie),
                Err(LibraryError::Storage(_))
            ));
            assert_eq!(
                LibraryStore::list(&store, luis, Favorites).unwrap(),
                [movie]
            );
        });
    }
}
