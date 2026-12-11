//! Lists with stacked filters, built from a structured [`Query`] (never from SQL text).
//!
//! Every field name is looked up in a whitelist (a fixed column table, plus attribute, position
//! and personality names checked against the database); every value is bound as a parameter. A
//! filter that names an unknown field, uses an operator the field's kind does not support, or
//! carries a value of the wrong shape is rejected with [`StoreError::Invalid`] before any SQL runs.
//!
//! NULL never matches a comparison: a player with no contract matches no `club` filter, not even
//! `club != 'X'`. A filter on a Boolean field is exact (no contract counts as `false`).

use std::collections::{BTreeMap, HashMap};

use rusqlite::types::Value as Sql;
use rusqlite::{params_from_iter, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::{Result, Store, StoreError};

pub const MAX_LIMIT: u32 = 500;
const MAX_IN_LIST: usize = 100;
/// The most extra columns one list query may ask for.
pub const MAX_COLUMNS: usize = 200;
/// The most sort levels one list query may use (`sort` and `then_by` together).
pub const MAX_SORTS: usize = 3;

fn default_limit() -> u32 {
    50
}

fn invalid<T>(msg: impl Into<String>) -> Result<T> {
    Err(StoreError::Invalid(msg.into()))
}

// ---------------------------------------------------------------------------------------------
// What the UI sends

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Subject {
    Player,
    Staff,
    Club,
}

impl Subject {
    pub fn as_str(self) -> &'static str {
        match self {
            Subject::Player => "player",
            Subject::Staff => "staff",
            Subject::Club => "club",
        }
    }

    pub fn parse(s: &str) -> Option<Subject> {
        match s {
            "player" => Some(Subject::Player),
            "staff" => Some(Subject::Staff),
            "club" => Some(Subject::Club),
            _ => None,
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Eq,
    Ne,
    Gte,
    Lte,
    Between,
    In,
    Contains,
}

/// The values suggested for a text box, best first, and how many matched in all.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Suggested {
    pub values: Vec<String>,
    /// More than `values.len()` when the list was cut short.
    pub total: u32,
}

/// A filter value. JSON `true`/`false`, a number, a string, or a list of those.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Bool(bool),
    Num(f64),
    Text(String),
    List(Vec<Value>),
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Filter {
    /// A column key from the catalogue (`ca`, `club`, ...), `attr.<name>`, `pos.<POSITION>` or
    /// `personality.<name>`.
    pub field: String,
    pub op: Op,
    pub value: Value,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sort {
    pub field: String,
    #[serde(default)]
    pub desc: bool,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Query {
    /// All of these must hold (AND).
    #[serde(default)]
    pub filters: Vec<Filter>,
    #[serde(default)]
    pub sort: Option<Sort>,
    /// Further sorts, for rows the one above leaves tied, in order (at most `MAX_SORTS` - 1; only with a `sort`).
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Sort>>", optional))]
    pub then_by: Vec<Sort>,
    #[serde(default)]
    pub offset: u32,
    #[serde(default = "default_limit")]
    pub limit: u32,
    /// Fields to return with each row, in its `extra`: any key a filter can use. An unknown key
    /// is refused, as for filters.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>", optional))]
    pub columns: Vec<String>,
}

impl Default for Query {
    fn default() -> Self {
        Query { filters: Vec::new(), sort: None, then_by: Vec::new(), offset: 0, limit: default_limit(), columns: Vec::new() }
    }
}

// ---------------------------------------------------------------------------------------------
// What the UI gets

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Page<T> {
    pub rows: Vec<T>,
    /// Rows matching the filters, ignoring offset and limit.
    pub total: i64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlayerRow {
    pub uid: u32,
    pub name: String,
    /// `player` or `player_staff`.
    pub kind: String,
    pub age: Option<i64>,
    pub is_female: bool,
    pub nation: Option<String>,
    pub nation_code: Option<String>,
    pub club: Option<String>,
    pub club_uid: Option<u32>,
    pub division: Option<String>,
    pub team_type: Option<i64>,
    pub best_position: Option<String>,
    pub ca: i64,
    pub pa: i64,
    /// Whole pounds; `None` when not set. For a player who is not for sale, the app's figure (`value_estimate`).
    pub value: Option<i64>,
    pub not_for_sale: bool,
    /// `value` is not the game's current value (the game gives none to a player who is not for sale): the last one it
    /// gave him in this save, on `value_as_of`, or the app's estimate when `value_as_of` is `None` (`crate::value`).
    pub value_estimate: bool,
    /// The in-game date of the last value the game gave him, when `value` is that one.
    pub value_as_of: Option<String>,
    /// Whole pounds.
    pub wage: Option<i64>,
    pub expires: Option<String>,
    /// The game's IDs of the nation and of the team's league (for their pictures).
    pub nation_uid: Option<u32>,
    pub competition_uid: Option<u32>,
    /// `injured` (before he returns from injury) or `returning` (training again, not yet fully fit) at the latest
    /// scan's in-game date (schema version 28); `None` when fit.
    pub injury: Option<String>,
    /// His (first) injury's name, and the days he returns from injury and is fully fit; `None` when fit.
    pub injury_name: Option<String>,
    pub injury_return: Option<String>,
    pub injury_fit: Option<String>,
    /// Days until he returns from injury, at the in-game date; `None` once back in training, and when fit.
    pub injury_days: Option<i64>,
    /// The values of the query's `columns`, by key; a key is missing when the value is NULL.
    pub extra: BTreeMap<String, Value>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StaffRow {
    pub uid: u32,
    pub name: String,
    pub age: Option<i64>,
    pub is_female: bool,
    pub nation: Option<String>,
    pub nation_code: Option<String>,
    pub club: Option<String>,
    pub club_uid: Option<u32>,
    pub division: Option<String>,
    pub ca: i64,
    pub pa: i64,
    pub preferred_job: Option<i64>,
    pub job_type: Option<i64>,
    pub wage: Option<i64>,
    pub expires: Option<String>,
    /// The game's IDs of the nation and of the team's league (for their pictures).
    pub nation_uid: Option<u32>,
    pub competition_uid: Option<u32>,
    /// The values of the query's `columns`, by key; a key is missing when the value is NULL.
    pub extra: BTreeMap<String, Value>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClubRow {
    pub uid: u32,
    pub name: String,
    pub short_name: Option<String>,
    pub division: Option<String>,
    pub reputation: Option<i64>,
    /// People with a first-team contract.
    pub first_team_players: i64,
    pub first_team_avg_ca: Option<f64>,
    pub first_team_avg_pa: Option<f64>,
    /// Years, with a fraction, at the latest scan's in-game date.
    pub first_team_avg_age: Option<f64>,
    /// The first team's head coach (contract job Head Coach), if the club has one.
    pub head_coach_uid: Option<u32>,
    pub head_coach: Option<String>,
    /// The club's own nation (the one the game shows under its name) and its short code.
    pub nation: Option<String>,
    pub nation_code: Option<String>,
    /// 1 professional, 2 semi-professional, 3 amateur.
    pub professional_status: Option<i64>,
    /// Facility levels 1-20, 0 for the game's "None".
    pub training_facilities: Option<i64>,
    pub youth_facilities: Option<i64>,
    pub academy_coaching: Option<i64>,
    pub youth_recruitment: Option<i64>,
    /// Bank balance in pounds.
    pub balance: Option<i64>,
    /// Transfer budget in pounds; wage budget in pounds per week (read from the game, not yet checked against its
    /// Finances screen: layout `club_budget`).
    pub transfer_budget: Option<i64>,
    pub transfer_available: Option<i64>,
    pub wage_budget: Option<i64>,
    /// The first team's captain and vice captain, if they are people in the database.
    pub captain_uid: Option<u32>,
    pub captain: Option<String>,
    pub vice_captain_uid: Option<u32>,
    pub vice_captain: Option<String>,
    /// The game's reputation level: 0 Obscure, 1 Local, 2 Regional, 3 National, 4 Continental, 5 Worldwide.
    pub reputation_level: Option<i64>,
    /// The game's IDs of the club's nation and of its first team's league (for their pictures).
    pub nation_uid: Option<u32>,
    pub competition_uid: Option<u32>,
    /// The values of the query's `columns`, by key; a key is missing when the value is NULL.
    pub extra: BTreeMap<String, Value>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    Number,
    Text,
    Bool,
    /// ISO `yyyy-mm-dd`.
    Date,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FieldDef {
    pub key: String,
    pub label: String,
    pub group: String,
    pub kind: FieldKind,
}

// ---------------------------------------------------------------------------------------------
// The whitelist

struct Col {
    key: &'static str,
    label: &'static str,
    group: &'static str,
    kind: FieldKind,
    /// A fixed SQL expression over the subject's aliases; `{age}` is replaced by the age expression.
    expr: &'static str,
    /// Never NULL, so sorting needs no NULLS-LAST wrapper and can use an index.
    not_null: bool,
    /// A column of the person's contract that is NULL for people with no contract, so a filter on
    /// it can be answered as "is in the set of contracts matching", starting from the small side
    /// (the club, the division) instead of from every player.
    contract_side: bool,
    /// The user's note: a filter on it is answered as "is among the people whose note matches", starting from
    /// the few notes instead of looking up every player's.
    note_side: bool,
}

const fn col(key: &'static str, label: &'static str, group: &'static str, kind: FieldKind, expr: &'static str) -> Col {
    Col { key, label, group, kind, expr, not_null: false, contract_side: false, note_side: false }
}

/// A column that is never NULL (see [`Col::not_null`]).
const fn coln(key: &'static str, label: &'static str, group: &'static str, kind: FieldKind, expr: &'static str) -> Col {
    Col { key, label, group, kind, expr, not_null: true, contract_side: false, note_side: false }
}

/// A contract column (see [`Col::contract_side`]).
const fn colc(key: &'static str, label: &'static str, group: &'static str, kind: FieldKind, expr: &'static str) -> Col {
    Col { key, label, group, kind, expr, not_null: false, contract_side: true, note_side: false }
}

/// The note column (see [`Col::note_side`]).
const NOTE_COL: Col =
    Col { key: "note", label: "Note", group: "Shortlist", kind: Text, expr: NOTE_EXPR, not_null: false, contract_side: false, note_side: true };


use FieldKind::{Bool, Date, Number, Text};

/// The save of the latest complete scan, as SQL: shortlists and notes are per save.
macro_rules! current_save {
    () => {
        "(SELECT save_id FROM scan WHERE status = 'complete' ORDER BY scan_id DESC LIMIT 1)"
    };
}

/// The user's note on the person (see `person_note`), for players and staff alike.
const NOTE_EXPR: &str =
    concat!("(SELECT pn.note FROM person_note pn WHERE pn.person_uid = pe.person_uid AND pn.save_id = ", current_save!(), ")");

/// The ids of the people on a shortlist of the current save: any of its lists, or the list `id`. The id
/// is a number parsed by [`lookup`], so it is safe in the SQL; a list that does not exist (deleted since a
/// view was saved, say) has nobody on it.
fn list_members(list: Option<i64>) -> String {
    match list {
        None => concat!(
            "SELECT se.person_uid FROM shortlist_entry se JOIN shortlist_list sl ON sl.list_id = se.list_id
             WHERE sl.save_id = ",
            current_save!()
        )
        .to_string(),
        Some(id) => format!("SELECT se.person_uid FROM shortlist_entry se WHERE se.list_id = {id}"),
    }
}

/// One injury's return day, over `pi`; a missing start date counts as far off, so such an injury stays 'injured'.
macro_rules! injury_return_day {
    () => {
        "IFNULL(date(pi.start_date, '+' || pi.days_to_return || ' days'), '9999-12-31')"
    };
}
/// The day a player returns from his injuries (the latest, with two); NULL when fit.
macro_rules! injury_return {
    () => {
        concat!("(SELECT MAX(", injury_return_day!(), ") FROM player_injury pi WHERE pi.person_uid = pe.person_uid)")
    };
}
/// Days from `{today}` until he returns from injury, while he is injured; NULL once back in training, and when fit.
macro_rules! injury_out {
    () => {
        concat!(
            "(SELECT CASE WHEN MAX(", injury_return_day!(), ") <= '{today}' THEN NULL ELSE CAST(julianday(MAX(",
            injury_return_day!(),
            ")) - julianday('{today}') AS INTEGER) END FROM player_injury pi WHERE pi.person_uid = pe.person_uid)"
        )
    };
}
/// The day a player is fully fit again (the latest, with two); NULL when fit.
macro_rules! injury_fit {
    () => {
        "(SELECT MAX(IFNULL(date(pi.start_date, '+' || pi.days_out || ' days'), '9999-12-31'))
          FROM player_injury pi WHERE pi.person_uid = pe.person_uid)"
    };
}
/// 'injured', 'returning' or 'fit' at `{today}` (filled in by `expand`).
macro_rules! injury_status {
    () => {
        concat!(
            "CASE WHEN NOT EXISTS (SELECT 1 FROM player_injury pi WHERE pi.person_uid = pe.person_uid) THEN 'fit' WHEN ",
            injury_return!(),
            " > '{today}' THEN 'injured' ELSE 'returning' END"
        )
    };
}
/// The name of a player's first injury; NULL when fit.
macro_rules! injury_name {
    () => {
        "(SELECT pi.name FROM player_injury pi WHERE pi.person_uid = pe.person_uid ORDER BY pi.seq LIMIT 1)"
    };
}
/// A player's (first) injury name, return day and fully-fit day, for a select over `pe` (NULLs when fit).
/// Whole days from `today` to `day` (both ISO dates) when `day` is later; `None` otherwise or for a date that does not
/// parse. A far-off placeholder (an injury with no date) gives a huge number, which the app shows as unknown.
pub(crate) fn days_until(day: Option<&str>, today: &str) -> Option<i64> {
    let (d, t) = (day_number(day?)?, day_number(today)?);
    (d > t).then_some(d - t)
}

/// Days since 1970-01-01 for an ISO date (the civil-from-days algorithm, proleptic Gregorian).
fn day_number(iso: &str) -> Option<i64> {
    let mut it = iso.get(..10)?.split('-');
    let (y, m, d): (i64, i64, i64) = (it.next()?.parse().ok()?, it.next()?.parse().ok()?, it.next()?.parse().ok()?);
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some(era * 146_097 + doe - 719_468)
}

/// A sum over a player's competitive club records (schema version 30) `$back` seasons ago, each by its own team's
/// league's season (`ago`, schema version 35: a calendar-year league can be a season ahead of a European one); NULL
/// when he has none. Records with no club are left out (a national team's).
macro_rules! season_stat {
    ($back:literal, $expr:literal) => {
        concat!(
            "(SELECT ",
            $expr,
            " FROM player_season_stats ps WHERE ps.person_uid = pe.person_uid AND ps.club_uid IS NOT NULL AND ps.ago = ",
            $back,
            ")"
        )
    };
}
/// The average match rating, two decimals, as the game shows it.
macro_rules! season_rating {
    ($back:literal) => {
        season_stat!($back, "ROUND(SUM(ps.rating_sum) * 1.0 / NULLIF(SUM(ps.rated_apps), 0) / 10 + 1e-9, 2)")
    };
}

pub(crate) const INJURY_ROW: &str =concat!(injury_name!(), ", ", injury_return!(), ", ", injury_fit!());
const INJURY_RETURN: &str = injury_return!();
const INJURY_FIT: &str = injury_fit!();
const INJURY_STATUS: &str = injury_status!();

const PLAYER_COLS: &[Col] = &[
    coln("name", "Name", "Identity", Text, "pe.display_name COLLATE NOCASE"),
    col("age", "Age", "Identity", Number, "{age}"),
    coln("female", "Gender", "Identity", Bool, "pe.is_female"),
    col("nation", "Nation", "Identity", Text, "n.name"),
    col("nation_code", "Nation code", "Identity", Text, "n.short_name"),
    col("height", "Height", "Identity", Number, "pl.height_cm"),
    coln("kind", "Kind (player, player_staff)", "Identity", Text, "pe.kind"),
    coln("ca", "Current ability", "Ability", Number, "pl.current_ability"),
    col(
        "ca_delta",
        "CA change",
        "Ability",
        Number,
        "(pl.current_ability - (SELECT ps.current_ability FROM person_snapshot ps JOIN scan s ON s.scan_id = ps.scan_id WHERE ps.person_uid = pe.person_uid AND s.status = 'complete' AND s.save_id = (SELECT save_id FROM scan WHERE status = 'complete' ORDER BY scan_id DESC LIMIT 1) ORDER BY ps.scan_id ASC LIMIT 1))",
    ),
    col(
        "value_delta",
        "Value change",
        "Contract",
        Number,
        "(CASE WHEN pl.value IS NULL THEN NULL ELSE pl.value - (SELECT ps.value FROM person_snapshot ps JOIN scan s ON s.scan_id = ps.scan_id WHERE ps.person_uid = pe.person_uid AND s.status = 'complete' AND s.save_id = (SELECT save_id FROM scan WHERE status = 'complete' ORDER BY scan_id DESC LIMIT 1) ORDER BY ps.scan_id ASC LIMIT 1) END)",
    ),
    coln("forecast_ca", "Forecast ability (3Y)", "Ability", Number, "COALESCE(pl.forecast_ca, pl.current_ability)"),
    coln("forecast_growth", "3Y Growth", "Ability", Number, "MAX(0, COALESCE(pl.forecast_ca, pl.current_ability) - pl.current_ability)"),
    coln("pa", "Potential ability", "Ability", Number, "pl.potential_ability"),
    coln("pa_gap", "PA Gap", "Ability", Number, "MAX(0, pl.potential_ability - pl.current_ability)"),
    col("home_reputation", "Home reputation", "Ability", Number, "pl.home_reputation"),
    col("current_reputation", "Current reputation", "Ability", Number, "pl.current_reputation"),
    col("world_reputation", "World reputation", "Ability", Number, "pl.world_reputation"),
    col("best_position", "Best position", "Ability", Text, "pl.best_position"),
    col("left_foot", "Left foot", "Ability", Number, "pl.left_foot"),
    col("right_foot", "Right foot", "Ability", Number, "pl.right_foot"),
    col("morale", "Morale (unverified)", "Condition", Number, "pl.morale"),
    // Injuries (schema version 28), at the latest scan's in-game date: 'injured' until he returns from injury,
    // 'returning' while back in training but not yet fully fit, else 'fit'. With two injuries, the later return wins.
    coln("injury", "Injury", "Condition", Text, INJURY_STATUS),
    col("injury_name", "Injury name", "Condition", Text, injury_name!()),
    col("injury_return", "Returns from injury", "Condition", Date, INJURY_RETURN),
    col("injury_fit", "Fully fit", "Condition", Date, INJURY_FIT),
    // days until he returns from injury, while injured (typed and shown in weeks or months in the app)
    col("injury_out", "Out for", "Condition", Number, injury_out!()),
    col("has_contract", "Has a contract", "Contract", Bool, "(co.person_uid IS NOT NULL)"),
    colc("club", "Club", "Contract", Text, "cl.name"),
    colc("club_uid", "Club id (internal)", "Contract", Number, "co.club_uid"),
    // the club a player on loan belongs to (schema version 27); the club profile lists its players out on loan by it
    col("on_loan", "On loan", "Contract", Bool, "(co.loan_from_club_uid IS NOT NULL)"),
    colc("loan_from", "Loaned from", "Contract", Text, "(SELECT lf.name FROM club lf WHERE lf.club_uid = co.loan_from_club_uid)"),
    colc("loan_until", "Loan ends", "Contract", Date, "co.loan_until"),
    colc("loan_from_club_uid", "Loaned from club id (internal)", "Contract", Number, "co.loan_from_club_uid"),
    // the club that holds his contract: the club he is on loan from, else the club he plays for, so a club's players
    // can be listed together with those out on loan (the Squad Overview's Best Youth "See all"); internal, not shown
    colc("contracted_to_uid", "Contracted to club id (internal)", "Contract", Number, "COALESCE(co.loan_from_club_uid, co.club_uid)"),
    colc("division", "Division", "Contract", Text, "comp.name"),
    colc("team_type", "Team type (0 first team)", "Contract", Number, "t.team_type"),
    // The national team that lists the player: the senior one first, then the oldest age level (schema version 12).
    col("intl_nation", "National team", "International", Text, "(SELECT n2.name FROM national_squad ns JOIN national_team nt USING (national_team_id) JOIN nation n2 ON n2.nation_uid = nt.nation_uid WHERE ns.person_uid = pe.person_uid ORDER BY nt.team_type LIMIT 1)"),
    col("intl_nation_uid", "National team nation id (internal)", "International", Number, "(SELECT nt.nation_uid FROM national_squad ns JOIN national_team nt USING (national_team_id) WHERE ns.person_uid = pe.person_uid ORDER BY nt.team_type LIMIT 1)"),
    col("intl_team_type", "National team type (0 senior)", "International", Number, "(SELECT nt.team_type FROM national_squad ns JOIN national_team nt USING (national_team_id) WHERE ns.person_uid = pe.person_uid ORDER BY nt.team_type LIMIT 1)"),
    // A job at a national team of this nation (schema version 13): how a nation's staff are listed, players who coach too.
    col("intl_job_nation_uid", "National team job, nation id (internal)", "International", Number, "(SELECT nt.nation_uid FROM national_staff nst JOIN national_team nt USING (national_team_id) WHERE nst.person_uid = pe.person_uid ORDER BY nt.team_type LIMIT 1)"),
    // The international record (schema versions 24 and 25): senior and youth caps and goals.
    col("caps", "Caps", "International", Number, "pe.intl_caps"),
    col("intl_goals", "International goals", "International", Number, "pe.intl_goals"),
    col("youth_caps", "Youth caps", "International", Number, "pe.youth_caps"),
    col("youth_goals", "Youth goals", "International", Number, "pe.youth_goals"),
    // Competitive club statistics (schema version 30): league, cups and the other competitive kinds, every club he
    // played for, in the season of the latest scan's in-game date and the one before.
    col("season_apps", "Apps this season", "Season stats", Number, season_stat!("0", "SUM(ps.starts + ps.subs)")),
    col("season_goals", "Goals this season", "Season stats", Number, season_stat!("0", "SUM(ps.goals)")),
    col("season_assists", "Assists this season", "Season stats", Number, season_stat!("0", "SUM(ps.assists)")),
    col("season_pom", "PoM this season", "Season stats", Number, season_stat!("0", "SUM(ps.player_of_match)")),
    col("season_rating", "Rating this season", "Season stats", Number, season_rating!("0")),
    col("last_apps", "Apps last season", "Season stats", Number, season_stat!("1", "SUM(ps.starts + ps.subs)")),
    col("last_goals", "Goals last season", "Season stats", Number, season_stat!("1", "SUM(ps.goals)")),
    col("last_assists", "Assists last season", "Season stats", Number, season_stat!("1", "SUM(ps.assists)")),
    col("last_pom", "PoM last season", "Season stats", Number, season_stat!("1", "SUM(ps.player_of_match)")),
    col("last_rating", "Rating last season", "Season stats", Number, season_rating!("1")),
    col("value", "Value, pounds (unverified)", "Contract", Number, "pl.value"),
    col("not_for_sale", "Not for sale", "Contract", Bool, "IFNULL(co.not_for_sale, 0)"),
    colc("wage", "Weekly wage, pounds", "Contract", Number, "co.weekly_wage"),
    colc("expires", "Contract expires", "Contract", Date, "co.expires_on"),
    colc("squad_number", "Squad number", "Contract", Number, "co.squad_number"),
    col("transfer_listed", "Transfer listed", "Contract", Bool, "IFNULL(co.transfer_listed, 0)"),
    col("listed_by_request", "Listed by request", "Contract", Bool, "IFNULL(co.listed_by_request, 0)"),
    col("release_clause", "Release clause set", "Contract", Bool, "IFNULL(co.release_clause_set, 0)"),
    col("listed_for_loan", "Listed for loan", "Contract", Bool, "IFNULL(co.listed_for_loan, 0)"),
    // One value for the two listing flags, so "listed for transfer or loan" is a single "is one of".
    col(
        "listing",
        "Listed for",
        "Contract",
        Text,
        "CASE WHEN IFNULL(co.transfer_listed, 0) AND IFNULL(co.listed_for_loan, 0) THEN 'both'
              WHEN IFNULL(co.transfer_listed, 0) THEN 'transfer'
              WHEN IFNULL(co.listed_for_loan, 0) THEN 'loan'
              ELSE 'none' END",
    ),
    NOTE_COL,
];

const STAFF_COLS: &[Col] = &[
    coln("name", "Name", "Identity", Text, "pe.display_name COLLATE NOCASE"),
    col("age", "Age", "Identity", Number, "{age}"),
    coln("female", "Gender", "Identity", Bool, "pe.is_female"),
    col("nation", "Nation", "Identity", Text, "n.name"),
    col("nation_code", "Nation code", "Identity", Text, "n.short_name"),
    coln("ca", "Current ability", "Ability", Number, "st.current_ability"),
    coln("pa", "Potential ability", "Ability", Number, "st.potential_ability"),
    coln("pa_gap", "PA Gap", "Ability", Number, "MAX(0, st.potential_ability - st.current_ability)"),
    col("home_reputation", "Home reputation", "Ability", Number, "st.home_reputation"),
    col("current_reputation", "Current reputation", "Ability", Number, "st.current_reputation"),
    col("world_reputation", "World reputation", "Ability", Number, "st.world_reputation"),
    col("preferred_job", "Preferred job (index)", "Job", Number, "st.preferred_job"),
    colc("job_type", "Contract job type", "Job", Number, "co.job_type"),
    col("best_job", "Best job", "Job", Text, "st.best_job"),
    col("best_job_score", "Best job rating", "Job", Number, "st.best_job_score"),
    col("intl_job_nation_uid", "National team job, nation id (internal)", "International", Number, "(SELECT nt.nation_uid FROM national_staff nst JOIN national_team nt USING (national_team_id) WHERE nst.person_uid = pe.person_uid ORDER BY nt.team_type LIMIT 1)"),
    col("has_contract", "Has a contract", "Contract", Bool, "(co.person_uid IS NOT NULL)"),
    colc("club", "Club", "Contract", Text, "cl.name"),
    colc("club_uid", "Club id (internal)", "Contract", Number, "co.club_uid"),
    colc("division", "Division", "Contract", Text, "comp.name"),
    colc("wage", "Weekly wage, pounds", "Contract", Number, "co.weekly_wage"),
    colc("expires", "Contract expires", "Contract", Date, "co.expires_on"),
    NOTE_COL,
];

const CLUB_COLS: &[Col] = &[
    // The game's own women's-club flag, under the same key as people's gender so that the global Gender
    // setting applies. A club whose scan did not read it (NULL) counts as a men's club.
    coln("female", "Women's club", "Club", Bool, "IFNULL(c.is_women, 0)"),
    coln("club_uid", "Club id (internal)", "Club", Number, "c.club_uid"),
    coln("name", "Name", "Club", Text, "c.name COLLATE NOCASE"),
    col("short_name", "Short name", "Club", Text, "c.short_name"),
    col("division", "Division", "Club", Text, "comp.name"),
    col("reputation", "Reputation", "Club", Number, "ft.reputation"),
    col("reputation_level", "Reputation level", "Club", Number, "c.reputation_level"),
    coln("first_team_players", "First-team players", "Squad", Number, "c.first_team_players"),
    col("first_team_avg_ca", "First-team average CA", "Squad", Number, "c.first_team_avg_ca"),
    col("first_team_avg_pa", "First-team average PA", "Squad", Number, "c.first_team_avg_pa"),
    col("first_team_avg_age", "First-team average age", "Squad", Number, "c.first_team_avg_age"),
    col("head_coach", "Head coach", "Club", Text, "hc.display_name COLLATE NOCASE"),
    col("nation", "Nation", "Club", Text, "cn.name"),
    col("captain", "Captain", "Club", Text, "cap.display_name COLLATE NOCASE"),
    col("professional_status", "Professional status", "Club", Number, "c.professional_status"),
    col("balance", "Balance", "Finances", Number, "c.balance"),
    col("training_facilities", "Training facilities", "Facilities", Number, "c.training_facilities"),
    col("youth_facilities", "Youth facilities", "Facilities", Number, "c.youth_facilities"),
    col("academy_coaching", "Academy coaching", "Facilities", Number, "c.academy_coaching"),
    col("youth_recruitment", "Youth recruitment", "Facilities", Number, "c.youth_recruitment"),
];

pub(crate) const PERSONALITY: [&str; 8] = [
    "adaptability",
    "ambition",
    "loyalty",
    "pressure",
    "professionalism",
    "sportsmanship",
    "temperament",
    "controversy",
];

/// One join of a list's FROM clause. A count query leaves out the joins its filters do not touch
/// (SQLite does not, and six lookups per player over 218,000 players is over a second).
struct Join {
    alias: &'static str,
    sql: &'static str,
    /// Joins this one's clause refers to, which must come first when it is used.
    needs: &'static [&'static str],
}

const PERSON_JOINS: &[Join] = &[
    Join { alias: "pe", sql: "JOIN person pe ON pe.person_uid = {base}.person_uid", needs: &[] },
    Join { alias: "n", sql: "LEFT JOIN nation n ON n.nation_uid = pe.nation_uid", needs: &["pe"] },
    Join { alias: "co", sql: "LEFT JOIN contract co ON co.person_uid = {base}.person_uid", needs: &[] },
    Join { alias: "cl", sql: "LEFT JOIN club cl ON cl.club_uid = co.club_uid", needs: &["co"] },
    Join { alias: "t", sql: "LEFT JOIN team t ON t.team_id = co.team_id", needs: &["co"] },
    Join {
        alias: "comp",
        sql: "LEFT JOIN competition comp ON comp.competition_uid = t.competition_uid",
        needs: &["t"],
    },
];

const CLUB_JOINS: &[Join] = &[
    // The first team is the club's lowest-numbered type-0 team (a club can have more than one).
    Join {
        alias: "ft",
        sql: "LEFT JOIN team ft ON ft.team_id = (SELECT MIN(team_id) FROM team WHERE club_uid = c.club_uid AND team_type = 0)",
        needs: &[],
    },
    Join {
        alias: "comp",
        sql: "LEFT JOIN competition comp ON comp.competition_uid = ft.competition_uid",
        needs: &["ft"],
    },
    Join {
        alias: "hc",
        sql: "LEFT JOIN person hc ON hc.person_uid = c.head_coach_uid",
        needs: &[],
    },
    Join {
        alias: "cn",
        sql: "LEFT JOIN nation cn ON cn.nation_uid = c.nation_uid",
        needs: &[],
    },
    Join {
        alias: "cap",
        sql: "LEFT JOIN person cap ON cap.person_uid = ft.captain_uid",
        needs: &["ft"],
    },
    Join {
        alias: "vc",
        sql: "LEFT JOIN person vc ON vc.person_uid = ft.vice_captain_uid",
        needs: &["ft"],
    },
];

/// Everything that differs between the three kinds of list.
struct Spec {
    subject: Subject,
    cols: &'static [Col],
    /// The table the list is of, with its alias: `player pl`, `staff st`, `club c`.
    base: &'static str,
    joins: &'static [Join],
    /// The expression for the subject's unique id (for a stable sort and attribute joins).
    uid: &'static str,
    /// Where the columns of a row come from.
    select: &'static str,
    /// Attribute table for the subject (`None` for clubs), and the `attribute.applies_to` value.
    attributes: Option<(&'static str, &'static str)>,
    positions: bool,
    personality: bool,
    default_sort: &'static str,
}

const PLAYER_SPEC: Spec = Spec {
    subject: Subject::Player,
    cols: PLAYER_COLS,
    base: "player pl",
    joins: PERSON_JOINS,
    uid: "pl.person_uid",
    select: concat!(
        "pe.person_uid, pe.display_name, pe.kind, {age}, pe.is_female, n.name, n.short_name,
         cl.name, co.club_uid, comp.name, t.team_type, pl.best_position, pl.current_ability,
         pl.potential_ability, pl.value, IFNULL(co.not_for_sale, 0), co.weekly_wage, co.expires_on,
         pe.nation_uid, t.competition_uid, NULLIF(",
        injury_status!(),
        ", 'fit'), ",
        injury_name!(),
        ", ",
        injury_return!(),
        ", ",
        injury_fit!(),
        ", ",
        injury_out!(),
        ", pl.value_is_estimate, pl.value_as_of"
    ),
    attributes: Some(("player_attribute", "player")),
    positions: true,
    personality: true,
    default_sort: "pl.current_ability",
};

const STAFF_SPEC: Spec = Spec {
    subject: Subject::Staff,
    cols: STAFF_COLS,
    base: "staff st",
    joins: PERSON_JOINS,
    uid: "st.person_uid",
    select: "pe.person_uid, pe.display_name, {age}, pe.is_female, n.name, n.short_name, cl.name,
             co.club_uid, comp.name, st.current_ability, st.potential_ability, st.preferred_job,
             co.job_type, co.weekly_wage, co.expires_on, pe.nation_uid, t.competition_uid",
    attributes: Some(("staff_attribute", "staff")),
    positions: false,
    personality: true,
    default_sort: "st.current_ability",
};

const CLUB_SPEC: Spec = Spec {
    subject: Subject::Club,
    cols: CLUB_COLS,
    base: "club c",
    joins: CLUB_JOINS,
    uid: "c.club_uid",
    select: "c.club_uid, c.name, c.short_name, comp.name, ft.reputation, c.first_team_players, c.first_team_avg_ca,
             c.first_team_avg_pa, c.first_team_avg_age, c.head_coach_uid, hc.display_name,
             cn.name, cn.short_name, c.professional_status, c.training_facilities, c.youth_facilities,
             c.academy_coaching, c.youth_recruitment, c.balance,
             cap.person_uid, cap.display_name, vc.person_uid, vc.display_name, c.reputation_level,
             c.nation_uid, ft.competition_uid, c.transfer_budget, c.transfer_available, c.wage_budget",
    attributes: None,
    positions: false,
    personality: false,
    default_sort: "c.name COLLATE NOCASE",
};

fn spec(subject: Subject) -> &'static Spec {
    match subject {
        Subject::Player => &PLAYER_SPEC,
        Subject::Staff => &STAFF_SPEC,
        Subject::Club => &CLUB_SPEC,
    }
}

/// Does `expr` use the table alias `alias` (as `alias.column`, not as the end of another name)?
fn uses_alias(expr: &str, alias: &str) -> bool {
    let pat = format!("{alias}.");
    expr.match_indices(&pat)
        .any(|(i, _)| !expr[..i].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_'))
}

/// `FROM <base> <joins>`. With `only`, just the joins that any of those expressions use (and the
/// joins those need); without, every join.
fn from_clause(sp: &Spec, only: Option<&[String]>) -> String {
    let base_alias = sp.base.split_whitespace().last().unwrap_or("");
    let mut wanted: Vec<&str> = match only {
        None => sp.joins.iter().map(|j| j.alias).collect(),
        Some(exprs) => sp.joins.iter().filter(|j| exprs.iter().any(|e| uses_alias(e, j.alias))).map(|j| j.alias).collect(),
    };
    // Add what the wanted joins need, last to first so chains (comp -> t -> co) are followed.
    for j in sp.joins.iter().rev() {
        if wanted.contains(&j.alias) {
            for n in j.needs {
                if !wanted.contains(n) {
                    wanted.push(n);
                }
            }
        }
    }
    let mut sql = format!("FROM {}", sp.base);
    for j in sp.joins.iter().filter(|j| wanted.contains(&j.alias)) {
        sql.push(' ');
        sql.push_str(&j.sql.replace("{base}", base_alias));
    }
    sql
}

// ---------------------------------------------------------------------------------------------
// Building the SQL

/// `yyyy-mm-dd` representing a real Gregorian calendar date (year >= 1, valid month and day with
/// leap years). The only text ever put into SQL besides the fixed tables above, so it is validated hard.
pub(crate) fn is_iso_date(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10
        || !b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
    {
        return false;
    }
    let year: u32 = ((b[0] - b'0') as u32) * 1000
        + ((b[1] - b'0') as u32) * 100
        + ((b[2] - b'0') as u32) * 10
        + ((b[3] - b'0') as u32);
    let month: u32 = ((b[5] - b'0') as u32) * 10 + ((b[6] - b'0') as u32);
    let day: u32 = ((b[8] - b'0') as u32) * 10 + ((b[9] - b'0') as u32);
    if year == 0 || !(1..=12).contains(&month) || day == 0 {
        return false;
    }
    let is_leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => if is_leap { 29 } else { 28 },
        _ => return false,
    };
    day <= max_day
}

/// The age in whole years at `today` (exact: the year difference, minus one before the birthday).
pub(crate) fn age_expr(today: &str) -> String {
    format!(
        "CAST(strftime('%Y', '{today}') - strftime('%Y', pe.birth_date)
              - (strftime('%m-%d', '{today}') < strftime('%m-%d', pe.birth_date)) AS INTEGER)"
    )
}

/// A column's SQL with `{age}` (the age expression) and `{today}` (the reference date, a checked ISO date) filled in.
pub(crate) fn expand(sql: &str, today: &str) -> String {
    let mut s = sql.to_string();
    if s.contains("{age}") {
        s = s.replace("{age}", &age_expr(today));
    }
    if s.contains("{today}") {
        s = s.replace("{today}", today);
    }
    s
}

fn to_sql(v: &Value, what: &str) -> Result<Sql> {
    match v {
        Value::Num(f) if f.is_finite() => {
            Ok(if f.fract() == 0.0 && f.abs() < 9.0e15 { Sql::Integer(*f as i64) } else { Sql::Real(*f) })
        }
        Value::Num(_) => invalid(format!("{what}: not a finite number")),
        Value::Text(s) => Ok(Sql::Text(s.clone())),
        Value::Bool(b) => Ok(Sql::Integer(i64::from(*b))),
        Value::List(_) => invalid(format!("{what}: a list is not allowed here")),
    }
}

fn list_of<'a>(v: &'a Value, what: &str) -> Result<&'a [Value]> {
    match v {
        Value::List(l) if !l.is_empty() && l.len() <= MAX_IN_LIST => Ok(l),
        Value::List(_) => invalid(format!("{what}: the list must have 1 to {MAX_IN_LIST} entries")),
        _ => invalid(format!("{what}: a list is needed")),
    }
}

fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")
}

/// One condition over `expr` (a trusted SQL expression), its values pushed onto `params`.
fn condition(field: &str, expr: &str, kind: FieldKind, f: &Filter, params: &mut Vec<Sql>) -> Result<String> {
    let what = format!("filter on '{field}'");
    let one = |v: &Value, params: &mut Vec<Sql>| -> Result<()> {
        let p = to_sql(v, &what)?;
        match (kind, &p) {
            (Number, Sql::Integer(_) | Sql::Real(_)) => {}
            (Text, Sql::Text(_)) => {}
            (Bool, Sql::Integer(0 | 1)) => {}
            (Date, Sql::Text(s)) if is_iso_date(s) => {}
            (Bool, _) => return invalid(format!("{what}: needs true or false")),
            (Date, _) => return invalid(format!("{what}: needs a date like 2030-06-21")),
            (Number, _) => return invalid(format!("{what}: needs a number")),
            (Text, _) => return invalid(format!("{what}: needs text")),
        }
        params.push(p);
        Ok(())
    };

    match (kind, f.op) {
        (Number | Date | Bool, Op::Eq) | (Text, Op::Eq) => {
            one(&f.value, params)?;
            Ok(if kind == Text { format!("{expr} = ? COLLATE NOCASE") } else { format!("{expr} = ?") })
        }
        (_, Op::Ne) => {
            one(&f.value, params)?;
            Ok(if kind == Text {
                format!("{expr} <> ? COLLATE NOCASE")
            } else if field == "club_uid" {
                format!("({expr} IS NULL OR {expr} <> ?)")
            } else {
                format!("{expr} <> ?")
            })
        }
        (Number | Date, Op::Gte) => {
            one(&f.value, params)?;
            Ok(format!("{expr} >= ?"))
        }
        (Number | Date, Op::Lte) => {
            one(&f.value, params)?;
            Ok(format!("{expr} <= ?"))
        }
        (Number | Date, Op::Between) => {
            let l = list_of(&f.value, &what)?;
            let [lo, hi] = l else { return invalid(format!("{what}: between needs exactly two values")) };
            one(lo, params)?;
            one(hi, params)?;
            if kind == Date {
                if let (Value::Text(a), Value::Text(b)) = (lo, hi) {
                    if a > b {
                        return invalid(format!("{what}: start date is after end date"));
                    }
                }
            }
            Ok(format!("{expr} BETWEEN ? AND ?"))
        }
        (Number | Text, Op::In) => {
            let l = list_of(&f.value, &what)?;
            for v in l {
                one(v, params)?;
            }
            let marks = vec!["?"; l.len()].join(", ");
            Ok(if kind == Text { format!("{expr} COLLATE NOCASE IN ({marks})") } else { format!("{expr} IN ({marks})") })
        }
        (Text, Op::Contains) => {
            // one piece of text, or a list of them: any of the pieces may appear in the value; a piece of several words
            // matches when each word appears, in any order ("Osman Fred" finds Fred Osman)
            let terms: Vec<&Value> = match &f.value {
                Value::List(_) => list_of(&f.value, &what)?.iter().collect(),
                v => vec![v],
            };
            let mut pieces = Vec::new();
            for t in terms {
                let Value::Text(s) = t else { return invalid(format!("{what}: contains needs text")) };
                let words: Vec<&str> = s.split_whitespace().collect();
                // blank text matches as before: anything
                let words = if words.is_empty() { vec![s.as_str()] } else { words };
                let mut likes = Vec::new();
                for w in words {
                    params.push(Sql::Text(format!("%{}%", escape_like(w))));
                    likes.push(format!("{expr} LIKE ? ESCAPE '\\'"));
                }
                pieces.push(if likes.len() == 1 { likes.remove(0) } else { format!("({})", likes.join(" AND ")) });
            }
            Ok(if pieces.len() == 1 { pieces.remove(0) } else { format!("({})", pieces.join(" OR ")) })
        }
        (k, op) => invalid(format!("{what}: {op:?} is not supported for {k:?} fields")),
    }
}

/// The birth date of the game's records that are not people (see [`apply_filters`]).
pub(crate) const PLACEHOLDER_BIRTH_DATE: &str = "1900-01-01";

/// A SQL statement under construction.
#[derive(Clone)]
struct Built {
    /// Extra joins for attribute and position filters (and sorts).
    joins: Vec<String>,
    join_params: Vec<Sql>,
    wheres: Vec<String>,
    where_params: Vec<Sql>,
    /// The expressions the WHERE conditions use, to know which of the list's joins a count needs.
    exprs: Vec<String>,
}

impl Built {
    fn new() -> Built {
        Built {
            joins: Vec::new(),
            join_params: Vec::new(),
            wheres: Vec::new(),
            where_params: Vec::new(),
            exprs: Vec::new(),
        }
    }

    fn where_sql(&self) -> String {
        if self.wheres.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", self.wheres.join(" AND "))
        }
    }
}

