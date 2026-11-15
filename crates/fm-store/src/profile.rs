//! Single-record reads: the database summary and profiles of a player, a member of staff or a club.

use std::collections::HashMap;

use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::query::{
    expand, ClubRow, Filter, Op, PlayerRow, Query, Sort, StaffRow, Value, PERSONALITY,
};
use crate::roles::{self, BestRole, PlayerRoles};
use crate::user::VerificationMark;
use crate::{Result, Store, SCHEMA_VERSION};

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScanInfo {
    pub scan_id: i64,
    pub save_id: i64,
    pub manager_name: String,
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
    /// `false`: someone else has the same display name.
    pub name_is_unique: bool,
    /// The eight hidden personality values, in the game's order; empty when not read.
    pub personality: Vec<NamedValue>,
    pub contract: Option<ContractView>,
    pub verification: Option<VerificationMark>,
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
    /// Whole pounds.
    pub value: Option<i64>,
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
    pub attributes: Vec<NamedValue>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TeamView {
    pub team_id: i64,
    pub team_type: i64,
    pub reputation: Option<i64>,
    pub division: Option<String>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ClubProfile {
    pub club: ClubRow,
    pub teams: Vec<TeamView>,
    /// Everyone with a contract at the club (any team), best first, at most `SQUAD_LIMIT`.
    pub players: Vec<PlayerRow>,
    pub players_total: i64,
    pub staff: Vec<StaffRow>,
    pub staff_total: i64,
}

const SQUAD_LIMIT: u32 = 100;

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
    pub ca: i64,
    /// The user's verification mark (`match` or `mismatch`), if there is one.
    pub verification: Option<String>,
}

/// A club or a nation whose name matches a search ([`Store::search_places`]).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlaceHit {
    /// `club` or `nation`.
    pub kind: String,
    pub name: String,
}

/// The most hits one search returns.
pub const MAX_HITS: u32 = 50;

