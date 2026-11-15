//! The SQLite store. The scanner writes complete scans; the UI reads.
//!
//! - The schema is `db/schema.sql`, embedded at build time. A new file is created from it; an
//!   existing file is checked against `schema_version`.
//! - [`Store::write_scan`] writes one complete scan in a single transaction: current-state tables
//!   are replaced, history is appended. Any error rolls the whole write back, so a failed scan
//!   leaves the database exactly as it was.

mod data;
pub mod potential;
pub mod roles;
mod profile;
mod query;
mod user;
mod write;

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};

pub use data::{
    Club, Competition, Contract, Nation, Person, PersonKind, PlayerPart, ScanData, ScanSummary, StaffPart,
    Team,
};
pub use profile::{
    AtPa, ClubProfile, ContractView, DbSummary, NamedValue, PersonHit, PersonView, PlaceHit, PlayerProfile,
    ProjectedValue, ScanInfo,
    StaffProfile, TeamView, MAX_HITS,
};
pub use query::{
    ClubRow, FieldDef, FieldKind, Filter, Op, Page, PlayerRow, Query, Sort, StaffRow, Subject, Suggested, Value,
    MAX_COLUMNS, MAX_LIMIT, MAX_SORTS,
};
pub use roles::{BestRole, PlayerRoles, PositionRoles, RoleRating};
pub use user::{
    Preset, PresetDef, ShortlistEntry, VerificationCounts, VerificationEntry, VerificationMark,
    VerificationResult,
};

/// Version 1 of the schema. A new database is created from it, then migrated.
pub const SCHEMA_SQL: &str = include_str!("../../../db/schema.sql");
/// The schema version this build understands.
pub const SCHEMA_VERSION: i64 = 6;

/// Migrations in order: `(version it upgrades to, SQL)`. Each runs in its own transaction and
/// sets `schema_version` itself. An existing database is upgraded in place on open.
const MIGRATIONS: &[(i64, &str)] = &[
    (2, include_str!("../../../db/migrations/002_verification.sql")),
    (3, include_str!("../../../db/migrations/003_indexes.sql")),
    (4, include_str!("../../../db/migrations/004_club_first_team.sql")),
    (5, include_str!("../../../db/migrations/005_listed_for_loan.sql")),
    (6, include_str!("../../../db/migrations/006_club_is_women.sql")),
];

/// Fills `club.first_team_players` and `club.first_team_avg_ca` from the contracts. A scan runs it
/// after the people are loaded and the indexes rebuilt; the store runs it once when it upgrades a
/// database to version 4.
pub(crate) const CLUB_FIRST_TEAM_SQL: &str = "
UPDATE club SET
  first_team_players = (SELECT COUNT(*) FROM contract co
                        JOIN player pl ON pl.person_uid = co.person_uid
                        JOIN team t ON t.team_id = co.team_id AND t.team_type = 0
                        WHERE co.club_uid = club.club_uid),
  first_team_avg_ca  = (SELECT AVG(pl.current_ability) FROM contract co
                        JOIN player pl ON pl.person_uid = co.person_uid
                        JOIN team t ON t.team_id = co.team_id AND t.team_type = 0
                        WHERE co.club_uid = club.club_uid)";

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
        // Upgrade an older database in place, one migration (and one transaction) at a time.
        for (to, sql) in MIGRATIONS.iter().filter(|(to, _)| *to > version) {
            let tx = conn.unchecked_transaction()?;
            tx.execute_batch(sql)?;
            if *to == 4 {
                // The new club columns are derived from the contracts of a scan already stored.
                tx.execute_batch(CLUB_FIRST_TEAM_SQL)?;
            }
            let now: i64 = tx.query_row("SELECT MAX(version) FROM schema_version", [], |r| r.get(0))?;
            if now != *to {
                return Err(StoreError::Invalid(format!("migration to version {to} left the schema at {now}")));
            }
            tx.commit()?;
        }
        let version: i64 = conn.query_row("SELECT MAX(version) FROM schema_version", [], |r| r.get(0))?;
        if version < SCHEMA_VERSION {
            return Err(StoreError::OlderSchema(version));
        }

        // A database written before statistics were collected gets them once, on first open.
        let has_stats: bool = conn
            .query_row("SELECT 1 FROM sqlite_master WHERE name = 'sqlite_stat1'", [], |_| Ok(true))
            .optional()?
            .unwrap_or(false);
        let has_data: bool = conn
            .query_row("SELECT 1 FROM scan LIMIT 1", [], |_| Ok(true))
            .optional()?
            .unwrap_or(false);
        if has_data && !has_stats {
            conn.execute_batch("PRAGMA analysis_limit = 1000; ANALYZE;")?;
        }
        Ok(Store { conn })
    }

    /// The connection, for the modules of this crate and for tests and checks.
    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    /// Writes one complete scan in a single transaction. On any error nothing is written.
    pub fn write_scan(&mut self, data: &ScanData) -> Result<ScanSummary> {
        let mut summary = write::write_scan(&mut self.conn, data)?;
        let t = std::time::Instant::now();
        // A scan is one large commit, so the write-ahead log grows as big as the data written. Fold it
        // back into the database file now so it does not sit on disk (best effort: a reader that is
        // open right now only delays this to a later checkpoint).
        let _ = self.conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
        summary.phases_ms.push(("checkpoint", t.elapsed().as_millis() as u64));
        Ok(summary)
    }
}