/// What a field key refers to.
enum Target {
    /// A fixed column.
    Column(&'static Col),
    /// A row of an attribute / position table: `(join clause, value expression)` once aliased.
    Joined { table: &'static str, key_column: &'static str, key: Sql, value_column: &'static str },
    /// A personality column of `person`.
    Personality(&'static str),
    /// On a shortlist of the current save (true / false): any list (`shortlisted`) or one (`list.<id>`).
    List(Option<i64>),
    /// The date someone went on a list: on the given list, or (with none) the first time they went on any list.
    Added(Option<i64>),
    /// Among the people a fixed subquery lists (`national.<nation id>`: in one of its squads; `national_staff.<nation id>`:
    /// with a job at one of its teams). The id is a parsed number, so the SQL is safe. Like a list, the database starts
    /// from the few people listed.
    Members(String),
    /// A player's score in an in-possession role (`role.<Role>`, `role.<POS>.<Role>`, `role_pa.*`, or `role_forecast.*`).
    Role { role: String, position: Option<String>, mode: RoleMode },
    /// Internal multi-role OR filter (`role_any.<POS>`, `role_any.<POS>.<R1>|<R2>`, `role_any.<R1>|<R2>`, plus `_pa` and `_forecast`).
    RoleAny { position: Option<String>, roles: Vec<String>, mode: RoleMode },
    /// A staff member's suitability score in a job (`job.<job_id>` or `job_pa.<job_id>`).
    StaffJob { job_id: String, at_pa: bool },
    /// A staff member's FM willingness rating in a job (`will.<job_id>`).
    StaffWill { job_index: i64 },
    /// A player's traits (`traits`, schema version 24): filtered by a list of layout keys, each one either wanted or,
    /// with a leading `!`, ruled out (`In`: has any wanted one; `Contains`: has every one); as a column, the keys
    /// the player has, comma-separated; sorted by how many he has.
    Traits,
    /// Internal Transfer Targets limit (`value_max_or_null` / `wage_max_or_null`): keeps NULLs alongside `<=`.
    MaxOrNull(&'static str),
    /// Internal Transfer Targets realistic reputation ceiling (`realistic_for = <club_uid>`).
    RealisticRep,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum RoleMode {
    Now,
    AtPa,
    Forecast,
}

impl RoleMode {
    fn sql_expr(self) -> &'static str {
        match self {
            Self::Now => "score",
            Self::AtPa => "COALESCE(score_at_pa, score)",
            Self::Forecast => "COALESCE(score_forecast, score)",
        }
    }

    fn aliased_expr(self, alias: &str) -> String {
        match self {
            Self::Now => format!("{alias}.score"),
            Self::AtPa => format!("COALESCE({alias}.score_at_pa, {alias}.score)"),
            Self::Forecast => format!("COALESCE({alias}.score_forecast, {alias}.score)"),
        }
    }
}

/// The list a query is about: the one named by a `list.<id>` = true filter, if any. The `added` field is the date on
/// that list.
fn list_context(filters: &[Filter]) -> Option<i64> {
    filters
        .iter()
        .filter(|f| f.op == Op::Eq && f.value == Value::Bool(true))
        .find_map(|f| f.field.strip_prefix("list.").and_then(|id| id.parse::<i64>().ok()).filter(|n| *n > 0))
}

/// The expression for the `added` field: the date (yyyy-mm-dd) the person went on `list`, or the earliest date they
/// went on any list of the current save.
fn added_expr(sp: &Spec, list: Option<i64>) -> String {
    match list {
        Some(id) => format!(
            "(SELECT date(se.added_at) FROM shortlist_entry se WHERE se.list_id = {id} AND se.person_uid = {})",
            sp.uid
        ),
        None => format!(
            concat!(
                "(SELECT date(MIN(se.added_at)) FROM shortlist_entry se JOIN shortlist_list sl ON sl.list_id = se.list_id ",
                "WHERE se.person_uid = {} AND sl.save_id = ",
                current_save!(),
                ")"
            ),
            sp.uid
        ),
    }
}

impl Target {
    /// The value expression of a [`Target::List`] for a row: true when the person is on the list.
    fn list_expr(sp: &Spec, list: Option<i64>) -> String {
        format!("({} IN ({}))", sp.uid, list_members(list))
    }
}

fn lookup(conn: &Connection, sp: &Spec, field: &str, list: Option<i64>) -> Result<Target> {
    if let Some(name) = field.strip_prefix("attr.") {
        let Some((table, applies_to)) = sp.attributes else {
            return invalid(format!("'{field}': this list has no attributes"));
        };
        let id: Option<i64> = conn
            .query_row(
                "SELECT attribute_id FROM attribute WHERE applies_to = ?1 AND name = ?2",
                [applies_to, name],
                |r| r.get(0),
            )
            .ok();
        return match id {
            Some(id) => Ok(Target::Joined { table, key_column: "attribute_id", key: Sql::Integer(id), value_column: "value" }),
            None => invalid(format!("unknown attribute '{name}'")),
        };
    }
    if let Some(pos) = field.strip_prefix("pos.") {
        if !sp.positions {
            return invalid(format!("'{field}': this list has no positions"));
        }
        let known: bool = conn
            .query_row("SELECT 1 FROM player_position WHERE position = ?1 LIMIT 1", [pos], |_| Ok(true))
            .unwrap_or(false);
        return if known {
            Ok(Target::Joined {
                table: "player_position",
                key_column: "position",
                key: Sql::Text(pos.to_string()),
                value_column: "rating",
            })
        } else {
            invalid(format!("unknown position '{pos}'"))
        };
    }
    let role_any_target = if let Some(rest) = field.strip_prefix("role_any.") {
        Some((RoleMode::Now, rest))
    } else if let Some(rest) = field.strip_prefix("role_any_pa.") {
        Some((RoleMode::AtPa, rest))
    } else if let Some(rest) = field.strip_prefix("role_any_forecast.") {
        Some((RoleMode::Forecast, rest))
    } else {
        None
    };
    if let Some((mode, rest)) = role_any_target {
        if !sp.positions {
            return invalid(format!("'{field}': this list has no roles"));
        }
        let (pos, roles) = match rest.split_once('.') {
            Some((pos, list)) => {
                if !crate::roles::is_known_position(pos) {
                    return invalid(format!("unknown position '{pos}' in '{field}'"));
                }
                let mut names: Vec<String> = Vec::new();
                for name in list.split('|') {
                    if !crate::roles::is_valid_role(name, Some(pos)) {
                        return invalid(format!("unknown role '{name}' at '{pos}' in '{field}'"));
                    }
                    if !names.iter().any(|x| x == name) {
                        names.push(name.to_string());
                    }
                }
                if names.is_empty() {
                    return invalid(format!("'{field}' needs at least one role"));
                }
                (Some(pos.to_string()), names)
            }
            None if crate::roles::is_known_position(rest) => (Some(rest.to_string()), Vec::new()),
            None => {
                let mut names: Vec<String> = Vec::new();
                for name in rest.split('|') {
                    if !crate::roles::is_valid_role(name, None) {
                        return invalid(format!("unknown role '{name}' in '{field}'"));
                    }
                    if !names.iter().any(|x| x == name) {
                        names.push(name.to_string());
                    }
                }
                if names.is_empty() {
                    return invalid(format!("'{field}' needs at least one role"));
                }
                (None, names)
            }
        };
        return Ok(Target::RoleAny { position: pos, roles, mode });
    }
    let role_target = if let Some(rest) = field.strip_prefix("role.") {
        Some((RoleMode::Now, rest))
    } else if let Some(rest) = field.strip_prefix("role_pa.") {
        Some((RoleMode::AtPa, rest))
    } else if let Some(rest) = field.strip_prefix("role_forecast.") {
        Some((RoleMode::Forecast, rest))
    } else {
        None
    };
    if let Some((mode, rest)) = role_target {
        if !sp.positions {
            return invalid(format!("'{field}': this list has no roles"));
        }
        let (position, role) = match rest.split_once('.') {
            Some((pos, name)) if crate::roles::is_known_position(pos) => (Some(pos), name),
            _ => (None, rest),
        };
        if !crate::roles::is_valid_role(role, position) {
            return invalid(format!("unknown role '{field}'"));
        }
        return Ok(Target::Role { role: role.to_string(), position: position.map(str::to_string), mode });
    }
    let staff_job_target = if let Some(id) = field.strip_prefix("job.") {
        Some((id, false))
    } else if let Some(id) = field.strip_prefix("job_pa.") {
        Some((id, true))
    } else {
        None
    };
    if let Some((id, at_pa)) = staff_job_target {
        if sp.subject != Subject::Staff {
            return invalid(format!("'{field}': only staff have job ratings"));
        }
        if crate::staff_jobs::job_info(id).is_none() {
            return invalid(format!("unknown staff job '{field}'"));
        }
        return Ok(Target::StaffJob { job_id: id.to_string(), at_pa });
    }
    if let Some(id) = field.strip_prefix("will.") {
        if sp.subject != Subject::Staff {
            return invalid(format!("'{field}': only staff have job willingness"));
        }
        let Some((_, idx)) = crate::staff_jobs::job_info(id) else {
            return invalid(format!("unknown staff job '{field}'"));
        };
        return Ok(Target::StaffWill { job_index: idx });
    }
    if let Some(name) = field.strip_prefix("personality.") {
        if !sp.personality {
            return invalid(format!("'{field}': this list has no personality"));
        }
        return PERSONALITY
            .iter()
            .find(|p| **p == name)
            .map(|p| Target::Personality(p))
            .ok_or_else(|| StoreError::Invalid(format!("unknown personality '{name}'")));
    }
    if field == "added" {
        if sp.subject == Subject::Club {
            return invalid("clubs are not on shortlists");
        }
        return Ok(Target::Added(list));
    }
    // a nation's squads and staff (schema versions 12 and 13): internal fields, not in the field catalogue
    for (prefix, members) in [
        ("national.", "SELECT ns.person_uid FROM national_squad ns JOIN national_team nt USING (national_team_id) WHERE nt.nation_uid = "),
        ("national_staff.", "SELECT nst.person_uid FROM national_staff nst JOIN national_team nt USING (national_team_id) WHERE nt.nation_uid = "),
    ] {
        if let Some(id) = field.strip_prefix(prefix) {
            if sp.subject == Subject::Club {
                return invalid(format!("'{field}': clubs are not in national teams"));
            }
            return match id.parse::<u32>() {
                Ok(n) if id.bytes().all(|c| c.is_ascii_digit()) => Ok(Target::Members(format!("{members}{n}"))),
                _ => invalid(format!("'{field}': a nation is named by its number")),
            };
        }
    }
    // "trait.<key>": has the trait, yes or no (the column a picked trait adds). Keys are the layout's snake_case names,
    // so only those characters are let into the SQL; a well-formed key that nobody has simply matches nobody.
    if let Some(key) = field.strip_prefix("trait.") {
        if sp.subject != Subject::Player {
            return invalid(format!("'{field}': only players have traits"));
        }
        if key.is_empty() || !key.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_') {
            return invalid(format!("'{field}': a trait is named by its key, e.g. trait.cuts_inside_from_left_wing"));
        }
        return Ok(Target::Members(format!("SELECT pt.person_uid FROM player_trait pt WHERE pt.trait = '{key}'")));
    }
    if field == "traits" {
        return if sp.subject == Subject::Player { Ok(Target::Traits) } else { invalid(format!("'{field}': only players have traits")) };
    }
    if field == "shortlisted" || field.starts_with("list.") {
        if sp.subject == Subject::Club {
            return invalid(format!("'{field}': clubs are not on shortlists"));
        }
        return match field.strip_prefix("list.") {
            None => Ok(Target::List(None)),
            Some(id) => match id.parse::<i64>() {
                Ok(n) if n > 0 && id.bytes().all(|c| c.is_ascii_digit()) => Ok(Target::List(Some(n))),
                _ => invalid(format!("'{field}': a list is named by its number")),
            },
        };
    }
    if field == "value_max_or_null" {
        return if sp.subject == Subject::Player {
            Ok(Target::MaxOrNull("pl.value"))
        } else {
            invalid(format!("'{field}': only players have a value limit"))
        };
    }
    if field == "wage_max_or_null" {
        return if sp.subject == Subject::Player {
            Ok(Target::MaxOrNull("co.weekly_wage"))
        } else {
            invalid(format!("'{field}': only players have a wage limit"))
        };
    }
    if field == "realistic_for" {
        return if sp.subject == Subject::Player {
            Ok(Target::RealisticRep)
        } else {
            invalid(format!("'{field}': only players have realistic targets"))
        };
    }
    sp.cols
        .iter()
        .find(|c| c.key == field)
        .map(Target::Column)
        .ok_or_else(|| StoreError::Invalid(format!("unknown field '{field}'")))
}

/// Adds every filter of `q` to `b`.
fn apply_filters(conn: &Connection, sp: &Spec, today: &str, q: &Query, b: &mut Built) -> Result<()> {
    let list = list_context(&q.filters);
    let mut alias = 0;
    for f in &q.filters {
        match lookup(conn, sp, &f.field, list)? {
            Target::Column(c) if c.note_side => {
                // the same test on the note itself, inside "is among the people with such a note"
                let cond = condition(&f.field, "pn.note", c.kind, f, &mut b.where_params)?;
                b.wheres.push(format!(
                    concat!("{uid} IN (SELECT pn.person_uid FROM person_note pn WHERE pn.save_id = ", current_save!(), " AND {cond})"),
                    uid = sp.uid,
                    cond = cond
                ));
            }
            Target::Column(c) if c.key == "club_uid" && f.op == Op::Ne => {
                // Keep free agents (no contract row, or NULL club_uid) while excluding the named club.
                let mut tmp = Vec::new();
                let _ = condition(&f.field, "co.club_uid", c.kind, f, &mut tmp)?;
                b.where_params.extend(tmp);
                b.wheres.push(format!(
                    "NOT EXISTS (SELECT 1 FROM contract co WHERE co.person_uid = {uid} AND co.club_uid = ?)",
                    uid = sp.uid
                ));
            }
            Target::Column(c) => {
                let expr = expand(c.expr, today);
                let cond = condition(&f.field, &expr, c.kind, f, &mut b.where_params)?;
                if c.contract_side {
                    // "is in the set of contracts that match": the database starts from the club or
                    // division and finds the few people, instead of checking every player.
                    b.wheres.push(format!(
                        "{uid} IN (SELECT co.person_uid FROM contract co
                                   LEFT JOIN club cl ON cl.club_uid = co.club_uid
                                   LEFT JOIN team t ON t.team_id = co.team_id
                                   LEFT JOIN competition comp ON comp.competition_uid = t.competition_uid
                                   WHERE {cond})",
                        uid = sp.uid
                    ));
                } else {
                    b.exprs.push(expr);
                    b.wheres.push(cond);
                }
            }
            Target::Personality(p) => {
                let expr = format!("pe.{p}");
                let cond = condition(&f.field, &expr, Number, f, &mut b.where_params)?;
                b.exprs.push(expr);
                b.wheres.push(cond);
            }
            Target::Added(l) => {
                let expr = added_expr(sp, l);
                let cond = condition(&f.field, &expr, Date, f, &mut b.where_params)?;
                b.wheres.push(cond);
            }
            Target::List(list) => {
                // "is (not) in the list's members": the database starts from the few people on the list.
                let on = match (f.op, &f.value) {
                    (Op::Eq, Value::Bool(v)) => *v,
                    (Op::Ne, Value::Bool(v)) => !*v,
                    (Op::Eq | Op::Ne, _) => return invalid(format!("filter on '{}': needs true or false", f.field)),
                    (op, _) => return invalid(format!("filter on '{}': {op:?} is not supported for Bool fields", f.field)),
                };
                b.wheres.push(format!("{} {}IN ({})", sp.uid, if on { "" } else { "NOT " }, list_members(list)));
            }
            Target::Traits => {
                // wanted keys (any or all of them) and ruled-out ones ("!key": none of them); bound as parameters
                let all = match f.op {
                    Op::In => false,
                    Op::Contains => true,
                    op => return invalid(format!("filter on 'traits': {op:?} is not supported (in: any, contains: all)")),
                };
                let words: Vec<&str> = match &f.value {
                    Value::Text(t) => vec![t.as_str()],
                    Value::List(l) => l
                        .iter()
                        .map(|v| match v {
                            Value::Text(t) => Ok(t.as_str()),
                            _ => invalid("filter on 'traits': needs trait keys".to_string()),
                        })
                        .collect::<Result<_>>()?,
                    _ => return invalid("filter on 'traits': needs trait keys".to_string()),
                };
                let (mut wanted, mut ruled_out) = (Vec::new(), Vec::new());
                for w in words {
                    let (key, out) = match w.strip_prefix('!') {
                        Some(k) => (k, true),
                        None => (w, false),
                    };
                    if key.is_empty() || !key.bytes().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_') {
                        return invalid(format!("filter on 'traits': '{w}' is not a trait key, e.g. cuts_inside_from_left_wing"));
                    }
                    let list = if out { &mut ruled_out } else { &mut wanted };
                    if !list.contains(&key) {
                        list.push(key);
                    }
                }
                if wanted.is_empty() && ruled_out.is_empty() {
                    return invalid("filter on 'traits': name at least one trait".to_string());
                }
                let marks = |n: usize| vec!["?"; n].join(", ");
                if !wanted.is_empty() {
                    let having = if all && wanted.len() > 1 { format!(" GROUP BY person_uid HAVING COUNT(*) = {}", wanted.len()) } else { String::new() };
                    b.wheres.push(format!(
                        "{} IN (SELECT person_uid FROM player_trait WHERE trait IN ({}){having})",
                        sp.uid,
                        marks(wanted.len())
                    ));
                    b.where_params.extend(wanted.iter().map(|k| Sql::Text((*k).to_string())));
                }
                if !ruled_out.is_empty() {
                    b.wheres.push(format!("{} NOT IN (SELECT person_uid FROM player_trait WHERE trait IN ({}))", sp.uid, marks(ruled_out.len())));
                    b.where_params.extend(ruled_out.iter().map(|k| Sql::Text((*k).to_string())));
                }
            }
            Target::Members(sql) => {
                let on = match (f.op, &f.value) {
                    (Op::Eq, Value::Bool(v)) => *v,
                    (Op::Ne, Value::Bool(v)) => !*v,
                    (Op::Eq | Op::Ne, _) => return invalid(format!("filter on '{}': needs true or false", f.field)),
                    (op, _) => return invalid(format!("filter on '{}': {op:?} is not supported for Bool fields", f.field)),
                };
                b.wheres.push(format!("{} {}IN ({sql})", sp.uid, if on { "" } else { "NOT " }));
            }
            Target::Joined { table, key_column, key, value_column } => {
                alias += 1;
                let a = format!("j{alias}");
                b.joins.push(format!(
                    "JOIN {table} {a} ON {a}.person_uid = {uid} AND {a}.{key_column} = ?",
                    uid = sp.uid
                ));
                b.join_params.push(key);
                let cond = condition(&f.field, &format!("{a}.{value_column}"), Number, f, &mut b.where_params)?;
                b.wheres.push(cond);
            }
            Target::Role { role, position, mode } => {
                alias += 1;
                let a = format!("j{alias}");
                let val_expr = mode.sql_expr();
                let col_expr = match position {
                    Some(pos) => {
                        b.joins.push(format!(
                            "JOIN player_role {a} ON {a}.person_uid = {uid} AND {a}.role = ? AND {a}.position = ?",
                            uid = sp.uid
                        ));
                        b.join_params.push(Sql::Text(role));
                        b.join_params.push(Sql::Text(pos));
                        mode.aliased_expr(&a)
                    }
                    None => {
                        b.joins.push(format!(
                            "JOIN (SELECT person_uid, MAX({val_expr}) AS role_val FROM player_role WHERE role = ? GROUP BY person_uid) {a} ON {a}.person_uid = {uid}",
                            uid = sp.uid
                        ));
                        b.join_params.push(Sql::Text(role));
                        format!("{a}.role_val")
                    }
                };
                let cond = condition(&f.field, &col_expr, Number, f, &mut b.where_params)?;
                b.wheres.push(cond);
            }
            Target::StaffJob { job_id, at_pa } => {
                alias += 1;
                let a = format!("j{alias}");
                b.joins.push(format!(
                    "JOIN staff_job_score {a} ON {a}.person_uid = {uid} AND {a}.job_id = ?",
                    uid = sp.uid
                ));
                b.join_params.push(Sql::Text(job_id));
                let col_expr = if at_pa {
                    format!("COALESCE({a}.score_at_pa, {a}.score)")
                } else {
                    format!("{a}.score")
                };
                let cond = condition(&f.field, &col_expr, Number, f, &mut b.where_params)?;
                b.wheres.push(cond);
            }
            Target::StaffWill { job_index } => {
                alias += 1;
                let a = format!("j{alias}");
                b.joins.push(format!(
                    "JOIN staff_job_preference {a} ON {a}.person_uid = {uid} AND {a}.job_index = ?",
                    uid = sp.uid
                ));
                b.join_params.push(Sql::Integer(job_index));
                let cond = condition(&f.field, &format!("{a}.rating"), Number, f, &mut b.where_params)?;
                b.wheres.push(cond);
            }
            Target::MaxOrNull(col) => {
                if f.op != Op::Lte {
                    return invalid(format!("'{}' only supports '<='", f.field));
                }
                let cond = condition(&f.field, col, Number, f, &mut b.where_params)?;
                b.exprs.push(col.to_string());
                b.wheres.push(format!("({col} IS NULL OR {cond})"));
            }
            Target::RealisticRep => {
                if f.op != Op::Eq {
                    return invalid("'realistic_for' only supports '='");
                }
                let club_uid = match &f.value {
                    Value::Num(n) if n.is_finite() && *n >= 0.0 && n.fract() == 0.0 => *n as i64,
                    _ => return invalid("'realistic_for' needs a club id"),
                };
                let age = age_expr(today);
                let pred = format!(
                    "((SELECT NULLIF(MAX(t.reputation), 0) FROM team t WHERE t.club_uid = ? AND t.team_type = 0) IS NULL
                      OR pl.current_reputation IS NULL
                      OR pl.current_reputation <= (SELECT MAX(t.reputation) FROM team t WHERE t.club_uid = ? AND t.team_type = 0) + CASE
                          WHEN co.club_uid IS NULL THEN 1200
                          WHEN IFNULL(co.transfer_listed, 0) = 1 OR IFNULL(co.listed_for_loan, 0) = 1 THEN 750
                          WHEN co.expires_on IS NOT NULL AND co.expires_on <= date(?, '+1 year') THEN 650
                          WHEN ({age}) <= 21 THEN 0
                          ELSE 450
                      END)"
                );
                b.exprs.push(pred.clone());
                b.wheres.push(pred);
                b.where_params.push(Sql::Integer(club_uid));
                b.where_params.push(Sql::Integer(club_uid));
                b.where_params.push(Sql::Text(today.to_string()));
            }
            Target::RoleAny { position, roles, mode } => {
                let score_expr = mode.aliased_expr("ra");
                let mut sub_params: Vec<Sql> = Vec::new();
                let pos_clause = if let Some(pos) = position {
                    sub_params.push(Sql::Text(pos));
                    " AND ra.position = ?"
                } else {
                    ""
                };
                let role_in = if roles.is_empty() {
                    String::new()
                } else {
                    let ph = vec!["?"; roles.len()].join(", ");
                    for r in roles {
                        sub_params.push(Sql::Text(r));
                    }
                    format!(" AND ra.role IN ({ph})")
                };
                let cond = condition(&f.field, &score_expr, Number, f, &mut sub_params)?;
                let pred = format!(
                    "EXISTS (SELECT 1 FROM player_role ra WHERE ra.person_uid = {uid}{pos_clause}{role_in} AND {cond})",
                    uid = sp.uid,
                );
                b.exprs.push(pred.clone());
                b.wheres.push(pred);
                b.where_params.extend(sub_params);
            }
        }
    }
    Ok(())
}

