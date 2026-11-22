//! In-possession role ratings: how well a player's attributes fit each role at each position he can
//! play. The data and the formula's numbers are `roles/fm27.json`, embedded at build time; the
//! evidence behind them is in that file's `scoring._note` (a fit to the order FM27 lists roles in).
//!
//! For one role at one position:
//!
//! ```text
//! raw = (key * sum(key attributes) + preferable * sum(preferable attributes)
//!        + unnecessary * sum(unnecessary attributes)) / (key * #key + preferable * #preferable)
//!       + per_point * (familiarity - full)
//! ```
//!
//! where `familiarity` is his rating at the position, or at the role's `moves_to` position if that is
//! higher. Roles are listed only at positions rated `min_position_rating` or more. When `scoring.calibration`
//! is present, `raw` is mapped per position group onto FM's CA-equivalent 1-20 scale (`(raw - intercept) / slope`)
//! with a smooth soft cap above `soft_cap_start` toward `max` (20.0). Because the mapping is strictly
//! monotonic per position, within-position role order is unchanged while removing the 200-CA cap bias
//! against defenders, wing-backs, and goalkeepers. Scores closer than the file's `scoring.close` (0.3)
//! are near-ties on the raw scale; that is a research finding only and nothing here reads it.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const ROLES_JSON: &str = include_str!("../../../roles/fm27.json");

/// The positions in the order the app lists them; also the tie-break for equal ratings.
const POSITION_ORDER: [&str; 14] =
    ["GK", "DL", "DC", "DR", "WBL", "WBR", "DM", "ML", "MC", "MR", "AML", "AMC", "AMR", "ST"];

#[derive(Debug, Deserialize)]
struct File {
    scoring: Scoring,
    roles: Vec<RoleDef>,
}

#[derive(Debug, Deserialize)]
struct Scoring {
    phase: String,
    key: f64,
    preferable: f64,
    unnecessary: f64,
    familiarity: Familiarity,
    min_position_rating: i64,
    #[serde(default)]
    calibration: Option<Calibration>,
}

#[derive(Debug, Deserialize)]
struct Calibration {
    min: f64,
    max: f64,
    soft_cap_start: f64,
    soft_cap_width: f64,
    groups: HashMap<String, String>,
    positions: HashMap<String, PositionCalibration>,
}

#[derive(Debug, Deserialize)]
struct PositionCalibration {
    intercept: f64,
    slope: f64,
}

#[derive(Debug, Deserialize)]
struct Familiarity {
    per_point: f64,
    full: f64,
}

#[derive(Debug, Deserialize)]
struct RoleDef {
    name: String,
    phase: String,
    positions: Vec<String>,
    #[serde(default)]
    moves_to: Option<String>,
    key: Vec<String>,
    preferable: Vec<String>,
    #[serde(default)]
    unnecessary: Vec<String>,
}

struct Model {
    scoring: Scoring,
    /// The scored phase's roles, in file order.
    roles: Vec<RoleDef>,
}

fn load(json: &str) -> Result<Model, String> {
    let file: File = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let s = &file.scoring;
    if s.key * file.roles.len() as f64 <= 0.0 || s.preferable < 0.0 || s.min_position_rating < 1 {
        return Err("bad scoring numbers".into());
    }
    if let Some(cal) = &s.calibration {
        if !(cal.min < cal.soft_cap_start && cal.soft_cap_start < cal.max && cal.soft_cap_width > 0.0) {
            return Err("bad calibration bounds".into());
        }
        for pos in POSITION_ORDER {
            let group = cal.groups.get(pos).ok_or_else(|| format!("calibration missing group for {pos}"))?;
            let pc = cal.positions.get(group).ok_or_else(|| format!("calibration missing position {group}"))?;
            if !(pc.slope > 0.0) {
                return Err(format!("calibration non-positive slope for {group}"));
            }
        }
    }
    let roles: Vec<RoleDef> = file.roles.into_iter().filter(|r| r.phase == file.scoring.phase).collect();
    for r in &roles {
        if r.key.is_empty() {
            return Err(format!("{}: no key attributes", r.name));
        }
        if let Some(p) = r.positions.iter().chain(r.moves_to.iter()).find(|p| !POSITION_ORDER.contains(&p.as_str())) {
            return Err(format!("{}: unknown position {p}", r.name));
        }
    }
    Ok(Model { scoring: file.scoring, roles })
}

