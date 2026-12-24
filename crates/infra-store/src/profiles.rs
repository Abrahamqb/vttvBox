//! Adaptador SQLite del almacén de perfiles locales.

use crate::SqliteStore;
use application::{ProfileError, ProfileStore};
use domain::{AudioPreference, Language, Preferences, Profile, ProfileId};
use rusqlite::{Connection, Error, OptionalExtension, Row, ffi::SQLITE_CONSTRAINT_UNIQUE};
use unicase::UniCase;

/// Añade a la conexión la comparación de nombres sin distinguir mayúsculas, que usan los índices de
/// perfiles y colecciones.
pub(super) fn register_name_collation(conn: &Connection) -> rusqlite::Result<()> {
    conn.create_collation("PROFILE_NAME", |left, right| {
        UniCase::unicode(left).cmp(&UniCase::unicode(right))
    })
}

impl ProfileStore for SqliteStore {
    fn list(&self) -> Result<Vec<Profile>, ProfileError> {
        let conn = self.conn().map_err(storage)?;
        let mut stmt = conn
            .prepare("SELECT id, name, language, subtitles FROM profiles ORDER BY id")
            .map_err(sql_error)?;
        let rows = stmt.query_map([], read_profile).map_err(sql_error)?;
        rows.collect::<Result<_, _>>().map_err(sql_error)
    }

    fn insert(&self, name: &str) -> Result<Profile, ProfileError> {
        self.conn()
            .map_err(storage)?
            .query_row(
                "INSERT INTO profiles (name) VALUES (?1) RETURNING id, name, language, subtitles",
                [name],
                read_profile,
            )
            .map_err(sql_error)
    }

    fn rename(&self, id: ProfileId, name: &str) -> Result<Profile, ProfileError> {
        self.conn()
            .map_err(storage)?
            .query_row(
                "UPDATE profiles SET name = ?1 WHERE id = ?2
                 RETURNING id, name, language, subtitles",
                (name, id.0),
                read_profile,
            )
            .optional()
            .map_err(sql_error)?
            .ok_or(ProfileError::NotFound)
    }

    fn set_preferences(
        &self,
        id: ProfileId,
        preferences: Preferences,
    ) -> Result<Profile, ProfileError> {
        let audio = preferences.audio.map(|audio| match audio {
            AudioPreference::Original => ORIGINAL,
            AudioPreference::Language(language) => language.code(),
        });
        self.conn()
            .map_err(storage)?
            .query_row(
                "UPDATE profiles SET language = ?1, subtitles = ?2 WHERE id = ?3
                 RETURNING id, name, language, subtitles",
                (audio, preferences.subtitles.map(Language::code), id.0),
                read_profile,
            )
            .optional()
            .map_err(sql_error)?
            .ok_or(ProfileError::NotFound)
    }

    fn delete(&self, id: ProfileId) -> Result<(), ProfileError> {
        let deleted = self
            .conn()
            .map_err(storage)?
            .execute("DELETE FROM profiles WHERE id = ?1", [id.0])
            .map_err(sql_error)?;
        if deleted == 0 {
            return Err(ProfileError::NotFound);
        }
        Ok(())
    }
}

fn read_profile(row: &Row<'_>) -> rusqlite::Result<Profile> {
    Ok(Profile {
        id: ProfileId(row.get(0)?),
        name: row.get(1)?,
        // Un código que esta versión no conoce cuenta como sin preferencia.
        preferences: Preferences {
            audio: row
                .get::<_, Option<String>>(2)?
                .and_then(|code| match code.as_str() {
                    ORIGINAL => Some(AudioPreference::Original),
                    code => Language::from_code(code)
                        .filter(|language| language.is_audio_choice())
                        .map(AudioPreference::Language),
                }),
            subtitles: row
                .get::<_, Option<String>>(3)?
                .and_then(|code| Language::from_code(&code))
                .filter(|language| Language::SUBTITLE_CHOICES.contains(language)),
        },
    })
}

/// Lo que guarda `language` con el audio en el idioma original.
const ORIGINAL: &str = "original";

fn storage(error: impl std::fmt::Display) -> ProfileError {
    ProfileError::Storage(error.to_string())
}

fn sql_error(error: Error) -> ProfileError {
    match error {
        Error::SqliteFailure(code, _) if code.extended_code.get() == SQLITE_CONSTRAINT_UNIQUE => {
            ProfileError::DuplicateName
        }
        error => storage(error),
    }
}
