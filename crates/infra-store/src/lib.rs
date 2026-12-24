//! Persistencia local en SQLite, en el directorio de datos del usuario (AD-21).

mod backup;
mod collections;
mod home;
mod images;
mod languages;
mod library;
mod metadata;
mod migrations;
mod profiles;
mod progress;
mod settings;

pub use backup::JsonAddons;
pub use home::DiskHome;
pub use images::DiskImages;

use application::{AddonError, AddonStore};
use domain::Addon;
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

/// Carpeta de la aplicación dentro de la de datos del sistema.
const APP_DIR: &str = "vttvBox";
/// Archivo de la base de datos.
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
    /// Conexión única.
    conn: Mutex<Connection>,
}

impl SqliteStore {
    /// Abre (o crea) la base de datos en `path`, con su directorio.
    ///
    /// # Errors
    ///
    /// [`AddonError::NewerDatabase`] si la base de datos es de una versión posterior y
    /// [`AddonError::Storage`] si no se puede crear, abrir o actualizar.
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

    /// Toma la conexión. Falla solo si otro hilo entró en pánico mientras la usaba.
    fn conn(&self) -> Result<MutexGuard<'_, Connection>, &'static str> {
        self.conn
            .lock()
            .map_err(|_| "la conexión quedó inutilizable")
    }
}

/// Convierte un fallo de disco o de SQLite en error del puerto de addons.
fn storage(error: impl std::fmt::Display) -> AddonError {
    AddonError::Storage(error.to_string())
}

/// Clave de `settings`: se aceptó el aviso de los addons.
const ADDONS_ACCEPTED: &str = "addons_warning_accepted";

impl AddonStore for SqliteStore {
    fn warning_accepted(&self) -> Result<bool, AddonError> {
        let saved = self.text(ADDONS_ACCEPTED).map_err(storage)?;
        Ok(saved.as_deref() == Some("1"))
    }

    fn accept_warning(&self) -> Result<(), AddonError> {
        self.save_setting(ADDONS_ACCEPTED, "1").map_err(storage)
    }

    fn list(&self) -> Result<Vec<Addon>, AddonError> {
        let conn = self.conn().map_err(storage)?;
        let mut stmt = conn
            .prepare(
                "SELECT manifest_url, name, version, resources, types FROM addons ORDER BY rowid",
            )
            .map_err(storage)?;
        let rows = stmt
            .query_map([], |row| {
                let list = |column| {
                    let json: String = row.get(column)?;
                    serde_json::from_str(&json).map_err(|error| {
                        rusqlite::Error::FromSqlConversionFailure(
                            column,
                            rusqlite::types::Type::Text,
                            Box::new(error),
                        )
                    })
                };
                Ok(Addon {
                    manifest_url: row.get(0)?,
                    name: row.get(1)?,
                    version: row.get(2)?,
                    resources: list(3)?,
                    types: list(4)?,
                })
            })
            .map_err(storage)?;
        rows.collect::<Result<_, _>>().map_err(storage)
    }

    fn save(&self, addon: &Addon) -> Result<(), AddonError> {
        let resources = serde_json::to_string(&addon.resources).map_err(storage)?;
        let types = serde_json::to_string(&addon.types).map_err(storage)?;
        // Con ON CONFLICT el addon conserva su posición en la lista.
        self.conn()
            .map_err(storage)?
            .execute(
                "INSERT INTO addons (manifest_url, name, version, resources, types)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(manifest_url) DO UPDATE SET name = excluded.name,
                    version = excluded.version, resources = excluded.resources, types = excluded.types",
                (&addon.manifest_url, &addon.name, &addon.version, resources, types),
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
            version: None,
            resources: Vec::new(),
            types: Vec::new(),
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
        let updated = Addon {
            version: Some("1.2.3".into()),
            resources: vec!["catalog".into(), "stream".into()],
            types: vec!["movie".into(), "series".into()],
            ..addon("http://127.0.0.1:1/a/manifest.json", "A2")
        };
        {
            let store = SqliteStore::open(&path).unwrap();
            store
                .save(&addon("http://127.0.0.1:1/a/manifest.json", "A"))
                .unwrap();
            store
                .save(&addon("http://127.0.0.1:1/b/manifest.json", "B"))
                .unwrap();
            store.save(&updated).unwrap();
            assert_eq!(store.warning_accepted(), Ok(false));
            store.accept_warning().unwrap();
        }
        let store = SqliteStore::open(&path).unwrap();
        assert_eq!(
            store.list().unwrap(),
            [updated, addon("http://127.0.0.1:1/b/manifest.json", "B")]
        );
        assert_eq!(store.warning_accepted(), Ok(true));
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
    fn new_database_has_the_current_version_and_no_profiles() {
        with_temp_db("profile-schema", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            assert_eq!(schema_version(&store.conn().unwrap()), 15);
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
                assert_eq!(schema_version(&store.conn().unwrap()), 15);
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
                .pragma_update(None, "user_version", 16)
                .unwrap();
            drop(store);

            assert!(matches!(
                SqliteStore::open(path),
                Err(AddonError::NewerDatabase(16))
            ));
            assert_eq!(schema_version(&Connection::open(path).unwrap()), 16);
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
    fn the_profile_languages_persist_and_an_unknown_value_reads_as_none() {
        use domain::{AudioPreference, Language, Preferences};

        with_temp_db("profile-language", |path| {
            let manage = ManageProfiles::new(Arc::new(SqliteStore::open(path).unwrap()));
            let ana = manage.create("Ana").unwrap();
            let chosen = Preferences {
                audio: Some(AudioPreference::Original),
                subtitles: Some(Language::SpanishLatam),
            };
            let saved = manage.set_preferences(ana.id, chosen).unwrap();
            assert_eq!(saved.preferences, chosen);
            drop(manage);

            let store = Arc::new(SqliteStore::open(path).unwrap());
            let manage = ManageProfiles::new(store.clone());
            assert_eq!(manage.choose(ana.id).unwrap().preferences, chosen);
            assert_eq!(manage.rename(ana.id, "Zoé").unwrap().preferences, chosen);
            // Lo que no se conoce, o no se ofrece en ese ajuste, es sin preferencia.
            for (audio, subtitles) in [("xx", "xx"), ("sv", "ja"), ("other", "es")] {
                store
                    .conn()
                    .unwrap()
                    .execute(
                        "UPDATE profiles SET language = ?1, subtitles = ?2",
                        (audio, subtitles),
                    )
                    .unwrap();
                assert_eq!(
                    manage.choose(ana.id).unwrap().preferences,
                    Preferences::default()
                );
            }
            manage.delete(ana.id).unwrap();
            assert_eq!(
                manage.set_preferences(ana.id, chosen),
                Err(ProfileError::NotFound)
            );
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
}
