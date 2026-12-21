//! Persistencia local en SQLite, en el directorio de datos del usuario (AD-21).

mod migrations;
mod profiles;
mod settings;

use application::{AddonError, AddonStore};
use domain::Addon;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

const APP_DIR: &str = "vttvBox";
const DB_FILE: &str = "vttvbox.db";

/// Ruta por defecto de la base de datos: `%LOCALAPPDATA%\vttvBox` en Windows,
/// `~/Library/Application Support/vttvBox` en macOS y `$XDG_DATA_HOME/vttvBox`
/// (o `~/.local/share/vttvBox`) en el resto. `None` si el sistema no da ninguna.
pub fn default_database_path() -> Option<PathBuf> {
    let env = |name| {
        std::env::var_os(name)
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    };
    let base = if cfg!(windows) {
        env("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library/Application Support"))
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share")))
    }?;
    Some(base.join(APP_DIR).join(DB_FILE))
}

/// Almacén SQLite. La conexión va tras un `Mutex` porque `Connection` no es `Sync`.
pub struct SqliteStore {
    conn: Mutex<Connection>,
}

impl SqliteStore {
    /// Abre (o crea) la base de datos en `path`, con su directorio.
    pub fn open(path: &Path) -> Result<Self, AddonError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(storage)?;
        }
        let mut conn = Connection::open(path).map_err(storage)?;
        conn.pragma_update(None, "foreign_keys", true)
            .map_err(storage)?;
        profiles::register_name_collation(&conn).map_err(storage)?;
        migrations::migrate(&mut conn)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn conn(&self) -> Result<MutexGuard<'_, Connection>, &'static str> {
        self.conn
            .lock()
            .map_err(|_| "la conexión quedó inutilizable")
    }
}

fn storage(error: impl std::fmt::Display) -> AddonError {
    AddonError::Storage(error.to_string())
}

impl AddonStore for SqliteStore {
    fn list(&self) -> Result<Vec<Addon>, AddonError> {
        let conn = self.conn().map_err(storage)?;
        let mut stmt = conn
            .prepare("SELECT manifest_url, name FROM addons ORDER BY rowid")
            .map_err(storage)?;
        let rows = stmt
            .query_map([], |row| {
                Ok(Addon {
                    manifest_url: row.get(0)?,
                    name: row.get(1)?,
                })
            })
            .map_err(storage)?;
        rows.collect::<Result<_, _>>().map_err(storage)
    }

    fn save(&self, addon: &Addon) -> Result<(), AddonError> {
        // Con ON CONFLICT el addon conserva su posición en la lista.
        self.conn()
            .map_err(storage)?
            .execute(
                "INSERT INTO addons (manifest_url, name) VALUES (?1, ?2)
                 ON CONFLICT(manifest_url) DO UPDATE SET name = excluded.name",
                (&addon.manifest_url, &addon.name),
            )
            .map_err(storage)?;
        Ok(())
    }

    fn remove(&self, manifest_url: &str) -> Result<(), AddonError> {
        self.conn()
            .map_err(storage)?
            .execute("DELETE FROM addons WHERE manifest_url = ?1", [manifest_url])
            .map_err(storage)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use application::{ManageProfiles, ProfileError};
    use rusqlite::{Error, ffi::SQLITE_CONSTRAINT_UNIQUE};
    use std::sync::Arc;

    pub(super) fn addon(url: &str, name: &str) -> Addon {
        Addon {
            manifest_url: url.into(),
            name: name.into(),
        }
    }

    fn temp_db(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("vttvbox-store-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir.join("sub").join(DB_FILE)
    }

    pub(super) fn with_temp_db(name: &str, test: impl FnOnce(&Path)) {
        let path = temp_db(name);
        test(&path);
        std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }

    pub(super) fn schema_version(conn: &Connection) -> i32 {
        conn.pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn new_database_has_no_addons() {
        let path = temp_db("empty");
        assert!(SqliteStore::open(&path).unwrap().list().unwrap().is_empty());
        std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn addons_survive_reopening_and_removal_is_persisted() {
        let path = temp_db("persist");
        {
            let store = SqliteStore::open(&path).unwrap();
            store
                .save(&addon("http://127.0.0.1:1/a/manifest.json", "A"))
                .unwrap();
            store
                .save(&addon("http://127.0.0.1:1/b/manifest.json", "B"))
                .unwrap();
            store
                .save(&addon("http://127.0.0.1:1/a/manifest.json", "A2"))
                .unwrap();
        }
        let store = SqliteStore::open(&path).unwrap();
        assert_eq!(
            store.list().unwrap(),
            [
                addon("http://127.0.0.1:1/a/manifest.json", "A2"),
                addon("http://127.0.0.1:1/b/manifest.json", "B")
            ]
        );
        store.remove("http://127.0.0.1:1/a/manifest.json").unwrap();
        drop(store);
        let store = SqliteStore::open(&path).unwrap();
        assert_eq!(
            store.list().unwrap(),
            [addon("http://127.0.0.1:1/b/manifest.json", "B")]
        );
        drop(store);
        std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap()).unwrap();
    }

    #[test]
    fn default_path_ends_in_the_app_directory() {
        if let Some(path) = default_database_path() {
            assert!(path.ends_with(Path::new(APP_DIR).join(DB_FILE)));
        }
    }

    #[test]
    fn new_database_has_version_three_and_no_profiles() {
        with_temp_db("profile-schema", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            assert_eq!(schema_version(&store.conn().unwrap()), 3);
            assert!(ManageProfiles::new(store).list().unwrap().is_empty());
        });
    }

    #[test]
    fn migrates_the_legacy_database_without_changing_addon_rows_or_order() {
        with_temp_db("legacy", |path| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let legacy = Connection::open(path).unwrap();
            legacy.execute_batch(
                "CREATE TABLE addons (manifest_url TEXT PRIMARY KEY NOT NULL, name TEXT NOT NULL);
                 INSERT INTO addons VALUES ('https://example.com/z', 'Z'),
                                           ('https://example.com/a', 'A');",
            ).unwrap();
            assert_eq!(schema_version(&legacy), 0);
            drop(legacy);

            for _ in 0..2 {
                let store = SqliteStore::open(path).unwrap();
                assert_eq!(schema_version(&store.conn().unwrap()), 3);
                assert_eq!(
                    store.list().unwrap(),
                    [
                        addon("https://example.com/z", "Z"),
                        addon("https://example.com/a", "A"),
                    ]
                );
            }
        });
    }

    #[test]
    fn rejects_future_database_version_without_migrating() {
        with_temp_db("future-schema", |path| {
            let store = SqliteStore::open(path).unwrap();
            store
                .conn()
                .unwrap()
                .pragma_update(None, "user_version", 4)
                .unwrap();
            drop(store);

            assert!(
                matches!(SqliteStore::open(path), Err(AddonError::Storage(message)) if message.contains("no compatible: 4"))
            );
            assert_eq!(schema_version(&Connection::open(path).unwrap()), 4);
        });
    }

    #[test]
    fn failed_migration_rolls_back_schema_and_version() {
        with_temp_db("migration-error", |path| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let conn = Connection::open(path).unwrap();
            conn.execute_batch("CREATE VIEW profiles AS SELECT 1")
                .unwrap();

            assert!(matches!(
                SqliteStore::open(path),
                Err(AddonError::Storage(_))
            ));
            assert_eq!(schema_version(&conn), 0);
            let tables: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_schema WHERE type = 'table'",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(tables, 0);
        });
    }

