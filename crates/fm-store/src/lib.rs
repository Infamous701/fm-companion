//! The SQLite store. The scanner writes complete scans; the UI reads.
//!
//! - The schema is `db/schema.sql`, embedded at build time. A new file is created from it; an
//!   existing file is checked against `schema_version`.
//! - [`Store::write_scan`] writes one complete scan in a single transaction: current-state tables
//!   are replaced, history is appended. Any error rolls the whole write back, so a failed scan
//!   leaves the database exactly as it was.

mod data;
pub mod ca;
pub mod forecast;
mod national;
mod options;
pub mod potential;
pub mod role_scores;
pub mod roles;
pub mod squad;
pub mod squad_analysis;
pub mod squad_development;
pub mod squad_overview;
pub mod staff_jobs;
pub mod staff_potential;
pub mod staff_squad;
mod profile;
mod query;
mod save_identity;
mod similar;
mod user;
pub mod value;
mod vs_league;
mod write;

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};

pub use forecast::{ForecastInput, PeakForecast};
pub use national::{NationRow, NationalJob, NationalJobPlace, NationalPlace, NationalProfile, NationalSquadPlace, NationalTeamView};
pub use data::{
    Club, Competition, Contract, Injury, Nation, SeasonStats, SEASON_DETAIL_COLUMNS, SEASON_DETAIL_LEN, NationalStaff, NationalTeam, Person, PersonKind, PlayerPart, ScanData, ScanSummary,
    StaffPart, Team,
};
pub use profile::{
    AtPa, AttributeChange, ClubProfile, ContractView, DbSummary, HistoryPoint, InjuryView, LoanPlace, NamedValue, PersonHit, PersonView, PlaceHit, PlayerProfile,
    ProjectedValue, ScanInfo, SeasonLine,
    SquadPlace, StaffJobPreference, StaffProfile, TeamView, MAX_HITS,
};
pub use query::{
    ClubRow, FieldDef, FieldKind, Filter, Op, Page, PlayerRow, Query, Sort, StaffRow, Subject, Suggested, Value,
    MAX_COLUMNS, MAX_LIMIT, MAX_SORTS,
};
pub use role_scores::RoleScore;
pub use options::{OptionFilters, OptionOrder, OptionRow, OptionsPage, OptionsQuery, MAX_OPTIONS};
pub use squad::{Cover, DepthEntry, OtherPosition, SlotPick, SquadMode, SquadSelection, SquadView, TacticInfo, TacticOutcome};
pub use squad_analysis::{
    AttrAvg, AttributePillar, BackLineFilter, ConcernCategory, ConcernPlayerRef, ConcernSeverity, FormationFit,
    FormationSlot, LeagueBenchmark, PillarStatus, PinnedPlayer, PlayerConcernItem, PlayerConcerns, ProfileBucket,
    SquadAnalysisOptions, SquadAnalysisView, SquadComposition, SquadConcern, SquadFinances, SquadGrowth,
    SquadPlayerOption, SquadProfile, ValuedPlayer,
};
pub use squad_development::{AttrDelta, DevelopmentRange, SquadDevelopmentView, SquadMoverRow};
pub use squad_overview::{AreaAvailability, OverviewPlayer, Performer, SquadOverview, TopPerformers};
pub use staff_jobs::StaffJobRating;
pub use staff_squad::{
    ClubStaffMember, ClubStaffOverviewRow, StaffAreaStatus, StaffAreaSummary, StaffOptionFilters,
    StaffOptionOrder, StaffOptionRow, StaffOptionsQuery, StaffSquadView,
};
pub use roles::{BestRole, PlayerRoles, PositionRoles, RoleRating};
pub use user::{
    PersonLists, Preset, PresetDef, Shortlist, ShortlistEntry, MAX_BULK, MAX_LIST_NAME, MAX_NOTE,
};
pub use similar::{SimilarPlayer, SimilarPlayersQuery};
pub use save_identity::{SaveOverview, SaveRenameMatch};
pub use vs_league::{LadderEntry, LeagueMetric, LeagueOption, PlayerVsLeague, RadarAxis, VsLeagueRoleOption};

