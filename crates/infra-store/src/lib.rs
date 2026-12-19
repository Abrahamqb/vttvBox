//! Persistencia local en SQLite, en el directorio de datos del usuario (AD-21).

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
        let conn = Connection::open(path).map_err(storage)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS addons (
                manifest_url TEXT PRIMARY KEY NOT NULL,
                name TEXT NOT NULL
            );",
        )
        .map_err(storage)?;
        Ok(Self {
            conn: Mutex::new(conn),
        })
    }

    fn conn(&self) -> Result<MutexGuard<'_, Connection>, AddonError> {
        self.conn
            .lock()
            .map_err(|_| AddonError::Storage("la conexión quedó inutilizable".into()))
    }
}

fn storage(error: impl std::fmt::Display) -> AddonError {
    AddonError::Storage(error.to_string())
}

impl AddonStore for SqliteStore {
    fn list(&self) -> Result<Vec<Addon>, AddonError> {
        let conn = self.conn()?;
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
        self.conn()?
            .execute(
                "INSERT INTO addons (manifest_url, name) VALUES (?1, ?2)
                 ON CONFLICT(manifest_url) DO UPDATE SET name = excluded.name",
                (&addon.manifest_url, &addon.name),
            )
            .map_err(storage)?;
        Ok(())
    }

    fn remove(&self, manifest_url: &str) -> Result<(), AddonError> {
        self.conn()?
            .execute("DELETE FROM addons WHERE manifest_url = ?1", [manifest_url])
            .map_err(storage)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addon(url: &str, name: &str) -> Addon {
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
}