    #[test]
    fn profiles_persist_in_creation_order_and_deleted_ids_are_not_reused() {
        with_temp_db("profile-persistence", |path| {
            let manage = ManageProfiles::new(Arc::new(SqliteStore::open(path).unwrap()));
            let ana = manage.create("Ana").unwrap();
            let luis = manage.create("Luis").unwrap();
            let renamed = manage.rename(ana.id, "Zoé").unwrap();
            drop(manage);

            let manage = ManageProfiles::new(Arc::new(SqliteStore::open(path).unwrap()));
            assert_eq!(manage.list().unwrap(), [renamed.clone(), luis.clone()]);
            assert_eq!(manage.choose(ana.id).unwrap(), renamed);
            manage.delete(luis.id).unwrap();
            assert_eq!(manage.choose(luis.id), Err(ProfileError::NotFound));
            assert_eq!(manage.rename(luis.id, "Luis"), Err(ProfileError::NotFound));
            assert_eq!(manage.delete(luis.id), Err(ProfileError::NotFound));
            drop(manage);

            let manage = ManageProfiles::new(Arc::new(SqliteStore::open(path).unwrap()));
            assert_eq!(manage.list().unwrap(), [renamed]);
            assert!(manage.create("Luis").unwrap().id.0 > luis.id.0);
        });
    }

    #[test]
    fn database_enforces_unicode_case_insensitive_names_on_insert_and_rename() {
        with_temp_db("profile-unique", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            let manage = ManageProfiles::new(store.clone());
            let alvaro = manage.create("Álvaro").unwrap();
            let ana = manage.create("Ana").unwrap();

            let raw_insert = store
                .conn()
                .unwrap()
                .execute("INSERT INTO profiles (name) VALUES ('álvaro')", []);
            assert!(
                matches!(raw_insert, Err(Error::SqliteFailure(code, _)) if code.extended_code.get() == SQLITE_CONSTRAINT_UNIQUE)
            );
            assert_eq!(manage.create("álvaro"), Err(ProfileError::DuplicateName));
            assert_eq!(
                manage.rename(ana.id, "ÁLVARO"),
                Err(ProfileError::DuplicateName)
            );
            assert_eq!(manage.choose(ana.id).unwrap(), ana);
            assert_eq!(manage.rename(alvaro.id, "ÁLVARO").unwrap().name, "ÁLVARO");
            manage.create("Straße").unwrap();
            assert_eq!(manage.create("STRASSE"), Err(ProfileError::DuplicateName));
        });
    }

    #[test]
    fn deleting_profile_cascades_to_its_own_rows_after_reopening() {
        with_temp_db("profile-cascade", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            let manage = ManageProfiles::new(store.clone());
            let ana = manage.create("Ana").unwrap();
            let luis = manage.create("Luis").unwrap();
            {
                let conn = store.conn().unwrap();
                conn.execute_batch(
                    "CREATE TABLE test_child (
                        profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE
                    );",
                )
                .unwrap();
                conn.execute(
                    "INSERT INTO test_child (profile_id) VALUES (?1), (?2)",
                    (ana.id.0, luis.id.0),
                )
                .unwrap();
            }
            drop(manage);
            drop(store);

            let store = Arc::new(SqliteStore::open(path).unwrap());
            let manage = ManageProfiles::new(store.clone());
            manage.delete(ana.id).unwrap();
            let luis_id = luis.id.0;
            assert_eq!(manage.list().unwrap(), [luis]);
            let conn = store.conn().unwrap();
            let mut stmt = conn.prepare("SELECT profile_id FROM test_child").unwrap();
            let remaining: Vec<i64> = stmt
                .query_map([], |row| row.get(0))
                .unwrap()
                .collect::<Result<_, _>>()
                .unwrap();
            assert_eq!(remaining, [luis_id]);
        });
    }
}
