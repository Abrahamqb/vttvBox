//! Adaptador SQLite de las preferencias del dispositivo (AD-52) y de la pestaña de fuentes de
//! cada perfil (AD-101, AD-108).

use crate::SqliteStore;
use application::{
    DisplayMode, NavPlace, SettingsError, SettingsStore, SourcePrefs, SourceTab, VideoPath,
};
use domain::{Language, ProfileId};
use rusqlite::OptionalExtension;
use rusqlite::types::ValueRef;
use serde_json::{Value, json};

const DISPLAY_MODE: &str = "display_mode";
const NAV_PLACE: &str = "nav_place";
const CACHE_GB: &str = "torrent_cache_gb";
const IMAGE_MB: &str = "image_cache_mb";
const CHECK_LANGUAGES: &str = "check_source_languages";
const TEST_SOURCES: &str = "test_sources";
const DISCARD_SILENT: &str = "discard_silent_sources";
const TEST_COUNT: &str = "test_sources_count";
const TORRENTS_ALWAYS_ON: &str = "torrents_always_on";
const LANGUAGES: &str = "language_preferences";
const SKIP_INTROS: &str = "skip_intros";
const LIVE_AVATAR: &str = "live_avatar";
const RESOURCE_MONITOR: &str = "resource_monitor";
const VIDEO_PATH: &str = "video_path";

fn error(e: impl std::fmt::Display) -> SettingsError {
    SettingsError::Storage(e.to_string())
}