/// Version 1 of the schema. A new database is created from it, then migrated.
pub const SCHEMA_SQL: &str = include_str!("../../../db/schema.sql");
/// The schema version this build understands.
pub const SCHEMA_VERSION: i64 = 39;

/// Migrations in order: `(version it upgrades to, SQL)`. Each runs in its own transaction and
/// sets `schema_version` itself. An existing database is upgraded in place on open.
const MIGRATIONS: &[(i64, &str)] = &[
    (2, include_str!("../../../db/migrations/002_verification.sql")),
    (3, include_str!("../../../db/migrations/003_indexes.sql")),
    (4, include_str!("../../../db/migrations/004_club_first_team.sql")),
    (5, include_str!("../../../db/migrations/005_listed_for_loan.sql")),
    (6, include_str!("../../../db/migrations/006_club_is_women.sql")),
    (7, include_str!("../../../db/migrations/007_club_squad_stats.sql")),
    (8, include_str!("../../../db/migrations/008_club_details.sql")),
    (9, include_str!("../../../db/migrations/009_shortlists.sql")),
    (10, include_str!("../../../db/migrations/010_default_shortlist.sql")),
    (11, include_str!("../../../db/migrations/011_save_name.sql")),
    (12, include_str!("../../../db/migrations/012_national_teams.sql")),
    (13, include_str!("../../../db/migrations/013_national_staff.sql")),
    (14, include_str!("../../../db/migrations/014_player_role.sql")),
    (15, include_str!("../../../db/migrations/015_squad_tactic.sql")),
    (16, include_str!("../../../db/migrations/016_tactic_roles.sql")),
    (17, include_str!("../../../db/migrations/017_picked_xi.sql")),
    (18, include_str!("../../../db/migrations/018_role_forecast.sql")),
    (19, include_str!("../../../db/migrations/019_forecast_ca.sql")),
    (20, include_str!("../../../db/migrations/020_staff_job_preferences.sql")),
    (21, include_str!("../../../db/migrations/021_staff_job_score.sql")),
    (22, include_str!("../../../db/migrations/022_tactic_instructions.sql")),
    (23, include_str!("../../../db/migrations/023_player_diff_hashes.sql")),
    (24, include_str!("../../../db/migrations/024_intl_caps_traits.sql")),
    (25, include_str!("../../../db/migrations/025_youth_caps.sql")),
    (26, include_str!("../../../db/migrations/026_tactic_source.sql")),
    (27, include_str!("../../../db/migrations/027_loan_until.sql")),
    (28, include_str!("../../../db/migrations/028_player_injury.sql")),
    (29, include_str!("../../../db/migrations/029_wage_payroll.sql")),
    (30, include_str!("../../../db/migrations/030_season_stats.sql")),
    (31, include_str!("../../../db/migrations/031_scan_warnings.sql")),
    (32, include_str!("../../../db/migrations/032_transfer_available.sql")),
    (33, include_str!("../../../db/migrations/033_attribute_history.sql")),
    (34, include_str!("../../../db/migrations/034_season_stats_detail.sql")),
    (35, include_str!("../../../db/migrations/035_season_stats_ago.sql")),
    (36, include_str!("../../../db/migrations/036_player_fitness.sql")),
    (37, include_str!("../../../db/migrations/037_value_estimate.sql")),
    (38, include_str!("../../../db/migrations/038_save_fingerprint.sql")),
    (39, include_str!("../../../db/migrations/039_clear_backfilled_fingerprints.sql")),
];

