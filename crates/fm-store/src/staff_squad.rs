use std::collections::HashMap;

use rusqlite::{params, types::Value, Connection};
use serde::{Deserialize, Serialize};

use crate::{options::MAX_OPTIONS, staff_potential, NamedValue, Result, Store};

/// Reputation gap floor (`my_club_rep - staff_cur_rep`) above which contracted staff
/// will realistically consider joining (10-season dump, p05 = -1,119 across 15,849 signings).
pub const REALISTIC_STAFF_REP_BUFFER: i64 = 1100;

/// Free-agent staff get a slightly wider reputation buffer than contracted staff, but still
/// respect club reputation so world-class unemployed managers do not appear for lower-league clubs.
pub const REALISTIC_STAFF_FREE_AGENT_REP_BUFFER: i64 = 1500;

/// Minimum score (1-20 scale) for an area's best staff member to be considered well covered.
const COVERED_SCORE_THRESHOLD: f64 = 12.0;

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StaffAreaStatus {
    Missing,
    Thin,
    Covered,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Serialize)]
pub struct ClubStaffMember {
    pub uid: u32,
    pub name: String,
    pub age: Option<i64>,
    pub nation_uid: Option<u32>,
    pub job_type: Option<i64>,
    pub preferred_job: Option<i64>,
    pub ca: Option<i64>,
    pub pa: Option<i64>,
    pub wage: Option<i64>,
    pub contract_expires: Option<String>,
    pub score: f64,
    pub score_now: f64,
    pub score_at_pa: f64,
    pub top_attrs: Vec<NamedValue>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Serialize)]
pub struct ClubStaffOverviewRow {
    pub uid: u32,
    pub name: String,
    pub age: Option<i64>,
    pub nation_uid: Option<u32>,
    pub job_type: Option<i64>,
    pub preferred_job: Option<i64>,
    pub department: String,
    pub best_area_id: Option<String>,
    pub best_area_label: Option<String>,
    pub ca: Option<i64>,
    pub pa: Option<i64>,
    pub wage: Option<i64>,
    pub contract_expires: Option<String>,
    pub score: f64,
    pub score_now: f64,
    pub score_at_pa: f64,
    pub top_attrs: Vec<NamedValue>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Serialize)]
pub struct StaffAreaSummary {
    pub id: String,
    pub label: String,
    pub group: String,
    pub singleton: bool,
    pub parent_id: Option<String>,
    pub status: StaffAreaStatus,
    pub count: usize,
    pub best_score: Option<f64>,
    pub best_uid: Option<u32>,
    pub best_name: Option<String>,
    pub key_attributes: Vec<String>,
    pub staff: Vec<ClubStaffMember>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Serialize)]
pub struct StaffSquadView {
    pub club_uid: u32,
    pub club_name: String,
    pub at_pa: bool,
    pub total_staff: usize,
    pub avg_ca: Option<f64>,
    pub avg_pa: Option<f64>,
    pub total_wage: i64,
    pub top_wage: Option<i64>,
    pub game_date: Option<String>,
    pub areas: Vec<StaffAreaSummary>,
    pub all_staff: Vec<ClubStaffOverviewRow>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Default, Deserialize)]
pub struct StaffOptionFilters {
    #[serde(default)]
    pub free_agents_only: bool,
    #[serde(default)]
    pub realistic_rep: bool,
    pub max_wage: Option<i64>,
    #[serde(default)]
    pub preferred_job_only: bool,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StaffOptionOrder {
    /// Highest area score first (default).
    #[default]
    Score,
    /// Youngest first (unknown age last; ties by score).
    Youngest,
    /// Lowest wage first (free agents first, unknown last; ties by score).
    Wage,
    /// Highest CA (or PA in PA view) first (ties by score).
    Ability,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Deserialize)]
pub struct StaffOptionsQuery {
    pub area_id: String,
    pub at_pa: bool,
    pub above: f64,
    pub limit: Option<usize>,
    #[serde(default)]
    pub order: StaffOptionOrder,
    /// Sort direction override (`true` = descending, `false` = ascending; `None` uses the column's natural default).
    #[serde(default)]
    pub order_desc: Option<bool>,
    #[serde(default)]
    pub filters: StaffOptionFilters,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Serialize)]
pub struct StaffOptionRow {
    pub uid: u32,
    pub name: String,
    pub age: Option<i64>,
    pub nation_uid: Option<u32>,
    pub club_uid: Option<u32>,
    pub club_name: Option<String>,
    pub job_type: Option<i64>,
    pub preferred_job: Option<i64>,
    pub ca: Option<i64>,
    pub pa: Option<i64>,
    pub score: f64,
    pub score_now: f64,
    pub score_at_pa: f64,
    pub wage: Option<i64>,
    pub contract_expires: Option<String>,
    pub top_attrs: Vec<NamedValue>,
}

struct StaffAreaDef {
    id: &'static str,
    label: &'static str,
    group: &'static str,
    singleton: bool,
    parent_id: Option<&'static str>,
    contract_jobs: &'static [i64],
    preferred_jobs: &'static [i64],
    attrs: &'static [(&'static str, f64)],
}

