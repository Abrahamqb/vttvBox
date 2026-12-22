//! Adaptador SQLite de las preferencias del dispositivo (AD-52) y las de fuentes de cada perfil
//! (AD-101).

use crate::SqliteStore;
use application::{DisplayMode, SettingsError, SettingsStore, SourcePrefs};
use domain::{Language, ProfileId};
use rusqlite::OptionalExtension;
use rusqlite::types::ValueRef;

const DISPLAY_MODE: &str = "display_mode";
const CACHE_GB: &str = "torrent_cache_gb";
const IMAGE_MB: &str = "image_cache_mb";

fn error(e: impl std::fmt::Display) -> SettingsError {
    SettingsError::Storage(e.to_string())
}

impl SettingsStore for SqliteStore {
    fn display_mode(&self) -> Result<Option<DisplayMode>, SettingsError> {
        let mode = self
            .conn()
            .map_err(error)?
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                [DISPLAY_MODE],
                |row| {
                    Ok(match row.get_ref(0)? {
                        ValueRef::Text(b"desktop") => Some(DisplayMode::Desktop),
                        ValueRef::Text(b"television") => Some(DisplayMode::Television),
                        _ => None,
                    })
                },
            )
            .optional()
            .map_err(error)?;
        Ok(mode.flatten())
    }

    fn set_display_mode(&self, mode: DisplayMode) -> Result<(), SettingsError> {
        let value = match mode {
            DisplayMode::Desktop => "desktop",
            DisplayMode::Television => "television",
        };
        self.save_setting(DISPLAY_MODE, value)
    }

    fn cache_gb(&self) -> Result<Option<u32>, SettingsError> {
        self.number(CACHE_GB)
    }

    fn set_cache_gb(&self, gb: u32) -> Result<(), SettingsError> {
        self.save_setting(CACHE_GB, &gb.to_string())
    }

    fn image_mb(&self) -> Result<Option<u32>, SettingsError> {
        self.number(IMAGE_MB)
    }

    fn set_image_mb(&self, mb: u32) -> Result<(), SettingsError> {
        self.save_setting(IMAGE_MB, &mb.to_string())
    }

    fn source_prefs(&self, profile: ProfileId) -> Result<Option<SourcePrefs>, SettingsError> {
        let saved: Option<String> = self
            .conn()
            .map_err(error)?
            .query_row(
                "SELECT source_prefs FROM profiles WHERE id = ?1",
                [profile.0],
                |row| row.get(0),
            )
            .map_err(error)?;
        // Un idioma que esta versión no conoce se ignora; un texto dañado cuenta como sin elegir.
        let saved = saved.and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok());
        let language = |value: &serde_json::Value| value.as_str().and_then(Language::from_code);
        Ok(saved
            .filter(serde_json::Value::is_object)
            .map(|saved| SourcePrefs {
                preferred: language(&saved["preferred"]),
                only: saved["only"]
                    .as_array()
                    .map(|only| only.iter().filter_map(language).collect())
                    .unwrap_or_default(),
                fewest_seeds_first: saved["fewest_seeds_first"].as_bool().unwrap_or_default(),
            }))
    }

    fn set_source_prefs(
        &self,
        profile: ProfileId,
        prefs: &SourcePrefs,
    ) -> Result<(), SettingsError> {
        let only: Vec<_> = prefs.only.iter().map(|lang| lang.code()).collect();
        let value = serde_json::json!({
            "preferred": prefs.preferred.map(Language::code),
            "only": only,
            "fewest_seeds_first": prefs.fewest_seeds_first,
        });
        let saved = self
            .conn()
            .map_err(error)?
            .execute(
                "UPDATE profiles SET source_prefs = ?1 WHERE id = ?2",
                (value.to_string(), profile.0),
            )
            .map_err(error)?;
        if saved == 0 {
            return Err(error("el perfil no existe"));
        }
        Ok(())
    }
}

