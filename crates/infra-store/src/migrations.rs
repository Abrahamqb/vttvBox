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
    // Orden y filtro de las fuentes por perfil; antes eran del dispositivo (AD-101). Es la 10 de
    // la versión publicada: no se toca.
    "ALTER TABLE profiles ADD COLUMN source_prefs TEXT;
    UPDATE profiles SET source_prefs = (SELECT value FROM settings WHERE key = 'source_prefs');
    DELETE FROM settings WHERE key = 'source_prefs';",
    // Idioma de audio del perfil (AD-105). Quien lo eligió en la versión publicada lo conserva.
    "ALTER TABLE profiles ADD COLUMN language TEXT;
    UPDATE profiles SET language = CASE WHEN json_valid(source_prefs)
        THEN replace(json_extract(source_prefs, '$.preferred'), 'es-mx', 'es-419') END;",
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
    // Huella de la última fuente usada, sin su dirección (AD-122).
    "ALTER TABLE playback_progress ADD COLUMN source TEXT;",
];

/// La versión que deja la última migración publicada.
const PUBLISHED: usize = 10;

fn has_source_prefs(conn: &Connection) -> Result<bool, AddonError> {
    conn.query_row(
        "SELECT count(*) FROM pragma_table_info('profiles') WHERE name = 'source_prefs'",
        [],
        |row| row.get(0),
    )
    .map(|columns: i64| columns > 0)
    .map_err(storage)
}