impl Store {
    pub fn summary(&self) -> Result<DbSummary> {
        let c = &self.conn;
        let count = |sql: &str| -> Result<i64> { Ok(c.query_row(sql, [], |r| r.get(0))?) };
        let latest_scan = c
            .query_row(
                "SELECT s.scan_id, s.save_id, v.manager_name, s.game, s.game_version, s.layout_id,
                        s.layout_verified, s.game_date, s.scanned_at, s.duration_ms,
                        (SELECT name FROM club WHERE club_uid = s.my_club_uid), s.my_club_uid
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
                    })
                },
            )
            .optional()?;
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
    /// name with any word that starts with the text, so a surname counts as much as a first name;
    /// then the text anywhere), then world reputation (the best known first), then potential
    /// ability. A name needs at least two characters.
    pub fn search_people(&self, text: &str, limit: u32) -> Result<Vec<PersonHit>> {
        self.search(text, limit, false)
    }

    /// The same search, for players only (people who are only staff are left out before the limit
    /// applies, so they cannot crowd players out).
    pub fn search_players(&self, text: &str, limit: u32) -> Result<Vec<PersonHit>> {
        self.search(text, limit, true)
    }

    /// Clubs and nations with a word that starts with `text` ("united" finds Manchester United), at
    /// most `each` of each, the whole-name and name-prefix matches first. Needs two characters.
    pub fn search_places(&self, text: &str, each: u32) -> Result<Vec<PlaceHit>> {
        let text = text.trim();
        if text.chars().count() < 2 {
            return Ok(Vec::new());
        }
        let escaped = text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        let (starts, word_starts) = (format!("{escaped}%"), format!("% {escaped}%"));
        let mut out = Vec::new();
        for (kind, table) in [("club", "club"), ("nation", "nation")] {
            let sql = format!(
                "SELECT DISTINCT name FROM {table}
                 WHERE name LIKE ?1 ESCAPE '\\' OR name LIKE ?2 ESCAPE '\\'
                 ORDER BY (lower(name) = lower(?3)) DESC, (name LIKE ?1 ESCAPE '\\') DESC, name COLLATE NOCASE
                 LIMIT ?4"
            );
            let mut st = self.conn.prepare(&sql)?;
            let names = st
                .query_map(params![starts, word_starts, text, each.clamp(1, 10)], |r| r.get::<_, String>(0))?
                .collect::<rusqlite::Result<Vec<_>>>()?;
            out.extend(names.into_iter().map(|name| PlaceHit { kind: kind.into(), name }));
        }
        Ok(out)
    }

    fn search(&self, text: &str, limit: u32, players_only: bool) -> Result<Vec<PersonHit>> {
        let text = text.trim();
        let uid: i64 = text.parse::<u32>().map(i64::from).unwrap_or(-1);
        if uid < 0 && text.chars().count() < 2 {
            return Ok(Vec::new());
        }
        let (today, _) = self.reference_date()?;
        let sql = expand(
            "SELECT pe.person_uid, pe.display_name, pe.kind, {age}, pe.is_female, cl.name,
                    COALESCE(pl.current_ability, st.current_ability, 0), v.result
             FROM person pe
             LEFT JOIN player pl ON pl.person_uid = pe.person_uid
             LEFT JOIN staff st ON st.person_uid = pe.person_uid
             LEFT JOIN contract co ON co.person_uid = pe.person_uid
             LEFT JOIN club cl ON cl.club_uid = co.club_uid
             LEFT JOIN verification v ON v.person_uid = pe.person_uid
             WHERE (pe.person_uid = ?1 OR pe.display_name LIKE ?2 ESCAPE '\\')
               AND (?7 = 0 OR pl.person_uid IS NOT NULL)
               AND COALESCE(pe.birth_date, '') <> '1900-01-01'
             ORDER BY (pe.person_uid = ?1) DESC,
                      CASE WHEN lower(pe.display_name) = lower(?4) THEN 0
                           WHEN pe.display_name LIKE ?5 ESCAPE '\\'
                             OR pe.display_name LIKE ?6 ESCAPE '\\' THEN 1
                           ELSE 2 END,
                      COALESCE(pl.world_reputation, st.world_reputation, 0) DESC,
                      COALESCE(pl.potential_ability, st.potential_ability, 0) DESC,
                      pe.person_uid
             LIMIT ?3",
            &today,
        );
        let escaped = text.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_");
        let pattern = format!("%{escaped}%");
        let starts = format!("{escaped}%");
        let word_starts = format!("% {escaped}%");
        let mut st = self.conn.prepare(&sql)?;
        let rows = st
            .query_map(params![uid, pattern, limit.clamp(1, MAX_HITS), text, starts, word_starts, players_only], |r| {
                Ok(PersonHit {
                    uid: r.get(0)?,
                    name: r.get(1)?,
                    kind: r.get(2)?,
                    age: r.get(3)?,
                    is_female: r.get(4)?,
                    club: r.get(5)?,
                    ca: r.get(6)?,
                    verification: r.get(7)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// What every person has: identity, personality, contract, and the user's verification mark.
    fn person_view(&self, uid: u32) -> Result<Option<PersonView>> {
        let (today, _) = self.reference_date()?;
        let sql = format!(
            "SELECT pe.display_name, pe.first_name, pe.last_name, pe.common_name, pe.kind, pe.birth_date,
                    pe.is_female, pe.name_is_unique, {{age}}, n.name, n.short_name,
                    pe.adaptability, pe.ambition, pe.loyalty, pe.pressure, pe.professionalism,
                    pe.sportsmanship, pe.temperament, pe.controversy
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
                    name_is_unique: r.get(7)?,
                    personality: if personality.len() == PERSONALITY.len() { personality } else { Vec::new() },
                    contract: None,
                    verification: None,
                })
            })
            .optional()?;
        let Some(p) = person.as_mut() else { return Ok(None) };
        p.contract = self
            .conn
            .query_row(
                "SELECT cl.name, co.club_uid, t.team_type, comp.name, co.weekly_wage, co.expires_on,
                        co.squad_number, co.job_type, co.transfer_listed, co.listed_by_request,
                        co.not_for_sale, co.release_clause_set, co.listed_for_loan
                 FROM contract co
                 LEFT JOIN club cl ON cl.club_uid = co.club_uid
                 LEFT JOIN team t ON t.team_id = co.team_id
                 LEFT JOIN competition comp ON comp.competition_uid = t.competition_uid
                 WHERE co.person_uid = ?1",
                params![uid],
                |r| {
                    Ok(ContractView {
                        club: r.get(0)?,
                        club_uid: r.get(1)?,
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
                    })
                },
            )
            .optional()?;
        p.verification = self.verification_get(uid)?;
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
                        world_reputation, height_cm, left_foot, right_foot, morale, value, best_position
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
                    ))
                },
            )
            .optional()?;
        let Some((ca, pa, home, current_rep, world, height, left, right, morale, value, best)) = row else {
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
        let at_pa = match (basis, pa > ca) {
            (Some(position), true) => self.at_pa(uid, &position, roles.as_ref().map(|r| r.best.clone()), ca, pa, &current, &ratings)?,
            _ => None,
        };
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
            best_position: best,
            positions,
            attributes,
            roles,
            at_pa,
        }))
    }

    /// His attributes projected to his PA, as if he played at `position`; `None` without a birth date or a model for it.
    #[allow(clippy::too_many_arguments)]
    fn at_pa(
        &self,
        uid: u32,
        position: &str,
        based_on: Option<BestRole>,
        ca: i64,
        pa: i64,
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
        let Some(list) = crate::potential::project(position, age, ca as f64, pa as f64, current) else {
            return Ok(None);
        };
        let attributes: Vec<ProjectedValue> = list
            .into_iter()
            .map(|p| ProjectedValue { name: p.name, value: p.value.round() as i64, fixed: p.fixed, uncertain: p.uncertain })
            .collect();
        // Role ratings on the rounded projection; attributes the model does not cover keep today's value.
        let mut projected = current.clone();
        for p in &attributes {
            projected.insert(p.name.clone(), p.value as f64);
        }
        Ok(Some(AtPa {
            target: pa,
            position: position.to_string(),
            based_on,
            attributes,
            roles: roles::rate(&projected, ratings),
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
        Ok(Some(StaffProfile {
            person,
            ca,
            pa,
            home_reputation: home,
            current_reputation: current,
            world_reputation: world,
            preferred_job: job,
            attributes: self.named_values(
                "SELECT a.name, sa.value FROM staff_attribute sa
                 JOIN attribute a ON a.attribute_id = sa.attribute_id
                 WHERE sa.person_uid = ?1 ORDER BY a.attribute_id",
                uid,
            )?,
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
            "SELECT t.team_id, t.team_type, t.reputation, comp.name
             FROM team t LEFT JOIN competition comp ON comp.competition_uid = t.competition_uid
             WHERE t.club_uid = ?1 ORDER BY t.team_type, t.team_id",
        )?;
        let teams = st
            .query_map(params![club_uid], |r| {
                Ok(TeamView { team_id: r.get(0)?, team_type: r.get(1)?, reputation: r.get(2)?, division: r.get(3)? })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let players = self.list_players(&by_uid)?;
        let staff = self.list_staff(&by_uid)?;
        Ok(Some(ClubProfile {
            club,
            teams,
            players: players.rows,
            players_total: players.total,
            staff: staff.rows,
            staff_total: staff.total,
        }))
    }
}
