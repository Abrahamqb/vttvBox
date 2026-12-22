//! Adaptador SQLite del almacén de perfiles locales.

use crate::SqliteStore;
use application::{ProfileError, ProfileStore};
use domain::{Language, Profile, ProfileId};
use rusqlite::{Connection, Error, OptionalExtension, Row, ffi::SQLITE_CONSTRAINT_UNIQUE};
use unicase::UniCase;

pub(super) fn register_name_collation(conn: &Connection) -> rusqlite::Result<()> {
    conn.create_collation("PROFILE_NAME", |left, right| {
        UniCase::unicode(left).cmp(&UniCase::unicode(right))
    })
}

impl ProfileStore for SqliteStore {
    fn list(&self) -> Result<Vec<Profile>, ProfileError> {
        let conn = self.conn().map_err(storage)?;
        let mut stmt = conn
            .prepare("SELECT id, name, language FROM profiles ORDER BY id")
            .map_err(sql_error)?;
        let rows = stmt.query_map([], read_profile).map_err(sql_error)?;
        rows.collect::<Result<_, _>>().map_err(sql_error)
    }

    fn insert(&self, name: &str) -> Result<Profile, ProfileError> {
        self.conn()
            .map_err(storage)?
            .query_row(
                "INSERT INTO profiles (name) VALUES (?1) RETURNING id, name, language",
                [name],
                read_profile,
            )
            .map_err(sql_error)
    }

    fn rename(&self, id: ProfileId, name: &str) -> Result<Profile, ProfileError> {
        self.conn()
            .map_err(storage)?
            .query_row(
                "UPDATE profiles SET name = ?1 WHERE id = ?2 RETURNING id, name, language",
                (name, id.0),
                read_profile,
            )
            .optional()
            .map_err(sql_error)?
            .ok_or(ProfileError::NotFound)
    }

    fn set_language(
        &self,
        id: ProfileId,
        language: Option<Language>,
    ) -> Result<Profile, ProfileError> {
        self.conn()
            .map_err(storage)?
            .query_row(
                "UPDATE profiles SET language = ?1 WHERE id = ?2 RETURNING id, name, language",
                (language.map(Language::code), id.0),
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
        language: row
            .get::<_, Option<String>>(2)?
            .as_deref()
            .and_then(Language::from_code),
    })
}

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
