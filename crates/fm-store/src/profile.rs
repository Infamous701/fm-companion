//! Single-record reads: the database summary and profiles of a player, a member of staff or a club.

use std::collections::HashMap;

use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::query::{
    expand, ClubRow, Filter, Op, PlayerRow, Query, Sort, StaffRow, Value, PERSONALITY,
};
use crate::roles::{self, BestRole, PlayerRoles};
use crate::{Result, Store, SCHEMA_VERSION};

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScanInfo {
    pub scan_id: i64,
    pub save_id: i64,
    pub manager_name: String,
    /// The game's save name, which identifies the save. `None` for a save no scan has read it for.
    pub save_name: Option<String>,
    /// Whether the save is a Cloud save (`true`) or a Local one (`false`); `None` when no scan has read it.
    pub cloud: Option<bool>,
    pub game: String,
    pub game_version: String,
    pub layout_id: String,
    /// `false`: no layout matched the game version exactly.
    pub layout_verified: bool,
    /// The in-game date at the scan, if it was read.
    pub game_date: Option<String>,
    pub scanned_at: String,
    pub duration_ms: Option<i64>,
    pub my_club: Option<String>,
    /// The club the save’s manager works for, as found by the scan (for the "My team" filter).
    pub my_club_uid: Option<u32>,
    /// The league of that club's first team, e.g. "Premier League"; `None` without a club or a league.
    pub my_club_league: Option<String>,
    /// What the scan could not read, as plain sentences for the user; empty when it read everything.
    pub warnings: Vec<String>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DbSummary {
    pub schema_version: i64,
    pub latest_scan: Option<ScanInfo>,
    pub scans: i64,
    pub history_rows: i64,
    pub people: i64,
    pub players: i64,
    pub staff: i64,
    pub clubs: i64,
    pub teams: i64,
    /// The date ages are computed at.
    pub reference_date: String,
    /// `true` when the in-game date was not read and the scan's real date is used instead.
    pub age_is_approximate: bool,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NamedValue {
    pub name: String,
    pub value: i64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ContractView {
    pub club: Option<String>,
    pub club_uid: Option<u32>,
    /// The game's ID of the team's league (for its picture).
    pub competition_uid: Option<u32>,
    pub team_type: Option<i64>,
    pub division: Option<String>,
    /// Whole pounds.
    pub wage: Option<i64>,
    pub expires: Option<String>,
    pub squad_number: Option<i64>,
    pub job_type: Option<i64>,
    pub transfer_listed: bool,
    pub listed_by_request: bool,
    pub not_for_sale: bool,
    pub release_clause_set: bool,
    pub listed_for_loan: bool,
    /// On loan at `club`: the club holding his own contract (`wage` and `expires` are that contract's), and the day
    /// the loan ends.
    pub loan_from: Option<String>,
    pub loan_from_uid: Option<u32>,
    pub loan_until: Option<String>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PersonView {
    pub uid: u32,
    pub name: String,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub common_name: Option<String>,
    pub kind: String,
    pub birth_date: Option<String>,
    pub age: Option<i64>,
    pub is_female: bool,
    pub nation: Option<String>,
    pub nation_code: Option<String>,
    /// The game's ID of the nation (for its flag).
    pub nation_uid: Option<u32>,
    /// `false`: someone else has the same display name.
    pub name_is_unique: bool,
    /// The eight hidden personality values, in the game's order; empty when not read.
    pub personality: Vec<NamedValue>,
    /// Full internationals played and goals scored in them (schema version 24); `None` when not scanned. Staff keep
    /// the record of their playing days.
    pub intl_caps: Option<i64>,
    pub intl_goals: Option<i64>,
    pub youth_caps: Option<i64>,
    pub youth_goals: Option<i64>,
    pub contract: Option<ContractView>,
}

/// One historical scan snapshot of a person in the current save (written when CA, PA, value, or club changed).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HistoryPoint {
    pub game_date: Option<String>,
    pub scanned_at: String,
    pub ca: i64,
    pub pa: i64,
    /// Whole pounds.
    pub value: Option<i64>,
    pub club: Option<String>,
}

/// One historical attribute change for a player in the current save (`player_attribute_history`).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AttributeChange {
    pub attribute: String,
    pub game_date: Option<String>,
    pub scanned_at: String,
    pub old_value: i64,
    pub new_value: i64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlayerProfile {
    pub person: PersonView,
    pub ca: i64,
    pub pa: i64,
    pub home_reputation: Option<i64>,
    pub current_reputation: Option<i64>,
    pub world_reputation: Option<i64>,
    pub height_cm: Option<i64>,
    pub left_foot: Option<i64>,
    pub right_foot: Option<i64>,
    pub morale: Option<i64>,
    /// Whole pounds. For a player who is not for sale, the app's figure (`value_estimate`).
    pub value: Option<i64>,
    /// `value` is the app's estimate, not the game's: he is not for sale, so the game gives none (`crate::value`).
    pub value_estimate: bool,
    pub best_position: Option<String>,
    /// Highest rating first.
    pub positions: Vec<NamedValue>,
    /// In the order the layout lists them (the game's memory order).
    pub attributes: Vec<NamedValue>,
    /// How well he fits each in-possession role at each position he is rated 12+ at (`crate::roles`);
    /// `None` when no position qualifies.
    pub roles: Option<PlayerRoles>,
    /// His attributes if he reaches his PA (`crate::potential`); `None` when PA is not above CA,
    /// or the model has no projection for his position or age.
    pub at_pa: Option<AtPa>,
    /// Expected attributes 3 years from now (`crate::forecast::predict_in_years` + `crate::potential`),
    /// computed for every player with a known age and position model (growth for youth, decline for veterans).
    pub at_forecast: Option<AtPa>,
    /// Realistic career peak CA forecast (`crate::forecast`); `None` when PA is not above CA,
    /// age is 25+, or birth date is missing.
    pub forecast: Option<crate::forecast::PeakForecast>,
    /// The national teams that list him (schema version 12), senior teams first; empty when none or not scanned.
    pub national_teams: Vec<crate::national::NationalPlace>,
    /// The national team jobs he holds as well (a player who coaches; schema version 13).
    pub national_jobs: Vec<crate::national::NationalJob>,
    /// His traits (preferred moves), as the layout's keys (e.g. `cuts_inside_from_right_wing`), in the game's bit
    /// order (schema version 24); empty when he has none or they were not scanned.
    pub traits: Vec<String>,
    /// The injuries he has now (schema version 28), in the game's order; empty when fit or not scanned.
    pub injuries: Vec<InjuryView>,
    /// Chronological scan history in the current save (`person_snapshot`), written whenever CA, PA, value, or club changed.
    pub history: Vec<HistoryPoint>,
    /// Chronological attribute changes in the current save (`player_attribute_history`, schema version 33).
    pub attribute_history: Vec<AttributeChange>,
    /// His competitive lines of the last and the current season (schema versions 30, 34 and 35), this season first,
    /// then league before cups, then by club; empty when none were read.
    pub season_stats: Vec<SeasonLine>,
}

/// One competitive line: a season, a kind of competition and a club.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SeasonLine {
    /// The year the season starts (2029 is 2029/30, or the calendar year 2029).
    pub season: i64,
    /// Seasons ago by his team's league (schema version 35): 0 the season in progress, 1 the one before.
    pub ago: i64,
    /// `true` when that league plays a calendar year (named "2030", not "2030/31").
    pub calendar: bool,
    /// 1 league, 2 cups (every cup of the team in one line); other values as the game stores them.
    pub kind: i64,
    pub club_uid: Option<i64>,
    pub club: Option<String>,
    pub starts: i64,
    pub subs: i64,
    pub goals: i64,
    pub assists: i64,
    pub player_of_match: i64,
    pub yellows: i64,
    pub reds: i64,
    /// Appearances with a rating; the average is `rating_sum / (rated_apps * 10)`.
    pub rated_apps: i64,
    /// Sum of match ratings x 10.
    pub rating_sum: i64,
    pub fouls: i64,
    pub fouls_against: i64,
    /// The detailed statistics (schema version 34) by column name (`crate::SEASON_DETAIL_COLUMNS`): xG values in
    /// hundredths, distance in units of 10 m. `None` when they were not read.
    pub detail: Option<std::collections::BTreeMap<String, i64>>,
}

/// One injury a player has now, with the dates worked out from the game's day counts.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct InjuryView {
    /// The game's short name, e.g. "ruptured Achilles tendon".
    pub name: String,
    /// ISO date it happened.
    pub start_date: Option<String>,
    /// ISO date he returns from injury (training again, not yet fully fit).
    pub return_date: Option<String>,
    /// ISO date he is fully fit; the game's Returning estimate is around it.
    pub fit_date: Option<String>,
    /// `injured` before the return date, `returning` from it, at the latest scan's in-game date.
    pub stage: String,
    /// Days until he returns from injury, at the in-game date; `None` once back in training, and when fit.
    pub days_left: Option<i64>,
    /// The game's treatment code: 1 Physio, 2 Specialist; others are not named.
    pub treatment: i64,
}

/// A player's attributes projected to his PA: a ceiling, not a forecast (`docs/potential.md`).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AtPa {
    /// The CA the attributes are projected to (his PA).
    pub target: i64,
    /// The position whose growth patterns and CA costs were used: his best role's position, or his best
    /// position when no role qualifies.
    pub position: String,
    /// The role that chose the position (his best role now); `None` when he has none.
    pub based_on: Option<BestRole>,
    /// Only the attributes the model covers for his position group, in name order.
    pub attributes: Vec<ProjectedValue>,
    /// His role ratings on the projected attributes (rounded as shown); his position ratings stay as they are.
    pub roles: Option<PlayerRoles>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProjectedValue {
    pub name: String,
    /// Rounded to the displayed 1-20 scale.
    pub value: i64,
    /// Never changes in the model (the feet).
    pub fixed: bool,
    /// The model is off by 2-3 on average for this one.
    pub uncertain: bool,
}

/// One entry of a staff member's in-game job-preference (willingness) table.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StaffJobPreference {
    /// 0-14 index into FM's job_preferences table (see UI's `preferredJobName`).
    pub job_index: i64,
    /// 1-20 willingness/familiarity rating as stored by FM.
    pub rating: i64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct StaffProfile {
    pub person: PersonView,
    pub ca: i64,
    pub pa: i64,
    pub home_reputation: Option<i64>,
    pub current_reputation: Option<i64>,
    pub world_reputation: Option<i64>,
    pub preferred_job: Option<i64>,
    /// Non-zero entries of FM's job-preference (willingness) table, highest rating first (schema version 20).
    pub job_preferences: Vec<StaffJobPreference>,
    pub attributes: Vec<NamedValue>,
    /// Suitability ratings for every staff job, best score first (`crate::staff_jobs`).
    pub jobs: Vec<crate::staff_jobs::StaffJobRating>,
    /// Projected attributes if they reach PA (`crate::staff_potential`); `None` when PA is not above CA
    /// or `preferred_job` has no model.
    pub at_pa: Option<Vec<ProjectedValue>>,
    /// Job ratings on the projected attributes when `at_pa` is present; empty otherwise.
    pub jobs_at_pa: Vec<crate::staff_jobs::StaffJobRating>,
    /// The national team jobs held (schema version 13), senior teams first.
    pub national_jobs: Vec<crate::national::NationalJob>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TeamView {
    pub team_id: i64,
    pub team_type: i64,
    pub reputation: Option<i64>,
    pub division: Option<String>,
    /// Players in this team (the team whose squad lists them).
    pub players: i64,
}

/// Which team a player of the club is in.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SquadPlace {
    pub uid: u32,
    pub team_id: i64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClubProfile {
    pub club: ClubRow,
    pub teams: Vec<TeamView>,
    /// Everyone with a contract at the club (any team), best first. The UI shows one team at a time.
    pub players: Vec<PlayerRow>,
    /// The team of each person in `players` and `staff` who has one (unique ids are shared by players and staff).
    pub squads: Vec<SquadPlace>,
    pub players_total: i64,
    pub staff: Vec<StaffRow>,
    pub staff_total: i64,
    /// The club's own players out on loan at other clubs, best first (they are not in `players`).
    pub loaned_out: Vec<PlayerRow>,
    /// The loan of every player in `players` (loaned in) and `loaned_out`: the clubs and when it ends.
    pub loans: Vec<LoanPlace>,
}

/// A player's loan: the club he belongs to, the club he plays for, and the day it ends.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LoanPlace {
    pub uid: u32,
    pub from_club_uid: u32,
    pub from_club: Option<String>,
    pub at_club_uid: Option<u32>,
    pub at_club: Option<String>,
    pub until: Option<String>,
}

/// Everyone: the largest club has about 200 players (Boca Juniors, 207) and 100 staff.
const SQUAD_LIMIT: u32 = crate::query::MAX_LIMIT;

/// One match of [`Store::search_people`].
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PersonHit {
    pub uid: u32,
    pub name: String,
    /// `player`, `player_staff` or `staff`.
    pub kind: String,
    pub age: Option<i64>,
    pub is_female: bool,
    pub club: Option<String>,
    /// The game's ID of the club (for its badge).
    pub club_uid: Option<u32>,
    /// The job of a member of staff (the contract's job type; see the UI's job names).
    pub job_type: Option<i64>,
    pub ca: i64,
}

/// A club or a nation whose name matches a search ([`Store::search_places`]).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlaceHit {
    /// `club` or `nation`.
    pub kind: String,
    /// The club's or the nation's unique ID.
    pub uid: u32,
    pub name: String,
    /// For a club: a women's club. None for a nation.
    pub is_female: Option<bool>,
    /// For a club: its nation and its first team's division.
    pub nation: Option<String>,
    pub division: Option<String>,
}

