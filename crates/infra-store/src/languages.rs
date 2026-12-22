//! Idiomas comprobados de las fuentes por torrent (HU-59, AD-100).

use crate::SqliteStore;
use application::{LanguageMemory, SettingsError};
use domain::TorrentFile;
use rusqlite::OptionalExtension;

fn error(e: impl std::fmt::Display) -> SettingsError {
    SettingsError::Storage(e.to_string())
}

impl LanguageMemory for SqliteStore {
    fn codes(&self, files: &[TorrentFile]) -> Result<Vec<Option<Vec<String>>>, SettingsError> {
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
                Ok(codes.map(|codes| {
                    codes
                        .split(',')
                        .filter(|code| !code.is_empty())
                        .map(str::to_owned)
                        .collect()
                }))
            })
            .collect()
    }

    fn remember(&self, file: &TorrentFile, codes: &[String]) -> Result<(), SettingsError> {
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
        let codes = |codes: &[&str]| codes.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>();
        assert_eq!(store.codes(&files).unwrap(), [None, None, None]);
        store.remember(&files[0], &codes(&["eng"])).unwrap();
        store.remember(&files[1], &[]).unwrap();
        store
            .remember(&files[0], &codes(&["es-419", "jpn"]))
            .unwrap();
        assert_eq!(
            store.codes(&files).unwrap(),
            [Some(codes(&["es-419", "jpn"])), Some(vec![]), None]
        );
    }
}
