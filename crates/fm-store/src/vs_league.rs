//! Player "Vs. League" benchmarking: compares a player's CA, PA, best role score, wage, and key/preferable
//! role attributes against first-team positional peers in his own division or the manager's club's division.

use std::collections::{HashMap, HashSet};

use rusqlite::{OptionalExtension, params};
use serde::Serialize;

use crate::{Result, Store, roles};

/// One league the user can benchmark this player against (his current division and/or the manager's division).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LeagueOption {
    pub competition_uid: u32,
    pub name: String,
    pub is_player_league: bool,
    pub is_my_club_league: bool,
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
    /// Upper bound of the bar chart (200 for CA/PA, 20 for role/attributes, peer max for wage).
    pub max_scale: f64,
}

/// Full "Vs. League" comparison payload for one player and one selected competition.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlayerVsLeague {
    pub competition_uid: u32,
    pub competition_name: String,
    /// Human description of the peer group, e.g. `"AMR in LaLiga EA Sports"` or `"Wingers in Premier League"`.
    pub cohort_label: String,
    pub sample_size: i64,
    /// Player's best role & position used to pick key/preferable attributes, e.g. `"Inside Forward (AMR)"`.
    pub role_label: Option<String>,
    pub leagues: Vec<LeagueOption>,
    pub summary: Vec<LeagueMetric>,
    pub attributes: Vec<LeagueMetric>,
}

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
    LeagueMetric {
        key: key.into(),
        label: label.into(),
        kind: kind.into(),
        emphasis: emphasis.into(),
        value: round1(value),
        league_avg: round1(avg),
        delta: round1(value - avg),
        top_pct: top_percent(value, peers),
        max_scale,
    }
}