/// Columns of the list's own table that have an index (see `db/schema.sql`): a sort by one is answered from the
/// index, without sorting every row.
fn is_indexed_column(subject: Subject, key: &str) -> bool {
    matches!((subject, key), (Subject::Player, "ca" | "pa" | "value") | (Subject::Staff, "ca"))
}

/// The `ORDER BY` of a list, and (for a sort by several columns) what its first sort orders by.
struct Ordering {
    sql: String,
    /// Only when there is more than one sort and the first is answered from an index: its expression and
    /// whether it is descending. Used to cut the rows to sort down first (see `page`).
    first: Option<(String, bool)>,
}

/// The `ORDER BY` for a list. NULLs always sort last. Several sorts (`sort` then each of `then_by`) apply in
/// order. Ties are broken by id in the direction of the first sort, so a sort on an indexed column can be
/// answered from the index without sorting every row.
///
/// Sorting by an attribute or position joins that table (inner), so a person who has no such row
/// is not listed; the game gives every player every attribute and position.
fn order_by(
    conn: &Connection,
    sp: &Spec,
    today: &str,
    sort: Option<&Sort>,
    then_by: &[Sort],
    list: Option<i64>,
    b: &mut Built,
) -> Result<Ordering> {
    if sort.is_none() && !then_by.is_empty() {
        return invalid("then_by needs a sort to follow");
    }
    let levels: Vec<&Sort> = sort.into_iter().chain(then_by).collect();
    if levels.len() > MAX_SORTS {
        return invalid(format!("at most {MAX_SORTS} sorts"));
    }
    // One term: NULL is the smallest value in SQLite, so descending already puts NULLs last; ascending
    // needs them moved to the end when the expression can be NULL.
    let term = |expr: &str, nullable: bool, desc: bool| {
        if desc {
            format!("{expr} DESC")
        } else if nullable {
            format!("({expr}) IS NULL, ({expr}) ASC")
        } else {
            format!("{expr} ASC")
        }
    };

    let mut terms: Vec<String> = Vec::new();
    let mut first = None;
    // no sort: the list's own default (best first; clubs by name)
    let mut tie_desc = sp.subject != Subject::Club;
    if levels.is_empty() {
        terms.push(term(sp.default_sort, false, tie_desc));
    }
    for (i, s) in levels.iter().enumerate() {
        if levels[..i].iter().any(|earlier| earlier.field == s.field) {
            return invalid(format!("sort field '{}' is used twice", s.field));
        }
        let (expr, nullable, indexed) = match lookup(conn, sp, &s.field, list)? {
            Target::Column(c) => (expand(c.expr, today), !c.not_null, is_indexed_column(sp.subject, c.key)),
            Target::Personality(p) => (format!("pe.{p}"), true, false),
            Target::List(list) => (Target::list_expr(sp, list), false, false),
            Target::Members(sql) => (format!("({} IN ({sql}))", sp.uid), false, false),
            Target::Traits => (format!("(SELECT COUNT(*) FROM player_trait WHERE person_uid = {})", sp.uid), false, false),
            Target::Added(l) => (added_expr(sp, l), true, false),
            Target::Joined { table, key_column, key, value_column } => {
                let alias = format!("jsort{i}");
                b.joins.push(format!(
                    "JOIN {table} {alias} ON {alias}.person_uid = {uid} AND {alias}.{key_column} = ?",
                    uid = sp.uid
                ));
                b.join_params.push(key);
                (format!("{alias}.{value_column}"), false, true)
            }
            Target::Role { role, position, mode } => {
                let alias = format!("jsort{i}");
                let val_expr = mode.sql_expr();
                match position {
                    Some(pos) => {
                        b.joins.push(format!(
                            "LEFT JOIN player_role {alias} ON {alias}.person_uid = {uid} AND {alias}.role = ? AND {alias}.position = ?",
                            uid = sp.uid
                        ));
                        b.join_params.push(Sql::Text(role));
                        b.join_params.push(Sql::Text(pos));
                        (mode.aliased_expr(&alias), true, false)
                    }
                    None => {
                        b.joins.push(format!(
                            "LEFT JOIN (SELECT person_uid, MAX({val_expr}) AS role_val FROM player_role WHERE role = ? GROUP BY person_uid) {alias} ON {alias}.person_uid = {uid}",
                            uid = sp.uid
                        ));
                        b.join_params.push(Sql::Text(role));
                        (format!("{alias}.role_val"), true, false)
                    }
                }
            }
            Target::StaffJob { job_id, at_pa } => {
                let alias = format!("jsort{i}");
                b.joins.push(format!(
                    "JOIN staff_job_score {alias} ON {alias}.person_uid = {uid} AND {alias}.job_id = ?",
                    uid = sp.uid
                ));
                b.join_params.push(Sql::Text(job_id));
                if at_pa {
                    (format!("COALESCE({alias}.score_at_pa, {alias}.score)"), true, false)
                } else {
                    (format!("{alias}.score"), false, true)
                }
            }
            Target::StaffWill { job_index } => {
                let alias = format!("jsort{i}");
                b.joins.push(format!(
                    "LEFT JOIN staff_job_preference {alias} ON {alias}.person_uid = {uid} AND {alias}.job_index = ?",
                    uid = sp.uid
                ));
                b.join_params.push(Sql::Integer(job_index));
                (format!("{alias}.rating"), true, false)
            }
            Target::MaxOrNull(_) | Target::RealisticRep | Target::RoleAny { .. } => {
                return invalid(format!("'{}' cannot be used for sorting", s.field));
            }
        };
        terms.push(term(&expr, nullable, s.desc));
        if i == 0 {
            tie_desc = s.desc;
            if indexed && levels.len() > 1 {
                first = Some((expr, s.desc));
            }
        }
    }
    terms.push(format!("{} {}", sp.uid, if tie_desc { "DESC" } else { "ASC" }));
    Ok(Ordering { sql: format!("ORDER BY {}", terms.join(", ")), first })
}