fn model() -> Option<&'static Model> {
    static MODEL: OnceLock<Option<Model>> = OnceLock::new();
    MODEL.get_or_init(|| load(ROLES_JSON).ok()).as_ref()
}

/// One role's rating at one position, with the attributes it is made of (for highlighting).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RoleRating {
    pub name: String,
    /// A weighted average of attributes on the 1-20 scale, plus the position-familiarity term.
    pub score: f64,
    pub key: Vec<String>,
    pub preferable: Vec<String>,
    /// Attributes that count against the role.
    pub unnecessary: Vec<String>,
}

/// The roles at one position, best first.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PositionRoles {
    pub position: String,
    /// His rating at the position (1-20).
    pub rating: i64,
    pub roles: Vec<RoleRating>,
}

/// The best role over all positions.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BestRole {
    pub name: String,
    pub position: String,
    pub score: f64,
}

/// A player's role ratings.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlayerRoles {
    /// Positions he is rated at least `min_position_rating` at, best rated first.
    pub positions: Vec<PositionRoles>,
    pub best: BestRole,
}

/// The in-possession roles offered at a position, in the file's order (the roles the squad screen's picker lists).
pub fn roles_at(position: &str) -> Vec<String> {
    match model() {
        Some(m) => m.roles.iter().filter(|r| r.positions.iter().any(|p| p == position)).map(|r| r.name.clone()).collect(),
        None => Vec::new(),
    }
}

/// Every distinct in-possession role name (in file order) and the positions it is offered at.
pub fn all_roles() -> Vec<(String, Vec<String>)> {
    let Some(m) = model() else { return Vec::new() };
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for r in &m.roles {
        if let Some((_, positions)) = out.iter_mut().find(|(name, _)| name == &r.name) {
            for p in &r.positions {
                if !positions.contains(p) {
                    positions.push(p.clone());
                }
            }
        } else {
            out.push((r.name.clone(), r.positions.clone()));
        }
    }
    out
}

/// Whether `role` is a known in-possession role (and, when `position` is given, offered at that position).
pub fn is_valid_role(role: &str, position: Option<&str>) -> bool {
    let Some(m) = model() else { return false };
    m.roles.iter().any(|r| r.name == role && position.map_or(true, |pos| r.positions.iter().any(|p| p == pos)))
}

/// Whether `pos` is one of the 14 known pitch positions.
pub fn is_known_position(pos: &str) -> bool {
    POSITION_ORDER.contains(&pos)
}

fn calibrate(cal: Option<&Calibration>, pos: &str, raw: f64) -> f64 {
    let Some(cal) = cal else { return raw };
    let Some(group) = cal.groups.get(pos) else { return raw };
    let Some(pc) = cal.positions.get(group) else { return raw };
    let lin = (raw - pc.intercept) / pc.slope;
    if lin <= cal.soft_cap_start {
        lin.max(cal.min)
    } else {
        (cal.soft_cap_start + (cal.max - cal.soft_cap_start) * ((lin - cal.soft_cap_start) / cal.soft_cap_width).tanh())
            .min(cal.max)
    }
}

