//! In-memory SQLite database.
//!
//! The database never touches the disk in plaintext: it lives in memory, is
//! serialized to bytes, and those bytes are encrypted by the [`crate::vault`].

use rusqlite::{Connection, MAIN_DB};
use zeroize::Zeroizing;

use crate::error::Result;

pub const SCHEMA_VERSION: i64 = 2;

const MIGRATION_1: &str = r#"
CREATE TABLE meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE categories (
    id   INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE
);

CREATE TABLE accounts (
    id          INTEGER PRIMARY KEY,
    name        TEXT NOT NULL,
    kind        TEXT NOT NULL CHECK (kind IN ('stocks','crypto','cash','collectibles','other')),
    currency    TEXT NOT NULL DEFAULT 'EUR',
    color       TEXT NOT NULL DEFAULT '#7C5CFF',
    category_id INTEGER REFERENCES categories(id) ON DELETE SET NULL,
    track_cash  INTEGER NOT NULL DEFAULT 0,
    created_at  TEXT NOT NULL,
    archived    INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE assets (
    id           INTEGER PRIMARY KEY,
    symbol       TEXT NOT NULL,
    name         TEXT NOT NULL,
    asset_class  TEXT NOT NULL CHECK (asset_class IN ('stock','etf','crypto','collectible','commodity','other')),
    currency     TEXT NOT NULL DEFAULT 'EUR',
    coingecko_id TEXT,
    UNIQUE (symbol, asset_class)
);

CREATE TABLE transactions (
    id          INTEGER PRIMARY KEY,
    account_id  INTEGER NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    asset_id    INTEGER REFERENCES assets(id) ON DELETE RESTRICT,
    kind        TEXT NOT NULL CHECK (kind IN ('buy','sell','dividend','deposit','withdrawal','fee','interest')),
    quantity    REAL NOT NULL DEFAULT 0,
    price       REAL NOT NULL DEFAULT 0,
    fee         REAL NOT NULL DEFAULT 0,
    amount      REAL NOT NULL DEFAULT 0,
    executed_at TEXT NOT NULL,
    note        TEXT NOT NULL DEFAULT ''
);
CREATE INDEX transactions_account ON transactions(account_id, executed_at);
CREATE INDEX transactions_asset ON transactions(asset_id);

CREATE TABLE prices (
    asset_id INTEGER NOT NULL REFERENCES assets(id) ON DELETE CASCADE,
    date     TEXT NOT NULL,
    price    REAL NOT NULL,
    source   TEXT NOT NULL,
    PRIMARY KEY (asset_id, date)
);
"#;

/// v2: one row per day with the total value, for the history chart.
const MIGRATION_2: &str = r#"
CREATE TABLE snapshots (
    date        TEXT PRIMARY KEY,
    total_value REAL NOT NULL,
    invested    REAL NOT NULL,
    cash        REAL NOT NULL
);
"#;

pub struct Database {
    conn: Connection,
}

impl Database {
    fn open_memory() -> Result<Connection> {
        let conn = Connection::open_in_memory()?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        Ok(conn)
    }

    /// A fresh, empty database with the current schema.
    pub fn new_empty() -> Result<Self> {
        let mut db = Database { conn: Self::open_memory()? };
        db.migrate()?;
        Ok(db)
    }

    /// Load a database from decrypted bytes and bring its schema up to date.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let mut conn = Self::open_memory()?;
        conn.deserialize_read_exact(MAIN_DB, bytes, bytes.len(), false)?;
        conn.execute_batch("PRAGMA foreign_keys = ON;")?;
        let mut db = Database { conn };
        db.migrate()?;
        Ok(db)
    }

    /// Serialize the whole database to bytes (to be encrypted by the vault).
    pub fn to_bytes(&mut self) -> Result<Zeroizing<Vec<u8>>> {
        let data = self.conn.serialize(MAIN_DB)?;
        Ok(Zeroizing::new(data.to_vec()))
    }

    fn migrate(&mut self) -> Result<()> {
        let version: i64 = self.conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
        if version < 1 {
            let tx = self.conn.transaction()?;
            tx.execute_batch(MIGRATION_1)?;
            tx.execute_batch("PRAGMA user_version = 1;")?;
            tx.commit()?;
        }
        if version < 2 {
            let tx = self.conn.transaction()?;
            tx.execute_batch(MIGRATION_2)?;
            tx.execute_batch("PRAGMA user_version = 2;")?;
            tx.commit()?;
        }
        Ok(())
    }

    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    pub fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_through_bytes() {
        let mut db = Database::new_empty().unwrap();
        db.conn().execute("INSERT INTO meta(key, value) VALUES ('name', 'Test')", []).unwrap();
        let bytes = db.to_bytes().unwrap();
        let db2 = Database::from_bytes(&bytes).unwrap();
        let v: String = db2.conn().query_row("SELECT value FROM meta WHERE key='name'", [], |r| r.get(0)).unwrap();
        assert_eq!(v, "Test");
        let ver: i64 = db2.conn().query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(ver, SCHEMA_VERSION);
    }
}