// ---------------------------------------------------------------------------------------------
// Extra columns

/// A list row that can carry extra column values.
trait Extras {
    fn uid(&self) -> u32;
    fn extra_mut(&mut self) -> &mut BTreeMap<String, Value>;
}

macro_rules! extras {
    ($($t:ty),*) => {$(
        impl Extras for $t {
            fn uid(&self) -> u32 {
                self.uid
            }
            fn extra_mut(&mut self) -> &mut BTreeMap<String, Value> {
                &mut self.extra
            }
        }
    )*};
}
extras!(PlayerRow, StaffRow, ClubRow);

/// The asked-for columns, checked and looked up (repeats dropped), before any SQL runs.
fn resolve_columns(conn: &Connection, sp: &Spec, keys: &[String], list: Option<i64>) -> Result<Vec<(String, Target)>> {
    if keys.len() > MAX_COLUMNS {
        return invalid(format!("at most {MAX_COLUMNS} columns"));
    }
    let mut out: Vec<(String, Target)> = Vec::new();
    for k in keys {
        if !out.iter().any(|(seen, _)| seen == k) {
            out.push((k.clone(), lookup(conn, sp, k, list)?));
        }
    }
    Ok(out)
}

/// A value read from the database as the UI gets it; `None` for NULL.
fn cell(v: Sql, kind: FieldKind) -> Option<Value> {
    match (v, kind) {
        (Sql::Null | Sql::Blob(_), _) => None,
        (Sql::Integer(i), Bool) => Some(Value::Bool(i != 0)),
        (Sql::Integer(i), Text | Date) => Some(Value::Text(i.to_string())),
        (Sql::Integer(i), Number) => Some(Value::Num(i as f64)),
        (Sql::Real(f), _) => Some(Value::Num(f)),
        (Sql::Text(s), _) => Some(Value::Text(s)),
    }
}