/// Runs one migration in its own transaction. With `check_foreign_keys`, any row that breaks a foreign key
/// afterwards is an error and the migration is rolled back (the transaction is dropped uncommitted).
fn run_migration(conn: &Connection, to: i64, sql: &str, check_foreign_keys: bool) -> Result<()> {
    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(sql)?;
    let now: i64 = tx.query_row("SELECT MAX(version) FROM schema_version", [], |r| r.get(0))?;
    if now != to {
        return Err(StoreError::Invalid(format!("migration to version {to} left the schema at {now}")));
    }
    if check_foreign_keys {
        // Only the tables that point at `save`: a violation elsewhere is not this migration's, and must not lock the
        // user out of the file.
        let broken: i64 = tx.query_row(
            "SELECT (SELECT COUNT(*) FROM pragma_foreign_key_check('scan'))
                  + (SELECT COUNT(*) FROM pragma_foreign_key_check('shortlist_list'))
                  + (SELECT COUNT(*) FROM pragma_foreign_key_check('person_note'))",
            [],
            |r| r.get(0),
        )?;
        if broken > 0 {
            return Err(StoreError::Invalid(format!("migration to version {to} left {broken} rows that break a foreign key")));
        }
    }
    tx.commit()?;
    Ok(())
}

/// Fills the club's first-team columns from the contracts: size, average CA and PA, average age at the
/// latest scan's in-game date (today's if it has none), and the head coach (the first team's staff member
/// with contract job 16, Head Coach; the best by CA if there are several). A scan runs it after the people
/// are loaded and the indexes rebuilt; the store runs it once after upgrading a database past version 4 or 7.
pub(crate) const CLUB_FIRST_TEAM_SQL: &str = "
UPDATE club SET
  first_team_players = 0,
  first_team_avg_ca  = NULL,
  first_team_avg_pa  = NULL,
  first_team_avg_age = NULL,
  head_coach_uid     = NULL;

UPDATE club SET
  first_team_players = s.cnt,
  first_team_avg_ca  = s.avg_ca,
  first_team_avg_pa  = s.avg_pa,
  first_team_avg_age = s.avg_age
FROM (
  SELECT co.club_uid,
         COUNT(*) AS cnt,
         AVG(pl.current_ability) AS avg_ca,
         AVG(pl.potential_ability) AS avg_pa,
         AVG(CASE WHEN pe.birth_date IS NOT NULL
                  THEN (julianday(ref.today) - julianday(pe.birth_date)) / 365.2425
             END) AS avg_age
  FROM (SELECT COALESCE((SELECT game_date FROM scan WHERE game_date IS NOT NULL AND game_date >= '1990-01-01'
                         ORDER BY scan_id DESC LIMIT 1), date('now')) AS today) ref
  JOIN contract co ON co.club_uid IS NOT NULL
  JOIN player pl ON pl.person_uid = co.person_uid
  JOIN person pe ON pe.person_uid = co.person_uid
  JOIN team t ON t.team_id = co.team_id AND t.team_type = 0
  GROUP BY co.club_uid
) s
WHERE club.club_uid = s.club_uid;

UPDATE club SET head_coach_uid = hc.person_uid
FROM (
  SELECT club_uid, person_uid FROM (
    SELECT co.club_uid, co.person_uid,
           ROW_NUMBER() OVER (PARTITION BY co.club_uid ORDER BY st.current_ability DESC, co.person_uid) AS rn
    FROM contract co
    JOIN staff st ON st.person_uid = co.person_uid
    JOIN team t ON t.team_id = co.team_id AND t.team_type = 0
    WHERE co.club_uid IS NOT NULL AND co.job_type = 16
  ) WHERE rn = 1
) hc
WHERE club.club_uid = hc.club_uid;

-- The reputation level the game shows (0 Obscure, 1 Local, 2 Regional, 3 National, 4 Continental, 5 Worldwide).
-- Read off FM27 for 61 clubs (2026-11-15), all reproduced by this rule: Continental and Worldwide are fixed
-- reputations (Krasnodar 7300 National, LOSC 7350 Continental; Chelsea 8150 Continental, Napoli 8250 Worldwide);
-- below that the level is the first team's reputation over the best league reputation of the country whose league
-- the club plays in (same gender): National from 0.642 (Cambridge 0.635 Regional, Bristol Rovers 0.649 National),
-- Regional from 0.406 (Hornchurch 0.396, Braintree 0.417), Local from 0.188 (Leighton 0.164, Corby 0.212).
WITH tops AS (
  SELECT c.league_nation_uid AS ln, IFNULL(c.is_women, 0) AS w, MAX(comp.reputation) AS top
  FROM club c
  JOIN team t ON t.club_uid = c.club_uid AND t.team_type = 0
  JOIN competition comp ON comp.competition_uid = t.competition_uid
  WHERE c.league_nation_uid IS NOT NULL AND comp.reputation IS NOT NULL
  GROUP BY 1, 2)
