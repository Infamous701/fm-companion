//! Player "Vs. League" benchmarking: compares a player's CA, PA, best role score, wage, and key/preferable
//! role attributes against first-team positional peers in his own division or the manager's club's division.

use std::collections::{HashMap, HashSet};

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::{Result, Store, roles};

/// One benchmark target: the player's division, the manager's division, or the manager's own first-team squad.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LeagueOption {
    pub competition_uid: u32,
    pub club_uid: Option<u32>,
    pub name: String,
    pub is_player_league: bool,
    pub is_my_club_league: bool,
    pub is_my_squad: bool,
}

/// One metric compared against the positional peer cohort in the selected league.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LeagueMetric {
    pub key: String,
    pub label: String,
    /// `"ability"`, `"role"`, `"attr"`, or `"wage"`.
    pub kind: String,
    /// `"summary"`, `"key"`, or `"preferable"`.
    pub emphasis: String,
    pub value: f64,
    pub league_avg: f64,
    pub delta: f64,
    /// Percentile rank where `1` means Top 1% and `100` means bottom of the cohort.
    pub top_pct: i64,
    /// Exact 1-based rank among peers (`1` = best in cohort, ties share the higher rank).
    pub rank: i64,
    /// Number of peers ranked against (at least `rank`).
    pub total: i64,
    /// Upper bound of the bar chart (200 for CA/PA, 20 for role/attributes, peer max for wage).
    pub max_scale: f64,
}

/// One axis of the 8-axis FM attribute octagon, comparing the player against league positional averages.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RadarAxis {
    pub key: String,
    pub label: String,
    pub player: f64,
    pub league_avg: f64,
    pub other_league_avg: Option<f64>,
}

/// One playable role & position option for switching the Vs. League benchmark role.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VsLeagueRoleOption {
    pub role: String,
    pub position: String,
    pub score: f64,
}

/// Full "Vs. League" comparison payload for one player and one selected competition.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlayerVsLeague {
    pub competition_uid: u32,
    pub is_my_squad: bool,
    pub competition_name: String,
    /// Human description of the peer group, e.g. `"AMR in LaLiga EA Sports"` or `"Wingers in Paris Saint-Germain"`.
    pub cohort_label: String,
    pub sample_size: i64,
    /// Active projection mode: `"now"`, `"forecast"`, or `"pa"`.
    pub mode: String,
    pub has_forecast: bool,
    pub has_pa: bool,
    pub current_ca: i64,
    pub forecast_ca: Option<i64>,
    pub potential_pa: i64,
    /// Active role & position used to pick key/preferable attributes, e.g. `"Inside Forward (AMR)"`.
    pub role_label: Option<String>,
    pub role_name: Option<String>,
    pub role_position: Option<String>,
    /// Playable roles for this player (sorted by score desc) so the user can switch roles in Vs. League.
    pub available_roles: Vec<VsLeagueRoleOption>,
    pub leagues: Vec<LeagueOption>,
    pub summary: Vec<LeagueMetric>,
    pub attributes: Vec<LeagueMetric>,
    /// Personality (8) and Hidden (5, excluding feet) attributes benchmarked against the same peer cohort.
    pub personality_hidden: Vec<LeagueMetric>,
    /// 8-axis FM octagon averages (player, selected league peers, and optionally the other league's peers).
    pub radar: Vec<RadarAxis>,
}

const OUTFIELD_RADAR: &[(&str, &str, &[&str])] = &[
    ("defending", "Defending", &["marking", "tackling", "positioning"]),
    ("physical", "Physical", &["agility", "balance", "stamina", "strength"]),
    ("speed", "Speed", &["acceleration", "pace"]),
    ("vision", "Vision", &["flair", "passing", "vision"]),
    ("attacking", "Attacking", &["crossing", "finishing", "long_shots", "off_the_ball"]),
    ("technical", "Technical", &["dribbling", "first_touch", "technique"]),
    ("aerial", "Aerial", &["heading", "jumping_reach"]),
    ("mental", "Mental", &["anticipation", "bravery", "composure", "concentration", "decisions", "determination", "teamwork", "work_rate"]),
];