/// An attribute or position table to read extra columns from: the key column, the value column,
/// and the wanted keys with the field each one fills.
struct Tall {
    table: &'static str,
    key_column: &'static str,
    value_column: &'static str,
    keys: Vec<(Sql, String)>,
}

/// Fills each row's `extra` with the `wanted` columns. Only the rows' ids are read, so this costs the
/// same whatever the filters were: one query for the list's own columns and personality, and one per
/// attribute or position table (read tall and pivoted here; a join per column would hit SQLite's
/// 64-table join limit).
fn fill_extras<T: Extras>(conn: &Connection, sp: &Spec, today: &str, wanted: Vec<(String, Target)>, rows: &mut [T]) -> Result<()> {
    if wanted.is_empty() || rows.is_empty() {
        return Ok(());
    }
    let at: HashMap<u32, usize> = rows.iter().enumerate().map(|(i, r)| (r.uid(), i)).collect();
    let ids: Vec<Sql> = rows.iter().map(|r| Sql::Integer(i64::from(r.uid()))).collect();
    let marks = vec!["?"; ids.len()].join(", ");

    // (field key, expression, kind)
    let mut plain: Vec<(String, String, FieldKind)> = Vec::new();
    let mut tall: Vec<Tall> = Vec::new();
    // (field key, role name, optional position, mode)
    let mut role_cols: Vec<(String, String, Option<String>, RoleMode)> = Vec::new();
    // (field key, job_id, at_pa)
    let mut staff_job_cols: Vec<(String, String, bool)> = Vec::new();
    for (field, target) in wanted {
        match target {
            Target::Column(c) => plain.push((field, expand(c.expr, today), c.kind)),
            Target::Personality(p) => plain.push((field, format!("pe.{p}"), Number)),
            Target::List(list) => plain.push((field, Target::list_expr(sp, list), Bool)),
            Target::Members(sql) => plain.push((field, format!("({} IN ({sql}))", sp.uid), Bool)),
            Target::Traits => plain.push((field, format!("(SELECT group_concat(trait, ',') FROM player_trait WHERE person_uid = {})", sp.uid), Text)),
            Target::Added(l) => plain.push((field, added_expr(sp, l), Date)),
            Target::Joined { table, key_column, key, value_column } => match tall.iter_mut().find(|t| t.table == table) {
                Some(t) => t.keys.push((key, field)),
                None => tall.push(Tall { table, key_column, value_column, keys: vec![(key, field)] }),
            },
            Target::Role { role, position, mode } => role_cols.push((field, role, position, mode)),
            Target::StaffJob { job_id, at_pa } => staff_job_cols.push((field, job_id, at_pa)),
            Target::StaffWill { job_index } => {
                let key = Sql::Integer(job_index);
                match tall.iter_mut().find(|t| t.table == "staff_job_preference") {
                    Some(t) => t.keys.push((key, field)),
                    None => tall.push(Tall {
                        table: "staff_job_preference",
                        key_column: "job_index",
                        value_column: "rating",
                        keys: vec![(key, field)],
                    }),
                }
            }
            Target::MaxOrNull(_) | Target::RealisticRep | Target::RoleAny { .. } => {
                return invalid(format!("'{field}' cannot be shown as a column"));
            }
        }
    }

    if !plain.is_empty() {
        let exprs: Vec<String> = plain.iter().map(|(_, e, _)| e.clone()).collect();
        let sql = format!(
            "SELECT {uid}, {cols} {from} WHERE {uid} IN ({marks})",
            uid = sp.uid,
            cols = exprs.join(", "),
            from = from_clause(sp, Some(&exprs)),
        );
        let mut st = conn.prepare(&sql)?;
        let mut q = st.query(params_from_iter(ids.iter()))?;
        while let Some(r) = q.next()? {
            let Some(&i) = at.get(&r.get::<_, u32>(0)?) else { continue };
            for (n, (field, _, kind)) in plain.iter().enumerate() {
                if let Some(v) = cell(r.get(n + 1)?, *kind) {
                    rows[i].extra_mut().insert(field.clone(), v);
                }
            }
        }
    }

    for t in tall {
        let key_marks = vec!["?"; t.keys.len()].join(", ");
        let sql = format!(
            "SELECT person_uid, {k}, {v} FROM {table} WHERE person_uid IN ({marks}) AND {k} IN ({key_marks})",
            k = t.key_column,
            v = t.value_column,
            table = t.table,
        );
        let params: Vec<Sql> = ids.iter().cloned().chain(t.keys.iter().map(|(k, _)| k.clone())).collect();
        let mut st = conn.prepare(&sql)?;
        let mut q = st.query(params_from_iter(params))?;
        while let Some(r) = q.next()? {
            let Some(&i) = at.get(&r.get::<_, u32>(0)?) else { continue };
            let key: Sql = r.get(1)?;
            let Some((_, field)) = t.keys.iter().find(|(want, _)| *want == key) else { continue };
            if let Some(v) = cell(r.get(2)?, Number) {
                rows[i].extra_mut().insert(field.clone(), v);
            }
        }
    }

    if !role_cols.is_empty() {
        let mut distinct_roles: Vec<String> = Vec::new();
        for (_, r, _, _) in &role_cols {
            if !distinct_roles.contains(r) {
                distinct_roles.push(r.clone());
            }
        }
        let role_marks = vec!["?"; distinct_roles.len()].join(", ");
        let sql = format!(
            "SELECT person_uid, position, role, score, COALESCE(score_at_pa, score), COALESCE(score_forecast, score)
             FROM player_role WHERE person_uid IN ({marks}) AND role IN ({role_marks})"
        );
        let params: Vec<Sql> = ids.iter().cloned().chain(distinct_roles.into_iter().map(Sql::Text)).collect();
        let mut st = conn.prepare(&sql)?;
        let mut q = st.query(params_from_iter(params))?;
        while let Some(r) = q.next()? {
            let Some(&i) = at.get(&r.get::<_, u32>(0)?) else { continue };
            let pos: String = r.get(1)?;
            let role: String = r.get(2)?;
            let score: f64 = r.get(3)?;
            let score_pa: f64 = r.get(4)?;
            let score_forecast: f64 = r.get(5)?;
            for (field, want_role, want_pos, mode) in &role_cols {
                if want_role == &role && want_pos.as_deref().map_or(true, |p| p == pos) {
                    let val = match mode {
                        RoleMode::Now => score,
                        RoleMode::AtPa => score_pa,
                        RoleMode::Forecast => score_forecast,
                    };
                    let extra = rows[i].extra_mut();
                    let keep = match extra.get(field) {
                        Some(Value::Num(prev)) => val > *prev,
                        _ => true,
                    };
                    if keep {
                        extra.insert(field.clone(), Value::Num(val));
                    }
                }
            }
        }
    }

    if !staff_job_cols.is_empty() {
        let mut distinct_jobs: Vec<String> = Vec::new();
        for (_, jid, _) in &staff_job_cols {
            if !distinct_jobs.contains(jid) {
                distinct_jobs.push(jid.clone());
            }
        }
        let job_marks = vec!["?"; distinct_jobs.len()].join(", ");
        let sql = format!(
            "SELECT person_uid, job_id, score, COALESCE(score_at_pa, score)
             FROM staff_job_score WHERE person_uid IN ({marks}) AND job_id IN ({job_marks})"
        );
        let params: Vec<Sql> = ids.iter().cloned().chain(distinct_jobs.into_iter().map(Sql::Text)).collect();
        let mut st = conn.prepare(&sql)?;
        let mut q = st.query(params_from_iter(params))?;
        while let Some(r) = q.next()? {
            let Some(&i) = at.get(&r.get::<_, u32>(0)?) else { continue };
            let job_id: String = r.get(1)?;
            let score: f64 = r.get(2)?;
            let score_pa: f64 = r.get(3)?;
            for (field, want_id, at_pa) in &staff_job_cols {
                if want_id == &job_id {
                    rows[i]
                        .extra_mut()
                        .insert(field.clone(), Value::Num(if *at_pa { score_pa } else { score }));
                }
            }
        }
    }
    Ok(())
}

