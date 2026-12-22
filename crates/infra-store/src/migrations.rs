//! Migraciones de esquema de la base local (AD-49).

use crate::storage;
use application::AddonError;
use rusqlite::{Connection, TransactionBehavior};

// La posición (desde 1) es la versión que deja cada migración.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS addons (
        manifest_url TEXT PRIMARY KEY NOT NULL,
        name TEXT NOT NULL
    );",
    "CREATE TABLE profiles (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL COLLATE PROFILE_NAME UNIQUE
    );",
    // Preferencias del dispositivo, no del perfil (AD-52).
    "CREATE TABLE settings (
        key TEXT PRIMARY KEY NOT NULL,
        value TEXT NOT NULL
    );",
    "CREATE TABLE library_entries (
        id INTEGER PRIMARY KEY,
        profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
        list TEXT NOT NULL CHECK (list IN ('favorites', 'watchlist')),
        title_kind TEXT NOT NULL CHECK (title_kind IN ('movie', 'series')),
        title_id TEXT NOT NULL,
        name TEXT NOT NULL,
        poster TEXT,
        UNIQUE (profile_id, list, title_kind, title_id)
    );",
    "CREATE TABLE playback_progress (
        profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
        title_kind TEXT NOT NULL CHECK (title_kind IN ('movie', 'series')),
        title_id TEXT NOT NULL,
        name TEXT NOT NULL,
        poster TEXT,
        season INTEGER,
        episode INTEGER,
        position_secs REAL NOT NULL,
        duration_secs REAL,
        updated_at_ms INTEGER NOT NULL
    );
    CREATE UNIQUE INDEX playback_progress_key ON playback_progress (
        profile_id, title_kind, title_id, coalesce(season, -1), coalesce(episode, -1)
    );",
    "CREATE TABLE collections (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        profile_id INTEGER NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
        name TEXT NOT NULL COLLATE PROFILE_NAME,
        UNIQUE (profile_id, name)
    );
    CREATE TABLE collection_titles (
        id INTEGER PRIMARY KEY,
        collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
        title_kind TEXT NOT NULL CHECK (title_kind IN ('movie', 'series')),
        title_id TEXT NOT NULL,
        name TEXT NOT NULL,
        poster TEXT,
        UNIQUE (collection_id, title_kind, title_id)
    );
    CREATE INDEX collection_titles_order ON collection_titles (collection_id, id);",
    // Marca pegajosa de visto (AD-56). El 0,9 repite el umbral de `ProgressEntry::is_watched`.
    "ALTER TABLE playback_progress ADD COLUMN watched INTEGER NOT NULL DEFAULT 0;
    UPDATE playback_progress SET watched = coalesce(position_secs >= duration_secs * 0.9, 0);",
    // Metadatos del manifiesto (AD-64).
    "ALTER TABLE addons ADD COLUMN version TEXT;
    ALTER TABLE addons ADD COLUMN resources TEXT NOT NULL DEFAULT '[]';
    ALTER TABLE addons ADD COLUMN types TEXT NOT NULL DEFAULT '[]';",
    // Identidad de cada título frente a su número de IMDb (AD-81).
    "CREATE TABLE metadata_ids (
        kind TEXT NOT NULL,
        title_id TEXT NOT NULL,
        imdb_id TEXT NOT NULL,
        PRIMARY KEY(kind, title_id),
        UNIQUE(kind, imdb_id)
    );",
    // Idioma de audio del perfil (AD-105).
    "ALTER TABLE profiles ADD COLUMN language TEXT;",
    // Idiomas comprobados de cada torrent y archivo (AD-106). Vacío: comprobado sin idioma.
    "CREATE TABLE source_languages (
        info_hash TEXT NOT NULL,
        file_index INTEGER,
        languages TEXT NOT NULL
    );
    CREATE UNIQUE INDEX source_languages_file
        ON source_languages (info_hash, coalesce(file_index, -1));",
    // Idioma de los subtítulos del perfil (AD-107). `language` pasa a admitir «original».
    "ALTER TABLE profiles ADD COLUMN subtitles TEXT;",
    // Subtítulos de cada video comprobado (HU-62, AD-103). NULL: comprobado antes, no se sabe.
    "ALTER TABLE source_languages ADD COLUMN subtitles TEXT;",
];

pub(super) fn migrate(conn: &mut Connection) -> Result<(), AddonError> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(storage)?;
    let version: i32 = tx
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(storage)?;
    let current = usize::try_from(version).map_err(|_| unsupported(version))?;
    let pending = MIGRATIONS
        .get(current..)
        .ok_or(AddonError::NewerDatabase(version))?;
    for (offset, sql) in pending.iter().enumerate() {
        tx.execute_batch(sql).map_err(storage)?;
        tx.pragma_update(None, "user_version", (current + offset + 1) as i32)
            .map_err(storage)?;
    }
    tx.commit().map_err(storage)
}

