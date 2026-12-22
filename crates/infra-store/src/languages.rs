//! Idiomas comprobados de las fuentes por torrent (HU-59, AD-100).

use crate::SqliteStore;
use application::{LanguageMemory, SettingsError, SourceCodes};
use domain::TorrentFile;
use rusqlite::OptionalExtension;

fn error(e: impl std::fmt::Display) -> SettingsError {
    SettingsError::Storage(e.to_string())
}

fn split(codes: &str) -> Vec<String> {
    codes
        .split(',')
        .filter(|code| !code.is_empty())
        .map(str::to_owned)
        .collect()
}

impl LanguageMemory for SqliteStore {
    fn codes(&self, files: &[TorrentFile]) -> Result<Vec<Option<SourceCodes>>, SettingsError> {
        let conn = self.conn().map_err(error)?;
        let mut query = conn
            .prepare(
                "SELECT languages, subtitles FROM source_languages
                 WHERE info_hash = ?1 AND coalesce(file_index, -1) = coalesce(?2, -1)",
            )
            .map_err(error)?;
        files
            .iter()
            .map(|file| {
                query
                    .query_row((&file.info_hash, file.file_index), |row| {
                        Ok(SourceCodes {
                            audio: split(&row.get::<_, String>(0)?),
                            subtitles: row.get::<_, Option<String>>(1)?.as_deref().map(split),
                        })
                    })
                    .optional()
                    .map_err(error)
            })
            .collect()
    }

    fn remember(&self, file: &TorrentFile, codes: &SourceCodes) -> Result<(), SettingsError> {
        self.conn()
            .map_err(error)?
            .execute(
                "INSERT OR REPLACE INTO source_languages
                     (info_hash, file_index, languages, subtitles)
                 VALUES (?1, ?2, ?3, ?4)",
                (
                    &file.info_hash,
                    file.file_index,
                    codes.audio.join(","),
                    codes.subtitles.as_ref().map(|codes| codes.join(",")),
                ),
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
        let list = |codes: &[&str]| codes.iter().map(|c| (*c).to_owned()).collect::<Vec<_>>();
        let codes = |audio: &[&str], subtitles: Option<&[&str]>| SourceCodes {
            audio: list(audio),
            subtitles: subtitles.map(list),
        };
        assert_eq!(store.codes(&files).unwrap(), [None, None, None]);
        store.remember(&files[0], &codes(&["eng"], None)).unwrap();
        // Sin subtítulos completos no es lo mismo que no haberlos mirado.
        store.remember(&files[1], &codes(&[], Some(&[]))).unwrap();
        let both = codes(&["es-419", "jpn"], Some(&["spa"]));
        store.remember(&files[0], &both).unwrap();
        assert_eq!(
            store.codes(&files).unwrap(),
            [Some(both), Some(codes(&[], Some(&[]))), None]
        );
    }
}
