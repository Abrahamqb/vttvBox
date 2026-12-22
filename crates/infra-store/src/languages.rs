//! Idiomas comprobados de las fuentes por torrent (HU-59, AD-100).

use crate::SqliteStore;
use application::{LanguageMemory, SettingsError};
use domain::{Language, TorrentFile};
use rusqlite::OptionalExtension;

fn error(e: impl std::fmt::Display) -> SettingsError {
    SettingsError::Storage(e.to_string())
}

impl LanguageMemory for SqliteStore {
    fn languages(
        &self,
        files: &[TorrentFile],
    ) -> Result<Vec<Option<Vec<Language>>>, SettingsError> {
        let conn = self.conn().map_err(error)?;
        let mut query = conn
            .prepare(
                "SELECT languages FROM source_languages
                 WHERE info_hash = ?1 AND coalesce(file_index, -1) = coalesce(?2, -1)",
            )
            .map_err(error)?;
        files
            .iter()
            .map(|file| {
                let codes: Option<String> = query
                    .query_row((&file.info_hash, file.file_index), |row| row.get(0))
                    .optional()
                    .map_err(error)?;
                // Un código que no se conoce se ignora.
                Ok(codes.map(|codes| codes.split(',').filter_map(Language::from_code).collect()))
            })
            .collect()
    }

    fn remember(&self, file: &TorrentFile, languages: &[Language]) -> Result<(), SettingsError> {
        let codes: Vec<_> = languages.iter().map(|language| language.code()).collect();
        self.conn()
            .map_err(error)?
            .execute(
                "INSERT OR REPLACE INTO source_languages (info_hash, file_index, languages)
                 VALUES (?1, ?2, ?3)",
                (&file.info_hash, file.file_index, codes.join(",")),
            )
            .map_err(error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn file(file_index: Option<u32>) -> TorrentFile {
        TorrentFile {
            info_hash: "a".repeat(40),
            file_index,
            trackers: vec![],
        }
    }

    #[test]
    fn what_was_checked_is_remembered_by_torrent_and_file() {
        let store = SqliteStore::open(Path::new(":memory:")).unwrap();
        let files = [file(None), file(Some(0)), file(Some(1))];
        assert_eq!(store.languages(&files).unwrap(), [None, None, None]);
        store.remember(&files[0], &[Language::English]).unwrap();
        store.remember(&files[1], &[]).unwrap();
        store
            .remember(&files[0], &[Language::SpanishLatam, Language::English])
            .unwrap();
        assert_eq!(
            store.languages(&files).unwrap(),
            [
                Some(vec![Language::SpanishLatam, Language::English]),
                Some(vec![]),
                None
            ]
        );
        store
            .conn()
            .unwrap()
            .execute("UPDATE source_languages SET languages = 'xx,en'", [])
            .unwrap();
        assert_eq!(
            store.languages(&files[..1]).unwrap(),
            [Some(vec![Language::English])]
        );
    }
}
