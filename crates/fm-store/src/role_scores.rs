//! One score per role at every position a player is rated 12+ at, now and at PA.
//!
//! This is the one place that turns attributes and position ratings into a flat list of scores. The profile's
//! At PA view and the scan's `player_role` rows both use it, so a stored score equals the profile's.

use std::collections::HashMap;

use serde::Serialize;

use crate::profile::ProjectedValue;
use crate::{potential, roles};

/// A player's score in one role at one position.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RoleScore {
    pub position: String,
    pub role: String,
    /// On the 1-20 attribute scale (see `roles::RoleRating::score`).
    pub score: f64,
    /// The same role at the same position with his attributes at PA; `None` when there is nothing to project.
    pub score_at_pa: Option<f64>,
    /// The same role at the same position with his attributes at 3-year forecast CA; `None` when there is no growth forecast.
    pub score_forecast: Option<f64>,
}

/// His attributes projected to `pa`, rounded to the displayed scale, and the full attribute map to rate:
/// attributes the model does not cover keep today's value. `None` without a model for `position`.
pub(crate) fn projected_attributes(
    position: &str,
    age_years: f64,
    ca: i64,
    pa: i64,
    current: &HashMap<String, f64>,
) -> Option<(Vec<ProjectedValue>, HashMap<String, f64>)> {
    let list = potential::project(position, age_years, ca as f64, pa as f64, current)?;
    let attributes: Vec<ProjectedValue> = list
        .into_iter()
        .map(|p| ProjectedValue { name: p.name, value: p.value.round() as i64, fixed: p.fixed, uncertain: p.uncertain })
        .collect();
    let mut projected = current.clone();
    for p in &attributes {
        projected.insert(p.name.clone(), p.value as f64);
    }
    Some((attributes, projected))
}

/// Role-focused heuristic projection to `pa`, spending the exact FM27 CA budget (`ca::estimate_ca`)
/// preferentially on `role_name`'s key and preferable attributes at `position`.
pub(crate) fn projected_attributes_for_role(
    position: &str,
    role_name: &str,
    positions: &HashMap<String, i64>,
    age_years: f64,
    ca: i64,
    pa: i64,
    current: &HashMap<String, f64>,
) -> Option<(Vec<ProjectedValue>, HashMap<String, f64>)> {
    let role_attrs = roles::role_attributes(position, role_name)?;
    let list = potential::project_for_role(position, &role_attrs, positions, age_years, ca as f64, pa as f64, current)?;
    let attributes: Vec<ProjectedValue> = list
        .into_iter()
        .map(|p| ProjectedValue { name: p.name, value: p.value.round() as i64, fixed: p.fixed, uncertain: p.uncertain })
        .collect();
    let mut projected = current.clone();
    for p in &attributes {
        projected.insert(p.name.clone(), p.value as f64);
    }
    Some((attributes, projected))
}

/// Every role at every position rated 12+, in `roles::rate`'s order. The projection follows his best role's
/// position (else `best_position`), as the profile does, and only exists when `pa > ca` and `age_years` is known.
pub fn role_scores(
    attributes: &HashMap<String, f64>,
    ratings: &HashMap<String, i64>,
    best_position: Option<&str>,
    ca: i64,
    pa: i64,
    age_years: Option<f64>,
) -> Vec<RoleScore> {
    role_scores_with_forecast(attributes, ratings, best_position, ca, pa, age_years, None)
}

/// Same as `role_scores`, plus 3-year forecast role scores when `forecast_ca` is above `ca` and `age_years` is known.
pub fn role_scores_with_forecast(
    attributes: &HashMap<String, f64>,
    ratings: &HashMap<String, i64>,
    best_position: Option<&str>,
    ca: i64,
    pa: i64,
    age_years: Option<f64>,
    forecast_ca: Option<i64>,
) -> Vec<RoleScore> {
    let Some(now) = roles::rate(attributes, ratings) else { return Vec::new() };
    let basis = Some(now.best.position.as_str()).or(best_position);
    let at_pa = match (age_years, pa > ca) {
        (Some(age), true) => basis
            .and_then(|pos| projected_attributes(pos, age, ca, pa, attributes))
            .and_then(|(_, projected)| roles::rate(&projected, ratings)),
        _ => None,
    };
    let at_forecast = match (age_years, forecast_ca) {
        // a decline is projected too (an older player's forecast is often below his CA), like the profile's
        (Some(age), Some(f_ca)) if f_ca != ca => basis
            .and_then(|pos| projected_attributes(pos, age, ca, f_ca, attributes))
            .and_then(|(_, projected)| roles::rate(&projected, ratings)),
        _ => None,
    };
    let mut out = Vec::new();
    for p in &now.positions {
        for r in &p.roles {
            let later = at_pa.as_ref().and_then(|l| {
                l.positions.iter().find(|x| x.position == p.position)?.roles.iter().find(|x| x.name == r.name).map(|x| x.score)
            });
            let forecast = at_forecast.as_ref().and_then(|l| {
                l.positions.iter().find(|x| x.position == p.position)?.roles.iter().find(|x| x.name == r.name).map(|x| x.score)
            });
            out.push(RoleScore {
                position: p.position.clone(),
                role: r.name.clone(),
                score: r.score,
                score_at_pa: later,
                score_forecast: forecast,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTFIELD: &[&str] = &[
        "crossing", "dribbling", "finishing", "first_touch", "heading", "long_shots", "marking", "passing", "tackling",
        "technique", "corners", "free_kicks", "long_throws", "penalty_taking", "aggression", "anticipation", "bravery",
        "composure", "concentration", "decisions", "determination", "flair", "leadership", "off_the_ball", "positioning",
        "teamwork", "vision", "work_rate", "acceleration", "agility", "balance", "jumping_reach", "natural_fitness",
        "pace", "stamina", "strength", "left_foot", "right_foot",
    ];

    #[test]
    fn a_forecast_below_ca_scores_lower_not_nothing() {
        let attributes: HashMap<String, f64> = OUTFIELD.iter().map(|k| (k.to_string(), 14.0)).collect();
        let ratings: HashMap<String, i64> = [("ST".to_string(), 20)].into_iter().collect();
        let declining = role_scores_with_forecast(&attributes, &ratings, Some("ST"), 150, 155, Some(32.0), Some(130));
        let st = declining.iter().filter(|r| r.position == "ST").collect::<Vec<_>>();
        assert!(!st.is_empty());
        for r in &st {
            let f = r.score_forecast.unwrap_or_else(|| panic!("{} has no forecast score", r.role));
            assert!(f < r.score, "{}: forecast {f} not below today's {}", r.role, r.score);
        }
        // no change forecast: nothing stored (the list falls back to today's score)
        let level = role_scores_with_forecast(&attributes, &ratings, Some("ST"), 150, 155, Some(32.0), Some(150));
        assert!(level.iter().all(|r| r.score_forecast.is_none()));
    }
}