impl Store {
    /// The date ages are computed at: the latest scan's valid in-game date (`>= 1990-01-01`,
    /// ignoring FM's uninitialized `1900-01-01` sentinel), else the real date of the latest scan
    /// (then `approximate` is true), else today's.
    pub fn reference_date(&self) -> Result<(String, bool)> {
        let row: Option<(Option<String>, Option<String>)> = self
            .conn
            .query_row("SELECT game_date, date(scanned_at) FROM scan ORDER BY scan_id DESC LIMIT 1", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .ok();
        let valid_iso = |s: &Option<String>| s.as_deref().filter(|d| is_iso_date(d)).map(String::from);
        let valid_game = |s: &Option<String>| s.as_deref().filter(|d| is_iso_date(d) && *d >= "1990-01-01").map(String::from);
        match row {
            Some((game, _)) if valid_game(&game).is_some() => Ok((valid_game(&game).unwrap(), false)),
            Some((_, real)) if valid_iso(&real).is_some() => Ok((valid_iso(&real).unwrap(), true)),
            _ => Ok((self.conn.query_row("SELECT date('now')", [], |r| r.get(0))?, true)),
        }
    }

    fn page<T: Extras>(&self, subject: Subject, q: &Query, map: impl Fn(&Row) -> rusqlite::Result<T>) -> Result<Page<T>> {
        if q.limit == 0 || q.limit > MAX_LIMIT {
            return invalid(format!("limit must be 1 to {MAX_LIMIT}"));
        }
        let sp = spec(subject);
        let (today, _) = self.reference_date()?;
        let list = list_context(&q.filters);
        let wanted = resolve_columns(&self.conn, sp, &q.columns, list)?;

        let mut b = Built::new();
        apply_filters(&self.conn, sp, &today, q, &mut b)?;

        // The game keeps a record for the platform profile (an Xbox profile name, say) as a person born on the
        // placeholder date: it is not a player or a member of staff, so no list shows it. When `person pe` is
        // already joined, filter `pe.birth_date` directly to avoid a second lookup per row.
        let placeholder_cond = |pe_joined: bool| -> Option<String> {
            if sp.subject == Subject::Club {
                None
            } else if pe_joined {
                Some(format!("(pe.birth_date IS NULL OR pe.birth_date <> '{PLACEHOLDER_BIRTH_DATE}')"))
            } else {
                Some(format!(
                    "NOT EXISTS (SELECT 1 FROM person np WHERE np.person_uid = {} AND np.birth_date = '{PLACEHOLDER_BIRTH_DATE}')",
                    sp.uid
                ))
            }
        };

        // The count needs only the joins the filters use.
        let mut count_from = from_clause(sp, Some(&b.exprs));
        let count_has_pe = count_from.contains("JOIN person pe ");
        // When counting staff with only `person` filters (e.g. the default Male filter), SQLite otherwise walks
        // `staff_ca` (ordered by CA) and does 117k random PK lookups into `person` (~380 ms). Scanning `person`
        // sequentially and probing `staff` by PK takes ~70 ms.
        if sp.subject == Subject::Staff
            && count_from == "FROM staff st JOIN person pe ON pe.person_uid = st.person_uid"
            && b.joins.is_empty()
            && b.wheres.iter().all(|w| !w.contains("st."))
        {
            count_from = "FROM person pe CROSS JOIN staff st ON st.person_uid = pe.person_uid".into();
        }
        let mut count_wheres = b.wheres.clone();
        if let Some(cond) = placeholder_cond(count_has_pe) {
            count_wheres.push(cond);
        }
        let count_where_sql = if count_wheres.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", count_wheres.join(" AND "))
        };
        let count_sql = format!(
            "SELECT COUNT(*) {count_from} {} {count_where_sql}",
            b.joins.join(" "),
        );
        let count_params: Vec<Sql> = b.join_params.iter().chain(&b.where_params).cloned().collect();
        let total: i64 = self.conn.query_row(&count_sql, params_from_iter(count_params), |r| r.get(0))?;

        // All subsequent queries join `person pe` (for non-club subjects), so filter `pe.birth_date` directly.
        if let Some(cond) = placeholder_cond(true) {
            b.exprs.push("pe.birth_date".into());
            b.wheres.push(cond);
        }

        let filtered = b.clone();
        let ordering = order_by(&self.conn, sp, &today, q.sort.as_ref(), &q.then_by, list, &mut b)?;
        let order = ordering.sql;
        // A sort by several columns on an indexed first column would otherwise sort every row that matches (the
        // database cannot use the index for the later columns). So first ask, with the first sort alone (fast),
        // for the first column's value at the last row of this page; every row of the page is at least that good
        // on it, and the rows that are not are left out of the multi-column sort.
        if let Some((expr, desc)) = &ordering.first {
            let mut cut = filtered;
            let one = order_by(&self.conn, sp, &today, q.sort.as_ref(), &[], list, &mut cut)?;
            let mut exprs = cut.exprs.clone();
            exprs.push(expr.clone());
            let cut_sql = format!(
                "SELECT {expr} {} {} {} {} LIMIT 1 OFFSET {}",
                from_clause(sp, Some(&exprs)),
                cut.joins.join(" "),
                cut.where_sql(),
                one.sql,
                u64::from(q.offset) + u64::from(q.limit) - 1
            );
            let cut_params: Vec<Sql> = cut.join_params.iter().chain(&cut.where_params).cloned().collect();
            let last: Option<Sql> = self.conn.query_row(&cut_sql, params_from_iter(cut_params), |r| r.get(0)).optional()?;
            // (no such row, or its value is NULL: nothing to cut at)
            if let Some(value) = last.filter(|v| !matches!(v, Sql::Null)) {
                b.wheres.push(format!("{expr} {} ?", if *desc { ">=" } else { "<=" }));
                b.where_params.push(value);
            }
        }
        let sql = format!(
            "SELECT {} {} {} {} {order} LIMIT {} OFFSET {}",
            expand(sp.select, &today),
            from_clause(sp, None),
            b.joins.join(" "),
            b.where_sql(),
            q.limit,
            q.offset
        );
        let params: Vec<Sql> = b.join_params.iter().chain(&b.where_params).cloned().collect();
        let mut st = self.conn.prepare(&sql)?;
        let mut rows = st.query_map(params_from_iter(params), map)?.collect::<rusqlite::Result<Vec<T>>>()?;
        fill_extras(&self.conn, sp, &today, wanted, &mut rows)?;
        Ok(Page { rows, total })
    }