const STAFF_AREAS: &[StaffAreaDef] = &[
    // --- Coaching ---
    StaffAreaDef {
        id: "head_coach",
        label: "Head Coach",
        group: "Coaching",
        singleton: true,
        parent_id: None,
        contract_jobs: &[16],
        preferred_jobs: &[0],
        attrs: &[
            ("coaching_tactical", 2.5),
            ("people_management", 2.0),
            ("motivating", 2.0),
            ("determination", 1.5),
            ("tactical_knowledge", 1.5),
        ],
    },
    StaffAreaDef {
        id: "youth_dev",
        label: "Head of Youth Dev.",
        group: "Coaching",
        singleton: true,
        parent_id: None,
        contract_jobs: &[64],
        preferred_jobs: &[10],
        attrs: &[
            ("working_with_youngsters", 2.5),
            ("judging_player_potential", 2.0),
            ("judging_player_ability", 1.5),
            ("people_management", 1.0),
            ("motivating", 1.0),
        ],
    },
    StaffAreaDef {
        id: "coaches",
        label: "Coaches",
        group: "Coaching",
        singleton: false,
        parent_id: None,
        contract_jobs: &[20, 2, 34, 26],
        preferred_jobs: &[2, 1, 5, 6],
        attrs: &[
            ("coaching_tactical", 2.0),
            ("coaching_technical", 2.0),
            ("coaching_attacking", 1.5),
            ("coaching_defending", 1.5),
            ("determination", 1.0),
            ("motivating", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffAreaDef {
        id: "attacking",
        label: "Attacking",
        group: "Coaching",
        singleton: false,
        parent_id: Some("coaches"),
        contract_jobs: &[2, 20, 16],
        preferred_jobs: &[2, 1, 0],
        attrs: &[
            ("coaching_attacking", 3.0),
            ("coaching_technical", 1.5),
            ("coaching_tactical", 1.5),
            ("determination", 1.0),
            ("motivating", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffAreaDef {
        id: "defending",
        label: "Defending",
        group: "Coaching",
        singleton: false,
        parent_id: Some("coaches"),
        contract_jobs: &[2, 20, 16],
        preferred_jobs: &[2, 1, 0],
        attrs: &[
            ("coaching_defending", 3.0),
            ("coaching_tactical", 1.5),
            ("coaching_technical", 1.5),
            ("determination", 1.0),
            ("motivating", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffAreaDef {
        id: "possession",
        label: "Possession",
        group: "Coaching",
        singleton: false,
        parent_id: Some("coaches"),
        contract_jobs: &[2, 20, 16],
        preferred_jobs: &[2, 1, 0],
        attrs: &[
            ("coaching_possession", 3.0),
            ("coaching_tactical", 1.5),
            ("coaching_technical", 1.5),
            ("determination", 1.0),
            ("motivating", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffAreaDef {
        id: "goalkeeping",
        label: "Goalkeeping",
        group: "Coaching",
        singleton: false,
        parent_id: Some("coaches"),
        contract_jobs: &[34, 2, 20],
        preferred_jobs: &[5],
        attrs: &[
            ("gk_shot_stopping", 3.0),
            ("determination", 1.0),
            ("motivating", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffAreaDef {
        id: "fitness",
        label: "Fitness",
        group: "Coaching",
        singleton: false,
        parent_id: Some("coaches"),
        contract_jobs: &[26, 2, 20],
        preferred_jobs: &[6],
        attrs: &[
            ("coaching_fitness", 3.0),
            ("determination", 1.0),
            ("motivating", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffAreaDef {
        id: "set_pieces",
        label: "Set Piece Coach",
        group: "Coaching",
        singleton: true,
        parent_id: None,
        contract_jobs: &[22],
        preferred_jobs: &[7],
        attrs: &[
            ("coaching_set_pieces", 3.0),
            ("coaching_tactical", 1.5),
            ("determination", 1.0),
            ("motivating", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffAreaDef {
        id: "head_analysis",
        label: "Head Perf. Analyst",
        group: "Coaching",
        singleton: true,
        parent_id: None,
        contract_jobs: &[62],
        preferred_jobs: &[12],
        attrs: &[
            ("analysing_data", 3.0),
            ("tactical_knowledge", 2.0),
            ("judging_player_ability", 1.0),
            ("judging_player_potential", 1.0),
        ],
    },
    StaffAreaDef {
        id: "analysis",
        label: "Perf. Analyst",
        group: "Coaching",
        singleton: false,
        parent_id: None,
        contract_jobs: &[60],
        preferred_jobs: &[12],
        attrs: &[
            ("analysing_data", 3.0),
            ("tactical_knowledge", 2.0),
            ("judging_player_ability", 1.0),
            ("judging_player_potential", 1.0),
        ],
    },
    // --- Recruitment ---
    StaffAreaDef {
        id: "general_manager",
        label: "General Manager",
        group: "Recruitment",
        singleton: true,
        parent_id: None,
        contract_jobs: &[10, 24],
        preferred_jobs: &[9],
        attrs: &[
            ("negotiating", 2.5),
            ("judging_player_ability", 2.0),
            ("judging_player_potential", 2.0),
            ("judging_staff_ability", 1.5),
            ("people_management", 1.0),
        ],
    },
    StaffAreaDef {
        id: "chief_scout",
        label: "Chief Scout",
        group: "Recruitment",
        singleton: true,
        parent_id: None,
        contract_jobs: &[44],
        preferred_jobs: &[4],
        attrs: &[
            ("judging_player_ability", 2.5),
            ("judging_player_potential", 2.5),
            ("analysing_data", 1.0),
            ("tactical_knowledge", 1.0),
        ],
    },
    StaffAreaDef {
        id: "technical_director",
        label: "Technical Director",
        group: "Recruitment",
        singleton: true,
        parent_id: None,
        contract_jobs: &[88],
        preferred_jobs: &[14],
        attrs: &[
            ("judging_staff_ability", 3.0),
            ("negotiating", 2.0),
            ("judging_player_ability", 1.5),
            ("judging_player_potential", 1.5),
            ("people_management", 1.0),
        ],
    },
    StaffAreaDef {
        id: "scouting",
        label: "Scout",
        group: "Recruitment",
        singleton: false,
        parent_id: None,
        contract_jobs: &[14],
        preferred_jobs: &[4],
        attrs: &[
            ("judging_player_ability", 2.5),
            ("judging_player_potential", 2.5),
            ("analysing_data", 1.0),
            ("tactical_knowledge", 1.0),
        ],
    },
    StaffAreaDef {
        id: "rec_analysis",
        label: "Rec. Analyst",
        group: "Recruitment",
        singleton: false,
        parent_id: None,
        contract_jobs: &[58],
        preferred_jobs: &[12],
        attrs: &[
            ("analysing_data", 3.0),
            ("judging_player_potential", 2.0),
            ("judging_player_ability", 1.5),
            ("tactical_knowledge", 1.0),
        ],
    },
    StaffAreaDef {
        id: "loan_manager",
        label: "Loan Manager",
        group: "Recruitment",
        singleton: true,
        parent_id: None,
        contract_jobs: &[86],
        preferred_jobs: &[11],
        attrs: &[
            ("judging_player_potential", 2.5),
            ("judging_player_ability", 2.0),
            ("negotiating", 1.5),
            ("people_management", 1.5),
        ],
    },
    // --- Medical ---
    StaffAreaDef {
        id: "physio",
        label: "Physio",
        group: "Medical",
        singleton: false,
        parent_id: None,
        contract_jobs: &[12, 50],
        preferred_jobs: &[3],
        attrs: &[
            ("physiotherapy", 3.0),
            ("determination", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffAreaDef {
        id: "chief_doctor",
        label: "Chief Doctor",
        group: "Medical",
        singleton: true,
        parent_id: None,
        contract_jobs: &[38],
        preferred_jobs: &[3],
        attrs: &[
            ("physiotherapy", 3.0),
            ("determination", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffAreaDef {
        id: "doctor",
        label: "Doctor",
        group: "Medical",
        singleton: false,
        parent_id: None,
        contract_jobs: &[46],
        preferred_jobs: &[3],
        attrs: &[
            ("physiotherapy", 3.0),
            ("determination", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffAreaDef {
        id: "head_sports_science",
        label: "Head of Sports Sci.",
        group: "Medical",
        singleton: true,
        parent_id: None,
        contract_jobs: &[40],
        preferred_jobs: &[13],
        attrs: &[
            ("sports_science", 3.0),
            ("determination", 1.0),
            ("people_management", 1.0),
        ],
    },
    StaffAreaDef {
        id: "sports_science",
        label: "Sports Scientist",
        group: "Medical",
        singleton: false,
        parent_id: None,
        contract_jobs: &[48],
        preferred_jobs: &[13],
        attrs: &[
            ("sports_science", 3.0),
            ("determination", 1.0),
            ("people_management", 1.0),
        ],
    },
];

fn find_area(id: &str) -> Option<&'static StaffAreaDef> {
    STAFF_AREAS.iter().find(|a| a.id == id)
}

/// Maps a `STAFF_AREAS` id to its matching precomputed `staff_job_score.job_id` when the
/// attribute weights are identical. Only the three coaching sub-areas (`attacking`, `defending`,
/// `possession`) are not precomputed in `staff_job_score`.
fn area_job_score_id(area_id: &str) -> Option<&'static str> {
    match area_id {
        "head_coach" => Some("head_coach"),
        "youth_dev" => Some("youth_dev"),
        "coaches" => Some("coach"),
        "goalkeeping" => Some("goalkeeping"),
        "fitness" => Some("fitness"),
        "set_pieces" => Some("set_pieces"),
        "head_analysis" | "analysis" => Some("analysis"),
        "general_manager" => Some("general_manager"),
        "chief_scout" | "scouting" => Some("scouting"),
        "technical_director" => Some("technical_director"),
        "rec_analysis" => Some("rec_analysis"),
        "loan_manager" => Some("loan_manager"),
        "physio" | "chief_doctor" | "doctor" => Some("physio"),
        "head_sports_science" | "sports_science" => Some("sports_science"),
        _ => None,
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn score_attrs(attrs: &[(&str, f64)], values: &HashMap<String, f64>) -> f64 {
    let mut num = 0.0;
    let mut den = 0.0;
    for &(name, weight) in attrs {
        if let Some(&v) = values.get(name) {
            num += v * weight;
            den += weight;
        }
    }
    if den > 0.0 {
        round2(num / den)
    } else {
        0.0
    }
}

fn project_attrs(
    preferred_job: Option<i64>,
    age_years: Option<f64>,
    ca: Option<i64>,
    pa: Option<i64>,
    current: &HashMap<String, f64>,
) -> HashMap<String, f64> {
    let (Some(pj), Some(age), Some(ca), Some(pa)) = (preferred_job, age_years, ca, pa) else {
        return current.clone();
    };
    if pa <= ca {
        return current.clone();
    }
    let Some(projected) = staff_potential::project(pj, age, ca, pa, current) else {
        return current.clone();
    };
    let mut out = current.clone();
    for p in projected {
        out.insert(p.name, p.value as f64);
    }
    out
}

fn top_area_attrs(attrs: &[(&str, f64)], values: &HashMap<String, f64>) -> Vec<NamedValue> {
    attrs
        .iter()
        .filter_map(|&(name, _)| {
            values.get(name).map(|&v| NamedValue {
                name: name.to_string(),
                value: v.round() as i64,
            })
        })
        .take(3)
        .collect()
}

fn area_covers_member(area: &StaffAreaDef, job_type: Option<i64>, preferred_job: Option<i64>) -> bool {
    if let Some(jt) = job_type {
        return area.contract_jobs.contains(&jt);
    }
    if let Some(pj) = preferred_job {
        return area.preferred_jobs.contains(&pj);
    }
    false
}

fn staff_department(job_type: Option<i64>, preferred_job: Option<i64>) -> &'static str {
    for area in STAFF_AREAS {
        if area.parent_id.is_none() && area_covers_member(area, job_type, preferred_job) {
            return area.group;
        }
    }
    "Other"
}

fn area_status(area: &StaffAreaDef, count: usize, best_score: Option<f64>) -> StaffAreaStatus {
    if count == 0 {
        return StaffAreaStatus::Missing;
    }
    let best = best_score.unwrap_or(0.0);
    let min_count = if area.singleton { 1 } else { 2 };
    if count >= min_count && best >= COVERED_SCORE_THRESHOLD {
        StaffAreaStatus::Covered
    } else {
        StaffAreaStatus::Thin
    }
}

struct RawStaff {
    uid: u32,
    name: String,
    age: Option<i64>,
    age_years: Option<f64>,
    nation_uid: Option<u32>,
    club_uid: Option<u32>,
    club_name: Option<String>,
    job_type: Option<i64>,
    preferred_job: Option<i64>,
    ca: Option<i64>,
    pa: Option<i64>,
    wage: Option<i64>,
    contract_expires: Option<String>,
}

fn load_staff_attributes(
    conn: &Connection,
    uids: &[u32],
) -> Result<HashMap<u32, HashMap<String, f64>>> {
    let mut out: HashMap<u32, HashMap<String, f64>> = HashMap::new();
    if uids.is_empty() {
        return Ok(out);
    }
    for chunk in uids.chunks(500) {
        let placeholders = std::iter::repeat_n("?", chunk.len())
            .collect::<Vec<_>>()
            .join(",");
        let sql = format!(
            "SELECT sa.person_uid, a.name, sa.value
             FROM staff_attribute sa
             JOIN attribute a ON a.attribute_id = sa.attribute_id
             WHERE a.applies_to = 'staff' AND sa.person_uid IN ({placeholders})"
        );
        let sql_params: Vec<Value> = chunk.iter().map(|&u| Value::Integer(u as i64)).collect();
        let mut stmt = conn.prepare(&sql)?;
        let rows = stmt.query_map(rusqlite::params_from_iter(sql_params), |r| {
            Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))
        })?;
        for row in rows {
            let (uid, name, val) = row?;
            out.entry(uid).or_default().insert(name, val as f64);
        }
    }
    Ok(out)
}

fn game_date_expr(conn: &Connection) -> Result<String> {
    let today: String = conn
        .query_row(
            "SELECT COALESCE(
                (SELECT game_date FROM scan WHERE game_date IS NOT NULL AND game_date >= '1990-01-01' ORDER BY scan_id DESC LIMIT 1),
                date('now')
            )",
            [],
            |r| r.get(0),
        )?;
    Ok(today)
}

impl Store {
    /// Backroom staff coverage overview for the user's club.
    pub fn staff_squad(&self, at_pa: bool) -> Result<Option<StaffSquadView>> {
        let me: Option<(Option<u32>, Option<String>)> = self
            .conn
            .query_row(
                "SELECT s.my_club_uid, c.name
                 FROM scan s
                 LEFT JOIN club c ON c.club_uid = s.my_club_uid
                 ORDER BY s.scan_id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .ok();
        let Some((Some(club_uid), club_name)) = me else {
            return Ok(None);
        };
        let club_name = club_name.unwrap_or_else(|| format!("Club #{club_uid}"));
        let today = game_date_expr(&self.conn)?;

        let mut stmt = self.conn.prepare(
            "SELECT p.person_uid, p.display_name,
                    CASE WHEN p.birth_date IS NOT NULL
                         THEN CAST((julianday(?2) - julianday(p.birth_date)) / 365.2425 AS INTEGER)
                    END AS age,
                    CASE WHEN p.birth_date IS NOT NULL
                         THEN (julianday(?2) - julianday(p.birth_date)) / 365.2425
                    END AS age_years,
                    p.nation_uid,
                    ct.job_type,
                    s.preferred_job,
                    s.current_ability,
                    s.potential_ability,
                    ct.weekly_wage,
                    ct.expires_on
             FROM person p
             JOIN staff s ON s.person_uid = p.person_uid
             JOIN contract ct ON ct.person_uid = p.person_uid
             LEFT JOIN team t ON t.team_id = ct.team_id
             WHERE ct.club_uid = ?1
               AND p.kind IN ('staff', 'player_staff')
               AND (t.team_type IS NULL OR t.team_type = 0)
             ORDER BY p.display_name",
        )?;

        let raw_rows: Vec<RawStaff> = stmt
            .query_map(params![club_uid, today], |r| {
                Ok(RawStaff {
                    uid: r.get(0)?,
                    name: r.get(1)?,
                    age: r.get(2)?,
                    age_years: r.get(3)?,
                    nation_uid: r.get(4)?,
                    club_uid: Some(club_uid),
                    club_name: Some(club_name.clone()),
                    job_type: r.get(5)?,
                    preferred_job: r.get(6)?,
                    ca: r.get(7)?,
                    pa: r.get(8)?,
                    wage: r.get(9)?,
                    contract_expires: r.get(10)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;

        let uids: Vec<u32> = raw_rows.iter().map(|r| r.uid).collect();
        let attr_map = load_staff_attributes(&self.conn, &uids)?;
        let empty = HashMap::new();

        let projected_map: HashMap<u32, HashMap<String, f64>> = raw_rows
            .iter()
            .map(|r| {
                let cur = attr_map.get(&r.uid).unwrap_or(&empty);
                let proj = project_attrs(r.preferred_job, r.age_years, r.ca, r.pa, cur);
                (r.uid, proj)
            })
            .collect();

        let top_wage = raw_rows.iter().filter_map(|r| r.wage).max();
        let total_wage: i64 = raw_rows.iter().filter_map(|r| r.wage).sum();
        let total_staff = raw_rows.len();
        let ca_vals: Vec<i64> = raw_rows.iter().filter_map(|r| r.ca).collect();
        let pa_vals: Vec<i64> = raw_rows.iter().filter_map(|r| r.pa).collect();
        let avg_ca = if ca_vals.is_empty() {
            None
        } else {
            Some(round1(ca_vals.iter().sum::<i64>() as f64 / ca_vals.len() as f64))
        };
        let avg_pa = if pa_vals.is_empty() {
            None
        } else {
            Some(round1(pa_vals.iter().sum::<i64>() as f64 / pa_vals.len() as f64))
        };

        let areas: Vec<StaffAreaSummary> = STAFF_AREAS
            .iter()
            .map(|area| {
                let mut members: Vec<ClubStaffMember> = raw_rows
                    .iter()
                    .filter(|r| area_covers_member(area, r.job_type, r.preferred_job))
                    .map(|r| {
                        let cur = attr_map.get(&r.uid).unwrap_or(&empty);
                        let proj = projected_map.get(&r.uid).unwrap_or(&empty);
                        let score_now = score_attrs(area.attrs, cur);
                        let score_at_pa = score_attrs(area.attrs, proj);
                        let score = if at_pa { score_at_pa } else { score_now };
                        let active_vals = if at_pa { proj } else { cur };
                        ClubStaffMember {
                            uid: r.uid,
                            name: r.name.clone(),
                            age: r.age,
                            nation_uid: r.nation_uid,
                            job_type: r.job_type,
                            preferred_job: r.preferred_job,
                            ca: r.ca,
                            pa: r.pa,
                            wage: r.wage,
                            contract_expires: r.contract_expires.clone(),
                            score,
                            score_now,
                            score_at_pa,
                            top_attrs: top_area_attrs(area.attrs, active_vals),
                        }
                    })
                    .collect();

                members.sort_by(|a, b| {
                    b.score
                        .total_cmp(&a.score)
                        .then_with(|| a.name.cmp(&b.name))
                });

                let count = members.len();
                let best = members.first();
                let best_score = best.map(|m| m.score);
                let best_uid = best.map(|m| m.uid);
                let best_name = best.map(|m| m.name.clone());
                let status = area_status(area, count, best_score);
                let key_attributes = area.attrs.iter().map(|(n, _)| (*n).to_string()).collect();

                StaffAreaSummary {
                    id: area.id.to_string(),
                    label: area.label.to_string(),
                    group: area.group.to_string(),
                    singleton: area.singleton,
                    parent_id: area.parent_id.map(|s| s.to_string()),
                    status,
                    count,
                    best_score,
                    best_uid,
                    best_name,
                    key_attributes,
                    staff: members,
                }
            })
            .collect();

        // Build deduplicated All Club Staff overview list.
        let mut all_staff: Vec<ClubStaffOverviewRow> = raw_rows
            .iter()
            .map(|r| {
                let cur = attr_map.get(&r.uid).unwrap_or(&empty);
                let proj = projected_map.get(&r.uid).unwrap_or(&empty);
                let active_vals = if at_pa { proj } else { cur };
                let dept = staff_department(r.job_type, r.preferred_job);

                // Pick the highest-scoring area this staff member covers (preferring specific sub-areas over generic coaches).
                let best_area = STAFF_AREAS
                    .iter()
                    .filter(|a| area_covers_member(a, r.job_type, r.preferred_job))
                    .max_by(|a, b| {
                        let sa = score_attrs(a.attrs, active_vals);
                        let sb = score_attrs(b.attrs, active_vals);
                        sa.total_cmp(&sb)
                            .then_with(|| (a.parent_id.is_some()).cmp(&(b.parent_id.is_some())))
                    });

                let (best_area_id, best_area_label, score_now, score_at_pa, top_attrs) =
                    if let Some(area) = best_area {
                        (
                            Some(area.id.to_string()),
                            Some(area.label.to_string()),
                            score_attrs(area.attrs, cur),
                            score_attrs(area.attrs, proj),
                            top_area_attrs(area.attrs, active_vals),
                        )
                    } else {
                        (None, None, 0.0, 0.0, Vec::new())
                    };
                let score = if at_pa { score_at_pa } else { score_now };

                ClubStaffOverviewRow {
                    uid: r.uid,
                    name: r.name.clone(),
                    age: r.age,
                    nation_uid: r.nation_uid,
                    job_type: r.job_type,
                    preferred_job: r.preferred_job,
                    department: dept.to_string(),
                    best_area_id,
                    best_area_label,
                    ca: r.ca,
                    pa: r.pa,
                    wage: r.wage,
                    contract_expires: r.contract_expires.clone(),
                    score,
                    score_now,
                    score_at_pa,
                    top_attrs,
                }
            })
            .collect();

        all_staff.sort_by(|a, b| {
            b.ca.unwrap_or(0)
                .cmp(&a.ca.unwrap_or(0))
                .then_with(|| b.score.total_cmp(&a.score))
                .then_with(|| a.name.cmp(&b.name))
        });

        Ok(Some(StaffSquadView {
            club_uid,
            club_name,
            at_pa,
            total_staff,
            avg_ca,
            avg_pa,
            total_wage,
            top_wage,
            game_date: Some(today),
            areas,
            all_staff,
        }))
    }

    /// Top staff elsewhere (or free agents) who beat `q.above` in `q.area_id`.
    pub fn staff_options(&self, q: &StaffOptionsQuery) -> Result<Vec<StaffOptionRow>> {
        let Some(area) = find_area(&q.area_id) else {
            return Ok(Vec::new());
        };
        let me: Option<u32> = self
            .conn
            .query_row(
                "SELECT my_club_uid FROM scan ORDER BY scan_id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .ok()
            .flatten();
        let Some(my_club) = me else {
            return Ok(Vec::new());
        };

        let my_rep: Option<i64> = if q.filters.realistic_rep {
            self.conn
                .query_row(
                    "SELECT MAX(reputation) FROM team WHERE club_uid = ?1",
                    params![my_club],
                    |r| r.get(0),
                )
                .ok()
                .flatten()
        } else {
            None
        };

        let today = game_date_expr(&self.conn)?;
        let limit = q.limit.unwrap_or(10).min(MAX_OPTIONS as usize);
        if limit == 0 {
            return Ok(Vec::new());
        }

        let pref_list = area
            .preferred_jobs
            .iter()
            .map(|j| j.to_string())
            .collect::<Vec<_>>()
            .join(",");

        let candidate_cap = if q.at_pa { 400 } else { limit };

        // Fast path: use the precomputed, indexed `staff_job_score` table when this area matches
        // a job_id and the table is populated (avoids scanning 5M+ `staff_attribute` rows).
        let precomputed_job_id = area_job_score_id(area.id).filter(|job_id| {
            self.conn
                .query_row(
                    "SELECT 1 FROM staff_job_score WHERE job_id = ?1 LIMIT 1",
                    params![job_id],
                    |_| Ok(true),
                )
                .unwrap_or(false)
        });

        let desc = q.order_desc.unwrap_or(matches!(q.order, StaffOptionOrder::Score | StaffOptionOrder::Ability));
        let dir = if desc { "DESC" } else { "ASC" };
        let raw_rows: Vec<(RawStaff, f64)> = if let Some(job_id) = precomputed_job_id {
            let run_indexed = |extra_where: &str, order_col: &str| -> Result<Vec<(RawStaff, f64)>> {
                let order_sql = match q.order {
                    StaffOptionOrder::Score => format!("{order_col} {dir}, p.display_name ASC"),
                    StaffOptionOrder::Youngest => format!("age IS NULL, age {dir}, {order_col} DESC, p.display_name ASC"),
                    StaffOptionOrder::Wage => if desc {
                        format!("ct.weekly_wage IS NULL, ct.weekly_wage DESC, {order_col} DESC, p.display_name ASC")
                    } else {
                        format!(
                            "CASE WHEN ct.person_uid IS NULL THEN 0 WHEN ct.weekly_wage IS NULL THEN 2 ELSE 1 END, ct.weekly_wage ASC, {order_col} DESC, p.display_name ASC"
                        )
                    },
                    StaffOptionOrder::Ability => {
                        let ab = if q.at_pa { "s.potential_ability" } else { "s.current_ability" };
                        format!("{ab} IS NULL, {ab} {dir}, {order_col} DESC, p.display_name ASC")
                    }
                };
                let sql = format!(
                    "SELECT p.person_uid,
                            p.display_name,
                            CASE WHEN p.birth_date IS NOT NULL
                                 THEN CAST((julianday(?3) - julianday(p.birth_date)) / 365.2425 AS INTEGER)
                            END AS age,
                            CASE WHEN p.birth_date IS NOT NULL
                                 THEN (julianday(?3) - julianday(p.birth_date)) / 365.2425
                            END AS age_years,
                            p.nation_uid,
                            ct.club_uid,
                            c.name AS club_name,
                            ct.job_type,
                            s.preferred_job,
                            s.current_ability,
                            s.potential_ability,
                            ct.weekly_wage,
                            ct.expires_on,
                            sjs.score
                     FROM staff_job_score sjs
                     JOIN person p ON p.person_uid = sjs.person_uid
                     JOIN staff s ON s.person_uid = sjs.person_uid
                     LEFT JOIN contract ct ON ct.person_uid = sjs.person_uid
                     LEFT JOIN club c ON c.club_uid = ct.club_uid
                     WHERE sjs.job_id = ?9
                       AND p.kind IN ('staff', 'player_staff')
                       AND COALESCE(ct.club_uid, -1) != ?1
                       AND (?4 = 0 OR ct.person_uid IS NULL)
                       AND (?5 IS NULL OR ct.person_uid IS NULL OR ct.weekly_wage IS NULL OR ct.weekly_wage <= ?5)
                       AND (?6 IS NULL OR COALESCE(s.current_reputation, 0) <= ?6 + CASE WHEN ct.person_uid IS NULL THEN {free_rep_buf} ELSE {rep_buf} END)
                       AND COALESCE(ct.job_type, -1) NOT IN (4, 6, 8, 66, 70)
                       AND COALESCE(s.preferred_job, -1) != 8
                       AND (?7 = 0 OR s.preferred_job IN ({pref_list}))
                       {extra_where}
                     ORDER BY {order_sql}
                     LIMIT ?8",
                    rep_buf = REALISTIC_STAFF_REP_BUFFER,
                    free_rep_buf = REALISTIC_STAFF_FREE_AGENT_REP_BUFFER,
                );
                let mut stmt = self.conn.prepare(&sql)?;
                let rows = stmt
                    .query_map(
                        params![
                            my_club,
                            q.above,
                            today,
                            if q.filters.free_agents_only { 1i64 } else { 0i64 },
                            q.filters.max_wage,
                            my_rep,
                            if q.filters.preferred_job_only { 1i64 } else { 0i64 },
                            limit as i64,
                            job_id,
                        ],
                        |r| {
                            Ok((
                                RawStaff {
                                    uid: r.get(0)?,
                                    name: r.get(1)?,
                                    age: r.get(2)?,
                                    age_years: r.get(3)?,
                                    nation_uid: r.get(4)?,
                                    club_uid: r.get(5)?,
                                    club_name: r.get(6)?,
                                    job_type: r.get(7)?,
                                    preferred_job: r.get(8)?,
                                    ca: r.get(9)?,
                                    pa: r.get(10)?,
                                    wage: r.get(11)?,
                                    contract_expires: r.get(12)?,
                                },
                                r.get::<_, f64>(13)?,
                            ))
                        },
                    )?
                    .collect::<rusqlite::Result<_>>()?;
                Ok(rows)
            };

            if q.at_pa {
                // `COALESCE(score_at_pa, score)` would prevent SQLite from using either index.
                // Taking the top `limit` from `staff_job_score_pa` (non-null `score_at_pa`) and
                // the top `limit` from `staff_job_score_lookup` (null `score_at_pa`) is exact and
                // uses both indexes in ~2-3 ms.
                let mut rows = run_indexed("AND sjs.score_at_pa > ?2", "sjs.score_at_pa")?;
                rows.extend(run_indexed(
                    "AND sjs.score_at_pa IS NULL AND sjs.score > ?2",
                    "sjs.score",
                )?);
                rows
            } else {
                run_indexed("AND sjs.score > ?2", "sjs.score")?
            }
        } else {
            // Fallback for coaching sub-areas (`attacking`, `defending`, `possession`) or databases
            // without `staff_job_score`. Filter `attribute` to only this area's 5-7 attributes so
            // SQLite does not scan all 50 staff attributes.
            let mut num_cases = String::new();
            let mut den_cases = String::new();
            let mut attr_names = Vec::with_capacity(area.attrs.len());
            for (name, w) in area.attrs {
                num_cases.push_str(&format!("WHEN '{name}' THEN sa.value * {w} "));
                den_cases.push_str(&format!("WHEN '{name}' THEN {w} "));
                attr_names.push(format!("'{name}'"));
            }
            let attr_in = attr_names.join(", ");

            let sql = format!(
                "WITH cand_scores AS (
                    SELECT sa.person_uid,
                           ROUND(SUM(CASE a.name {num_cases} ELSE 0.0 END)
                                 / NULLIF(SUM(CASE a.name {den_cases} ELSE 0.0 END), 0.0), 1) AS score_now
                    FROM staff_attribute sa
                    JOIN attribute a ON a.attribute_id = sa.attribute_id
                    WHERE a.applies_to = 'staff'
                      AND a.name IN ({attr_in})
                    GROUP BY sa.person_uid
                 )
                 SELECT p.person_uid,
                        p.display_name,
                        CASE WHEN p.birth_date IS NOT NULL
                             THEN CAST((julianday(?3) - julianday(p.birth_date)) / 365.2425 AS INTEGER)
                        END AS age,
                        CASE WHEN p.birth_date IS NOT NULL
                             THEN (julianday(?3) - julianday(p.birth_date)) / 365.2425
                        END AS age_years,
                        p.nation_uid,
                        ct.club_uid,
                        c.name AS club_name,
                        ct.job_type,
                        s.preferred_job,
                        s.current_ability,
                        s.potential_ability,
                        ct.weekly_wage,
                        ct.expires_on,
                        cs.score_now
                 FROM person p
                 JOIN staff s ON s.person_uid = p.person_uid
                 JOIN cand_scores cs ON cs.person_uid = p.person_uid
                 LEFT JOIN contract ct ON ct.person_uid = p.person_uid
                 LEFT JOIN club c ON c.club_uid = ct.club_uid
                 WHERE p.kind IN ('staff', 'player_staff')
                   AND COALESCE(ct.club_uid, -1) != ?1
                   AND (?4 = 0 OR ct.person_uid IS NULL)
                   AND (?5 IS NULL OR ct.person_uid IS NULL OR ct.weekly_wage IS NULL OR ct.weekly_wage <= ?5)
                   AND (?6 IS NULL OR COALESCE(s.current_reputation, 0) <= ?6 + CASE WHEN ct.person_uid IS NULL THEN {free_rep_buf} ELSE {rep_buf} END)
                   AND COALESCE(ct.job_type, -1) NOT IN (4, 6, 8, 66, 70)
                   AND COALESCE(s.preferred_job, -1) != 8
                   AND (?7 = 0 OR s.preferred_job IN ({pref_list}))
                   AND (?8 = 1 OR cs.score_now > ?2)
                 ORDER BY CASE WHEN ?8 = 1
                               THEN cs.score_now + MAX(0, COALESCE(s.potential_ability, 0) - COALESCE(s.current_ability, 0)) * 0.08
                               ELSE cs.score_now
                          END DESC,
                          p.display_name ASC
                 LIMIT ?9",
                rep_buf = REALISTIC_STAFF_REP_BUFFER,
                free_rep_buf = REALISTIC_STAFF_FREE_AGENT_REP_BUFFER,
            );

            let mut stmt = self.conn.prepare(&sql)?;
            let rows = stmt
                .query_map(
                    params![
                        my_club,
                        q.above,
                        today,
                        if q.filters.free_agents_only { 1i64 } else { 0i64 },
                        q.filters.max_wage,
                        my_rep,
                        if q.filters.preferred_job_only { 1i64 } else { 0i64 },
                        if q.at_pa { 1i64 } else { 0i64 },
                        candidate_cap as i64,
                    ],
                    |r| {
                        Ok((
                            RawStaff {
                                uid: r.get(0)?,
                                name: r.get(1)?,
                                age: r.get(2)?,
                                age_years: r.get(3)?,
                                nation_uid: r.get(4)?,
                                club_uid: r.get(5)?,
                                club_name: r.get(6)?,
                                job_type: r.get(7)?,
                                preferred_job: r.get(8)?,
                                ca: r.get(9)?,
                                pa: r.get(10)?,
                                wage: r.get(11)?,
                                contract_expires: r.get(12)?,
                            },
                            r.get::<_, f64>(13)?,
                        ))
                    },
                )?
                .collect::<rusqlite::Result<_>>()?;
            rows
        };

        let uids: Vec<u32> = raw_rows.iter().map(|(r, _)| r.uid).collect();
        let attr_map = load_staff_attributes(&self.conn, &uids)?;
        let empty = HashMap::new();

        let mut out: Vec<StaffOptionRow> = raw_rows
            .into_iter()
            .filter_map(|(r, sql_now)| {
                let cur = attr_map.get(&r.uid).unwrap_or(&empty);
                let score_now = if cur.is_empty() {
                    sql_now
                } else {
                    score_attrs(area.attrs, cur)
                };
                let (score_at_pa, active_vals_owned) = if q.at_pa {
                    let proj = project_attrs(r.preferred_job, r.age_years, r.ca, r.pa, cur);
                    let s = score_attrs(area.attrs, &proj);
                    (s, Some(proj))
                } else {
                    (score_now, None)
                };
                let score = if q.at_pa { score_at_pa } else { score_now };
                if score <= q.above {
                    return None;
                }
                let active_vals = active_vals_owned.as_ref().unwrap_or(cur);
                Some(StaffOptionRow {
                    uid: r.uid,
                    name: r.name,
                    age: r.age,
                    nation_uid: r.nation_uid,
                    club_uid: r.club_uid,
                    club_name: r.club_name,
                    job_type: r.job_type,
                    preferred_job: r.preferred_job,
                    ca: r.ca,
                    pa: r.pa,
                    score,
                    score_now,
                    score_at_pa,
                    wage: r.wage,
                    contract_expires: r.contract_expires,
                    top_attrs: top_area_attrs(area.attrs, active_vals),
                })
            })
            .collect();

        out.sort_by(|a, b| {
            let primary = match q.order {
                StaffOptionOrder::Score => {
                    if desc { b.score.total_cmp(&a.score) } else { a.score.total_cmp(&b.score) }
                }
                StaffOptionOrder::Youngest => match (a.age, b.age) {
                    (Some(x), Some(y)) => if desc { y.cmp(&x) } else { x.cmp(&y) },
                    (Some(_), None) => std::cmp::Ordering::Less,
                    (None, Some(_)) => std::cmp::Ordering::Greater,
                    (None, None) => std::cmp::Ordering::Equal,
                },
                StaffOptionOrder::Wage => if desc {
                    match (a.wage, b.wage) {
                        (Some(x), Some(y)) => y.cmp(&x),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => std::cmp::Ordering::Equal,
                    }
                } else {
                    let rank = |r: &StaffOptionRow| match (r.club_uid, r.wage) {
                        (None, _) => (0u8, 0i64),
                        (Some(_), Some(w)) => (1u8, w),
                        (Some(_), None) => (2u8, 0i64),
                    };
                    rank(a).cmp(&rank(b))
                },
                StaffOptionOrder::Ability => {
                    let ab = |r: &StaffOptionRow| if q.at_pa { r.pa } else { r.ca };
                    match (ab(a), ab(b)) {
                        (Some(x), Some(y)) => if desc { y.cmp(&x) } else { x.cmp(&y) },
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => std::cmp::Ordering::Equal,
                    }
                }
            };
            primary
                .then_with(|| b.score.total_cmp(&a.score))
                .then_with(|| a.name.cmp(&b.name))
        });
        out.truncate(limit);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;

    fn test_store() -> Store {
        let store = Store::open_in_memory().unwrap();
        store
            .conn
            .execute_batch(
                "INSERT INTO save (save_id, save_name, manager_name) VALUES (1, 'test', 'Manager');
                 INSERT INTO club (club_uid, name, is_women) VALUES (1, 'My Club', 0), (2, 'Rival FC', 0);
                 INSERT INTO team (team_id, club_uid, team_type, reputation) VALUES (1, 1, 0, 7000), (2, 2, 0, 8000);
                 INSERT INTO scan (scan_id, save_id, game, game_version, layout_id, layout_verified, game_date, my_club_uid, status)
                 VALUES (1, 1, 'FM27', '27.0', 'l1', 1, '2026-07-01', 1, 'complete');
                 INSERT INTO attribute (attribute_id, applies_to, name) VALUES
                    (1, 'staff', 'coaching_attacking'),
                    (2, 'staff', 'coaching_technical'),
                    (3, 'staff', 'coaching_tactical'),
                    (4, 'staff', 'determination'),
                    (5, 'staff', 'motivating'),
                    (6, 'staff', 'people_management'),
                    (7, 'staff', 'gk_shot_stopping'),
                    (8, 'staff', 'judging_player_ability'),
                    (9, 'staff', 'judging_player_potential'),
                    (10, 'staff', 'analysing_data'),
                    (11, 'staff', 'tactical_knowledge');",
            )
            .unwrap();
        store
    }

    fn insert_staff(
        store: &Store,
        uid: u32,
        name: &str,
        birth_date: &str,
        ca: i64,
        pa: i64,
        cur_rep: i64,
        preferred_job: i64,
        club_uid: Option<u32>,
        job_type: Option<i64>,
        wage: Option<i64>,
        attrs: &[(i64, i64)],
    ) {
        store
            .conn
            .execute(
                "INSERT INTO person (person_uid, display_name, birth_date, kind) VALUES (?1, ?2, ?3, 'staff')",
                params![uid, name, birth_date],
            )
            .unwrap();
        store
            .conn
            .execute(
                "INSERT INTO staff (person_uid, current_ability, potential_ability, current_reputation, preferred_job)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![uid, ca, pa, cur_rep, preferred_job],
            )
            .unwrap();
        if let Some(cid) = club_uid {
            store
                .conn
                .execute(
                    "INSERT INTO contract (person_uid, club_uid, job_type, weekly_wage, expires_on)
                     VALUES (?1, ?2, ?3, ?4, '2028-06-30')",
                    params![uid, cid, job_type, wage],
                )
                .unwrap();
        }
        for &(aid, val) in attrs {
            store
                .conn
                .execute(
                    "INSERT INTO staff_attribute (person_uid, attribute_id, value) VALUES (?1, ?2, ?3)",
                    params![uid, aid, val],
                )
                .unwrap();
        }
    }

    #[test]
    fn staff_squad_computes_coverage_and_pa_projection() {
        let store = test_store();
        // Young coach with room to grow (CA 110 -> PA 170)
        insert_staff(
            &store,
            101,
            "Young Coach",
            "1994-01-01",
            110,
            170,
            6000,
            2,
            Some(1),
            Some(2),
            Some(4000),
            &[(1, 13), (2, 12), (3, 12), (4, 13), (5, 13), (6, 13)],
        );
        // Second coach so Attacking has count=2 and best >= 12 -> Covered
        insert_staff(
            &store,
            102,
            "Senior Coach",
            "1980-01-01",
            140,
            140,
            6500,
            2,
            Some(1),
            Some(2),
            Some(7000),
            &[(1, 15), (2, 14), (3, 14), (4, 14), (5, 14), (6, 14)],
        );
        // Single scout with low score -> Thin; Goalkeeping has 0 GK specialists? Wait: coaches cover GK too in contract_jobs,
        // whereas Scouting only has 1 scout -> Thin; Analysis has 0 -> Missing.
        insert_staff(
            &store,
            103,
            "Junior Scout",
            "1990-01-01",
            100,
            100,
            5000,
            4,
            Some(1),
            Some(14),
            Some(2000),
            &[(8, 10), (9, 10), (10, 9), (11, 10)],
        );

        // Youth team coach (team_type = 10) must be excluded from first-team staff squad.
        insert_staff(
            &store,
            104,
            "Youth Team Coach",
            "1988-01-01",
            150,
            150,
            6500,
            2,
            Some(1),
            Some(2),
            Some(5000),
            &[(1, 18), (2, 17), (3, 17), (4, 17), (5, 17), (6, 17)],
        );
        store
            .conn
            .execute_batch(
                "INSERT INTO team (team_id, club_uid, team_type, reputation) VALUES (10, 1, 10, 4000);
                 UPDATE contract SET team_id = 10 WHERE person_uid = 104;",
            )
            .unwrap();

        let now = store.staff_squad(false).unwrap().expect("has club");
        assert_eq!(now.total_staff, 3);
        assert_eq!(now.top_wage, Some(7000));

        let att = now.areas.iter().find(|a| a.id == "attacking").unwrap();
        assert_eq!(att.status, StaffAreaStatus::Covered);
        assert_eq!(att.count, 2);
        assert_eq!(att.best_name.as_deref(), Some("Senior Coach"));

        let scout = now.areas.iter().find(|a| a.id == "scouting").unwrap();
        assert_eq!(scout.status, StaffAreaStatus::Thin);
        assert_eq!(scout.count, 1);

        let analysis = now.areas.iter().find(|a| a.id == "analysis").unwrap();
        assert_eq!(analysis.status, StaffAreaStatus::Missing);
        assert_eq!(analysis.count, 0);

        let pa = store.staff_squad(true).unwrap().expect("has club");
        let att_pa = pa.areas.iter().find(|a| a.id == "attacking").unwrap();
        let young_pa = att_pa.staff.iter().find(|m| m.uid == 101).unwrap();
        assert!(young_pa.score_at_pa > young_pa.score_now);
    }

    #[test]
    fn staff_options_respects_realistic_rep_free_agents_and_wage() {
        let store = test_store();
        insert_staff(
            &store,
            101,
            "My Scout",
            "1985-01-01",
            120,
            120,
            6000,
            4,
            Some(1),
            Some(14),
            Some(3000),
            &[(8, 12), (9, 12), (10, 12), (11, 12)],
        );
        // Unrealistic rep contracted scout (rep 9000 > 7000 + 1100)
        insert_staff(
            &store,
            201,
            "Elite Rival Scout",
            "1982-01-01",
            170,
            170,
            9000,
            4,
            Some(2),
            Some(44),
            Some(15000),
            &[(8, 19), (9, 19), (10, 18), (11, 17)],
        );
        // Realistic rep contracted scout, high wage
        insert_staff(
            &store,
            202,
            "Realistic Rival Scout",
            "1984-01-01",
            150,
            150,
            7800,
            4,
            Some(2),
            Some(14),
            Some(8000),
            &[(8, 16), (9, 16), (10, 15), (11, 15)],
        );
        // Realistic free agent scout (within +1500 free-agent rep buffer of club rep 7000)
        insert_staff(
            &store,
            203,
            "Free Agent Scout",
            "1986-01-01",
            145,
            145,
            8200,
            4,
            None,
            None,
            None,
            &[(8, 15), (9, 15), (10, 14), (11, 14)],
        );
        // Superstar unemployed scout (rep 9500 exceeds 7000 + 1500, so excluded in Realistic mode)
        insert_staff(
            &store,
            204,
            "Superstar Free Agent Scout",
            "1978-01-01",
            175,
            175,
            9500,
            4,
            None,
            None,
            None,
            &[(8, 18), (9, 18), (10, 17), (11, 17)],
        );

        let all = store
            .staff_options(&StaffOptionsQuery {
                area_id: "scouting".into(),
                at_pa: false,
                above: 12.0,
                limit: Some(10),
                order: StaffOptionOrder::Score,
                order_desc: None,
                filters: StaffOptionFilters::default(),
            })
            .unwrap();
        assert_eq!(all.len(), 4);
        assert_eq!(all[0].uid, 201);

        let realistic = store
            .staff_options(&StaffOptionsQuery {
                area_id: "scouting".into(),
                at_pa: false,
                above: 12.0,
                limit: Some(10),
                order: StaffOptionOrder::Score,
                order_desc: None,
                filters: StaffOptionFilters {
                    realistic_rep: true,
                    max_wage: Some(6000),
                    ..Default::default()
                },
            })
            .unwrap();
        assert_eq!(realistic.len(), 1);
        assert_eq!(realistic[0].uid, 203);

        let free_only = store
            .staff_options(&StaffOptionsQuery {
                area_id: "scouting".into(),
                at_pa: false,
                above: 12.0,
                limit: Some(10),
                order: StaffOptionOrder::Score,
                order_desc: None,
                filters: StaffOptionFilters {
                    free_agents_only: true,
                    ..Default::default()
                },
            })
            .unwrap();
        assert_eq!(free_only.len(), 2);
        assert_eq!(free_only[0].uid, 204);
    }

    #[test]
    fn staff_options_uses_precomputed_job_scores_for_now_and_pa() {
        let store = test_store();
        insert_staff(
            &store,
            101,
            "My Scout",
            "1985-01-01",
            120,
            120,
            6000,
            4,
            Some(1),
            Some(14),
            Some(3000),
            &[(8, 12), (9, 12), (10, 12), (11, 12)],
        );
        insert_staff(
            &store,
            201,
            "Veteran Scout",
            "1980-01-01",
            150,
            150,
            7200,
            4,
            Some(2),
            Some(14),
            Some(5000),
            &[(8, 16), (9, 16), (10, 15), (11, 15)],
        );
        insert_staff(
            &store,
            202,
            "Young Prodigy Scout",
            "1996-01-01",
            115,
            185,
            6500,
            4,
            None,
            None,
            None,
            &[(8, 13), (9, 13), (10, 12), (11, 12)],
        );
        // Populate precomputed `staff_job_score` to exercise the indexed fast path.
        store
            .conn
            .execute_batch(
                "INSERT INTO staff_job_score (person_uid, job_id, score, score_at_pa) VALUES
                   (101, 'scouting', 12.0, NULL),
                   (201, 'scouting', 15.7, NULL),
                   (202, 'scouting', 12.7, 17.4);",
            )
            .unwrap();

        let now = store
            .staff_options(&StaffOptionsQuery {
                area_id: "scouting".into(),
                at_pa: false,
                above: 12.0,
                limit: Some(10),
                order: StaffOptionOrder::Score,
                order_desc: None,
                filters: StaffOptionFilters::default(),
            })
            .unwrap();
        assert_eq!(now.len(), 2);
        assert_eq!(now[0].uid, 201);
        assert_eq!(now[1].uid, 202);

        let pa = store
            .staff_options(&StaffOptionsQuery {
                area_id: "scouting".into(),
                at_pa: true,
                above: 12.0,
                limit: Some(10),
                order: StaffOptionOrder::Score,
                order_desc: None,
                filters: StaffOptionFilters::default(),
            })
            .unwrap();
        assert_eq!(pa.len(), 2);
        // Young Prodigy Scout has much higher PA projection than Veteran Scout
        assert_eq!(pa[0].uid, 202);
        assert!(pa[0].score_at_pa > pa[0].score_now);
    }
}