impl SettingsStore for SqliteStore {
    fn display_mode(&self) -> Result<Option<DisplayMode>, SettingsError> {
        Ok(match self.text(DISPLAY_MODE)?.as_deref() {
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
        self.save_setting(DISPLAY_MODE, value)
    }

    fn nav_place(&self) -> Result<Option<NavPlace>, SettingsError> {
        Ok(match self.text(NAV_PLACE)?.as_deref() {
            Some("top") => Some(NavPlace::Top),
            Some("left") => Some(NavPlace::Left),
            Some("right") => Some(NavPlace::Right),
            _ => None,
        })
    }

    fn set_nav_place(&self, place: NavPlace) -> Result<(), SettingsError> {
        let value = match place {
            NavPlace::Top => "top",
            NavPlace::Left => "left",
            NavPlace::Right => "right",
        };
        self.save_setting(NAV_PLACE, value)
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

    fn check_languages(&self) -> Result<Option<bool>, SettingsError> {
        Ok(self.number(CHECK_LANGUAGES)?.map(|value| value != 0))
    }

    fn set_check_languages(&self, on: bool) -> Result<(), SettingsError> {
        self.save_setting(CHECK_LANGUAGES, if on { "1" } else { "0" })
    }

    fn test_sources(&self) -> Result<Option<bool>, SettingsError> {
        Ok(self.number(TEST_SOURCES)?.map(|value| value != 0))
    }

    fn set_test_sources(&self, on: bool) -> Result<(), SettingsError> {
        self.save_setting(TEST_SOURCES, if on { "1" } else { "0" })
    }

    fn discard_silent(&self) -> Result<Option<bool>, SettingsError> {
        Ok(self.number(DISCARD_SILENT)?.map(|value| value != 0))
    }

    fn set_discard_silent(&self, on: bool) -> Result<(), SettingsError> {
        self.save_setting(DISCARD_SILENT, if on { "1" } else { "0" })
    }

    fn test_count(&self) -> Result<Option<u32>, SettingsError> {
        self.number(TEST_COUNT)
    }

    fn set_test_count(&self, count: u32) -> Result<(), SettingsError> {
        self.save_setting(TEST_COUNT, &count.to_string())
    }

    fn torrents_always_on(&self) -> Result<Option<bool>, SettingsError> {
        // Solo lo que se guardó al aceptar cuenta como consentimiento.
        Ok(self.text(TORRENTS_ALWAYS_ON)?.map(|value| value == "1"))
    }

    fn set_torrents_always_on(&self, on: bool) -> Result<(), SettingsError> {
        self.save_setting(TORRENTS_ALWAYS_ON, if on { "1" } else { "0" })
    }

    fn languages(&self) -> Result<Option<bool>, SettingsError> {
        Ok(self.number(LANGUAGES)?.map(|value| value != 0))
    }

    fn set_languages(&self, on: bool) -> Result<(), SettingsError> {
        self.save_setting(LANGUAGES, if on { "1" } else { "0" })
    }

    fn skip_intros(&self) -> Result<Option<bool>, SettingsError> {
        Ok(self.number(SKIP_INTROS)?.map(|value| value != 0))
    }

    fn set_skip_intros(&self, on: bool) -> Result<(), SettingsError> {
        self.save_setting(SKIP_INTROS, if on { "1" } else { "0" })
    }

    fn live_avatar(&self) -> Result<Option<bool>, SettingsError> {
        Ok(self.number(LIVE_AVATAR)?.map(|value| value != 0))
    }

    fn set_live_avatar(&self, on: bool) -> Result<(), SettingsError> {
        self.save_setting(LIVE_AVATAR, if on { "1" } else { "0" })
    }

    fn resource_monitor(&self) -> Result<Option<bool>, SettingsError> {
        Ok(self.number(RESOURCE_MONITOR)?.map(|value| value != 0))
    }

    fn set_resource_monitor(&self, on: bool) -> Result<(), SettingsError> {
        self.save_setting(RESOURCE_MONITOR, if on { "1" } else { "0" })
    }

    fn video_path(&self) -> Result<Option<VideoPath>, SettingsError> {
        Ok(match self.text(VIDEO_PATH)?.as_deref() {
            Some("automatic") => Some(VideoPath::Automatic),
            Some("composed") => Some(VideoPath::Composed),
            Some("window") => Some(VideoPath::Window),
            Some("compatible") => Some(VideoPath::Compatible),
            _ => None,
        })
    }

    fn set_video_path(&self, path: VideoPath) -> Result<(), SettingsError> {
        let value = match path {
            VideoPath::Automatic => "automatic",
            VideoPath::Composed => "composed",
            VideoPath::Window => "window",
            VideoPath::Compatible => "compatible",
        };
        self.save_setting(VIDEO_PATH, value)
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
        // Un texto dañado cuenta como sin elegir.
        Ok(saved
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())
            .filter(Value::is_object)
            .map(|saved| SourcePrefs { tab: tab(&saved) }))
    }

    fn set_source_prefs(
        &self,
        profile: ProfileId,
        prefs: SourcePrefs,
    ) -> Result<(), SettingsError> {
        let value = match prefs.tab {
            None => json!({}),
            Some(SourceTab::All) => json!({ "tab": ALL }),
            // Uno solo, como lo guardaban las versiones anteriores.
            Some(SourceTab::Languages(languages)) => match languages.as_slice() {
                [one] => json!({ "tab": one.code() }),
                several => {
                    let codes: Vec<_> = several.iter().map(|language| language.code()).collect();
                    json!({ "tab": codes })
                }
            },
        };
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

/// Lo que guarda `tab` con todas las fuentes.
const ALL: &str = "all";

/// La pestaña guardada o, en lo que guardó la versión publicada, el primer idioma de su filtro.
/// Lo que no se conoce no elige ninguna.
fn tab(saved: &Value) -> Option<SourceTab> {
    if let Some(codes) = saved["tab"].as_array() {
        let mut languages: Vec<Language> = Vec::new();
        for language in codes.iter().filter_map(Value::as_str) {
            if let Some(language) = Language::from_code(language)
                && !languages.contains(&language)
            {
                languages.push(language);
            }
        }
        return (!languages.is_empty()).then_some(SourceTab::Languages(languages));
    }
    match saved["tab"].as_str() {
        Some(ALL) => Some(SourceTab::All),
        Some(code) => Language::from_code(code).map(SourceTab::language),
        None => saved["only"]
            .as_array()?
            .iter()
            .filter_map(|code| Language::of_track(code.as_str(), None))
            .find(|language| language.name().is_some())
            .map(SourceTab::language),
    }
}

impl SqliteStore {
    fn number(&self, key: &str) -> Result<Option<u32>, SettingsError> {
        Ok(self.text(key)?.and_then(|text| text.parse().ok()))
    }

    /// Lo guardado en `key`; `None` si no hay nada o no es texto.
    pub(super) fn text(&self, key: &str) -> Result<Option<String>, SettingsError> {
        let text = self
            .conn()
            .map_err(error)?
            .query_row("SELECT value FROM settings WHERE key = ?1", [key], |row| {
                Ok(match row.get_ref(0)? {
                    ValueRef::Text(text) => std::str::from_utf8(text).ok().map(str::to_owned),
                    _ => None,
                })
            })
            .optional()
            .map_err(error)?;
        Ok(text.flatten())
    }

    /// Guarda una preferencia, sustituyendo la que hubiera con esa clave.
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
            assert_eq!(settings.torrents_always_on(), Ok(false));
            settings.set_torrents_always_on(true).unwrap();
            assert_eq!(settings.skip_intros(), Ok(true));
            settings.set_skip_intros(false).unwrap();
            assert_eq!(settings.live_avatar(), Ok(true));
            settings.set_live_avatar(false).unwrap();
            assert_eq!(settings.test_sources(), Ok(false));
            settings.set_test_sources(true).unwrap();
            assert_eq!(settings.discard_silent(), Ok(true));
            settings.set_discard_silent(false).unwrap();
            assert_eq!(settings.test_count(), Ok(10));
            settings.set_test_count(500).unwrap();
            assert_eq!(settings.test_count(), Ok(99));
            settings.set_test_count(25).unwrap();
            assert_eq!(settings.resource_monitor(), Ok(false));
            settings.set_resource_monitor(true).unwrap();
            assert_eq!(settings.video_path(), Ok(VideoPath::Automatic));
            for path in [
                VideoPath::Automatic,
                VideoPath::Composed,
                VideoPath::Compatible,
                VideoPath::Window,
            ] {
                settings.set_video_path(path).unwrap();
                assert_eq!(settings.video_path(), Ok(path));
            }
            assert_eq!(settings.nav_place(), Ok(NavPlace::Top));
            for place in [NavPlace::Left, NavPlace::Top, NavPlace::Right] {
                settings.set_nav_place(place).unwrap();
                assert_eq!(settings.nav_place(), Ok(place));
            }
            drop(settings);
            let settings = ManageSettings::new(Arc::new(SqliteStore::open(path).unwrap()));
            assert_eq!(settings.display_mode(), Ok(DisplayMode::Television));
            assert_eq!(settings.cache_gb(), Ok(Some(8)));
            assert_eq!(settings.image_mb(), Ok(Some(256)));
            assert_eq!(settings.torrents_always_on(), Ok(true));
            assert_eq!(settings.skip_intros(), Ok(false));
            assert_eq!(settings.live_avatar(), Ok(false));
            assert_eq!(settings.test_sources(), Ok(true));
            assert_eq!(settings.discard_silent(), Ok(false));
            assert_eq!(settings.test_count(), Ok(25));
            assert_eq!(settings.resource_monitor(), Ok(true));
            assert_eq!(settings.video_path(), Ok(VideoPath::Window));
            assert_eq!(settings.nav_place(), Ok(NavPlace::Right));
        });
    }

    #[test]
    fn the_source_tab_is_of_each_profile_and_survives_reopening() {
        with_temp_db("settings-source-tab", |path| {
            let store = Arc::new(SqliteStore::open(path).unwrap());
            let profiles = ManageProfiles::new(store.clone());
            let ana = profiles.create("Ana").unwrap().id;
            let luis = profiles.create("Luis").unwrap().id;
            assert_eq!(store.source_prefs(ana), Ok(None));
            let french = SourceTab::language(Language::Other(*b"fra"));
            let two = french.toggled(Language::Japanese);
            for tab in [None, Some(SourceTab::All), Some(two), Some(french.clone())] {
                let prefs = SourcePrefs { tab };
                store.set_source_prefs(ana, prefs.clone()).unwrap();
                assert_eq!(store.source_prefs(ana), Ok(Some(prefs)));
            }
            assert_eq!(store.source_prefs(luis), Ok(None), "cada perfil, el suyo");
            drop(profiles);
            drop(store);

            let store = SqliteStore::open(path).unwrap();
            assert_eq!(
                store.source_prefs(ana),
                Ok(Some(SourcePrefs { tab: Some(french) }))
            );
            let gone = ProfileId(99);
            assert!(store.source_prefs(gone).is_err());
            assert!(
                store
                    .set_source_prefs(gone, SourcePrefs::default())
                    .is_err()
            );
        });
    }

    #[test]
    fn the_published_format_is_read_and_a_damaged_value_counts_as_unset() {
        let store = Arc::new(SqliteStore::open(std::path::Path::new(":memory:")).unwrap());
        let ana = ManageProfiles::new(store.clone()).create("Ana").unwrap().id;
        let read = |saved: &str| {
            store
                .conn()
                .unwrap()
                .execute("UPDATE profiles SET source_prefs = ?1", [saved])
                .unwrap();
            store.source_prefs(ana).unwrap()
        };
        let tab = |language| {
            Some(SourcePrefs {
                tab: Some(SourceTab::language(language)),
            })
        };
        let none = Some(SourcePrefs::default());
        for (saved, expected) in [
            (
                r#"{"preferred":"ja","only":["es-mx","en"],"fewest_seeds_first":true}"#,
                tab(Language::SpanishLatam),
            ),
            (r#"{"only":["xx",4,"fr"]}"#, tab(Language::Other(*b"fra"))),
            (r#"{"only":["es"]}"#, tab(Language::Spanish)),
            (r#"{"preferred":"ja","only":[]}"#, none.clone()),
            (r#"{"only":"en"}"#, none.clone()),
            (r#"{"tab":"xx"}"#, none.clone()),
            (r#"{"tab":["xx",4]}"#, none),
            (r#"{"tab":["xx","en","en"]}"#, tab(Language::English)),
            (
                r#"{"tab":"all"}"#,
                Some(SourcePrefs {
                    tab: Some(SourceTab::All),
                }),
            ),
            ("{", None),
            ("3", None),
            ("", None),
        ] {
            assert_eq!(read(saved), expected, "{saved}");
        }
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
                     ALTER TABLE profiles DROP COLUMN language;
                     ALTER TABLE profiles DROP COLUMN subtitles;
                     ALTER TABLE profiles DROP COLUMN source_prefs;
                     DROP TABLE source_languages;
                     PRAGMA user_version = 2;",
                )
                .unwrap();
            drop(profiles);
            drop(store);

            let store = Arc::new(SqliteStore::open(path).unwrap());
            assert_eq!(schema_version(&store.conn().unwrap()), 15);
            assert_eq!(
                ManageProfiles::new(store.clone()).list().unwrap(),
                expected_profiles
            );
            assert_eq!(store.list().unwrap(), expected_addons);
            assert_eq!(store.display_mode(), Ok(None));
        });
    }
}