fn unsupported(version: i32) -> AddonError {
    storage(format!("versión de base de datos no compatible: {version}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{schema_version, with_temp_db};
    use crate::{SqliteStore, profiles::register_name_collation};
    use rusqlite::types::Value;

    #[test]
    fn upgrades_previous_databases_preserving_complete_rows() {
        let queries = [
            "SELECT rowid, manifest_url, name FROM addons ORDER BY rowid",
            "SELECT id, name FROM profiles ORDER BY id",
            "SELECT * FROM settings ORDER BY key",
            "SELECT * FROM library_entries ORDER BY id",
            "SELECT rowid, profile_id, title_kind, title_id, name, poster, season, episode,
                    position_secs, duration_secs, updated_at_ms FROM playback_progress ORDER BY rowid",
            "SELECT * FROM collections ORDER BY id",
            "SELECT * FROM collection_titles ORDER BY id",
        ];
        for version in [3, 4, 5, 7, 8, 9] {
            with_temp_db("progress-upgrade", |path| {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                let legacy = Connection::open(path).unwrap();
                register_name_collation(&legacy).unwrap();
                for sql in &MIGRATIONS[..version] {
                    legacy.execute_batch(sql).unwrap();
                }
                legacy.execute_batch(
                    "INSERT INTO addons (manifest_url, name) VALUES ('https://example.com/z', 'Z'),
                                               ('https://example.com/a', 'A');
                     INSERT INTO profiles VALUES (3, 'Ana'), (9, 'Luis');
                     INSERT INTO settings VALUES ('display_mode', 'television'), ('test_key', 'otro valor');",
                ).unwrap();
                if version >= 4 {
                    legacy.execute_batch(
                        "INSERT INTO library_entries VALUES
                         (5, 3, 'favorites', 'movie', '18446744073709551615', 'Película', 'https://example.com/a.jpg'),
                         (7, 9, 'watchlist', 'series', '41', 'Serie', NULL);",
                    ).unwrap();
                }
                if version >= 5 {
                    legacy.execute_batch(
                        "INSERT INTO playback_progress (profile_id, title_kind, title_id, name,
                            poster, season, episode, position_secs, duration_secs, updated_at_ms) VALUES
                         (3, 'movie', '18446744073709551615', 'Película', 'https://example.com/a.jpg', NULL, NULL, 91.5, 100, 123),
                         (9, 'series', '41', 'Serie', NULL, 0, 2, 20.5, NULL, 456);",
                    ).unwrap();
                }
                if version >= 7 {
                    legacy.execute_batch(
                        "UPDATE playback_progress SET watched = 1 WHERE profile_id = 3;
                         INSERT INTO collections VALUES (4, 3, 'Para ver');
                         INSERT INTO collection_titles VALUES (6, 4, 'movie', '41', 'Película', NULL);",
                    ).unwrap();
                }
                legacy
                    .pragma_update(None, "user_version", version as i32)
                    .unwrap();
                assert_eq!(schema_version(&legacy), version as i32);
                let queries = &queries[..version.min(queries.len())];
                let before: Vec<_> = queries.iter().map(|sql| rows(&legacy, sql)).collect();
                drop(legacy);

                let store = SqliteStore::open(path).unwrap();
                let conn = store.conn().unwrap();
                assert_eq!(schema_version(&conn), 13);
                assert_eq!(
                    rows(&conn, "SELECT language FROM profiles"),
                    [[Value::Null], [Value::Null]]
                );
                let after: Vec<_> = queries.iter().map(|sql| rows(&conn, sql)).collect();
                assert_eq!(after, before);
                if version < 5 {
                    assert!(rows(&conn, "SELECT * FROM playback_progress").is_empty());
                } else {
                    // 91,5/100 queda visto; 20,5 sin duración, no.
                    let flags = rows(
                        &conn,
                        "SELECT watched FROM playback_progress ORDER BY rowid",
                    );
                    assert_eq!(flags, [[Value::Integer(1)], [Value::Integer(0)]]);
                }
                if version < 7 {
                    assert!(rows(&conn, "SELECT * FROM collections").is_empty());
                    assert!(rows(&conn, "SELECT * FROM collection_titles").is_empty());
                }
                assert_eq!(
                    rows(
                        &conn,
                        "SELECT version, resources, types FROM addons ORDER BY rowid"
                    ),
                    vec![
                        vec![
                            Value::Null,
                            Value::Text("[]".into()),
                            Value::Text("[]".into())
                        ];
                        2
                    ]
                );
            });
        }
    }

    #[test]
    fn upgrading_from_10_keeps_the_profile_language() {
        with_temp_db("languages-upgrade", |path| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let legacy = Connection::open(path).unwrap();
            register_name_collation(&legacy).unwrap();
            for sql in &MIGRATIONS[..10] {
                legacy.execute_batch(sql).unwrap();
            }
            legacy
                .execute_batch(
                    "INSERT INTO profiles VALUES (3, 'Ana', 'es-419');
                     INSERT INTO settings VALUES ('torrent_cache_gb', '8');",
                )
                .unwrap();
            legacy.pragma_update(None, "user_version", 10).unwrap();
            drop(legacy);

            let store = SqliteStore::open(path).unwrap();
            let conn = store.conn().unwrap();
            assert_eq!(schema_version(&conn), 13);
            assert_eq!(
                rows(&conn, "SELECT * FROM profiles"),
                [[
                    Value::Integer(3),
                    Value::Text("Ana".into()),
                    Value::Text("es-419".into()),
                    Value::Null
                ]]
            );
            assert_eq!(rows(&conn, "SELECT * FROM settings").len(), 1);
            assert!(rows(&conn, "SELECT * FROM source_languages").is_empty());
        });
    }

    /// Un perfil de antes queda con su audio y sin subtítulos (CA-60.1).
    #[test]
    fn upgrading_from_11_adds_no_subtitles_to_the_existing_profiles() {
        with_temp_db("subtitles-upgrade", |path| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let legacy = Connection::open(path).unwrap();
            register_name_collation(&legacy).unwrap();
            for sql in &MIGRATIONS[..11] {
                legacy.execute_batch(sql).unwrap();
            }
            legacy
                .execute_batch(
                    "INSERT INTO profiles VALUES (3, 'Ana', 'es-419'), (9, 'Luis', NULL);
                     INSERT INTO source_languages VALUES ('abc', 0, 'jpn');",
                )
                .unwrap();
            legacy.pragma_update(None, "user_version", 11).unwrap();
            drop(legacy);

            let store = SqliteStore::open(path).unwrap();
            let profiles = application::ProfileStore::list(&store).unwrap();
            let audio = domain::AudioPreference::Language(domain::Language::SpanishLatam);
            assert_eq!(profiles[0].preferences.audio, Some(audio));
            assert_eq!(profiles[0].preferences.subtitles, None);
            assert_eq!(profiles[1].preferences, domain::Preferences::default());
            let conn = store.conn().unwrap();
            assert_eq!(schema_version(&conn), 13);
            assert_eq!(rows(&conn, "SELECT * FROM source_languages").len(), 1);
        });
    }

    /// Lo comprobado antes no dice nada de subtítulos (CA-62.1).
    #[test]
    fn upgrading_from_12_keeps_what_was_checked_without_subtitles() {
        with_temp_db("source-subtitles-upgrade", |path| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let legacy = Connection::open(path).unwrap();
            register_name_collation(&legacy).unwrap();
            for sql in &MIGRATIONS[..12] {
                legacy.execute_batch(sql).unwrap();
            }
            legacy
                .execute_batch("INSERT INTO source_languages VALUES ('abc', 0, 'jpn')")
                .unwrap();
            legacy.pragma_update(None, "user_version", 12).unwrap();
            drop(legacy);

            let store = SqliteStore::open(path).unwrap();
            let file = domain::TorrentFile {
                info_hash: "abc".into(),
                file_index: Some(0),
                trackers: vec![],
            };
            let known = application::LanguageMemory::codes(&store, &[file]).unwrap();
            let expected = application::SourceCodes {
                audio: vec!["jpn".into()],
                subtitles: None,
            };
            assert_eq!(known, [Some(expected)]);
            assert_eq!(schema_version(&store.conn().unwrap()), 13);
        });
    }

    #[test]
    fn failed_migration_rolls_back_every_pending_step() {
        with_temp_db("migration-rollback", |path| {
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let legacy = Connection::open(path).unwrap();
            register_name_collation(&legacy).unwrap();
            for sql in &MIGRATIONS[..3] {
                legacy.execute_batch(sql).unwrap();
            }
            legacy.pragma_update(None, "user_version", 3).unwrap();
            // Choca con la migración 6, después de que 4 y 5 hayan creado sus tablas.
            legacy
                .execute_batch("CREATE VIEW collections AS SELECT 1")
                .unwrap();
            drop(legacy);

            assert!(SqliteStore::open(path).is_err());
            let conn = Connection::open(path).unwrap();
            assert_eq!(schema_version(&conn), 3);
            let tables: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master
                     WHERE name IN ('library_entries', 'playback_progress')",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(tables, 0);
        });
    }

    fn rows(conn: &Connection, sql: &str) -> Vec<Vec<Value>> {
        let mut stmt = conn.prepare(sql).unwrap();
        let columns = stmt.column_count();
        stmt.query_map([], |row| {
            (0..columns).map(|column| row.get(column)).collect()
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
    }
}