UPDATE club SET reputation_level = (
  SELECT CASE
           WHEN ft.reputation >= 8200 THEN 5
           WHEN ft.reputation >= 7325 THEN 4
           WHEN tp.top IS NULL OR tp.top = 0 THEN NULL
           WHEN ft.reputation >= 0.642 * tp.top THEN 3
           WHEN ft.reputation >= 0.406 * tp.top THEN 2
           WHEN ft.reputation >= 0.188 * tp.top THEN 1
           ELSE 0
         END
  FROM team ft
  LEFT JOIN tops tp ON tp.ln = club.league_nation_uid AND tp.w = IFNULL(club.is_women, 0)
  WHERE ft.team_id = (SELECT MIN(team_id) FROM team WHERE club_uid = club.club_uid AND team_type = 0)
    AND ft.reputation IS NOT NULL)";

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
        // The club columns added at versions 4 and 7 are derived from the contracts of a scan already
        // stored: fill them once, after the last migration (version 4's columns alone would not take the SQL).
        let mut club_stats = false;
        let mut role_forecast = false;
        let mut forecast_ca = false;
        let mut staff_job_scores = false;
        for (to, sql) in MIGRATIONS.iter().filter(|(to, _)| *to > version) {
            // Version 11 rebuilds `save`, which other tables point at: foreign keys must be off while it
            // runs (a PRAGMA does nothing inside a transaction, so it is set here) and are checked before
            // the commit. They are switched back on whatever happens.
            let rebuilds_save = *to == 11;
            if rebuilds_save {
                conn.pragma_update(None, "foreign_keys", "OFF")?;
            }
            let done = if *to == 18
                && conn
                    .query_row(
                        "SELECT 1 FROM pragma_table_info('player_role') WHERE name = 'score_forecast'",
                        [],
                        |_| Ok(true),
                    )
                    .optional()?
                    .unwrap_or(false)
            {
                run_migration(
                    &conn,
                    *to,
                    "CREATE INDEX IF NOT EXISTS player_role_forecast ON player_role(role, position, score_forecast);
                     UPDATE schema_version SET version = 18;",
                    false,
                )
            } else if *to == 19
                && conn
                    .query_row(
                        "SELECT 1 FROM pragma_table_info('player') WHERE name = 'forecast_ca'",
                        [],
                        |_| Ok(true),
                    )
                    .optional()?
                    .unwrap_or(false)
            {
                run_migration(
                    &conn,
                    *to,
                    "CREATE INDEX IF NOT EXISTS player_forecast_ca ON player(forecast_ca);
                     UPDATE schema_version SET version = 19;",
                    false,
                )
            } else if *to == 21
                && conn
                    .query_row(
                        "SELECT 1 FROM pragma_table_info('staff') WHERE name = 'best_job'",
                        [],
                        |_| Ok(true),
                    )
                    .optional()?
                    .unwrap_or(false)
            {
                run_migration(
                    &conn,
                    *to,
                    "CREATE TABLE IF NOT EXISTS staff_job_score (
                         person_uid  INTEGER NOT NULL REFERENCES staff(person_uid) ON DELETE CASCADE,
                         job_id      TEXT NOT NULL,
                         score       REAL NOT NULL,
                         score_at_pa REAL,
                         PRIMARY KEY (person_uid, job_id)
                     ) WITHOUT ROWID;
                     CREATE INDEX IF NOT EXISTS staff_job_score_lookup ON staff_job_score(job_id, score);
                     CREATE INDEX IF NOT EXISTS staff_job_score_pa ON staff_job_score(job_id, score_at_pa);
                     UPDATE schema_version SET version = 21;",
                    false,
                )
            } else if *to == 23
                && conn
                    .query_row(
                        "SELECT 1 FROM pragma_table_info('player') WHERE name = 'attrs_hash'",
                        [],
                        |_| Ok(true),
                    )
                    .optional()?
                    .is_some()
            {
                run_migration(&conn, *to, "UPDATE schema_version SET version = 23;", false)
            } else if *to == 24
                && conn
                    .query_row(
                        "SELECT 1 FROM pragma_table_info('person') WHERE name = 'intl_caps'",
                        [],
                        |_| Ok(true),
                    )
                    .optional()?
                    .is_some()
            {
                // The columns survive a test's step back to an older version; only the trait table may be missing.
                run_migration(
                    &conn,
                    *to,
                    "CREATE TABLE IF NOT EXISTS player_trait (
                         person_uid INTEGER NOT NULL REFERENCES player(person_uid) ON DELETE CASCADE,
                         bit        INTEGER NOT NULL,
                         trait      TEXT NOT NULL,
                         PRIMARY KEY (person_uid, bit)
                     ) WITHOUT ROWID;
                     CREATE INDEX IF NOT EXISTS player_trait_lookup ON player_trait(trait);
                     UPDATE schema_version SET version = 24;",
                    false,
                )
            } else if *to == 25
                && conn
                    .query_row(
                        "SELECT 1 FROM pragma_table_info('person') WHERE name = 'youth_caps'",
                        [],
                        |_| Ok(true),
                    )
                    .optional()?
                    .is_some()
            {
                run_migration(&conn, *to, "UPDATE schema_version SET version = 25;", false)
            } else if *to == 38
                && conn
                    .query_row(
                        "SELECT 1 FROM pragma_table_info('save') WHERE name = 'fingerprint'",
                        [],
                        |_| Ok(true),
                    )
                    .optional()?
                    .is_some()
            {
                run_migration(
                    &conn,
                    *to,
                    "CREATE TABLE IF NOT EXISTS save_dismissed_match (
                         save_id       INTEGER NOT NULL REFERENCES save(save_id) ON DELETE CASCADE,
                         other_save_id INTEGER NOT NULL REFERENCES save(save_id) ON DELETE CASCADE,
                         PRIMARY KEY (save_id, other_save_id)
                     ) WITHOUT ROWID;
                     UPDATE schema_version SET version = 38;",
                    false,
                )
            } else {
                run_migration(&conn, *to, sql, rebuilds_save)
            };
            if rebuilds_save {
                conn.pragma_update(None, "foreign_keys", "ON")?;
            }
            done?;
            club_stats |= *to == 4 || *to == 7 || *to == 8;
            role_forecast |= *to == 18;
            forecast_ca |= *to == 19;
            staff_job_scores |= *to == 21;
        }
        if club_stats {
            let tx = conn.unchecked_transaction()?;
            tx.execute_batch(CLUB_FIRST_TEAM_SQL)?;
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
        let mut store = Store { conn };
        if (role_forecast || forecast_ca) && has_data {
            store.backfill_role_forecast()?;
        }
        if staff_job_scores && has_data {
            store.backfill_staff_job_scores()?;
        }
        if has_data {
            save_identity::backfill_latest_fingerprint(&mut store.conn)?;
        }
        Ok(store)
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

    /// Populates `player_role.score_forecast` for an existing database upgraded to schema version 18.
    fn backfill_role_forecast(&mut self) -> Result<()> {
        let uids: Vec<u32> = {
            let mut st = self.conn.prepare("SELECT DISTINCT person_uid FROM player_role")?;
            let rows = st.query_map([], |r| r.get::<_, u32>(0))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        if uids.is_empty() {
            return Ok(());
        }
        let forecasts = self.forecast_role_scores_for_players(&uids)?;
        let tx = self.conn.transaction()?;
        {
            let mut upd_role = tx.prepare(
                "UPDATE player_role SET score_forecast = ?4 WHERE person_uid = ?1 AND position = ?2 AND role = ?3",
            )?;
            let mut upd_ca = tx.prepare("UPDATE player SET forecast_ca = ?2 WHERE person_uid = ?1")?;
            for (uid, (f_ca, rated)) in forecasts {
                upd_ca.execute(rusqlite::params![uid, f_ca])?;
                for p in rated.positions {
                    for r in p.roles {
                        upd_role.execute(rusqlite::params![uid, p.position, r.name, r.score])?;
                    }
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Populates `staff_job_score`, `staff.best_job`, and `staff.best_job_score` for an existing database upgraded to schema version 21.
    fn backfill_staff_job_scores(&mut self) -> Result<()> {
        let (today, _) = self.reference_date()?;
        let staff_rows: Vec<(u32, i64, i64, Option<i64>, Option<f64>)> = {
            let mut st = self.conn.prepare(
                "SELECT s.person_uid, s.current_ability, s.potential_ability, s.preferred_job,
                        CASE WHEN pe.birth_date IS NOT NULL THEN (julianday(?1) - julianday(pe.birth_date)) / 365.25 ELSE NULL END
                 FROM staff s JOIN person pe ON pe.person_uid = s.person_uid",
            )?;
            let rows = st.query_map(rusqlite::params![today], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        if staff_rows.is_empty() {
            return Ok(());
        }
        let mut attrs_by_uid: std::collections::HashMap<u32, std::collections::HashMap<String, f64>> =
            std::collections::HashMap::with_capacity(staff_rows.len());
        {
            let mut st = self.conn.prepare(
                "SELECT sa.person_uid, a.name, sa.value
                 FROM staff_attribute sa JOIN attribute a ON a.attribute_id = sa.attribute_id",
            )?;
            let mut rows = st.query([])?;
            while let Some(r) = rows.next()? {
                let uid: u32 = r.get(0)?;
                let name: String = r.get(1)?;
                let val: f64 = r.get(2)?;
                attrs_by_uid.entry(uid).or_default().insert(name, val);
            }
        }
        let tx = self.conn.transaction()?;
        {
            let mut ins = tx.prepare(
                "INSERT OR REPLACE INTO staff_job_score (person_uid, job_id, score, score_at_pa) VALUES (?1, ?2, ?3, ?4)",
            )?;
            let mut upd = tx.prepare("UPDATE staff SET best_job = ?2, best_job_score = ?3 WHERE person_uid = ?1")?;
            for (uid, ca, pa, job, age) in staff_rows {
                let Some(attrs) = attrs_by_uid.get(&uid) else { continue };
                let rated = crate::staff_jobs::rate_with_pa(attrs, job, age, ca, pa);
                if let Some((best, _)) = rated.first() {
                    upd.execute(rusqlite::params![uid, best.name, best.score])?;
                }
                for (r, score_pa) in rated {
                    ins.execute(rusqlite::params![uid, r.id, r.score, score_pa])?;
                }
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// Detects if the latest scanned save matches an older save's PA world fingerprint (e.g. after a save rename).
    pub fn save_rename_match(&self) -> Result<Option<SaveRenameMatch>> {
        save_identity::detect_rename_match(&self.conn)
    }

    /// Lists all career saves stored in the database, newest scanned first.
    pub fn list_saves(&self) -> Result<Vec<SaveOverview>> {
        save_identity::list_saves(&self.conn)
    }

    /// Dismisses a rename suggestion between two saves so it won't be shown again.
    pub fn dismiss_save_match(&self, save_id: i64, other_save_id: i64) -> Result<()> {
        save_identity::dismiss_save_match(&self.conn, save_id, other_save_id)
    }

    /// Transactionally merges `from_save_id` into `into_save_id`, adopting `from_save_id`'s name/cloud identity.
    pub fn merge_saves(&mut self, from_save_id: i64, into_save_id: i64) -> Result<()> {
        save_identity::merge_saves(&mut self.conn, from_save_id, into_save_id)
    }

    #[cfg(test)]
    pub(crate) fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }
}