/// Whom a name search looks among.
#[derive(Clone, Copy)]
enum Who {
    Everyone = 0,
    Players = 1,
    Staff = 2,
}

/// The most hits one search returns.
pub const MAX_HITS: u32 = 50;

impl Store {
    /// Stores what a scan could not read (plain sentences, one per line); none clears it.
    pub fn set_scan_warnings(&self, scan_id: i64, warnings: &[String]) -> Result<()> {
        let text = (!warnings.is_empty()).then(|| warnings.iter().map(|w| w.replace('\n', " ")).collect::<Vec<_>>().join("\n"));
        self.conn.execute("UPDATE scan SET warnings = ?1 WHERE scan_id = ?2", rusqlite::params![text, scan_id])?;
        Ok(())
    }

    /// The latest complete scan: the save, the manager, the club and its league, the in-game date. One row, so cheap
    /// enough for the top bar's club chip, unlike `summary`, which also counts every table.
    pub fn latest_scan(&self) -> Result<Option<ScanInfo>> {
        Ok(self
            .conn
            .query_row(
                "SELECT s.scan_id, s.save_id, v.manager_name, s.game, s.game_version, s.layout_id,
                        s.layout_verified, s.game_date, s.scanned_at, s.duration_ms,
                        (SELECT name FROM club WHERE club_uid = s.my_club_uid), s.my_club_uid, v.save_name, v.cloud, s.warnings,
                        (SELECT comp.name FROM team t JOIN competition comp ON comp.competition_uid = t.competition_uid
                         WHERE t.club_uid = s.my_club_uid AND t.team_type = 0 ORDER BY t.team_id LIMIT 1)
                 FROM scan s JOIN save v ON v.save_id = s.save_id
                 WHERE s.status = 'complete' ORDER BY s.scan_id DESC LIMIT 1",
                [],
                |r| {
                    Ok(ScanInfo {
                        scan_id: r.get(0)?,
                        save_id: r.get(1)?,
                        manager_name: r.get(2)?,
                        game: r.get(3)?,
                        game_version: r.get(4)?,
                        layout_id: r.get(5)?,
                        layout_verified: r.get(6)?,
                        game_date: r.get(7)?,
                        scanned_at: r.get(8)?,
                        duration_ms: r.get(9)?,
                        my_club: r.get(10)?,
                        my_club_uid: r.get(11)?,
                        save_name: r.get(12)?,
                        cloud: r.get::<_, Option<i64>>(13)?.map(|v| v != 0),
                        warnings: r
                            .get::<_, Option<String>>(14)?
                            .map(|w| w.lines().filter(|l| !l.is_empty()).map(String::from).collect())
                            .unwrap_or_default(),
                        my_club_league: r.get(15)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn summary(&self) -> Result<DbSummary> {
        let c = &self.conn;
        let count = |sql: &str| -> Result<i64> { Ok(c.query_row(sql, [], |r| r.get(0))?) };
        let latest_scan = self.latest_scan()?;
        let (reference_date, age_is_approximate) = self.reference_date()?;
        Ok(DbSummary {
            schema_version: SCHEMA_VERSION,
            latest_scan,
            scans: count("SELECT COUNT(*) FROM scan WHERE status = 'complete'")?,
            history_rows: count("SELECT COUNT(*) FROM person_snapshot")?,
            people: count("SELECT COUNT(*) FROM person")?,
            players: count("SELECT COUNT(*) FROM player")?,
            staff: count("SELECT COUNT(*) FROM staff")?,
            clubs: count("SELECT COUNT(*) FROM club")?,
            teams: count("SELECT COUNT(*) FROM team")?,
            reference_date,
            age_is_approximate,
        })
    }

    /// Finds people by their id (the number FM shows on a profile) or by part of their name,
    /// players and staff alike. An id match comes first, then the closest name (the whole name; a
    /// name with any word that starts with the text, so a surname counts as much as a first name, or
    /// in which every word typed starts a word, in any order, so "osman fred" finds Fred Osman;
    /// then the text anywhere), then world reputation (the best known first), then potential
    /// ability. A name needs at least two characters.
    pub fn search_people(&self, text: &str, limit: u32) -> Result<Vec<PersonHit>> {
        self.search(text, limit, Who::Everyone)
    }

    /// The same search, for players only (people who are only staff are left out before the limit
    /// applies, so they cannot crowd players out).
    pub fn search_players(&self, text: &str, limit: u32) -> Result<Vec<PersonHit>> {
        self.search(text, limit, Who::Players)
    }

    /// The same search, for staff only (people who are both count as staff).
    pub fn search_staff(&self, text: &str, limit: u32) -> Result<Vec<PersonHit>> {
        self.search(text, limit, Who::Staff)
    }

    /// Clubs whose name contains `text` (or whose id it is), at most `clubs`: the id match first, then
    /// the closest name (the whole name; a word that starts with the text; the text anywhere), then the best known
    /// (the first team's reputation, as the Clubs list sorts). Then nations with a word that starts with `text`,
    /// at most `nations`. A name needs two characters.
    pub fn search_places(&self, text: &str, clubs: u32, nations: u32) -> Result<Vec<PlaceHit>> {
        let text = text.trim();
        let uid: i64 = text.parse::<u32>().map(i64::from).unwrap_or(-1);
        if uid < 0 && text.chars().count() < 2 {
            return Ok(Vec::new());
        }
        let escaped = text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        let (anywhere, starts, word_starts) = (format!("%{escaped}%"), format!("{escaped}%"), format!("% {escaped}%"));
        let mut out = Vec::new();
        let mut st = self.conn.prepare(
            "SELECT c.club_uid, c.name, IFNULL(c.is_women, 0), cn.name, comp.name
             FROM club c
             LEFT JOIN team ft ON ft.team_id = (SELECT MIN(team_id) FROM team WHERE club_uid = c.club_uid AND team_type = 0)
             LEFT JOIN competition comp ON comp.competition_uid = ft.competition_uid
             LEFT JOIN nation cn ON cn.nation_uid = c.nation_uid
             WHERE c.club_uid = ?1 OR (length(?4) >= 2 AND (c.name LIKE ?2 ESCAPE '\\' OR c.short_name LIKE ?2 ESCAPE '\\'))
             ORDER BY (c.club_uid = ?1) DESC,
                      CASE WHEN lower(c.name) = lower(?4) OR lower(c.short_name) = lower(?4) THEN 0
                           WHEN c.name LIKE ?5 ESCAPE '\\' OR c.name LIKE ?6 ESCAPE '\\'
                             OR c.short_name LIKE ?5 ESCAPE '\\' OR c.short_name LIKE ?6 ESCAPE '\\' THEN 1
                           ELSE 2 END,
                      COALESCE(ft.reputation, 0) DESC, c.name COLLATE NOCASE, c.club_uid
             LIMIT ?3",
        )?;
        let hits = st
            .query_map(params![uid, anywhere, clubs.clamp(1, MAX_HITS), text, starts, word_starts], |r| {
                Ok(PlaceHit { kind: "club".into(), uid: r.get(0)?, name: r.get(1)?, is_female: r.get(2)?, nation: r.get(3)?, division: r.get(4)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        out.extend(hits);
        if uid >= 0 {
            return Ok(out);
        }
        let mut st = self.conn.prepare(
            "SELECT nation_uid, name FROM nation
             WHERE name LIKE ?1 ESCAPE '\\' OR name LIKE ?2 ESCAPE '\\'
             ORDER BY (lower(name) = lower(?3)) DESC, (name LIKE ?1 ESCAPE '\\') DESC, name COLLATE NOCASE, nation_uid
             LIMIT ?4",
        )?;
        let hits = st
            .query_map(params![starts, word_starts, text, nations.clamp(1, 10)], |r| {
                Ok(PlaceHit { kind: "nation".into(), uid: r.get(0)?, name: r.get(1)?, is_female: None, nation: None, division: None })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        out.extend(hits);
        Ok(out)
    }

    fn search(&self, text: &str, limit: u32, who: Who) -> Result<Vec<PersonHit>> {
        let text = text.trim();
        let uid: i64 = text.parse::<u32>().map(i64::from).unwrap_or(-1);
        if uid < 0 && text.chars().count() < 2 {
            return Ok(Vec::new());
        }
        let (today, _) = self.reference_date()?;
        // several words: each starts a word of the name, in any order (parameters from ?8 on)
        let words: Vec<String> = text.split_whitespace().map(|w| w.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_")).collect();
        let mut word_params = Vec::new();
        let mut each = Vec::new();
        if words.len() > 1 {
            for w in &words {
                word_params.push(format!("{w}%"));
                word_params.push(format!("% {w}%"));
                let n = 7 + word_params.len();
                each.push(format!("(pe.display_name LIKE ?{} ESCAPE '\\' OR pe.display_name LIKE ?{n} ESCAPE '\\')", n - 1));
            }
        }
        let every_word = if each.is_empty() { "0".to_string() } else { each.join(" AND ") };
        let template = "SELECT pe.person_uid, pe.display_name, pe.kind, {age}, pe.is_female, cl.name,
                    COALESCE(pl.current_ability, st.current_ability, 0), co.job_type, co.club_uid
             FROM person pe
             LEFT JOIN player pl ON pl.person_uid = pe.person_uid
             LEFT JOIN staff st ON st.person_uid = pe.person_uid
             LEFT JOIN contract co ON co.person_uid = pe.person_uid
             LEFT JOIN club cl ON cl.club_uid = co.club_uid
             WHERE (pe.person_uid = ?1 OR pe.display_name LIKE ?2 ESCAPE '\\' OR {every_word})
               AND (?7 <> 1 OR pl.person_uid IS NOT NULL)
               AND (?7 <> 2 OR st.person_uid IS NOT NULL)
               AND COALESCE(pe.birth_date, '') <> '1900-01-01'
             ORDER BY (pe.person_uid = ?1) DESC,
                      CASE WHEN lower(pe.display_name) = lower(?4) THEN 0
                           WHEN pe.display_name LIKE ?5 ESCAPE '\\'
                             OR pe.display_name LIKE ?6 ESCAPE '\\' OR {every_word} THEN 1
                           ELSE 2 END,
                      COALESCE(pl.world_reputation, st.world_reputation, 0) DESC,
                      COALESCE(pl.potential_ability, st.potential_ability, 0) DESC,
                      pe.person_uid
             LIMIT ?3";
        let sql = expand(&template.replace("{every_word}", &every_word), &today);
        let escaped = text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        let pattern = format!("%{escaped}%");
        let starts = format!("{escaped}%");
        let word_starts = format!("% {escaped}%");
        let mut st = self.conn.prepare(&sql)?;
        let mut all: Vec<rusqlite::types::Value> = vec![
            uid.into(),
            pattern.into(),
            i64::from(limit.clamp(1, MAX_HITS)).into(),
            text.to_string().into(),
            starts.into(),
            word_starts.into(),
            (who as i64).into(),
        ];
        all.extend(word_params.into_iter().map(rusqlite::types::Value::from));
        let rows = st
            .query_map(rusqlite::params_from_iter(all), |r| {
                Ok(PersonHit {
                    uid: r.get(0)?,
                    name: r.get(1)?,
                    kind: r.get(2)?,
                    age: r.get(3)?,
                    is_female: r.get(4)?,
                    club: r.get(5)?,
                    club_uid: r.get(8)?,
                    job_type: r.get(7)?,
                    ca: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// What every person has: identity, personality, contract.
    fn person_view(&self, uid: u32) -> Result<Option<PersonView>> {
        let (today, _) = self.reference_date()?;
        let sql = format!(
            "SELECT pe.display_name, pe.first_name, pe.last_name, pe.common_name, pe.kind, pe.birth_date,
                    pe.is_female, pe.name_is_unique, {{age}}, n.name, n.short_name,
                    pe.adaptability, pe.ambition, pe.loyalty, pe.pressure, pe.professionalism,
                    pe.sportsmanship, pe.temperament, pe.controversy, pe.nation_uid, pe.intl_caps, pe.intl_goals, pe.youth_caps, pe.youth_goals
             FROM person pe LEFT JOIN nation n ON n.nation_uid = pe.nation_uid
             WHERE pe.person_uid = ?1"
        );
        let mut person = self
            .conn
            .query_row(&expand(&sql, &today), params![uid], |r| {
                let personality = PERSONALITY
                    .iter()
                    .enumerate()
                    .filter_map(|(i, name)| {
                        r.get::<_, Option<i64>>(11 + i)
                            .ok()
                            .flatten()
                            .map(|value| NamedValue { name: (*name).into(), value })
                    })
                    .collect::<Vec<_>>();
                Ok(PersonView {
                    uid,
                    name: r.get(0)?,
                    first_name: r.get(1)?,
                    last_name: r.get(2)?,
                    common_name: r.get(3)?,
                    kind: r.get(4)?,
                    birth_date: r.get(5)?,
                    age: r.get(8)?,
                    is_female: r.get(6)?,
                    nation: r.get(9)?,
                    nation_code: r.get(10)?,
                    nation_uid: r.get(19)?,
                    name_is_unique: r.get(7)?,
                    personality: if personality.len() == PERSONALITY.len() { personality } else { Vec::new() },
                    intl_caps: r.get(20)?,
                    intl_goals: r.get(21)?,
                    youth_caps: r.get(22)?,
                    youth_goals: r.get(23)?,
                    contract: None,
                })
            })
            .optional()?;
        let Some(p) = person.as_mut() else { return Ok(None) };
        p.contract = self
            .conn
            .query_row(
                "SELECT cl.name, co.club_uid, t.team_type, comp.name, co.weekly_wage, co.expires_on,
                        co.squad_number, co.job_type, co.transfer_listed, co.listed_by_request,
                        co.not_for_sale, co.release_clause_set, co.listed_for_loan, t.competition_uid,
                        lf.name, co.loan_from_club_uid, co.loan_until
                 FROM contract co
                 LEFT JOIN club cl ON cl.club_uid = co.club_uid
                 LEFT JOIN club lf ON lf.club_uid = co.loan_from_club_uid
                 LEFT JOIN team t ON t.team_id = co.team_id
                 LEFT JOIN competition comp ON comp.competition_uid = t.competition_uid
                 WHERE co.person_uid = ?1",
                params![uid],
                |r| {
                    Ok(ContractView {
                        club: r.get(0)?,
                        club_uid: r.get(1)?,
                        competition_uid: r.get(13)?,
                        team_type: r.get(2)?,
                        division: r.get(3)?,
                        wage: r.get(4)?,
                        expires: r.get(5)?,
                        squad_number: r.get(6)?,
                        job_type: r.get(7)?,
                        transfer_listed: r.get(8)?,
                        listed_by_request: r.get(9)?,
                        not_for_sale: r.get(10)?,
                        release_clause_set: r.get(11)?,
                        listed_for_loan: r.get(12)?,
                        loan_from: r.get(14)?,
                        loan_from_uid: r.get(15)?,
                        loan_until: r.get(16)?,
                    })
                },
            )
            .optional()?;
        Ok(person)
    }

    fn named_values(&self, sql: &str, uid: u32) -> Result<Vec<NamedValue>> {
        let mut st = self.conn.prepare(sql)?;
        let rows = st
            .query_map(params![uid], |r| Ok(NamedValue { name: r.get(0)?, value: r.get(1)? }))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn player_profile(&self, uid: u32) -> Result<Option<PlayerProfile>> {
        let Some(person) = self.person_view(uid)? else { return Ok(None) };
        let row = self
            .conn
            .query_row(
                "SELECT current_ability, potential_ability, home_reputation, current_reputation,
                        world_reputation, height_cm, left_foot, right_foot, morale, value, best_position,
                        value_is_estimate
                 FROM player WHERE person_uid = ?1",
                params![uid],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, Option<i64>>(2)?,
                        r.get::<_, Option<i64>>(3)?,
                        r.get::<_, Option<i64>>(4)?,
                        r.get::<_, Option<i64>>(5)?,
                        r.get::<_, Option<i64>>(6)?,
                        r.get::<_, Option<i64>>(7)?,
                        r.get::<_, Option<i64>>(8)?,
                        r.get::<_, Option<i64>>(9)?,
                        r.get::<_, Option<String>>(10)?,
                        r.get::<_, Option<bool>>(11)?.unwrap_or(false),
                    ))
                },
            )
            .optional()?;
        let Some((ca, pa, home, current_rep, world, height, left, right, morale, value, best, value_estimate)) = row
        else {
            return Ok(None); // a person, but not a player
        };
        let attributes = self.named_values(
            "SELECT a.name, pa.value FROM player_attribute pa
             JOIN attribute a ON a.attribute_id = pa.attribute_id
             WHERE pa.person_uid = ?1 ORDER BY a.attribute_id",
            uid,
        )?;
        let positions = self.named_values(
            "SELECT position, rating FROM player_position WHERE person_uid = ?1 ORDER BY rating DESC, position",
            uid,
        )?;
        let current: HashMap<String, f64> = attributes.iter().map(|a| (a.name.clone(), a.value as f64)).collect();
        let ratings: HashMap<String, i64> = positions.iter().map(|p| (p.name.clone(), p.value)).collect();
        let roles = roles::rate(&current, &ratings);
        // The projection uses the growth patterns and CA costs of his best role's position.
        let basis = roles.as_ref().map(|r| r.best.position.clone()).or_else(|| best.clone());
        let at_pa = match (&basis, pa > ca) {
            (Some(position), true) => self.at_ca(uid, position, roles.as_ref().map(|r| r.best.clone()), ca, pa, &current, &ratings)?,
            _ => None,
        };
        let f_inp = self.forecast_input(uid, &person, ca, pa, best.as_deref(), &current)?;
        let at_forecast = match (&basis, &f_inp) {
            (Some(position), Some(inp)) => {
                if let Some(target_3y) = crate::forecast::predict_in_years(inp, 3) {
                    self.at_ca(uid, position, roles.as_ref().map(|r| r.best.clone()), ca, target_3y, &current, &ratings)?
                } else {
                    None
                }
            }
            _ => None,
        };
        let forecast = match (&f_inp, pa > ca) {
            (Some(inp), true) if inp.age_years < crate::forecast::MAX_FORECAST_AGE => {
                self.player_forecast_from_input(inp, person.contract.as_ref().and_then(|c| c.club_uid), ca)?
            }
            _ => None,
        };
        let history = self.person_history(uid)?;
        let attribute_history = self.player_attribute_history(uid)?;
        Ok(Some(PlayerProfile {
            person,
            ca,
            pa,
            home_reputation: home,
            current_reputation: current_rep,
            world_reputation: world,
            height_cm: height,
            left_foot: left,
            right_foot: right,
            morale,
            value,
            value_estimate,
            best_position: best,
            positions,
            attributes,
            roles,
            at_pa,
            at_forecast,
            forecast,
            national_teams: self.national_places(uid)?,
            national_jobs: self.national_jobs(uid)?,
            traits: self.player_traits(uid)?,
            injuries: self.player_injuries(uid)?,
            history,
            attribute_history,
            season_stats: self.player_season_lines(uid)?,
        }))
    }

    /// A player's competitive season lines with their club's name.
    fn player_season_lines(&self, uid: u32) -> Result<Vec<SeasonLine>> {
        let cols = crate::SEASON_DETAIL_COLUMNS;
        let sql = format!(
            "SELECT s.season, s.kind, s.club_uid, c.name, s.starts, s.subs, s.goals, s.assists, s.player_of_match,
                    s.yellows, s.reds, s.rated_apps, s.rating_sum, s.fouls, s.fouls_against, s.ago, s.calendar, {}
             FROM player_season_stats s LEFT JOIN club c ON c.club_uid = s.club_uid
             WHERE s.person_uid = ?1
             ORDER BY s.ago, s.season DESC, s.kind, c.name",
            cols.iter().map(|c| format!("s.{c}")).collect::<Vec<_>>().join(", ")
        );
        let mut st = self.conn.prepare_cached(&sql)?;
        let rows = st
            .query_map(params![uid], |r| {
                let mut detail = std::collections::BTreeMap::new();
                for (i, c) in cols.iter().enumerate() {
                    if let Some(v) = r.get::<_, Option<i64>>(17 + i)? {
                        detail.insert((*c).to_string(), v);
                    }
                }
                Ok(SeasonLine {
                    season: r.get(0)?,
                    ago: r.get(15)?,
                    calendar: r.get(16)?,
                    kind: r.get(1)?,
                    club_uid: r.get(2)?,
                    club: r.get(3)?,
                    starts: r.get(4)?,
                    subs: r.get(5)?,
                    goals: r.get(6)?,
                    assists: r.get(7)?,
                    player_of_match: r.get(8)?,
                    yellows: r.get(9)?,
                    reds: r.get(10)?,
                    rated_apps: r.get(11)?,
                    rating_sum: r.get(12)?,
                    fouls: r.get(13)?,
                    fouls_against: r.get(14)?,
                    detail: (!detail.is_empty()).then_some(detail),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// A player's current injuries in the game's order.
    fn player_injuries(&self, uid: u32) -> Result<Vec<InjuryView>> {
        let mut st = self.conn.prepare_cached(
            "SELECT name, start_date, date(start_date, '+' || days_to_return || ' days'),
                    date(start_date, '+' || days_out || ' days'), treatment
             FROM player_injury WHERE person_uid = ?1 ORDER BY seq",
        )?;
        let (today, _) = self.reference_date()?;
        let rows = st
            .query_map(params![uid], |r| {
                let return_date: Option<String> = r.get(2)?;
                // no date: the return is unknown, so he counts as injured (as in the lists)
                let stage = if return_date.as_deref().is_none_or(|d| d > today.as_str()) { "injured" } else { "returning" };
                let days_left = crate::query::days_until(return_date.as_deref(), &today);
                Ok(InjuryView {
                    name: r.get(0)?,
                    start_date: r.get(1)?,
                    return_date,
                    fit_date: r.get(3)?,
                    days_left,
                    stage: stage.into(),
                    treatment: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// A player's trait keys in bit order.
    fn player_traits(&self, uid: u32) -> Result<Vec<String>> {
        let mut st = self.conn.prepare_cached("SELECT trait FROM player_trait WHERE person_uid = ?1 ORDER BY bit")?;
        let rows = st.query_map(params![uid], |r| r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
        Ok(rows)
    }

    fn person_history(&self, uid: u32) -> Result<Vec<HistoryPoint>> {
        let mut st = self.conn.prepare(
            "SELECT CASE WHEN s.game_date >= '1990-01-01' THEN s.game_date END,
                    s.scanned_at, ps.current_ability, ps.potential_ability, ps.value, cl.name
             FROM person_snapshot ps
             JOIN scan s ON s.scan_id = ps.scan_id
             LEFT JOIN club cl ON cl.club_uid = ps.club_uid
             WHERE ps.person_uid = ?1
               AND s.status = 'complete'
               AND s.save_id = (SELECT save_id FROM scan WHERE status = 'complete' ORDER BY scan_id DESC LIMIT 1)
             ORDER BY s.scan_id ASC",
        )?;
        let rows = st
            .query_map(params![uid], |r| {
                Ok(HistoryPoint {
                    game_date: r.get(0)?,
                    scanned_at: r.get(1)?,
                    ca: r.get(2)?,
                    pa: r.get(3)?,
                    value: r.get(4)?,
                    club: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    fn player_attribute_history(&self, uid: u32) -> Result<Vec<AttributeChange>> {
        let mut st = self.conn.prepare(
            "SELECT a.name, CASE WHEN s.game_date >= '1990-01-01' THEN s.game_date END,
                    s.scanned_at, h.old_value, h.new_value
             FROM player_attribute_history h
             JOIN attribute a ON a.attribute_id = h.attribute_id
             JOIN scan s ON s.scan_id = h.scan_id
             WHERE h.person_uid = ?1
               AND s.status = 'complete'
               AND s.save_id = (SELECT save_id FROM scan WHERE status = 'complete' ORDER BY scan_id DESC LIMIT 1)
             ORDER BY h.scan_id ASC, a.attribute_id ASC",
        )?;
        let rows = st
            .query_map(params![uid], |r| {
                Ok(AttributeChange {
                    attribute: r.get(0)?,
                    game_date: r.get(1)?,
                    scanned_at: r.get(2)?,
                    old_value: r.get(3)?,
                    new_value: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Builds the forecast input for any player with a birth date (`age >= 14`).
    fn forecast_input(
        &self,
        uid: u32,
        person: &PersonView,
        ca: i64,
        pa: i64,
        best_pos: Option<&str>,
        current: &HashMap<String, f64>,
    ) -> Result<Option<crate::forecast::ForecastInput>> {
        let (today, _) = self.reference_date()?;
        let age: Option<f64> = self
            .conn
            .query_row(
                "SELECT (julianday(?1) - julianday(birth_date)) / 365.25 FROM person
                 WHERE person_uid = ?2 AND birth_date IS NOT NULL",
                params![today, uid],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        let Some(age_years) = age else { return Ok(None) };
        if age_years < 14.0 {
            return Ok(None);
        }

        let pers = |name: &str| -> f64 {
            person
                .personality
                .iter()
                .find(|p| p.name == name)
                .map(|p| p.value as f64)
                .unwrap_or(10.0)
        };
        let attr = |name: &str| -> f64 { *current.get(name).unwrap_or(&10.0) };

        let club_uid = person.contract.as_ref().and_then(|c| c.club_uid);
        let (tf, yf, club_avg_ca) = if let Some(cid) = club_uid {
            self.club_dev_context(cid)?
        } else {
            (10.0, 10.0, None)
        };
        let ca_rel_club = club_avg_ca
            .map(|avg| ((ca as f64 - avg) / 20.0).clamp(-2.5, 2.5))
            .unwrap_or(0.0);
        let in_first_team = person
            .contract
            .as_ref()
            .and_then(|c| c.team_type)
            .map(|t| t == 0)
            .unwrap_or(false);

        Ok(Some(crate::forecast::ForecastInput {
            age_years,
            ca,
            pa,
            is_gk: best_pos == Some("GK"),
            professionalism: pers("professionalism"),
            ambition: pers("ambition"),
            determination: attr("determination"),
            work_rate: attr("work_rate"),
            injury_proneness: attr("injury_proneness"),
            training_facilities: tf,
            youth_facilities: yf,
            free_agent: club_uid.is_none(),
            in_first_team,
            ca_rel_club,
        }))
    }

    /// Computes 3-year forecast role ratings for a batch of players (reusing prepared statements and
    /// caching club development context). Players without a birth date or valid projection are omitted.
    pub(crate) fn forecast_role_scores_for_players(
        &self,
        uids: &[u32],
    ) -> Result<HashMap<u32, (i64, crate::roles::PlayerRoles)>> {
        let mut out = HashMap::with_capacity(uids.len());
        if uids.is_empty() {
            return Ok(out);
        }
        let (today, _) = self.reference_date()?;
        let mut club_cache: HashMap<u32, (f64, f64, Option<f64>)> = HashMap::new();
        let mut info_st = self.conn.prepare_cached(
            "SELECT (julianday(?1) - julianday(pe.birth_date)) / 365.25,
                    pl.current_ability, pl.potential_ability, pl.best_position,
                    pe.professionalism, pe.ambition, c.club_uid, t.team_type
             FROM player pl
             JOIN person pe ON pe.person_uid = pl.person_uid
             LEFT JOIN contract c ON c.person_uid = pl.person_uid
             LEFT JOIN team t ON t.team_id = c.team_id
             WHERE pl.person_uid = ?2 AND pe.birth_date IS NOT NULL",
        )?;
        let mut attr_st = self.conn.prepare_cached(
            "SELECT a.name, pa.value
             FROM player_attribute pa
             JOIN attribute a ON a.attribute_id = pa.attribute_id
             WHERE pa.person_uid = ?1 AND a.applies_to = 'player'",
        )?;
        let mut pos_st = self.conn.prepare_cached(
            "SELECT position, rating FROM player_position WHERE person_uid = ?1",
        )?;

        for &uid in uids {
            let row: Option<(Option<f64>, i64, i64, Option<String>, Option<i64>, Option<i64>, Option<u32>, Option<i64>)> =
                info_st
                    .query_row(params![today, uid], |r| {
                        Ok((
                            r.get(0)?,
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            r.get(4)?,
                            r.get(5)?,
                            r.get(6)?,
                            r.get(7)?,
                        ))
                    })
                    .optional()?;
            let Some((Some(age_years), ca, pa, best_pos, prof, amb, club_uid, team_type)) = row else {
                continue;
            };
            if age_years < 14.0 {
                continue;
            }

            let mut current = HashMap::new();
            for r in attr_st.query_map(params![uid], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
                let (name, val) = r?;
                current.insert(name, val as f64);
            }
            let mut ratings = HashMap::new();
            for r in pos_st.query_map(params![uid], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))? {
                let (pos, val) = r?;
                ratings.insert(pos, val);
            }

            let (tf, yf, club_avg_ca) = if let Some(cid) = club_uid {
                if let Some(&cached) = club_cache.get(&cid) {
                    cached
                } else {
                    let ctx = self.club_dev_context(cid)?;
                    club_cache.insert(cid, ctx);
                    ctx
                }
            } else {
                (10.0, 10.0, None)
            };
            let ca_rel_club = club_avg_ca
                .map(|avg| ((ca as f64 - avg) / 20.0).clamp(-2.5, 2.5))
                .unwrap_or(0.0);
            let attr = |name: &str| *current.get(name).unwrap_or(&10.0);

            let inp = crate::forecast::ForecastInput {
                age_years,
                ca,
                pa,
                is_gk: best_pos.as_deref() == Some("GK"),
                professionalism: prof.unwrap_or(10) as f64,
                ambition: amb.unwrap_or(10) as f64,
                determination: attr("determination"),
                work_rate: attr("work_rate"),
                injury_proneness: attr("injury_proneness"),
                training_facilities: tf,
                youth_facilities: yf,
                free_agent: club_uid.is_none(),
                in_first_team: team_type == Some(0),
                ca_rel_club,
            };
            let Some(target_3y) = crate::forecast::predict_in_years(&inp, 3) else {
                continue;
            };
            let basis = crate::roles::rate(&current, &ratings)
                .map(|r| r.best.position)
                .or(best_pos);
            let Some(pos) = basis else { continue };
            let Some((_, projected)) =
                crate::role_scores::projected_attributes(&pos, age_years, ca, target_3y, &current)
            else {
                continue;
            };
            if let Some(rated) = crate::roles::rate(&projected, &ratings) {
                out.insert(uid, (target_3y, rated));
            }
        }
        Ok(out)
    }

    /// Realistic career peak CA forecast (current club, plus at the user's club when elsewhere).
    fn player_forecast_from_input(
        &self,
        inp: &crate::forecast::ForecastInput,
        club_uid: Option<u32>,
        ca: i64,
    ) -> Result<Option<crate::forecast::PeakForecast>> {
        let Some(mut out) = crate::forecast::predict(inp) else {
            return Ok(None);
        };

        // Also estimate peak CA at the user's own club when the player is elsewhere.
        let my_club: Option<(u32, String)> = self
            .conn
            .query_row(
                "SELECT s.my_club_uid, c.name FROM scan s JOIN club c ON c.club_uid = s.my_club_uid
                 WHERE s.status = 'complete' AND s.my_club_uid IS NOT NULL
                 ORDER BY s.scan_id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        if let Some((my_uid, my_name)) = my_club {
            if club_uid != Some(my_uid) {
                let (my_tf, my_yf, my_avg) = self.club_dev_context(my_uid)?;
                let my_inp = crate::forecast::ForecastInput {
                    training_facilities: my_tf,
                    youth_facilities: my_yf,
                    free_agent: false,
                    in_first_team: inp.in_first_team || inp.age_years >= 19.0,
                    ca_rel_club: my_avg
                        .map(|avg| ((ca as f64 - avg) / 20.0).clamp(-2.5, 2.5))
                        .unwrap_or(0.0),
                    ..*inp
                };
                if let Some(my_p75) = crate::forecast::predict_p75(&my_inp) {
                    if (my_p75 - out.expected).abs() >= 2 {
                        out.at_my_club = Some(my_p75);
                        out.my_club_name = Some(my_name);
                    }
                }
            }
        }
        Ok(Some(out))
    }

    fn club_dev_context(&self, club_uid: u32) -> Result<(f64, f64, Option<f64>)> {
        let facs: Option<(Option<i64>, Option<i64>)> = self
            .conn
            .query_row(
                "SELECT training_facilities, youth_facilities FROM club WHERE club_uid = ?1",
                params![club_uid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let (tf, yf) = facs.unwrap_or((None, None));
        let avg_ca: Option<f64> = self
            .conn
            .query_row(
                "SELECT AVG(pl.current_ability)
                 FROM contract ct
                 JOIN team t ON t.team_id = ct.team_id AND t.team_type = 0
                 JOIN player pl ON pl.person_uid = ct.person_uid
                 WHERE ct.club_uid = ?1",
                params![club_uid],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        Ok((tf.unwrap_or(10) as f64, yf.unwrap_or(10) as f64, avg_ca))
    }

    /// His attributes projected to `target_ca`, as if he played at `position`; `None` without a birth date or a model for it.
    #[allow(clippy::too_many_arguments)]
    fn at_ca(
        &self,
        uid: u32,
        position: &str,
        based_on: Option<BestRole>,
        ca: i64,
        target_ca: i64,
        current: &HashMap<String, f64>,
        ratings: &HashMap<String, i64>,
    ) -> Result<Option<AtPa>> {
        let (today, _) = self.reference_date()?;
        let age: Option<f64> = self
            .conn
            .query_row(
                "SELECT (julianday(?1) - julianday(birth_date)) / 365.25 FROM person
                 WHERE person_uid = ?2 AND birth_date IS NOT NULL",
                params![today, uid],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        let Some(age) = age else { return Ok(None) };
        let Some((attributes, projected)) = crate::role_scores::projected_attributes(position, age, ca, target_ca, current) else {
            return Ok(None);
        };
        Ok(Some(AtPa {
            target: target_ca,
            position: position.to_string(),
            based_on,
            attributes,
            roles: roles::rate(&projected, ratings),
        }))
    }

    /// Role-focused heuristic projection to `target_ca` (defaults to `pa` when `None`),
    /// spending his remaining CA budget preferentially on `role`'s key and preferable attributes at `position`.
    pub fn player_at_pa_for_role(&self, uid: u32, position: &str, role: &str, target_ca: Option<i64>) -> Result<Option<AtPa>> {
        let row: Option<(i64, i64)> = self
            .conn
            .query_row(
                "SELECT current_ability, potential_ability FROM player WHERE person_uid = ?1",
                params![uid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((ca, pa)) = row else { return Ok(None) };
        let goal = target_ca.unwrap_or(pa);
        if goal <= ca {
            return Ok(None);
        }
        let (today, _) = self.reference_date()?;
        let age: Option<f64> = self
            .conn
            .query_row(
                "SELECT (julianday(?1) - julianday(birth_date)) / 365.25 FROM person
                 WHERE person_uid = ?2 AND birth_date IS NOT NULL",
                params![today, uid],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        let Some(age) = age else { return Ok(None) };

        let attributes = self.named_values(
            "SELECT a.name, pa.value FROM player_attribute pa
             JOIN attribute a ON a.attribute_id = pa.attribute_id
             WHERE pa.person_uid = ?1 ORDER BY a.attribute_id",
            uid,
        )?;
        let positions = self.named_values(
            "SELECT position, rating FROM player_position WHERE person_uid = ?1 ORDER BY rating DESC, position",
            uid,
        )?;
        let current: HashMap<String, f64> = attributes.iter().map(|a| (a.name.clone(), a.value as f64)).collect();
        let ratings: HashMap<String, i64> = positions.iter().map(|p| (p.name.clone(), p.value)).collect();

        let Some((proj_attrs, projected)) =
            crate::role_scores::projected_attributes_for_role(position, role, &ratings, age, ca, goal, &current)
        else {
            return Ok(None);
        };
        let rated = roles::rate(&projected, &ratings);
        let score = rated
            .as_ref()
            .and_then(|r| r.positions.iter().find(|p| p.position == position))
            .and_then(|p| p.roles.iter().find(|r| r.name == role))
            .map(|r| r.score)
            .unwrap_or(0.0);
        Ok(Some(AtPa {
            target: goal,
            position: position.to_string(),
            based_on: Some(BestRole { position: position.to_string(), name: role.to_string(), score }),
            attributes: proj_attrs,
            roles: rated,
        }))
    }

    pub fn staff_profile(&self, uid: u32) -> Result<Option<StaffProfile>> {
        let Some(person) = self.person_view(uid)? else { return Ok(None) };
        let row = self
            .conn
            .query_row(
                "SELECT current_ability, potential_ability, home_reputation, current_reputation,
                        world_reputation, preferred_job
                 FROM staff WHERE person_uid = ?1",
                params![uid],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, Option<i64>>(2)?,
                        r.get::<_, Option<i64>>(3)?,
                        r.get::<_, Option<i64>>(4)?,
                        r.get::<_, Option<i64>>(5)?,
                    ))
                },
            )
            .optional()?;
        let Some((ca, pa, home, current, world, job)) = row else { return Ok(None) };
        let job_preferences = {
            let mut st = self.conn.prepare(
                "SELECT job_index, rating FROM staff_job_preference
                 WHERE person_uid = ?1 ORDER BY rating DESC, job_index ASC",
            )?;
            let rows = st.query_map(params![uid], |r| {
                Ok(StaffJobPreference { job_index: r.get(0)?, rating: r.get(1)? })
            })?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        let attributes = self.named_values(
            "SELECT a.name, sa.value FROM staff_attribute sa
             JOIN attribute a ON a.attribute_id = sa.attribute_id
             WHERE sa.person_uid = ?1 ORDER BY a.attribute_id",
            uid,
        )?;
        let cur: HashMap<String, f64> = attributes.iter().map(|a| (a.name.clone(), a.value as f64)).collect();
        let jobs = crate::staff_jobs::rate(&cur, job);
        let at_pa = if let (Some(j), true) = (job, pa > ca) {
            let (today, _) = self.reference_date()?;
            let age: Option<f64> = self
                .conn
                .query_row(
                    "SELECT (julianday(?1) - julianday(birth_date)) / 365.25 FROM person
                     WHERE person_uid = ?2 AND birth_date IS NOT NULL",
                    params![today, uid],
                    |r| r.get(0),
                )
                .optional()?
                .flatten();
            crate::staff_potential::project(j, age.unwrap_or(40.0), ca, pa, &cur)
        } else {
            None
        };
        let jobs_at_pa = if let Some(ref proj) = at_pa {
            let mut projected_map = cur;
            for p in proj {
                projected_map.insert(p.name.clone(), p.value as f64);
            }
            crate::staff_jobs::rate(&projected_map, job)
        } else {
            Vec::new()
        };
        Ok(Some(StaffProfile {
            person,
            ca,
            pa,
            home_reputation: home,
            current_reputation: current,
            world_reputation: world,
            preferred_job: job,
            job_preferences,
            attributes,
            jobs,
            at_pa,
            jobs_at_pa,
            national_jobs: self.national_jobs(uid)?,
        }))
    }

    pub fn club_profile(&self, club_uid: u32) -> Result<Option<ClubProfile>> {
        let uid_is_club = || Filter {
            field: "club_uid".into(),
            op: Op::Eq,
            value: Value::Num(f64::from(club_uid)),
        };
        // The club itself, through the club list so it carries the same derived numbers.
        let club = self.list_clubs(&Query { filters: vec![uid_is_club()], sort: None, then_by: Vec::new(), offset: 0, limit: 1, columns: Vec::new() })?;
        let Some(club) = club.rows.into_iter().next() else { return Ok(None) };

        let by_uid = Query {
            filters: vec![uid_is_club()],
            sort: Some(Sort { field: "ca".into(), desc: true }),
            then_by: Vec::new(),
            offset: 0,
            limit: SQUAD_LIMIT,
            columns: Vec::new(),
        };

        let mut st = self.conn.prepare(
            "SELECT t.team_id, t.team_type, t.reputation, comp.name,
                    (SELECT COUNT(*) FROM contract co JOIN player pl ON pl.person_uid = co.person_uid
                     WHERE co.team_id = t.team_id AND co.club_uid = t.club_uid)
             FROM team t LEFT JOIN competition comp ON comp.competition_uid = t.competition_uid
             WHERE t.club_uid = ?1 ORDER BY t.team_type, t.team_id",
        )?;
        let teams = st
            .query_map(params![club_uid], |r| {
                Ok(TeamView {
                    team_id: r.get(0)?,
                    team_type: r.get(1)?,
                    reputation: r.get(2)?,
                    division: r.get(3)?,
                    players: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let players = self.list_players(&by_uid)?;
        let mut team_of = self.conn.prepare("SELECT team_id FROM contract WHERE person_uid = ?1 AND team_id IS NOT NULL")?;
        let mut squads = Vec::new();
        let staff = self.list_staff(&by_uid)?;
        let uids = players.rows.iter().map(|p| p.uid).chain(staff.rows.iter().map(|s| s.uid));
        for uid in uids {
            if let Some(team_id) = team_of.query_row(params![uid], |r| r.get::<_, i64>(0)).optional()? {
                squads.push(SquadPlace { uid, team_id });
            }
        }
        let loaned_out = self.list_players(&Query {
            filters: vec![Filter { field: "loan_from_club_uid".into(), op: Op::Eq, value: Value::Num(f64::from(club_uid)) }],
            ..by_uid.clone()
        })?;
        let mut st = self.conn.prepare(
            "SELECT c.person_uid, c.loan_from_club_uid, lf.name, c.club_uid, at.name, c.loan_until
             FROM contract c LEFT JOIN club lf ON lf.club_uid = c.loan_from_club_uid LEFT JOIN club at ON at.club_uid = c.club_uid
             WHERE c.loan_from_club_uid IS NOT NULL AND (c.club_uid = ?1 OR c.loan_from_club_uid = ?1)",
        )?;
        let loans = st
            .query_map(params![club_uid], |r| {
                Ok(LoanPlace { uid: r.get(0)?, from_club_uid: r.get(1)?, from_club: r.get(2)?, at_club_uid: r.get(3)?, at_club: r.get(4)?, until: r.get(5)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Some(ClubProfile {
            club,
            teams,
            players: players.rows,
            squads,
            players_total: players.total,
            staff: staff.rows,
            staff_total: staff.total,
            loaned_out: loaned_out.rows,
            loans,
        }))
    }
}
