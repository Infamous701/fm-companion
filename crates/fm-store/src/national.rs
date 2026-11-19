//! National teams (schema version 12): the list of nations that have them, one nation's teams with their squads,
//! and the national teams a player is in. Read-only.

use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::query::{Filter, Op, PlayerRow, Query, Sort, StaffRow, Value};
use crate::{Result, Store};

/// One nation that has national teams, with its senior teams' reputations and squad sizes.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NationRow {
    pub nation_uid: u32,
    pub name: String,
    pub code: Option<String>,
    /// The senior team's reputation (team type 0), men's and women's; `None` when it has none.
    pub men_reputation: Option<i64>,
    pub women_reputation: Option<i64>,
    /// Players in any of the nation's men's / women's squads.
    pub men_players: i64,
    pub women_players: i64,
    /// The senior teams' captains' names.
    pub men_captain: Option<String>,
    pub women_captain: Option<String>,
    /// The senior teams' head coaches' names (job 16; schema version 13).
    pub men_head_coach: Option<String>,
    pub women_head_coach: Option<String>,
}

/// One national team of a nation.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NationalTeamView {
    pub national_team_id: i64,
    /// `None` when the scan could not tell.
    pub is_women: Option<bool>,
    /// The club team type code: 0 senior, 10 under-21, ...
    pub team_type: i64,
    pub reputation: Option<i64>,
    pub competition: Option<String>,
    pub captain_uid: Option<u32>,
    pub vice_captain_uid: Option<u32>,
    /// Players in the squad.
    pub players: i64,
}

/// A player in a national team's squad, in the game's order.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NationalSquadPlace {
    pub uid: u32,
    pub national_team_id: i64,
    /// 0-based place in the game's list.
    pub position: i64,
}

/// A nation's national teams, men's and women's, with everyone in their squads.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NationalProfile {
    pub nation_uid: u32,
    pub name: String,
    pub code: Option<String>,
    /// Men's first, then by team type.
    pub teams: Vec<NationalTeamView>,
    /// Everyone in any of the nation's squads, best first (the UI shows one team at a time).
    pub players: Vec<PlayerRow>,
    pub squads: Vec<NationalSquadPlace>,
    /// Everyone with a job at any of the nation's teams: members of staff, and players who also coach (schema version 13).
    pub staff: Vec<StaffRow>,
    pub staff_players: Vec<PlayerRow>,
    /// Who holds which job at which team (a person may hold two).
    pub jobs: Vec<NationalJobPlace>,
}

/// A job at one of a nation's teams.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NationalJobPlace {
    pub uid: u32,
    pub national_team_id: i64,
    /// The contract job code (16 head coach, 20 assistant manager, ...).
    pub job_type: i64,
}

/// A national team job a person holds.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NationalJob {
    pub nation_uid: u32,
    pub nation: String,
    pub is_women: Option<bool>,
    pub team_type: i64,
    pub job_type: i64,
}

/// A national team a player is in.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NationalPlace {
    pub nation_uid: u32,
    pub nation: String,
    pub is_women: Option<bool>,
    pub team_type: i64,
    pub captain: bool,
}

/// The players in a nation's squads: a national team has 23, a nation at most 14 teams.
const NATION_PLAYERS_LIMIT: u32 = crate::query::MAX_LIMIT;

