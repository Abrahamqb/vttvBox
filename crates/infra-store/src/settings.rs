//! Adaptador SQLite de las preferencias del dispositivo (AD-52).

use crate::SqliteStore;
use application::{DisplayMode, SettingsError, SettingsStore};
use rusqlite::OptionalExtension;

const DISPLAY_MODE: &str = "display_mode";

fn error(e: impl std::fmt::Display) -> SettingsError {
    SettingsError::Storage(e.to_string())
}

impl SettingsStore for SqliteStore {
    fn display_mode(&self) -> Result<Option<DisplayMode>, SettingsError> {
        let value: Option<String> = self
            .conn()
            .map_err(error)?
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [DISPLAY_MODE],
                |row| row.get(0),
            )
            .optional()
            .map_err(error)?;
        Ok(match value.as_deref() {
            Some("desktop") => Some(DisplayMode::Desktop),
            Some("television") => Some(DisplayMode::Television),
            _ => None,
        })
    }

    fn set_display_mode(&self, mode: DisplayMode) -> Result<(), SettingsError> {
        let value = match mode {
            DisplayMode::Desktop => "desktop",
            DisplayMode::Television => "television",
        };
        self.conn()
            .map_err(error)?
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                (DISPLAY_MODE, value),
            )
            .map_err(error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DB_FILE;
    use application::{ManageProfiles, ManageSettings};
    use rusqlite::Connection;
    use std::sync::Arc;

    fn with_db(name: &str, test: impl FnOnce(&std::path::Path)) {
        let dir =
            std::env::temp_dir().join(format!("vttvbox-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        test(&dir.join(DB_FILE));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn defaults_to_desktop_and_persists_across_reopening() {
        with_db("persist", |path| {
            let settings = ManageSettings::new(Arc::new(SqliteStore::open(path).unwrap()));
            assert_eq!(settings.display_mode(), Ok(DisplayMode::Desktop));
            settings.set_display_mode(DisplayMode::Television).unwrap();
            settings.set_display_mode(DisplayMode::Television).unwrap();
            drop(settings);
            let settings = ManageSettings::new(Arc::new(SqliteStore::open(path).unwrap()));
            assert_eq!(settings.display_mode(), Ok(DisplayMode::Television));
        });
    }

    #[test]
    fn unknown_stored_value_falls_back_to_the_default() {
        with_db("unknown", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            store
                .conn()
                .unwrap()
                .execute(
                    "INSERT INTO settings VALUES ('display_mode', 'hologram')",
                    [],
                )
                .unwrap();
            assert_eq!(store.display_mode(), Ok(None));
            assert_eq!(
                ManageSettings::new(store).display_mode(),
                Ok(DisplayMode::Desktop)
            );
        });
    }

    #[test]
    fn version_two_database_upgrades_keeping_profiles_and_addons() {
        with_db("upgrade", |path| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            {
                let store = SqliteStore::open(path).unwrap();
                ManageProfiles::new(Arc::new(store)).create("Ana").unwrap();
            }
            let conn = Connection::open(path).unwrap();
            conn.execute_batch(
                "DROP TABLE settings; PRAGMA user_version = 2;
                 INSERT INTO addons VALUES ('https://example.com/a', 'A');",
            )
            .unwrap();
            drop(conn);

            let store = Arc::new(SqliteStore::open(path).unwrap());
            let version: i32 = store
                .conn()
                .unwrap()
                .pragma_query_value(None, "user_version", |r| r.get(0))
                .unwrap();
            assert_eq!(version, 3);
            assert_eq!(ManageProfiles::new(store.clone()).list().unwrap().len(), 1);
            assert_eq!(application::AddonStore::list(&*store).unwrap().len(), 1);
            assert_eq!(store.display_mode(), Ok(None));
        });
    }
}