/// Rates the in-possession roles from attributes (1-20) and position ratings (1-20, all positions).
/// `None` when no position qualifies. A role is skipped when an attribute it needs is missing.
pub fn rate(attributes: &HashMap<String, f64>, ratings: &HashMap<String, i64>) -> Option<PlayerRoles> {
    let m = model()?;
    let s = &m.scoring;
    let mut positions: Vec<(&str, i64)> = POSITION_ORDER
        .iter()
        .filter_map(|p| ratings.get(*p).map(|r| (*p, *r)))
        .filter(|(_, r)| *r >= s.min_position_rating)
        .collect();
    positions.sort_by_key(|(_, r)| std::cmp::Reverse(*r)); // stable: equal ratings keep the position order
    let sum = |names: &[String]| -> Option<f64> { names.iter().map(|n| attributes.get(n).copied()).sum() };

    let mut out = Vec::new();
    for (pos, rating) in positions {
        let mut roles: Vec<RoleRating> = Vec::new();
        for r in m.roles.iter().filter(|r| r.positions.iter().any(|p| p == pos)) {
            let (Some(k), Some(p), Some(u)) = (sum(&r.key), sum(&r.preferable), sum(&r.unnecessary)) else {
                continue;
            };
            let weight = s.key * r.key.len() as f64 + s.preferable * r.preferable.len() as f64;
            let attr = (s.key * k + s.preferable * p + s.unnecessary * u) / weight;
            let here = ratings.get(pos).copied().unwrap_or(1);
            let there = r.moves_to.as_deref().and_then(|m| ratings.get(m).copied()).unwrap_or(1);
            let familiarity = here.max(there) as f64;
            let raw = attr + s.familiarity.per_point * (familiarity - s.familiarity.full);
            roles.push(RoleRating {
                name: r.name.clone(),
                score: calibrate(s.calibration.as_ref(), pos, raw),
                key: r.key.clone(),
                preferable: r.preferable.clone(),
                unnecessary: r.unnecessary.clone(),
            });
        }
        if roles.is_empty() {
            continue;
        }
        roles.sort_by(|a, b| b.score.total_cmp(&a.score)); // stable: equal scores keep the file order
        out.push(PositionRoles { position: pos.to_string(), rating, roles });
    }
    let best = out
        .iter()
        .flat_map(|p| p.roles.iter().map(move |r| (p, r)))
        .fold(None::<(&PositionRoles, &RoleRating)>, |best, (p, r)| match best {
            Some((_, b)) if b.score >= r.score => best,
            _ => Some((p, r)),
        })
        .map(|(p, r)| BestRole { name: r.name.clone(), position: p.position.clone(), score: r.score })?;
    Some(PlayerRoles { positions: out, best })
}

/// Key, preferable, and unnecessary attribute keys for a specific `(position, role)` pair.
#[derive(Debug, Clone, PartialEq)]
pub struct RoleAttributes {
    pub key: Vec<String>,
    pub preferable: Vec<String>,
    pub unnecessary: Vec<String>,
}