/// Lleva la base de datos al esquema actual en una sola transacción. Rechaza la de una versión
/// posterior.
pub(super) fn migrate(conn: &mut Connection) -> Result<(), AddonError> {
    let tx = conn
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(storage)?;
    let version: i32 = tx
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(storage)?;
    let mut current = usize::try_from(version).map_err(|_| unsupported(version))?;
    // Antes de unir las dos versiones, las 10 a 13 de esta eran las que ahora van de la 11 a la
    // 14. Se reconocen porque les falta lo de la publicada (AD-108).
    if (PUBLISHED..PUBLISHED + 4).contains(&current) && !has_source_prefs(&tx)? {
        tx.execute_batch(MIGRATIONS[PUBLISHED - 1])
            .map_err(storage)?;
        current += 1;
        tx.pragma_update(None, "user_version", current as i32)
            .map_err(storage)?;
    }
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
                     INSERT INTO profiles (id, name) VALUES (3, 'Ana'), (9, 'Luis');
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
                assert_eq!(schema_version(&conn), 15);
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

    /// La numeración propia antes de unir las dos versiones: sus migraciones 10 a 13.
    const UNPUBLISHED: [&str; 4] = [
        "ALTER TABLE profiles ADD COLUMN language TEXT;",
        "CREATE TABLE source_languages (
            info_hash TEXT NOT NULL,
            file_index INTEGER,
            languages TEXT NOT NULL
        );
        CREATE UNIQUE INDEX source_languages_file
            ON source_languages (info_hash, coalesce(file_index, -1));",
        "ALTER TABLE profiles ADD COLUMN subtitles TEXT;",
        "ALTER TABLE source_languages ADD COLUMN subtitles TEXT;",
    ];

    /// Una base de antes de las migraciones pendientes: las nueve comunes y las de `then`.
    fn legacy(path: &std::path::Path, then: &[&str], data: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let conn = Connection::open(path).unwrap();
        register_name_collation(&conn).unwrap();
        for sql in MIGRATIONS[..9].iter().chain(then) {
            conn.execute_batch(sql).unwrap();
        }
        conn.execute_batch(data).unwrap();
        conn.pragma_update(None, "user_version", 9 + then.len() as i32)
            .unwrap();
    }

    fn text(value: &str) -> Value {
        Value::Text(value.into())
    }

    /// La publicada (9), la de la otra versión (10) y las propias 10 a 13 llegan a la 14 con
    /// todo dentro, y abrirlas otra vez no cambia nada (CA-66.11).
    #[test]
    fn databases_of_both_versions_upgrade_keeping_everything() {
        const PROFILES: &str =
            "INSERT INTO profiles (id, name) VALUES (3, 'Ana'), (9, 'Luis'), (12, 'Eva');
             INSERT INTO settings VALUES ('display_mode', 'television'), ('torrent_cache_gb', '8');
             INSERT INTO library_entries VALUES (5, 3, 'favorites', 'movie', '41', 'Película', NULL);
             INSERT INTO playback_progress (profile_id, title_kind, title_id, name,
                position_secs, duration_secs, updated_at_ms, watched)
                VALUES (3, 'movie', '41', 'Película', 91.5, 100, 123, 1);";
        const THEIRS: &str = r#"
            UPDATE profiles SET source_prefs =
                '{"preferred":"es-mx","only":["fr","en"],"fewest_seeds_first":true}' WHERE id = 3;
            UPDATE profiles SET source_prefs =
                '{"preferred":null,"only":[],"fewest_seeds_first":false}' WHERE id = 9;
            UPDATE profiles SET source_prefs = '{"preferred":' WHERE id = 12;"#;
        let ours: [&str; 4] = [
            "UPDATE profiles SET language = 'es-419' WHERE id = 3;",
            "INSERT INTO source_languages (info_hash, file_index, languages) VALUES ('abc', 0, 'jpn');",
            "UPDATE profiles SET subtitles = 'en' WHERE id = 3;",
            "UPDATE source_languages SET subtitles = 'spa';",
        ];
        let kept = [
            "SELECT id, name FROM profiles ORDER BY id",
            "SELECT * FROM settings ORDER BY key",
            "SELECT * FROM library_entries",
            "SELECT rowid, profile_id, title_kind, title_id, name, poster, season, episode,
                    position_secs, duration_secs, updated_at_ms, watched FROM playback_progress",
        ];
        let everything = [
            "SELECT * FROM profiles ORDER BY id",
            "SELECT * FROM settings ORDER BY key",
            "SELECT * FROM source_languages",
        ];
        // (nombre, si es la de la otra versión, cuántas migraciones propias tenía)
        for (name, theirs, own) in [
            ("published", false, 0),
            ("theirs", true, 0),
            ("own-10", false, 1),
            ("own-11", false, 2),
            ("own-12", false, 3),
            ("own-13", false, 4),
        ] {
            with_temp_db(&format!("unify-{name}"), |path| {
                let then: Vec<_> = if theirs {
                    vec![MIGRATIONS[9]]
                } else {
                    UNPUBLISHED[..own].to_vec()
                };
                let mut data = PROFILES.to_owned();
                if theirs {
                    data += THEIRS;
                }
                data += &ours[..own].concat();
                legacy(path, &then, &data);
                let before = Connection::open(path).unwrap();
                let kept_before: Vec<_> = kept.iter().map(|sql| rows(&before, sql)).collect();
                drop(before);

                let store = SqliteStore::open(path).unwrap();
                // Con el puerto antes de tomar la conexión, que no es reentrante. El perfil con el
                // JSON dañado también se lee.
                assert_eq!(application::ProfileStore::list(&store).unwrap().len(), 3);
                let conn = store.conn().unwrap();
                assert_eq!(schema_version(&conn), 15, "{name}");
                let kept_after: Vec<_> = kept.iter().map(|sql| rows(&conn, sql)).collect();
                assert_eq!(kept_after, kept_before, "{name}");
                let ana = if theirs || own >= 1 {
                    text("es-419")
                } else {
                    Value::Null
                };
                let subtitles = if own >= 3 { text("en") } else { Value::Null };
                assert_eq!(
                    rows(
                        &conn,
                        "SELECT language, subtitles FROM profiles ORDER BY id"
                    ),
                    [
                        [ana, subtitles],
                        [Value::Null, Value::Null],
                        [Value::Null, Value::Null]
                    ],
                    "{name}"
                );
                let checked = rows(&conn, "SELECT * FROM source_languages");
                if own >= 2 {
                    let subtitles = if own >= 4 { text("spa") } else { Value::Null };
                    assert_eq!(
                        checked,
                        [[text("abc"), Value::Integer(0), text("jpn"), subtitles]],
                        "{name}"
                    );
                } else {
                    assert!(checked.is_empty(), "{name}");
                }
                let prefs = rows(&conn, "SELECT count(source_prefs) FROM profiles");
                let saved = if theirs { 3 } else { 0 };
                assert_eq!(prefs, [[Value::Integer(saved)]], "{name}");
                let first: Vec<_> = everything.iter().map(|sql| rows(&conn, sql)).collect();
                drop(conn);
                drop(store);
                let store = SqliteStore::open(path).unwrap();
                let conn = store.conn().unwrap();
                assert_eq!(schema_version(&conn), 15, "{name}");
                let again: Vec<_> = everything.iter().map(|sql| rows(&conn, sql)).collect();
                assert_eq!(again, first, "{name}");
            });
        }
    }

    /// Lo que se eligió por dispositivo antes de la publicada pasa a cada perfil (AD-101).
    #[test]
    fn the_device_preferences_reach_every_profile() {
        use application::{SettingsStore, SourcePrefs, SourceTab};
        use domain::{AudioPreference, Language};
        with_temp_db("device-preferences-upgrade", |path| {
            legacy(
                path,
                &[],
                r#"INSERT INTO profiles (id, name) VALUES (3, 'Ana');
                   INSERT INTO settings VALUES ('source_prefs', '{"preferred":"ja","only":["ko"]}');"#,
            );
            let store = SqliteStore::open(path).unwrap();
            let profiles = application::ProfileStore::list(&store).unwrap();
            let japanese = AudioPreference::Language(Language::Japanese);
            assert_eq!(profiles[0].preferences.audio, Some(japanese));
            let korean = SourceTab::language(Language::Other(*b"kor"));
            assert_eq!(
                store.source_prefs(profiles[0].id),
                Ok(Some(SourcePrefs { tab: Some(korean) }))
            );
        });
    }

    /// El idioma preferente de la publicada pasa al audio del perfil (AD-108).
    #[test]
    fn the_preferred_language_becomes_the_audio_of_the_profile() {
        use domain::AudioPreference::Language as Audio;
        use domain::Language::{self, English, Japanese, Other, Spanish, SpanishLatam};
        let codes: [(&str, Option<Language>); 15] = [
            (r#""es-mx""#, Some(SpanishLatam)),
            (r#""es""#, Some(Spanish)),
            (r#""en""#, Some(English)),
            (r#""ja""#, Some(Japanese)),
            (r#""fr""#, Some(Other(*b"fra"))),
            (r#""it""#, Some(Other(*b"ita"))),
            (r#""de""#, Some(Other(*b"deu"))),
            (r#""pt""#, Some(Other(*b"por"))),
            (r#""ko""#, Some(Other(*b"kor"))),
            (r#""zh""#, Some(Other(*b"zho"))),
            (r#""ru""#, Some(Other(*b"rus"))),
            (r#""hi""#, Some(Other(*b"hin"))),
            (r#""xx""#, None),
            ("7", None),
            (r#"{"a":1}"#, None),
        ];
        with_temp_db("preferred-upgrade", |path| {
            let data: String = codes
                .iter()
                .enumerate()
                .map(|(i, (code, _))| {
                    format!(
                        r#"INSERT INTO profiles (id, name, source_prefs)
                           VALUES ({i}, 'P{i}', '{{"preferred":{code}}}');"#
                    )
                })
                .collect();
            legacy(path, &[MIGRATIONS[9]], &data);
            let store = SqliteStore::open(path).unwrap();
            let profiles = application::ProfileStore::list(&store).unwrap();
            for (profile, (code, expected)) in profiles.iter().zip(codes) {
                assert_eq!(profile.preferences.audio, expected.map(Audio), "{code}");
            }
            assert_eq!(profiles.len(), codes.len());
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