impl Store {
    /// Every nation that has a national team, by name. About 250 rows.
    pub fn list_nations(&self) -> Result<Vec<NationRow>> {
        let mut st = self.conn.prepare(
            "SELECT n.nation_uid, n.name, n.short_name,
                    (SELECT reputation FROM national_team WHERE nation_uid = n.nation_uid AND team_type = 0 AND IFNULL(is_women, 0) = 0 LIMIT 1),
                    (SELECT reputation FROM national_team WHERE nation_uid = n.nation_uid AND team_type = 0 AND is_women = 1 LIMIT 1),
                    (SELECT COUNT(DISTINCT ns.person_uid) FROM national_squad ns JOIN national_team nt USING (national_team_id)
                     WHERE nt.nation_uid = n.nation_uid AND IFNULL(nt.is_women, 0) = 0),
                    (SELECT COUNT(DISTINCT ns.person_uid) FROM national_squad ns JOIN national_team nt USING (national_team_id)
                     WHERE nt.nation_uid = n.nation_uid AND nt.is_women = 1),
                    (SELECT p.display_name FROM national_team nt JOIN person p ON p.person_uid = nt.captain_uid
                     WHERE nt.nation_uid = n.nation_uid AND nt.team_type = 0 AND IFNULL(nt.is_women, 0) = 0 LIMIT 1),
                    (SELECT p.display_name FROM national_team nt JOIN person p ON p.person_uid = nt.captain_uid
                     WHERE nt.nation_uid = n.nation_uid AND nt.team_type = 0 AND nt.is_women = 1 LIMIT 1),
                    (SELECT p.display_name FROM national_staff nst JOIN national_team nt USING (national_team_id) JOIN person p ON p.person_uid = nst.person_uid
                     WHERE nt.nation_uid = n.nation_uid AND nt.team_type = 0 AND IFNULL(nt.is_women, 0) = 0 AND nst.job_type = 16 LIMIT 1),
                    (SELECT p.display_name FROM national_staff nst JOIN national_team nt USING (national_team_id) JOIN person p ON p.person_uid = nst.person_uid
                     WHERE nt.nation_uid = n.nation_uid AND nt.team_type = 0 AND nt.is_women = 1 AND nst.job_type = 16 LIMIT 1)
             FROM nation n
             WHERE EXISTS (SELECT 1 FROM national_team nt WHERE nt.nation_uid = n.nation_uid)
             ORDER BY n.name COLLATE NOCASE",
        )?;
        let rows = st.query_map([], |r| {
            Ok(NationRow {
                nation_uid: r.get(0)?,
                name: r.get(1)?,
                code: r.get(2)?,
                men_reputation: r.get(3)?,
                women_reputation: r.get(4)?,
                men_players: r.get(5)?,
                women_players: r.get(6)?,
                men_captain: r.get(7)?,
                women_captain: r.get(8)?,
                men_head_coach: r.get(9)?,
                women_head_coach: r.get(10)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// A nation's national teams and their squads; `None` when it has none.
    pub fn national_profile(&self, nation_uid: u32) -> Result<Option<NationalProfile>> {
        // the nation, if it has a national team (read directly: the whole nation list is far slower)
        let nation: Option<(String, Option<String>)> = self
            .conn
            .query_row(
                "SELECT n.name, n.short_name FROM nation n
                 WHERE n.nation_uid = ?1 AND EXISTS (SELECT 1 FROM national_team nt WHERE nt.nation_uid = n.nation_uid)",
                params![nation_uid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((nation_name, nation_code)) = nation else { return Ok(None) };
        let mut st = self.conn.prepare(
            "SELECT nt.national_team_id, nt.is_women, nt.team_type, nt.reputation, comp.name, nt.captain_uid,
                    nt.vice_captain_uid, (SELECT COUNT(*) FROM national_squad ns WHERE ns.national_team_id = nt.national_team_id)
             FROM national_team nt LEFT JOIN competition comp ON comp.competition_uid = nt.competition_uid
             WHERE nt.nation_uid = ?1
             ORDER BY IFNULL(nt.is_women, 0), nt.team_type, nt.national_team_id",
        )?;
        let teams = st
            .query_map(params![nation_uid], |r| {
                Ok(NationalTeamView {
                    national_team_id: r.get(0)?,
                    is_women: r.get(1)?,
                    team_type: r.get(2)?,
                    reputation: r.get(3)?,
                    competition: r.get(4)?,
                    captain_uid: r.get(5)?,
                    vice_captain_uid: r.get(6)?,
                    players: r.get(7)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let mut st = self.conn.prepare(
            "SELECT ns.person_uid, ns.national_team_id, ns.position
             FROM national_squad ns JOIN national_team nt USING (national_team_id)
             WHERE nt.nation_uid = ?1 ORDER BY ns.national_team_id, ns.position",
        )?;
        let squads = st
            .query_map(params![nation_uid], |r| Ok(NationalSquadPlace { uid: r.get(0)?, national_team_id: r.get(1)?, position: r.get(2)? }))?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        let players = self.list_players(&Query {
            filters: vec![Filter { field: format!("national.{nation_uid}"), op: Op::Eq, value: Value::Bool(true) }],
            sort: Some(Sort { field: "ca".into(), desc: true }),
            then_by: Vec::new(),
            offset: 0,
            limit: NATION_PLAYERS_LIMIT,
            columns: Vec::new(),
        })?;
        let by_job = || Query {
            filters: vec![Filter { field: format!("national_staff.{nation_uid}"), op: Op::Eq, value: Value::Bool(true) }],
            sort: Some(Sort { field: "ca".into(), desc: true }),
            then_by: Vec::new(),
            offset: 0,
            limit: NATION_PLAYERS_LIMIT,
            columns: Vec::new(),
        };
        let staff = self.list_staff(&by_job())?;
        let staff_players = self.list_players(&by_job())?;
        let mut st = self.conn.prepare(
            "SELECT nst.person_uid, nst.national_team_id, nst.job_type
             FROM national_staff nst JOIN national_team nt USING (national_team_id)
             WHERE nt.nation_uid = ?1 ORDER BY nst.national_team_id, nst.job_type",
        )?;
        let jobs = st
            .query_map(params![nation_uid], |r| Ok(NationalJobPlace { uid: r.get(0)?, national_team_id: r.get(1)?, job_type: r.get(2)? }))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Some(NationalProfile {
            nation_uid,
            name: nation_name,
            code: nation_code,
            teams,
            players: players.rows,
            squads,
            staff: staff.rows,
            staff_players: staff_players.rows,
            jobs,
        }))
    }

    /// The national teams that list the player, senior teams first.
    pub fn national_places(&self, uid: u32) -> Result<Vec<NationalPlace>> {
        let mut st = self.conn.prepare(
            "SELECT nt.nation_uid, n.name, nt.is_women, nt.team_type, IFNULL(nt.captain_uid = ns.person_uid, 0)
             FROM national_squad ns
             JOIN national_team nt USING (national_team_id)
             JOIN nation n ON n.nation_uid = nt.nation_uid
             WHERE ns.person_uid = ?1
             ORDER BY nt.team_type, n.name",
        )?;
        let rows = st.query_map(params![uid], |r| {
            Ok(NationalPlace { nation_uid: r.get(0)?, nation: r.get(1)?, is_women: r.get(2)?, team_type: r.get(3)?, captain: r.get(4)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

impl Store {
    /// The national team jobs a person holds (schema version 13), senior teams first.
    pub fn national_jobs(&self, uid: u32) -> Result<Vec<NationalJob>> {
        let mut st = self.conn.prepare(
            "SELECT nt.nation_uid, n.name, nt.is_women, nt.team_type, nst.job_type
             FROM national_staff nst
             JOIN national_team nt USING (national_team_id)
             JOIN nation n ON n.nation_uid = nt.nation_uid
             WHERE nst.person_uid = ?1
             ORDER BY nt.team_type, n.name, nst.job_type",
        )?;
        let rows = st.query_map(params![uid], |r| {
            Ok(NationalJob { nation_uid: r.get(0)?, nation: r.get(1)?, is_women: r.get(2)?, team_type: r.get(3)?, job_type: r.get(4)? })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