    pub fn list_players(&self, q: &Query) -> Result<Page<PlayerRow>> {
        self.page(Subject::Player, q, |r| {
            Ok(PlayerRow {
                uid: r.get(0)?,
                name: r.get(1)?,
                kind: r.get(2)?,
                age: r.get(3)?,
                is_female: r.get(4)?,
                nation: r.get(5)?,
                nation_code: r.get(6)?,
                club: r.get(7)?,
                club_uid: r.get(8)?,
                division: r.get(9)?,
                team_type: r.get(10)?,
                best_position: r.get(11)?,
                ca: r.get(12)?,
                pa: r.get(13)?,
                value: r.get(14)?,
                not_for_sale: r.get(15)?,
                wage: r.get(16)?,
                expires: r.get(17)?,
                nation_uid: r.get(18)?,
                competition_uid: r.get(19)?,
                injury: r.get(20)?,
                injury_name: r.get(21)?,
                injury_return: r.get(22)?,
                injury_fit: r.get(23)?,
                injury_days: r.get(24)?,
                value_estimate: r.get::<_, Option<bool>>(25)?.unwrap_or(false),
                value_as_of: r.get(26)?,
                extra: BTreeMap::new(),
            })
        })
    }

    pub fn list_staff(&self, q: &Query) -> Result<Page<StaffRow>> {
        self.page(Subject::Staff, q, |r| {
            Ok(StaffRow {
                uid: r.get(0)?,
                name: r.get(1)?,
                age: r.get(2)?,
                is_female: r.get(3)?,
                nation: r.get(4)?,
                nation_code: r.get(5)?,
                club: r.get(6)?,
                club_uid: r.get(7)?,
                division: r.get(8)?,
                ca: r.get(9)?,
                pa: r.get(10)?,
                preferred_job: r.get(11)?,
                job_type: r.get(12)?,
                wage: r.get(13)?,
                expires: r.get(14)?,
                nation_uid: r.get(15)?,
                competition_uid: r.get(16)?,
                extra: BTreeMap::new(),
            })
        })
    }