impl Store {
    /// Benchmarks one player against first-team positional peers in his own league or the manager's club's league.
    pub fn player_vs_league(&self, uid: u32, requested_comp: Option<u32>) -> Result<Option<PlayerVsLeague>> {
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

        // Build available league choices (deduplicated when player is already in my club's league)
        let mut leagues: Vec<LeagueOption> = Vec::new();
        if let Some((cid, name)) = &player_comp {
            let same = my_comp.as_ref().is_some_and(|(mc, _)| mc == cid);
            leagues.push(LeagueOption {
                competition_uid: *cid,
                name: name.clone(),
                is_player_league: true,
                is_my_club_league: same,
            });
        }
        if let Some((cid, name)) = &my_comp {
            if !leagues.iter().any(|l| l.competition_uid == *cid) {
                leagues.push(LeagueOption {
                    competition_uid: *cid,
                    name: name.clone(),
                    is_player_league: false,
                    is_my_club_league: true,
                });
            }
        }
        if leagues.is_empty() {
            return Ok(None);
        }

        let selected = requested_comp
            .and_then(|req| leagues.iter().find(|l| l.competition_uid == req))
            .unwrap_or(&leagues[0])
            .clone();

        // Player's attributes & positions -> best role and its key/preferable attributes
        let mut attr_st = self.conn.prepare(
            "SELECT a.name, pa.value FROM player_attribute pa
             JOIN attribute a ON a.attribute_id = pa.attribute_id
             WHERE pa.person_uid = ?1",
        )?;
        let player_attrs: HashMap<String, f64> = attr_st
            .query_map(params![uid], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as f64)))?
            .collect::<rusqlite::Result<_>>()?;

        let mut pos_st = self
            .conn
            .prepare("SELECT position, rating FROM player_position WHERE person_uid = ?1")?;
        let player_positions: HashMap<String, i64> = pos_st
            .query_map(params![uid], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
            .collect::<rusqlite::Result<_>>()?;

        let rated_roles = roles::rate(&player_attrs, &player_positions);
        let best_role = rated_roles.as_ref().map(|r| r.best.clone());
        let best_role_rating = rated_roles.as_ref().and_then(|r| {
            r.positions
                .iter()
                .find(|p| p.position == r.best.position)
                .and_then(|p| p.roles.iter().find(|rr| rr.name == r.best.name))
                .cloned()
        });
        let role_label = best_role.as_ref().map(|b| format!("{} ({})", b.name, b.position));

        // Fetch all first-team players of the same gender in the selected competition
        let mut peer_st = self.conn.prepare(
            "SELECT DISTINCT pl.person_uid, pl.current_ability, pl.potential_ability, pl.best_position, co.weekly_wage
             FROM team t
             JOIN contract co ON co.team_id = t.team_id
             JOIN person pe ON pe.person_uid = co.person_uid
             JOIN player pl ON pl.person_uid = pe.person_uid
             WHERE t.competition_uid = ?1 AND t.team_type = 0 AND pe.is_female = ?2",
        )?;
        let all_peers: Vec<(u32, i64, i64, Option<String>, Option<i64>)> = peer_st
            .query_map(params![selected.competition_uid, is_female as i64], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        if all_peers.is_empty() {
            return Ok(None);
        }

        // Narrow to exact best_position when >= 5 peers, else position group, else all first-team players
        let (peers, cohort_label) = if let Some(ref pos) = best_position {
            let exact: Vec<_> = all_peers.iter().filter(|p| p.3.as_deref() == Some(pos.as_str())).cloned().collect();
            if exact.len() >= 5 {
                (exact, format!("{pos} in {}", selected.name))
            } else {
                let (grp_name, grp_positions) = position_group(pos);
                let grouped: Vec<_> = all_peers
                    .iter()
                    .filter(|p| p.3.as_deref().is_some_and(|bp| grp_positions.contains(&bp)))
                    .cloned()
                    .collect();
                if grouped.len() >= 5 {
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

        // Summary metrics: CA, PA, Best Role, Wage
        let peer_cas: Vec<f64> = peers.iter().map(|p| p.1 as f64).collect();
        let peer_pas: Vec<f64> = peers.iter().map(|p| p.2 as f64).collect();
        let mut summary = vec![
            make_metric("ca", "Current Ability (CA)", "ability", "summary", ca as f64, &peer_cas, 200.0),
            make_metric("pa", "Potential Ability (PA)", "ability", "summary", pa as f64, &peer_pas, 200.0),
        ];

        if let Some(ref br) = best_role {
            let mut role_st = self.conn.prepare(
                "SELECT pr.person_uid, pr.score
                 FROM player_role pr
                 WHERE pr.role = ?1 AND pr.position = ?2",
            )?;
            let peer_roles: Vec<f64> = role_st
                .query_map(params![&br.name, &br.position], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, f64>(1)?)))?
                .filter_map(|r| r.ok())
                .filter(|(puid, _)| peer_uids.contains(puid))
                .map(|(_, s)| s)
                .collect();
            if !peer_roles.is_empty() {
                summary.push(make_metric(
                    "best_role",
                    format!("{} ({})", br.name, br.position),
                    "role",
                    "summary",
                    br.score,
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

        // Key & preferable role attributes
        let mut wanted_attrs: Vec<(String, &'static str)> = Vec::new();
        if let Some(ref rr) = best_role_rating {
            for k in &rr.key {
                wanted_attrs.push((k.clone(), "key"));
            }
            for k in &rr.preferable {
                if !wanted_attrs.iter().any(|(x, _)| x == k) {
                    wanted_attrs.push((k.clone(), "preferable"));
                }
            }
        }

        let mut attributes = Vec::new();
        if !wanted_attrs.is_empty() {
            let mut peer_attr_vals: HashMap<String, Vec<f64>> = HashMap::new();
            let mut st = self.conn.prepare(
                "SELECT pa.person_uid, a.name, pa.value
                 FROM team t
                 JOIN contract co ON co.team_id = t.team_id
                 JOIN player_attribute pa ON pa.person_uid = co.person_uid
                 JOIN attribute a ON a.attribute_id = pa.attribute_id
                 WHERE t.competition_uid = ?1 AND t.team_type = 0",
            )?;
            let rows = st.query_map(params![selected.competition_uid], |r| {
                Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)? as f64))
            })?;
            let wanted_set: HashSet<&str> = wanted_attrs.iter().map(|(k, _)| k.as_str()).collect();
            for row in rows {
                let (puid, name, val) = row?;
                if peer_uids.contains(&puid) && wanted_set.contains(name.as_str()) {
                    peer_attr_vals.entry(name).or_default().push(val);
                }
            }

            for (attr_key, emphasis) in wanted_attrs {
                let Some(&val) = player_attrs.get(&attr_key) else { continue };
                let Some(pvals) = peer_attr_vals.get(&attr_key) else { continue };
                if pvals.is_empty() {
                    continue;
                }
                attributes.push(make_metric(&attr_key, &attr_key, "attr", emphasis, val, pvals, 20.0));
            }
            // Key attributes first (by highest delta), then preferable attributes (by highest delta)
            attributes.sort_by(|a, b| {
                let rank = |e: &str| if e == "key" { 0 } else { 1 };
                rank(&a.emphasis)
                    .cmp(&rank(&b.emphasis))
                    .then_with(|| b.delta.partial_cmp(&a.delta).unwrap_or(std::cmp::Ordering::Equal))
            });
        }

        Ok(Some(PlayerVsLeague {
            competition_uid: selected.competition_uid,
            competition_name: selected.name,
            cohort_label,
            sample_size,
            role_label,
            leagues,
            summary,
            attributes,
        }))
    }
}
