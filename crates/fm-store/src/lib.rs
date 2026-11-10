//! The SQLite store. The scanner writes complete scans; the UI reads.
//!
//! - The schema is `db/schema.sql`, embedded at build time. A new file is created from it; an
//!   existing file is checked against `schema_version`.
//! - [`Store::write_scan`] writes one complete scan in a single transaction: current-state tables
//!   are replaced, history is appended. Any error rolls the whole write back, so a failed scan
//!   leaves the database exactly as it was.

mod data;
mod write;

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};

pub use data::{
    Club, Competition, Contract, Nation, Person, PersonKind, PlayerPart, ScanData, ScanSummary, StaffPart,
    Team,
};

/// The schema this build creates and understands.
pub const SCHEMA_SQL: &str = include_str!("../../../db/schema.sql");
pub const SCHEMA_VERSION: i64 = 1;

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),

    #[error("database schema version {found} is newer than this build supports ({supported})")]
    NewerSchema { found: i64, supported: i64 },

    #[error("database schema version {0} is older than this build supports and there is no migration for it")]
    OlderSchema(i64),

    #[error("the file is a SQLite database but not an FM companion database (it has no schema_version table)")]
    NotAStore,

    #[error("invalid scan data: {0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, StoreError>;

pub struct Store {
    conn: Connection,
}

impl Store {
    /// Opens the database at `path`, creating it from the schema if the file is new or empty.
    pub fn open(path: impl AsRef<Path>) -> Result<Store> {
        Store::init(Connection::open(path)?)
    }

    /// A private in-memory database, for tests.
    pub fn open_in_memory() -> Result<Store> {
        Store::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Store> {
        // Foreign keys are a per-connection setting in SQLite; the PRAGMA in schema.sql only
        // covers the connection that created the file.
        conn.pragma_update(None, "foreign_keys", "ON")?;
        // With WAL, NORMAL keeps the database consistent on a crash; only the last commit can be
        // lost, and a scan is a single commit that can simply be run again.
        conn.pragma_update(None, "synchronous", "NORMAL")?;

        let has_version: bool = conn
            .query_row(
                "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'schema_version'",
                [],
                |_| Ok(true),
            )
            .optional()?
            .unwrap_or(false);

        if !has_version {
            let objects: i64 = conn.query_row("SELECT COUNT(*) FROM sqlite_master", [], |r| r.get(0))?;
            if objects > 0 {
                return Err(StoreError::NotAStore);
            }
            conn.execute_batch(SCHEMA_SQL)?;
        }

        let version: i64 = conn.query_row("SELECT MAX(version) FROM schema_version", [], |r| r.get(0))?;
        if version > SCHEMA_VERSION {
            return Err(StoreError::NewerSchema { found: version, supported: SCHEMA_VERSION });
        }
        if version < SCHEMA_VERSION {
            return Err(StoreError::OlderSchema(version));
        }
        Ok(Store { conn })
    }

    /// Read access for queries (the UI, tests and checks).
    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    /// Writes one complete scan in a single transaction. On any error nothing is written.
    pub fn write_scan(&mut self, data: &ScanData) -> Result<ScanSummary> {
        write::write_scan(&mut self.conn, data)
    }
}
