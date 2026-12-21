//! Migraciones de esquema de la base local (AD-49).

use crate::storage;
use application::AddonError;
use rusqlite::{Connection, TransactionBehavior};

// La posición (desde 1) es la versión que deja cada migración.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS addons (
        manifest_url TEXT PRIMARY KEY NOT NULL,
        name TEXT NOT NULL
    );",
    "CREATE TABLE profiles (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL COLLATE PROFILE_NAME UNIQUE
    );",
    // Preferencias del dispositivo, no del perfil (AD-52).
    "CREATE TABLE settings (
        key TEXT PRIMARY KEY NOT NULL,
        value TEXT NOT NULL
    );",
    "CREATE TABLE library_entries (
        id INTEGER PRIMARY KEY,
        profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
        list TEXT NOT NULL CHECK (list IN ('favorites', 'watchlist')),
        title_kind TEXT NOT NULL CHECK (title_kind IN ('movie', 'series')),
        title_id TEXT NOT NULL,
        name TEXT NOT NULL,
        poster TEXT,
        UNIQUE (profile_id, list, title_kind, title_id)
    );",
];

pub(super) fn migrate(conn: &mut Connection) -> Result<(), AddonError> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(storage)?;
    let version: i32 = tx
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(storage)?;
    let current = usize::try_from(version).map_err(|_| unsupported(version))?;
    let pending = MIGRATIONS
        .get(current..)
        .ok_or_else(|| unsupported(version))?;
    for (offset, sql) in pending.iter().enumerate() {
        tx.execute_batch(sql).map_err(storage)?;
        tx.pragma_update(None, "user_version", (current + offset + 1) as i32)
            .map_err(storage)?;
    }
    tx.commit().map_err(storage)
}

fn unsupported(version: i32) -> AddonError {
    storage(format!("versión de base de datos no compatible: {version}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{addon, schema_version, with_temp_db};
    use crate::{SqliteStore, profiles::register_name_collation};
    use application::{AddonStore, DisplayMode, ProfileStore, SettingsStore};
    use domain::{Profile, ProfileId};

    #[test]
    fn version_three_database_upgrades_preserving_all_rows() {
        with_temp_db("library-upgrade", |path| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let legacy = Connection::open(path).unwrap();
            register_name_collation(&legacy).unwrap();
            legacy
                .execute_batch(
                    "CREATE TABLE addons (manifest_url TEXT PRIMARY KEY NOT NULL, name TEXT NOT NULL);
                     CREATE TABLE profiles (
                         id INTEGER PRIMARY KEY AUTOINCREMENT,
                         name TEXT NOT NULL COLLATE PROFILE_NAME UNIQUE
                     );
                     CREATE TABLE settings (key TEXT PRIMARY KEY NOT NULL, value TEXT NOT NULL);
                     INSERT INTO addons VALUES ('https://example.com/z', 'Z'),
                                               ('https://example.com/a', 'A');
                     INSERT INTO profiles VALUES (3, 'Ana'), (9, 'Luis');
                     INSERT INTO settings VALUES ('display_mode', 'television'), ('test_key', 'otro valor');
                     PRAGMA user_version = 3;",
                )
                .unwrap();
            assert_eq!(schema_version(&legacy), 3);
            drop(legacy);

            let store = SqliteStore::open(path).unwrap();
            assert_eq!(schema_version(&store.conn().unwrap()), 4);
            assert_eq!(
                ProfileStore::list(&store).unwrap(),
                [
                    Profile {
                        id: ProfileId(3),
                        name: "Ana".into()
                    },
                    Profile {
                        id: ProfileId(9),
                        name: "Luis".into()
                    },
                ]
            );
            assert_eq!(
                AddonStore::list(&store).unwrap(),
                [
                    addon("https://example.com/z", "Z"),
                    addon("https://example.com/a", "A")
                ]
            );
            assert_eq!(store.display_mode().unwrap(), Some(DisplayMode::Television));
            let conn = store.conn().unwrap();
            let mut stmt = conn
                .prepare("SELECT key, value FROM settings ORDER BY key")
                .unwrap();
            let settings: Vec<(String, String)> = stmt
                .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            assert_eq!(
                settings,
                [
                    ("display_mode".into(), "television".into()),
                    ("test_key".into(), "otro valor".into()),
                ]
            );
        });
    }
}