/// Look up the key, preferable, and unnecessary attributes of `role_name` at `position`.
pub fn role_attributes(position: &str, role_name: &str) -> Option<RoleAttributes> {
    let m = model()?;
    let def = m
        .roles
        .iter()
        .find(|r| r.name == role_name && r.positions.iter().any(|p| p == position))?;
    Some(RoleAttributes {
        key: def.key.clone(),
        preferable: def.preferable.clone(),
        unnecessary: def.unnecessary.clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attrs(pairs: &[(&str, f64)], default: f64, names: &[&str]) -> HashMap<String, f64> {
        let mut m: HashMap<String, f64> = names.iter().map(|n| (n.to_string(), default)).collect();
        for (k, v) in pairs {
            m.insert(k.to_string(), *v);
        }
        m
    }

    /// Every attribute any in-possession role mentions.
    fn all_attribute_names() -> Vec<String> {
        let mut v: Vec<String> = model()
            .unwrap()
            .roles
            .iter()
            .flat_map(|r| r.key.iter().chain(&r.preferable).chain(&r.unnecessary).cloned())
            .collect();
        v.sort();
        v.dedup();
        v
    }

    #[test]
    fn embedded_file_loads() {
        load(ROLES_JSON).expect("roles/fm27.json");
        assert!(model().unwrap().roles.len() >= 40);
    }

    #[test]
    fn a_flat_player_scores_his_calibrated_attribute_level() {
        let names = all_attribute_names();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let a = attrs(&[], 10.0, &refs);
        let ratings: HashMap<String, i64> = [("ST".to_string(), 20), ("DC".to_string(), 11)].into();
        let r = rate(&a, &ratings).unwrap();
        // DC is under the listing threshold, ST at 20 has no familiarity term.
        assert_eq!(r.positions.len(), 1);
        assert_eq!(r.positions[0].position, "ST");
        let want = calibrate(model().unwrap().scoring.calibration.as_ref(), "ST", 10.0);
        for role in &r.positions[0].roles {
            assert!((role.score - want).abs() < 1e-9, "{} {}", role.name, role.score);
        }
        assert_eq!(r.best.position, "ST");
    }

    #[test]
    fn a_lower_position_rating_lowers_the_score_by_the_familiarity_term() {
        let names = all_attribute_names();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let a = attrs(&[], 12.0, &refs);
        let at = |rating: i64| {
            let ratings: HashMap<String, i64> = [("ST".to_string(), rating)].into();
            rate(&a, &ratings).unwrap().positions[0].roles[0].score
        };
        let s = &model().unwrap().scoring;
        let slope = s.calibration.as_ref().map(|c| c.positions["ST"].slope).unwrap_or(1.0);
        assert!((at(20) - at(14) - 6.0 * s.familiarity.per_point / slope).abs() < 1e-9);
    }

    #[test]
    fn calibration_stays_within_bounds_and_is_strictly_increasing() {
        let cal = model().unwrap().scoring.calibration.as_ref();
        for pos in POSITION_ORDER {
            let low = calibrate(cal, pos, 1.0);
            let mid = calibrate(cal, pos, 14.0);
            let high = calibrate(cal, pos, 17.5);
            let extreme = calibrate(cal, pos, 20.0);
            assert!(low >= 1.0 && extreme <= 20.0, "{pos}: {low}..{extreme}");
            assert!(low < mid && mid < high && high < extreme, "{pos}: not strictly increasing");
        }
    }

    #[test]
    fn nobody_rated_below_the_threshold_gets_roles() {
        let names = all_attribute_names();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let a = attrs(&[], 10.0, &refs);
        let ratings: HashMap<String, i64> = [("ST".to_string(), 11), ("GK".to_string(), 1)].into();
        assert!(rate(&a, &ratings).is_none());
    }

    #[test]
    fn missing_attributes_skip_the_role_not_the_player() {
        // Only the goalkeeper attributes: outfield roles at GK do not exist, GK roles do.
        let gk: Vec<String> = model()
            .unwrap()
            .roles
            .iter()
            .filter(|r| r.positions.iter().any(|p| p == "GK"))
            .flat_map(|r| r.key.iter().chain(&r.preferable).chain(&r.unnecessary).cloned())
            .collect();
        let refs: Vec<&str> = gk.iter().map(String::as_str).collect();
        let a = attrs(&[], 12.0, &refs);
        let ratings: HashMap<String, i64> = [("GK".to_string(), 20), ("ST".to_string(), 15)].into();
        let r = rate(&a, &ratings).unwrap();
        assert_eq!(r.positions.len(), 1, "no outfield attributes, so no ST roles");
        assert_eq!(r.positions[0].position, "GK");
        assert_eq!(r.positions[0].roles.len(), 3);
    }

    #[test]
    fn roles_are_sorted_best_first_and_equal_ratings_keep_the_position_order() {
        let names = all_attribute_names();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let a = attrs(&[("finishing", 18.0), ("passing", 5.0)], 10.0, &refs);
        let ratings: HashMap<String, i64> = [("ST".to_string(), 19), ("AMC".to_string(), 19), ("AMR".to_string(), 20)].into();
        let r = rate(&a, &ratings).unwrap();
        let order: Vec<&str> = r.positions.iter().map(|p| p.position.as_str()).collect();
        assert_eq!(order, ["AMR", "AMC", "ST"]);
        for p in &r.positions {
            assert!(p.roles.windows(2).all(|w| w[0].score >= w[1].score), "{} not sorted", p.position);
        }
    }
}