impl SqliteStore {
    fn number(&self, key: &str) -> Result<Option<u32>, SettingsError> {
        let number = self
            .conn()
            .map_err(error)?
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                Ok(match row.get_ref(0)? {
                    ValueRef::Text(text) => std::str::from_utf8(text)
                        .ok()
                        .and_then(|text| text.parse().ok()),
                    _ => None,
                })
            })
            .optional()
            .map_err(error)?;
        Ok(number.flatten())
    }

    pub(super) fn save_setting(&self, key: &str, value: &str) -> Result<(), SettingsError> {
        self.conn()
            .map_err(error)?
            .execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                (key, value),
            )
            .map_err(error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{addon, schema_version, with_temp_db};
    use application::{AddonStore, ManageProfiles, ManageSettings};
    use std::sync::Arc;

    #[test]
    fn defaults_to_desktop_and_persists_across_reopening() {
        with_temp_db("settings-persist", |path| {
            let settings = ManageSettings::new(Arc::new(SqliteStore::open(path).unwrap()));
            assert_eq!(settings.display_mode(), Ok(DisplayMode::Desktop));
            settings.set_display_mode(DisplayMode::Desktop).unwrap();
            settings.set_display_mode(DisplayMode::Television).unwrap();
            assert_eq!(settings.cache_gb(), Ok(None));
            settings.set_cache_gb(16).unwrap();
            settings.set_cache_gb(8).unwrap();
            assert_eq!(settings.image_mb(), Ok(None));
            settings.set_image_mb(256).unwrap();
            drop(settings);
            let settings = ManageSettings::new(Arc::new(SqliteStore::open(path).unwrap()));
            assert_eq!(settings.display_mode(), Ok(DisplayMode::Television));
            assert_eq!(settings.cache_gb(), Ok(Some(8)));
            assert_eq!(settings.image_mb(), Ok(Some(256)));
        });
    }

    #[test]
    fn the_source_preferences_survive_reopening_and_a_damaged_value_counts_as_unset() {
        with_temp_db("settings-sources", |path| {
            let chosen = SourcePrefs {
                preferred: Some(Language::Spanish),
                only: vec![Language::Spanish, Language::Japanese],
                fewest_seeds_first: true,
            };
            let store = Arc::new(SqliteStore::open(path).unwrap());
            let profiles = ManageProfiles::new(store.clone());
            let ana = profiles.create("Ana").unwrap().id;
            let luis = profiles.create("Luis").unwrap().id;
            assert_eq!(store.source_prefs(ana), Ok(None));
            store.set_source_prefs(ana, &chosen).unwrap();
            assert_eq!(store.source_prefs(luis), Ok(None), "cada perfil, el suyo");
            drop((profiles, store));
            let store = SqliteStore::open(path).unwrap();
            assert_eq!(store.source_prefs(ana), Ok(Some(chosen)));
            store
                .set_source_prefs(ana, &SourcePrefs::default())
                .unwrap();
            assert_eq!(store.source_prefs(ana), Ok(Some(SourcePrefs::default())));
            let write = |text: &str| {
                let conn = store.conn().unwrap();
                conn.execute("UPDATE profiles SET source_prefs = ?1", [text])
                    .unwrap();
            };
            for damaged in ["{", "3", ""] {
                write(damaged);
                assert_eq!(store.source_prefs(ana), Ok(None), "{damaged}");
            }
            write(r#"{"preferred":"xx","only":["xx","en",4]}"#);
            let kept = SourcePrefs {
                only: vec![Language::English],
                ..SourcePrefs::default()
            };
            assert_eq!(store.source_prefs(ana), Ok(Some(kept)));
            let gone = ProfileId(99);
            assert!(store.source_prefs(gone).is_err());
            assert!(
                store
                    .set_source_prefs(gone, &SourcePrefs::default())
                    .is_err()
            );
        });
    }

    #[test]
    fn the_device_preferences_move_to_every_profile() {
        with_temp_db("settings-sources-upgrade", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            let ana = ManageProfiles::new(store.clone()).create("Ana").unwrap().id;
            store
                .conn()
                .unwrap()
                .execute_batch(
                    r#"ALTER TABLE profiles DROP COLUMN source_prefs;
                     INSERT INTO settings VALUES ('source_prefs', '{"preferred":"ja"}');
                     PRAGMA user_version = 9;"#,
                )
                .unwrap();
            drop(store);
            let store = SqliteStore::open(path).unwrap();
            let prefs = store.source_prefs(ana).unwrap().unwrap();
            assert_eq!(prefs.preferred, Some(Language::Japanese));
        });
    }

    #[test]
    fn unknown_stored_value_falls_back_to_the_default() {
        with_temp_db("settings-invalid", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            let settings = ManageSettings::new(store.clone());
            store
                .conn()
                .unwrap()
                .execute(
                    "INSERT INTO settings VALUES ('display_mode', 'hologram')",
                    [],
                )
                .unwrap();
            assert_eq!(store.display_mode(), Ok(None));
            assert_eq!(settings.display_mode(), Ok(DisplayMode::Desktop));
            store
                .conn()
                .unwrap()
                .execute("UPDATE settings SET value = X'FF'", [])
                .unwrap();
            assert_eq!(store.display_mode(), Ok(None));
            assert_eq!(settings.display_mode(), Ok(DisplayMode::Desktop));
        });
    }

    #[test]
    fn propagates_sqlite_errors() {
        with_temp_db("settings-sqlite-error", |path| {
            let store = SqliteStore::open(path).unwrap();
            store
                .conn()
                .unwrap()
                .execute_batch("DROP TABLE settings")
                .unwrap();
            assert!(matches!(
                store.display_mode(),
                Err(SettingsError::Storage(_))
            ));
        });
    }

    #[test]
    fn version_two_database_upgrades_keeping_profiles_and_addons() {
        with_temp_db("settings-upgrade", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            let profiles = ManageProfiles::new(store.clone());
            let expected_profiles = [
                profiles.create("Ana").unwrap(),
                profiles.create("Luis").unwrap(),
            ];
            let expected_addons = [
                addon("https://example.com/z", "Z"),
                addon("https://example.com/a", "A"),
            ];
            for addon in &expected_addons {
                store.save(addon).unwrap();
            }
            store
                .conn()
                .unwrap()
                .execute_batch(
                    "DROP TABLE collection_titles; DROP TABLE collections;
                     DROP TABLE playback_progress; DROP TABLE library_entries;
                     DROP TABLE settings; DROP TABLE metadata_ids;
                     ALTER TABLE addons DROP COLUMN version;
                     ALTER TABLE addons DROP COLUMN resources;
                     ALTER TABLE addons DROP COLUMN types;
                     ALTER TABLE profiles DROP COLUMN source_prefs;
                     PRAGMA user_version = 2;",
                )
                .unwrap();
            drop(profiles);
            drop(store);

            let store = Arc::new(SqliteStore::open(path).unwrap());
            assert_eq!(schema_version(&store.conn().unwrap()), 10);
            assert_eq!(
                ManageProfiles::new(store.clone()).list().unwrap(),
                expected_profiles
            );
            assert_eq!(store.list().unwrap(), expected_addons);
            assert_eq!(store.display_mode(), Ok(None));
        });
    }
}
