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
        .ok_or_else(|| unsupported(version))?;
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