const GK_RADAR: &[(&str, &str, &[&str])] = &[
    ("shot_stopping", "Shot Stopping", &["reflexes", "one_on_ones", "handling"]),
    ("physical", "Physical", &["agility", "balance", "strength"]),
    ("speed", "Speed", &["acceleration", "pace"]),
    ("distribution", "Distribution", &["kicking", "throwing", "passing", "first_touch"]),
    ("communication", "Communication", &["communication", "leadership"]),
    ("sweeping", "Sweeping", &["rushing_out", "punching"]),
    ("aerial", "Aerial", &["aerial_reach", "command_of_area", "jumping_reach"]),
    ("mental", "Mental", &["anticipation", "composure", "concentration", "decisions", "positioning"]),
];

/// Broader position group fallback when a league has fewer than 5 first-team players at the exact `best_position`.
fn position_group(pos: &str) -> (&'static str, &'static [&'static str]) {
    match pos {
        "GK" => ("Goalkeepers", &["GK"]),
        "DC" => ("Centre-Backs", &["DC"]),
        "DL" | "DR" | "WBL" | "WBR" => ("Full-Backs", &["DL", "DR", "WBL", "WBR"]),
        "DM" | "MC" | "AMC" => ("Central Midfielders", &["DM", "MC", "AMC"]),
        "ML" | "MR" | "AML" | "AMR" => ("Wingers", &["ML", "MR", "AML", "AMR"]),
        "ST" => ("Strikers", &["ST"]),
        _ => ("Outfielders", &["DL", "DC", "DR", "WBL", "DM", "WBR", "ML", "MC", "MR", "AML", "AMC", "AMR", "ST"]),
    }
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

const HIDDEN_ATTRS: &[(&str, bool)] = &[
    ("consistency", false),
    ("important_matches", false),
    ("versatility", false),
    ("dirtiness", true),
    ("injury_proneness", true),
];

const PERSONALITY_ATTRS: &[(&str, bool)] = &[
    ("adaptability", false),
    ("ambition", false),
    ("loyalty", false),
    ("pressure", false),
    ("professionalism", false),
    ("sportsmanship", false),
    ("temperament", false),
    ("controversy", true),
];

/// Computes `top_pct` (`1..=100`): percentage of peers strictly better than `val` plus half of ties, clamped to `1..=100`.
fn top_percent(val: f64, peers: &[f64]) -> i64 {
    if peers.is_empty() {
        return 50;
    }
    let better = peers.iter().filter(|&&x| x > val + 1e-9).count() as f64;
    let equal = peers.iter().filter(|&&x| (x - val).abs() <= 1e-9).count() as f64;
    let rank_frac = (better + 0.5 * equal) / (peers.len() as f64);
    (rank_frac * 100.0).ceil().clamp(1.0, 100.0) as i64
}

/// Inverted `top_pct` for lower-is-better attributes (e.g. Injury Proneness, Dirtiness, Controversy).
fn top_percent_low(val: f64, peers: &[f64]) -> i64 {
    if peers.is_empty() {
        return 50;
    }
    let better = peers.iter().filter(|&&x| x < val - 1e-9).count() as f64;
    let equal = peers.iter().filter(|&&x| (x - val).abs() <= 1e-9).count() as f64;
    let rank_frac = (better + 0.5 * equal) / (peers.len() as f64);
    (rank_frac * 100.0).ceil().clamp(1.0, 100.0) as i64
}

fn mean(vals: &[f64]) -> f64 {
    if vals.is_empty() {
        return 0.0;
    }
    vals.iter().sum::<f64>() / (vals.len() as f64)
}

fn make_metric(
    key: impl Into<String>,
    label: impl Into<String>,
    kind: &str,
    emphasis: &str,
    value: f64,
    peers: &[f64],
    max_scale: f64,
) -> LeagueMetric {
    let avg = mean(peers);
    let (top_pct, better) = if kind == "attr_low" {
        (top_percent_low(value, peers), peers.iter().filter(|&&x| x < value - 1e-9).count() as i64)
    } else {
        (top_percent(value, peers), peers.iter().filter(|&&x| x > value + 1e-9).count() as i64)
    };
    let rank = better + 1;
    let total = (peers.len() as i64).max(rank);
    LeagueMetric {
        key: key.into(),
        label: label.into(),
        kind: kind.into(),
        emphasis: emphasis.into(),
        value: round1(value),
        league_avg: round1(avg),
        delta: round1(value - avg),
        top_pct,
        rank,
        total,
        max_scale,
    }
}

impl Store {
    /// Benchmarks one player against first-team positional peers in his own league, the manager's league, or the manager's squad.
    pub fn player_vs_league(
        &self,
        uid: u32,
        requested_comp: Option<u32>,
        my_squad: bool,
        requested_role: Option<(&str, &str)>,
        mode: Option<&str>,
    ) -> Result<Option<PlayerVsLeague>> {
        let player_row = self
            .conn
            .query_row(
                "SELECT pe.is_female, pl.current_ability, pl.potential_ability, pl.best_position,
                        co.club_uid, co.weekly_wage
                 FROM person pe
                 JOIN player pl ON pl.person_uid = pe.person_uid
                 LEFT JOIN contract co ON co.person_uid = pe.person_uid
                 WHERE pe.person_uid = ?1",
                params![uid],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)? != 0,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                        r.get::<_, Option<String>>(3)?,
                        r.get::<_, Option<u32>>(4)?,
                        r.get::<_, Option<i64>>(5)?,
                    ))
                },
            )
            .optional()?;
        let Some((is_female, ca, pa, best_position, club_uid, wage)) = player_row else {
            return Ok(None);
        };

        let comp_for_club = |cid: u32| -> Result<Option<(u32, String)>> {
            Ok(self
                .conn
                .query_row(
                    "SELECT comp.competition_uid, comp.name
                     FROM team t
                     JOIN competition comp ON comp.competition_uid = t.competition_uid
                     WHERE t.club_uid = ?1 AND t.team_type = 0
                     ORDER BY t.reputation DESC NULLS LAST, t.team_id ASC
                     LIMIT 1",
                    params![cid],
                    |r| Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?)),
                )
                .optional()?)
        };

        let player_comp = match club_uid {
            Some(cid) => comp_for_club(cid)?,
            None => None,
        };
        let my_club_uid: Option<u32> = self
            .conn
            .query_row(
                "SELECT my_club_uid FROM scan WHERE status = 'complete' ORDER BY scan_id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        let my_comp = match my_club_uid {
            Some(cid) => comp_for_club(cid)?,
            None => None,
        };

        let my_club_name: Option<String> = match my_club_uid {
            Some(cid) => self
                .conn
                .query_row("SELECT name FROM club WHERE club_uid = ?1", params![cid], |r| r.get(0))
                .optional()?,
            None => None,
        };

        // Build available benchmark choices (Player's League, My League, My Squad)
        let mut leagues: Vec<LeagueOption> = Vec::new();
        if let Some((cid, name)) = &player_comp {
            let same = my_comp.as_ref().is_some_and(|(mc, _)| mc == cid);
            leagues.push(LeagueOption {
                competition_uid: *cid,
                club_uid: None,
                name: name.clone(),
                is_player_league: true,
                is_my_club_league: same,
                is_my_squad: false,
            });
        }
        if let Some((cid, name)) = &my_comp {
            if !leagues.iter().any(|l| !l.is_my_squad && l.competition_uid == *cid) {
                leagues.push(LeagueOption {
                    competition_uid: *cid,
                    club_uid: None,
                    name: name.clone(),
                    is_player_league: false,
                    is_my_club_league: true,
                    is_my_squad: false,
                });
            }
        }
        if let (Some(mc), Some(mc_name)) = (my_club_uid, my_club_name) {
            leagues.push(LeagueOption {
                competition_uid: 0,
                club_uid: Some(mc),
                name: mc_name,
                is_player_league: false,
                is_my_club_league: false,
                is_my_squad: true,
            });
        }
        if leagues.is_empty() {
            return Ok(None);
        }

        let selected = if my_squad {
            leagues.iter().find(|l| l.is_my_squad).unwrap_or(&leagues[0]).clone()
        } else {
            requested_comp
                .and_then(|req| leagues.iter().find(|l| !l.is_my_squad && l.competition_uid == req))
                .unwrap_or(&leagues[0])
                .clone()
        };

        // Player's attributes & positions (with optional Forecast / PA projection from player_profile)
        let prof = self.player_profile(uid)?;
        let has_forecast = prof.as_ref().and_then(|p| p.at_forecast.as_ref()).is_some();
        let has_pa = prof.as_ref().and_then(|p| p.at_pa.as_ref()).is_some();
        let forecast_ca = prof.as_ref().and_then(|p| p.at_forecast.as_ref()).map(|f| f.target);

        let mut attr_st = self.conn.prepare(
            "SELECT a.name, pa.value FROM player_attribute pa
             JOIN attribute a ON a.attribute_id = pa.attribute_id
             WHERE pa.person_uid = ?1",
        )?;
        let mut player_attrs: HashMap<String, f64> = attr_st
            .query_map(params![uid], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as f64)))?
            .collect::<rusqlite::Result<_>>()?;

        let (active_mode, active_ca) = match mode {
            Some("forecast") => {
                if let Some(proj) = prof.as_ref().and_then(|p| p.at_forecast.as_ref()) {
                    for pv in &proj.attributes {
                        player_attrs.insert(pv.name.clone(), pv.value as f64);
                    }
                    ("forecast".to_string(), proj.target)
                } else {
                    ("now".to_string(), ca)
                }
            }
            Some("pa") => {
                if let Some(proj) = prof.as_ref().and_then(|p| p.at_pa.as_ref()) {
                    for pv in &proj.attributes {
                        player_attrs.insert(pv.name.clone(), pv.value as f64);
                    }
                    ("pa".to_string(), proj.target)
                } else {
                    ("now".to_string(), ca)
                }
            }
            _ => ("now".to_string(), ca),
        };

        let mut pos_st = self
            .conn
            .prepare("SELECT position, rating FROM player_position WHERE person_uid = ?1")?;
        let player_positions: HashMap<String, i64> = pos_st
            .query_map(params![uid], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
            .collect::<rusqlite::Result<_>>()?;

        let rated_roles = roles::rate(&player_attrs, &player_positions);
        let mut available_roles: Vec<VsLeagueRoleOption> = Vec::new();
        if let Some(ref rr) = rated_roles {
            for pos in &rr.positions {
                for r in &pos.roles {
                    available_roles.push(VsLeagueRoleOption {
                        role: r.name.clone(),
                        position: pos.position.clone(),
                        score: r.score,
                    });
                }
            }
            available_roles.sort_by(|a, b| {
                b.score
                    .partial_cmp(&a.score)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.role.cmp(&b.role))
            });
            available_roles.truncate(5);
        }

        // Resolve requested (role, position) if valid for this player, else fall back to best role
        let active_role_pair = requested_role.and_then(|(req_role, req_pos)| {
            rated_roles.as_ref().and_then(|rr| {
                rr.positions.iter().find(|p| p.position == req_pos).and_then(|p| {
                    p.roles
                        .iter()
                        .find(|r| r.name == req_role)
                        .map(|r| (r.name.clone(), p.position.clone(), r.score, r.clone()))
                })
            })
        });
        let (active_role_name, active_role_pos, active_role_score, active_role_rating) =
            if let Some((name, pos, score, rating)) = active_role_pair {
                (Some(name), Some(pos), Some(score), Some(rating))
            } else if let Some(ref rr) = rated_roles {
                let rating = rr
                    .positions
                    .iter()
                    .find(|p| p.position == rr.best.position)
                    .and_then(|p| p.roles.iter().find(|r| r.name == rr.best.name))
                    .cloned();
                (
                    Some(rr.best.name.clone()),
                    Some(rr.best.position.clone()),
                    Some(rr.best.score),
                    rating,
                )
            } else {
                (None, None, None, None)
            };
        let role_label = match (&active_role_name, &active_role_pos) {
            (Some(n), Some(p)) => Some(format!("{n} ({p})")),
            _ => None,
        };
        let target_position = active_role_pos.as_deref().or(best_position.as_deref());

        // Fetch all first-team players of the same gender in the selected league or manager's squad
        let (peer_sql, peer_filter_id) = if selected.is_my_squad {
            (
                "SELECT DISTINCT pl.person_uid, pl.current_ability, pl.potential_ability, pl.best_position, co.weekly_wage
                 FROM team t
                 JOIN contract co ON co.team_id = t.team_id
                 JOIN person pe ON pe.person_uid = co.person_uid
                 JOIN player pl ON pl.person_uid = pe.person_uid
                 WHERE t.club_uid = ?1 AND t.team_type = 0 AND pe.is_female = ?2",
                selected.club_uid.unwrap_or(0),
            )
        } else {
            (
                "SELECT DISTINCT pl.person_uid, pl.current_ability, pl.potential_ability, pl.best_position, co.weekly_wage
                 FROM team t
                 JOIN contract co ON co.team_id = t.team_id
                 JOIN person pe ON pe.person_uid = co.person_uid
                 JOIN player pl ON pl.person_uid = pe.person_uid
                 WHERE t.competition_uid = ?1 AND t.team_type = 0 AND pe.is_female = ?2",
                selected.competition_uid,
            )
        };
        let mut peer_st = self.conn.prepare(peer_sql)?;
        let all_peers: Vec<(u32, i64, i64, Option<String>, Option<i64>)> = peer_st
            .query_map(params![peer_filter_id, is_female as i64], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        if all_peers.is_empty() {
            return Ok(None);
        }

        // Narrow to exact target_position when >= min_peers, else position group, else all first-team players
        let min_peers = if selected.is_my_squad { 2 } else { 5 };
        let (peers, cohort_label) = if let Some(pos) = target_position {
            let exact: Vec<_> = all_peers.iter().filter(|p| p.3.as_deref() == Some(pos)).cloned().collect();
            if exact.len() >= min_peers {
                (exact, format!("{pos} in {}", selected.name))
            } else {
                let (grp_name, grp_positions) = position_group(pos);
                let grouped: Vec<_> = all_peers
                    .iter()
                    .filter(|p| p.3.as_deref().is_some_and(|bp| grp_positions.contains(&bp)))
                    .cloned()
                    .collect();
                if grouped.len() >= min_peers {
                    (grouped, format!("{grp_name} in {}", selected.name))
                } else {
                    (all_peers, format!("Players in {}", selected.name))
                }
            }
        } else {
            (all_peers, format!("Players in {}", selected.name))
        };

        let sample_size = peers.len() as i64;
        let peer_uids: HashSet<u32> = peers.iter().map(|p| p.0).collect();

        // Summary metrics: CA (or Forecast/PA projected CA), PA, Active Role, Wage
        let peer_cas: Vec<f64> = peers.iter().map(|p| p.1 as f64).collect();
        let peer_pas: Vec<f64> = peers.iter().map(|p| p.2 as f64).collect();
        let ca_label = match active_mode.as_str() {
            "forecast" => "3Y Forecast CA",
            "pa" => "Projected Ability (PA)",
            _ => "Current Ability (CA)",
        };
        let mut summary = vec![
            make_metric("ca", ca_label, "ability", "summary", active_ca as f64, &peer_cas, 200.0),
            make_metric("pa", "Potential Ability (PA)", "ability", "summary", pa as f64, &peer_pas, 200.0),
        ];

        if let (Some(r_name), Some(r_pos), Some(r_score)) = (&active_role_name, &active_role_pos, active_role_score) {
            let mut role_st = self.conn.prepare(
                "SELECT pr.person_uid, pr.score
                 FROM player_role pr
                 WHERE pr.role = ?1 AND pr.position = ?2",
            )?;
            let peer_roles: Vec<f64> = role_st
                .query_map(params![r_name, r_pos], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, f64>(1)?)))?
                .filter_map(|r| r.ok())
                .filter(|(puid, _)| peer_uids.contains(puid))
                .map(|(_, s)| s)
                .collect();
            if !peer_roles.is_empty() {
                summary.push(make_metric(
                    "best_role",
                    format!("{r_name} ({r_pos})"),
                    "role",
                    "summary",
                    r_score,
                    &peer_roles,
                    20.0,
                ));
            }
        }

        if let Some(w) = wage {
            let peer_wages: Vec<f64> = peers.iter().filter_map(|p| p.4.map(|v| v as f64)).collect();
            if peer_wages.len() >= 3 {
                let max_w = peer_wages.iter().copied().fold(w as f64, f64::max).max(1.0);
                summary.push(make_metric("wage", "Weekly Wage", "wage", "summary", w as f64, &peer_wages, max_w));
            }
        }

        // Key & preferable role attributes + 8-axis radar averages
        let is_gk = target_position == Some("GK");
        let radar_spec = if is_gk { GK_RADAR } else { OUTFIELD_RADAR };

        let mut wanted_attrs: Vec<(String, &'static str)> = Vec::new();
        if let Some(ref rr) = active_role_rating {
            for k in &rr.key {
                wanted_attrs.push((k.clone(), "key"));
            }
            for k in &rr.preferable {
                if !wanted_attrs.iter().any(|(x, _)| x == k) {
                    wanted_attrs.push((k.clone(), "preferable"));
                }
            }
        }

        let mut wanted_set: HashSet<&str> = wanted_attrs.iter().map(|(k, _)| k.as_str()).collect();
        for (_, _, keys) in radar_spec {
            for k in *keys {
                wanted_set.insert(*k);
            }
        }
        for &(k, _) in HIDDEN_ATTRS {
            wanted_set.insert(k);
        }

        let mut peer_attr_vals: HashMap<String, Vec<f64>> = HashMap::new();
        {
            let (attr_sql, filter_id) = if selected.is_my_squad {
                (
                    "SELECT pa.person_uid, a.name, pa.value
                     FROM team t
                     JOIN contract co ON co.team_id = t.team_id
                     JOIN player_attribute pa ON pa.person_uid = co.person_uid
                     JOIN attribute a ON a.attribute_id = pa.attribute_id
                     WHERE t.club_uid = ?1 AND t.team_type = 0",
                    selected.club_uid.unwrap_or(0),
                )
            } else {
                (
                    "SELECT pa.person_uid, a.name, pa.value
                     FROM team t
                     JOIN contract co ON co.team_id = t.team_id
                     JOIN player_attribute pa ON pa.person_uid = co.person_uid
                     JOIN attribute a ON a.attribute_id = pa.attribute_id
                     WHERE t.competition_uid = ?1 AND t.team_type = 0",
                    selected.competition_uid,
                )
            };
            let mut st = self.conn.prepare(attr_sql)?;
            let rows = st.query_map(params![filter_id], |r| {
                Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)? as f64))
            })?;
            for row in rows {
                let (puid, name, val) = row?;
                if peer_uids.contains(&puid) && wanted_set.contains(name.as_str()) {
                    peer_attr_vals.entry(name).or_default().push(val);
                }
            }
        }

        let mut attributes = Vec::new();
        for (attr_key, emphasis) in &wanted_attrs {
            let Some(&val) = player_attrs.get(attr_key) else { continue };
            let Some(pvals) = peer_attr_vals.get(attr_key) else { continue };
            if pvals.is_empty() {
                continue;
            }
            attributes.push(make_metric(attr_key, attr_key, "attr", emphasis, val, pvals, 20.0));
        }
        // Key attributes first (by highest delta), then preferable attributes (by highest delta)
        attributes.sort_by(|a, b| {
            let rank = |e: &str| if e == "key" { 0 } else { 1 };
            rank(&a.emphasis)
                .cmp(&rank(&b.emphasis))
                .then_with(|| b.delta.partial_cmp(&a.delta).unwrap_or(std::cmp::Ordering::Equal))
        });

        // Personality (8 columns on person) + Hidden (5 attributes in player_attribute, excluding feet)
        let mut personality_hidden = Vec::new();
        {
            let target_pers: Option<[Option<i64>; 8]> = self
                .conn
                .query_row(
                    "SELECT adaptability, ambition, loyalty, pressure,
                            professionalism, sportsmanship, temperament, controversy
                     FROM person WHERE person_uid = ?1",
                    params![uid],
                    |r| {
                        Ok([
                            r.get(0)?,
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            r.get(4)?,
                            r.get(5)?,
                            r.get(6)?,
                            r.get(7)?,
                        ])
                    },
                )
                .optional()?;

            if let Some(tp) = target_pers {
                let mut peer_pers: [Vec<f64>; 8] = Default::default();
                let (pers_sql, pers_filter) = if selected.is_my_squad {
                    (
                        "SELECT DISTINCT pe.person_uid, pe.adaptability, pe.ambition, pe.loyalty, pe.pressure,
                                         pe.professionalism, pe.sportsmanship, pe.temperament, pe.controversy
                         FROM team t
                         JOIN contract co ON co.team_id = t.team_id
                         JOIN person pe ON pe.person_uid = co.person_uid
                         WHERE t.club_uid = ?1 AND t.team_type = 0",
                        selected.club_uid.unwrap_or(0),
                    )
                } else {
                    (
                        "SELECT DISTINCT pe.person_uid, pe.adaptability, pe.ambition, pe.loyalty, pe.pressure,
                                         pe.professionalism, pe.sportsmanship, pe.temperament, pe.controversy
                         FROM team t
                         JOIN contract co ON co.team_id = t.team_id
                         JOIN person pe ON pe.person_uid = co.person_uid
                         WHERE t.competition_uid = ?1 AND t.team_type = 0",
                        selected.competition_uid,
                    )
                };
                let mut st = self.conn.prepare(pers_sql)?;
                let rows = st.query_map(params![pers_filter], |r| {
                    Ok((
                        r.get::<_, u32>(0)?,
                        [
                            r.get::<_, Option<i64>>(1)?,
                            r.get::<_, Option<i64>>(2)?,
                            r.get::<_, Option<i64>>(3)?,
                            r.get::<_, Option<i64>>(4)?,
                            r.get::<_, Option<i64>>(5)?,
                            r.get::<_, Option<i64>>(6)?,
                            r.get::<_, Option<i64>>(7)?,
                            r.get::<_, Option<i64>>(8)?,
                        ],
                    ))
                })?;
                for row in rows {
                    let (puid, vals) = row?;
                    if peer_uids.contains(&puid) {
                        for (i, v) in vals.into_iter().enumerate() {
                            if let Some(n) = v {
                                peer_pers[i].push(n as f64);
                            }
                        }
                    }
                }
                for (i, &(key, lower_better)) in PERSONALITY_ATTRS.iter().enumerate() {
                    if let Some(val) = tp[i] {
                        if !peer_pers[i].is_empty() {
                            let kind = if lower_better { "attr_low" } else { "attr" };
                            personality_hidden.push(make_metric(
                                key,
                                key,
                                kind,
                                "personality",
                                val as f64,
                                &peer_pers[i],
                                20.0,
                            ));
                        }
                    }
                }
            }

            for &(key, lower_better) in HIDDEN_ATTRS {
                let Some(&val) = player_attrs.get(key) else { continue };
                let Some(pvals) = peer_attr_vals.get(key) else { continue };
                if pvals.is_empty() {
                    continue;
                }
                let kind = if lower_better { "attr_low" } else { "attr" };
                personality_hidden.push(make_metric(key, key, kind, "hidden", val, pvals, 20.0));
            }
        }

        // Optional second league radar averages for overlay comparison (when viewing My Squad, overlay My League)
        let other_comp_uid = if selected.is_my_squad {
            leagues
                .iter()
                .find(|l| !l.is_my_squad && l.is_my_club_league)
                .or_else(|| leagues.iter().find(|l| !l.is_my_squad))
                .map(|l| l.competition_uid)
        } else {
            leagues
                .iter()
                .find(|l| !l.is_my_squad && l.competition_uid != selected.competition_uid)
                .map(|l| l.competition_uid)
        };
        let other_league_attr_vals: Option<HashMap<String, Vec<f64>>> = match other_comp_uid {
            Some(other_cid) => {
                let mut other_peer_st = self.conn.prepare(
                    "SELECT DISTINCT pl.person_uid, pl.best_position
                     FROM team t
                     JOIN contract co ON co.team_id = t.team_id
                     JOIN person pe ON pe.person_uid = co.person_uid
                     JOIN player pl ON pl.person_uid = pe.person_uid
                     WHERE t.competition_uid = ?1 AND t.team_type = 0 AND pe.is_female = ?2",
                )?;
                let other_all: Vec<(u32, Option<String>)> = other_peer_st
                    .query_map(params![other_cid, is_female as i64], |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<_>>()?;
                let other_uids: HashSet<u32> = if let Some(pos) = target_position {
                    let exact: Vec<u32> = other_all.iter().filter(|p| p.1.as_deref() == Some(pos)).map(|p| p.0).collect();
                    if exact.len() >= 5 {
                        exact.into_iter().collect()
                    } else {
                        let (_, grp_positions) = position_group(pos);
                        let grouped: Vec<u32> = other_all
                            .iter()
                            .filter(|p| p.1.as_deref().is_some_and(|bp| grp_positions.contains(&bp)))
                            .map(|p| p.0)
                            .collect();
                        if grouped.len() >= 5 {
                            grouped.into_iter().collect()
                        } else {
                            other_all.into_iter().map(|p| p.0).collect()
                        }
                    }
                } else {
                    other_all.into_iter().map(|p| p.0).collect()
                };
                if other_uids.is_empty() {
                    None
                } else {
                    let mut map: HashMap<String, Vec<f64>> = HashMap::new();
                    let mut st = self.conn.prepare(
                        "SELECT pa.person_uid, a.name, pa.value
                         FROM team t
                         JOIN contract co ON co.team_id = t.team_id
                         JOIN player_attribute pa ON pa.person_uid = co.person_uid
                         JOIN attribute a ON a.attribute_id = pa.attribute_id
                         WHERE t.competition_uid = ?1 AND t.team_type = 0",
                    )?;
                    let rows = st.query_map(params![other_cid], |r| {
                        Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)? as f64))
                    })?;
                    for row in rows {
                        let (puid, name, val) = row?;
                        if other_uids.contains(&puid) && wanted_set.contains(name.as_str()) {
                            map.entry(name).or_default().push(val);
                        }
                    }
                    Some(map)
                }
            }
            None => None,
        };

        let axis_avg = |keys: &[&str], map: &HashMap<String, Vec<f64>>| -> Option<f64> {
            let mut sum = 0.0;
            let mut n = 0usize;
            for k in keys {
                if let Some(vals) = map.get(*k) {
                    if !vals.is_empty() {
                        sum += mean(vals);
                        n += 1;
                    }
                }
            }
            if n == 0 { None } else { Some(round1(sum / n as f64)) }
        };

        let radar: Vec<RadarAxis> = radar_spec
            .iter()
            .filter_map(|(key, label, keys)| {
                let p_vals: Vec<f64> = keys.iter().filter_map(|k| player_attrs.get(*k).copied()).collect();
                if p_vals.is_empty() {
                    return None;
                }
                let league_avg = axis_avg(keys, &peer_attr_vals)?;
                let other_league_avg = other_league_attr_vals.as_ref().and_then(|m| axis_avg(keys, m));
                Some(RadarAxis {
                    key: (*key).into(),
                    label: (*label).into(),
                    player: round1(mean(&p_vals)),
                    league_avg,
                    other_league_avg,
                })
            })
            .collect();

        Ok(Some(PlayerVsLeague {
            competition_uid: selected.competition_uid,
            is_my_squad: selected.is_my_squad,
            competition_name: selected.name,
            cohort_label,
            sample_size,
            mode: active_mode,
            has_forecast,
            has_pa,
            current_ca: ca,
            forecast_ca,
            potential_pa: pa,
            role_label,
            role_name: active_role_name,
            role_position: active_role_pos,
            available_roles,
            leagues,
            summary,
            attributes,
            personality_hidden,
            radar,
        }))
    }
}