    pub fn list_clubs(&self, q: &Query) -> Result<Page<ClubRow>> {
        self.page(Subject::Club, q, |r| {
            Ok(ClubRow {
                uid: r.get(0)?,
                name: r.get(1)?,
                short_name: r.get(2)?,
                division: r.get(3)?,
                reputation: r.get(4)?,
                first_team_players: r.get(5)?,
                first_team_avg_ca: r.get(6)?,
                first_team_avg_pa: r.get(7)?,
                first_team_avg_age: r.get(8)?,
                head_coach_uid: r.get(9)?,
                head_coach: r.get(10)?,
                nation: r.get(11)?,
                nation_code: r.get(12)?,
                professional_status: r.get(13)?,
                training_facilities: r.get(14)?,
                youth_facilities: r.get(15)?,
                academy_coaching: r.get(16)?,
                youth_recruitment: r.get(17)?,
                balance: r.get(18)?,
                captain_uid: r.get(19)?,
                captain: r.get(20)?,
                vice_captain_uid: r.get(21)?,
                vice_captain: r.get(22)?,
                reputation_level: r.get(23)?,
                nation_uid: r.get(24)?,
                competition_uid: r.get(25)?,
                transfer_budget: r.get(26)?,
                transfer_available: r.get(27)?,
                wage_budget: r.get(28)?,
                extra: BTreeMap::new(),
            })
        })
    }

    /// Every field a filter or sort can use for `subject`: the fixed columns, then the attributes,
    /// positions and personality values the database knows.
    pub fn field_catalogue(&self, subject: Subject) -> Result<Vec<FieldDef>> {
        let sp = spec(subject);
        let mut out: Vec<FieldDef> = sp
            .cols
            .iter()
            .map(|c| FieldDef { key: c.key.into(), label: c.label.into(), group: c.group.into(), kind: c.kind })
            .collect();
        if let Some((_, applies_to)) = sp.attributes {
            let mut st = self
                .conn
                .prepare("SELECT name FROM attribute WHERE applies_to = ?1 ORDER BY attribute_id")?;
            for name in st.query_map([applies_to], |r| r.get::<_, String>(0))? {
                let name = name?;
                out.push(FieldDef {
                    key: format!("attr.{name}"),
                    label: name.replace('_', " "),
                    group: "Attributes".into(),
                    kind: Number,
                });
            }
        }
        if sp.positions {
            // Every player has the same positions, so one player's list is the list (reading the
            // distinct values of the whole table would scan millions of rows).
            let mut st = self.conn.prepare(
                "SELECT position FROM player_position
                 WHERE person_uid = (SELECT MIN(person_uid) FROM player) ORDER BY position",
            )?;
            for pos in st.query_map([], |r| r.get::<_, String>(0))? {
                let pos = pos?;
                out.push(FieldDef { key: format!("pos.{pos}"), label: pos, group: "Positions".into(), kind: Number });
            }
            for (name, positions) in crate::roles::all_roles() {
                out.push(FieldDef {
                    key: format!("role.{name}"),
                    label: name.clone(),
                    group: "Roles".into(),
                    kind: Number,
                });
                out.push(FieldDef {
                    key: format!("role_pa.{name}"),
                    label: format!("{name} (PA)"),
                    group: "Roles (PA)".into(),
                    kind: Number,
                });
                out.push(FieldDef {
                    key: format!("role_forecast.{name}"),
                    label: format!("{name} (3Y)"),
                    group: "Roles (3Y)".into(),
                    kind: Number,
                });
                for pos in positions {
                    out.push(FieldDef {
                        key: format!("role.{pos}.{name}"),
                        label: format!("{name} ({pos})"),
                        group: "Condition".into(),
                        kind: Number,
                    });
                    out.push(FieldDef {
                        key: format!("role_pa.{pos}.{name}"),
                        label: format!("{name} ({pos}, PA)"),
                        group: "Condition".into(),
                        kind: Number,
                    });
                    out.push(FieldDef {
                        key: format!("role_forecast.{pos}.{name}"),
                        label: format!("{name} ({pos}, 3Y)"),
                        group: "Condition".into(),
                        kind: Number,
                    });
                }
            }
        }
        if subject == Subject::Staff {
            for (id, name, _) in crate::staff_jobs::all_jobs() {
                out.push(FieldDef {
                    key: format!("job.{id}"),
                    label: name.into(),
                    group: "Job Ratings".into(),
                    kind: Number,
                });
                out.push(FieldDef {
                    key: format!("job_pa.{id}"),
                    label: format!("{name} (PA)"),
                    group: "Job Ratings (PA)".into(),
                    kind: Number,
                });
                out.push(FieldDef {
                    key: format!("will.{id}"),
                    label: format!("{name} Willing"),
                    group: "Job Willing".into(),
                    kind: Number,
                });
            }
        }
        if sp.personality {
            for p in PERSONALITY {
                out.push(FieldDef {
                    key: format!("personality.{p}"),
                    label: format!("{p} (hidden)"),
                    group: "Personality".into(),
                    kind: Number,
                });
            }
        }
        // one field for the traits (the window offers the game's traits by name and combines them)
        if subject == Subject::Player {
            out.push(FieldDef { key: "traits".into(), label: "Traits".into(), group: "Traits".into(), kind: Text });
        }
        if subject != Subject::Club {
            out.push(FieldDef { key: "shortlisted".into(), label: "On a shortlist".into(), group: "Shortlist".into(), kind: Bool });
            // (on the Shortlists screen it is the date on the list shown; elsewhere the first time on any list)
            out.push(FieldDef { key: "added".into(), label: "Added".into(), group: "Shortlist".into(), kind: Date });
            for l in self.shortlists()? {
                out.push(FieldDef { key: format!("list.{}", l.id), label: l.name, group: "Shortlists".into(), kind: Bool });
            }
        }
        Ok(out)
    }

    /// Distinct values of a text field in which every word of `prefix` starts a word, in any order
    /// (case-insensitive), for pickers. Best first: the whole value, then the better known (clubs by
    /// reputation, people by world reputation), then one that starts with the text, then A to Z. Read from the small table that holds the values (clubs, nations,
    /// competitions) rather than through the whole list query; only the fields below are allowed.
    pub fn suggest(&self, subject: Subject, field: &str, prefix: &str, limit: u32) -> Result<Vec<String>> {
        Ok(self.suggest_page(subject, field, prefix, limit)?.values)
    }

    /// [`Store::suggest`] with the number of values that matched in all, so a list that was cut short
    /// can say how many more there are.
    pub fn suggest_page(&self, subject: Subject, field: &str, prefix: &str, limit: u32) -> Result<Suggested> {
        // how well known a value is: trusted SQL expressions, 0 where nothing is stored
        const CLUB_FAME: &str = "COALESCE((SELECT MAX(reputation) FROM team WHERE team.club_uid = club.club_uid), 0)";
        const PERSON_FAME: &str = "COALESCE((SELECT world_reputation FROM player WHERE player.person_uid = person.person_uid),
                                            (SELECT world_reputation FROM staff WHERE staff.person_uid = person.person_uid), 0)";
        let (table, column, fame) = match (subject, field) {
            (Subject::Club, "name") | (_, "club") | (Subject::Player, "loan_from") => ("club", "name", CLUB_FAME),
            (Subject::Club, "short_name") => ("club", "short_name", CLUB_FAME),
            (_, "nation") => ("nation", "name", "0"),
            (_, "nation_code") => ("nation", "short_name", "0"),
            (_, "division") => ("competition", "name", "0"),
            (Subject::Player | Subject::Staff, "name") => ("person", "display_name", PERSON_FAME),
            (Subject::Player, "best_position") => ("player", "best_position", "0"),
            _ => return invalid(format!("'{field}' is not a text field with suggestions")),
        };
        // a name is suggested only if the person is in the list being filtered (a player is not offered in the Staff list)
        let scope = match (subject, field) {
            (Subject::Staff, "name") => " AND EXISTS (SELECT 1 FROM staff WHERE staff.person_uid = person.person_uid) AND COALESCE(person.birth_date, '') <> '1900-01-01'",
            (Subject::Player, "name") => " AND EXISTS (SELECT 1 FROM player WHERE player.person_uid = person.person_uid) AND COALESCE(person.birth_date, '') <> '1900-01-01'",
            _ => "",
        };
        // ?1 the whole text, ?2 the whole text as a start; then for each word typed, it as the start of the value
        // or of a later word
        let mut params = vec![Sql::Text(prefix.to_string()), Sql::Text(format!("{}%", escape_like(prefix.trim())))];
        let mut matches = Vec::new();
        for w in prefix.split_whitespace() {
            let w = escape_like(w);
            params.push(Sql::Text(format!("{w}%")));
            params.push(Sql::Text(format!("% {w}%")));
            let (a, b) = (params.len() - 1, params.len());
            matches.push(format!("({column} LIKE ?{a} ESCAPE '\\' OR {column} LIKE ?{b} ESCAPE '\\')"));
        }
        // SQLite numbers parameters up to the highest used, so the count below binds all of them, or none with no words
        let word_params = if matches.is_empty() { &params[..0] } else { &params[..] };
        let matches = if matches.is_empty() { "1".to_string() } else { matches.join(" AND ") };
        let sql = format!(
            "SELECT {column} AS v FROM {table}
             WHERE {matches}{scope}
             GROUP BY {column}
             ORDER BY (lower({column}) = lower(?1)) DESC, MAX({fame}) DESC, ({column} LIKE ?2 ESCAPE '\\') DESC,
                      {column} COLLATE NOCASE
             LIMIT {n}",
            n = limit.clamp(1, 100)
        );
        let mut st = self.conn.prepare(&sql)?;
        let values = st
            .query_map(rusqlite::params_from_iter(params.iter()), |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        // how many values match in all (a short list needs no second query)
        let total = if (values.len() as u32) < limit.clamp(1, 100) {
            values.len() as u32
        } else {
            let count = format!("SELECT COUNT(DISTINCT {column}) FROM {table} WHERE {matches}{scope}");
            self.conn.query_row(&count, rusqlite::params_from_iter(word_params.iter()), |r| r.get::<_, u32>(0))?
        };
        Ok(Suggested { values, total })
    }
}
