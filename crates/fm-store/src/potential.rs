//! Attributes at potential: a player's attributes projected to a target CA, normally his PA ("if he
//! reaches his PA"). A ceiling, not a forecast. The model is `models/fm27-potential.json`, embedded
//! at build time; method, evidence and limits are in `docs/potential.md`.
//!
//! Two steps, both read from the model file:
//! 1. Per position group and attribute, a regression gives the new value from the current value,
//!    the player's mean attribute, his age and the CA change (gain and loss separately). It is used
//!    only inside the range it was fitted on (`projection.limits`: at most `max_change` CA, age held
//!    to `age_min..=age_max`); outside it its linear age and gain terms run away.
//! 2. A linear CA formula per group: every attribute that costs CA (and is not fixed) is shifted
//!    until the formula lands on the target, keeping the player's own offset from the formula.
//!    It runs twice: onto the CA step 1 covers, then onto the target, so any change beyond
//!    `max_change` is spread by CA cost alone.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

const MODEL_JSON: &str = include_str!("../../../models/fm27-potential.json");

/// The regression inputs, in the model file's order (checked when the model is loaded).
const FEATURES: [&str; 13] =
    ["1", "a0", "m", "age", "dp", "dn", "dp*a0", "dn*a0", "dp*m", "dn*m", "dp*age", "dn*age", "a0*age"];
/// Attributes left out of the player's mean attribute `m`.
const FEET: [&str; 2] = ["left_foot", "right_foot"];
/// Lowest and highest attribute value.
const MIN: f64 = 1.0;
const MAX: f64 = 20.0;
/// Above this age, linear decline terms (`dn*age`, `a0*age`) extrapolate past the training bulk.
const DECLINE_AGE_CAP: f64 = 32.0;
/// The CA fit stops when the formula is this close to the target, or after this many rounds.
const CA_TOLERANCE: f64 = 0.05;
const CA_ROUNDS: usize = 30;
/// Only attributes whose CA weight is above this are moved by the CA fit.
const CA_MIN_WEIGHT: f64 = 0.05;

#[derive(Debug, Deserialize)]
struct Model {
    /// Position (e.g. "DL") to group (e.g. "FB").
    groups: HashMap<String, String>,
    fixed: Vec<String>,
    uncertain: Vec<String>,
    projection: Projection,
    ca: CaFormula,
}

#[derive(Debug, Deserialize)]
struct Projection {
    features: Vec<String>,
    /// Group -> attribute -> one weight per feature.
    weights: HashMap<String, HashMap<String, Vec<f64>>>,
    limits: Limits,
}

/// The range the regression was fitted and tested on.
#[derive(Debug, Deserialize)]
struct Limits {
    /// The most CA change (either way) the regression covers.
    max_change: f64,
    age_min: f64,
    age_max: f64,
}

#[derive(Debug, Deserialize)]
struct CaFormula {
    /// Group -> attribute names, in the order of `weights[1..]`.
    attributes: HashMap<String, Vec<String>>,
    /// Group -> intercept, then one weight per attribute.
    weights: HashMap<String, Vec<f64>>,
}

fn load(json: &str) -> Result<Model, String> {
    let m: Model = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if m.projection.features != FEATURES {
        return Err(format!("unexpected features {:?}", m.projection.features));
    }
    let l = &m.projection.limits;
    if !(l.max_change > 0.0 && l.age_min <= l.age_max) {
        return Err(format!("bad limits {l:?}"));
    }
    for (group, attrs) in &m.projection.weights {
        for (a, w) in attrs {
            if w.len() != FEATURES.len() {
                return Err(format!("{group}.{a}: {} weights, expected {}", w.len(), FEATURES.len()));
            }
        }
        let (Some(names), Some(w)) = (m.ca.attributes.get(group), m.ca.weights.get(group)) else {
            return Err(format!("no CA formula for group {group}"));
        };
        if w.len() != names.len() + 1 {
            return Err(format!("{group}: {} CA weights for {} attributes", w.len(), names.len()));
        }
        if let Some(a) = names.iter().find(|a| !attrs.contains_key(*a)) {
            return Err(format!("{group}: CA formula uses {a}, which the projection does not cover"));
        }
    }
    Ok(m)
}

/// The embedded model. It is part of the build and checked by the tests, so a broken file is a
/// build error in practice; at run time a load failure just means no projection.
fn model() -> Option<&'static Model> {
    static MODEL: OnceLock<Option<Model>> = OnceLock::new();
    MODEL.get_or_init(|| load(MODEL_JSON).ok()).as_ref()
}

/// One projected attribute.
#[derive(Debug, Clone, PartialEq)]
pub struct Projected {
    pub name: String,
    /// Unrounded, 1-20.
    pub value: f64,
    /// Never changes in the model (the feet).
    pub fixed: bool,
    /// The model is off by 2-3 on average for this one (it changes through personality, events).
    pub uncertain: bool,
}

/// Projects a player's attributes to `target` CA.
///
/// `position` is his best position (e.g. "AML"), `age_years` his age in years with a fraction,
/// `current` his attributes on the 1-20 scale. Returns `None` for a position the model has no group
/// for, or when an attribute the model needs is missing. Attributes the model does not cover for
/// that group (hidden ones, the other kind of player's) are not returned.
pub fn project(
    position: &str,
    age_years: f64,
    ca: f64,
    target: f64,
    current: &HashMap<String, f64>,
) -> Option<Vec<Projected>> {
    let m = model()?;
    let group = m.groups.get(position)?;
    let weights = m.projection.weights.get(group)?;
    let ca_names = m.ca.attributes.get(group)?;
    let ca_w = m.ca.weights.get(group)?;

    let mut names: Vec<&String> = weights.keys().collect();
    names.sort(); // a fixed order, so results do not depend on map order
    let value = |a: &str| current.get(a).copied();
    let not_feet: Vec<&String> = names.iter().copied().filter(|a| !FEET.contains(&a.as_str())).collect();
    let mut sum = 0.0;
    for a in &not_feet {
        sum += value(a)?;
    }
    let mean = sum / not_feet.len() as f64;
    let limits = &m.projection.limits;
    // The CA the regression covers: at most `max_change` away from today; the rest is left to the CA fit.
    let mid = ca + (target - ca).clamp(-limits.max_change, limits.max_change);
    let d = mid - ca;
    // Growth was learned from players up to about `age_max`; decline uses real age capped at
    // `DECLINE_AGE_CAP` so linear `dn*age`/`a0*age` terms don't extrapolate for 35+ outliers.
    let age = if d > 0.0 { age_years.clamp(limits.age_min, limits.age_max) } else { age_years.min(DECLINE_AGE_CAP) } - 20.0;
    let (dp, dn) = (d.max(0.0), d.min(0.0));
    let is_fixed = |a: &str| m.fixed.iter().any(|f| f == a);
    let declining = target < ca;

    let mut out: HashMap<&str, f64> = HashMap::new();
    for a in &names {
        let x = value(a)?;
        let v = if is_fixed(a) {
            x
        } else {
            let f = [1.0, x, mean, age, dp, dn, dp * x, dn * x, dp * mean, dn * mean, dp * age, dn * age, x * age];
            let w = &weights[*a];
            let pred = f.iter().zip(w).map(|(f, w)| f * w).sum::<f64>().clamp(MIN, MAX);
            if declining { pred.min(x) } else { pred }
        };
        out.insert(a.as_str(), v);
    }

    // CA fit: keep the player's offset from the formula, move the CA-costing attributes onto `goal`.
    let formula = |get: &dyn Fn(&str) -> f64| -> f64 {
        ca_w[0] + ca_names.iter().zip(&ca_w[1..]).map(|(a, w)| w * get(a)).sum::<f64>()
    };
    let now = |a: &str| current.get(a).copied().unwrap_or(0.0);
    let upper = |a: &str| if declining { now(a).clamp(MIN, MAX) } else { MAX };
    let offset = ca - formula(&now);
    let fit = |out: &mut HashMap<&str, f64>, goal: f64| {
        for _ in 0..CA_ROUNDS {
            let projected = |a: &str| out.get(a).copied().unwrap_or_else(|| now(a));
            let gap = goal - formula(&projected) - offset;
            if gap.abs() < CA_TOLERANCE {
                break;
            }
            let movable: Vec<(&str, f64)> = ca_names
                .iter()
                .zip(&ca_w[1..])
                .filter(|(a, w)| {
                    let v = out[a.as_str()];
                    let hi = upper(a);
                    **w > CA_MIN_WEIGHT && !is_fixed(a) && if gap > 0.0 { v < hi } else { v > MIN }
                })
                .map(|(a, w)| (a.as_str(), *w))
                .collect();
            let ww: f64 = movable.iter().map(|(_, w)| w * w).sum();
            if ww == 0.0 {
                break;
            }
            for (a, w) in movable {
                let hi = upper(a);
                let v = out.get_mut(a).expect("CA attributes are covered by the projection (checked on load)");
                *v = (*v + gap * w / ww).clamp(MIN, hi);
            }
        }
    };
    fit(&mut out, mid);
    if target != mid {
        fit(&mut out, target); // beyond the regression's range: by CA cost alone
    }

    Some(
        names
            .into_iter()
            .map(|a| Projected {
                name: a.clone(),
                value: out[a.as_str()],
                fixed: is_fixed(a),
                uncertain: m.uncertain.iter().any(|u| u == a),
            })
            .collect(),
    )
}

/// Heuristic role-focused projection to `target` CA: starts from the typical regression baseline,
/// trims passive drift on non-role attributes, and redirects the player's remaining CA budget
/// toward `role`'s key and preferable attributes while preserving FM27's exact 10-position +
/// clamp + multi-position CA budget (`crate::ca::estimate_ca`).
pub fn project_for_role(
    position: &str,
    role: &crate::roles::RoleAttributes,
    positions: &HashMap<String, i64>,
    age_years: f64,
    ca: f64,
    target: f64,
    current: &HashMap<String, f64>,
) -> Option<Vec<Projected>> {
    let baseline = project(position, age_years, ca, target, current)?;
    if target <= ca {
        return Some(baseline);
    }

    let base_est = crate::ca::estimate_ca(positions, Some(position), current)?;
    let goal_est = base_est + (target - ca);

    let is_key = |a: &str| role.key.iter().any(|k| k == a);
    let is_pref = |a: &str| role.preferable.iter().any(|k| k == a);
    let is_unnec = |a: &str| role.unnecessary.iter().any(|k| k == a);

    // Compute mean typical positive gain across CA-costing movable attributes so each attribute's
    // age/headroom growth propensity scales smoothly around 1.0.
    let mut gain_sum = 0.0;
    let mut gain_cnt = 0usize;
    for p in &baseline {
        if p.fixed {
            continue;
        }
        let w = crate::ca::attribute_weight(position, &p.name).unwrap_or(0.0);
        if w < CA_MIN_WEIGHT {
            continue;
        }
        let cur = current.get(&p.name).copied().unwrap_or(p.value);
        let g = (p.value - cur).max(0.0);
        gain_sum += g;
        gain_cnt += 1;
    }
    let mean_gain = if gain_cnt > 0 && gain_sum > 1e-6 {
        gain_sum / gain_cnt as f64
    } else {
        1.0
    };

    // Per-attribute base value and priority for role-focused CA allocation.
    struct Slot {
        name: String,
        cur: f64,
        typ: f64,
        base: f64,
        prio: f64,
        other_prio: f64,
        fixed: bool,
        uncertain: bool,
    }

    let mut slots = Vec::with_capacity(baseline.len());
    for p in baseline {
        let cur = current.get(&p.name).copied().unwrap_or(p.value);
        let typ = p.value;
        let typ_gain = (typ - cur).max(0.0);
        let ca_w = crate::ca::attribute_weight(position, &p.name).unwrap_or(0.0);

        if p.fixed || ca_w < CA_MIN_WEIGHT || typ < cur {
            // Fixed attributes never move; zero-CA attributes (Determination, Natural Fitness, Flair)
            // and declining attributes keep their typical projection.
            slots.push(Slot {
                name: p.name,
                cur,
                typ,
                base: typ,
                prio: 0.0,
                other_prio: 0.0,
                fixed: p.fixed,
                uncertain: p.uncertain,
            });
            continue;
        }

        let headroom = ((MAX - cur) / 10.0).clamp(0.15, 1.25);
        let prop = (0.45 + 0.55 * (typ_gain / mean_gain).clamp(0.25, 2.0)) * headroom;

        if is_key(&p.name) {
            slots.push(Slot {
                name: p.name,
                cur,
                typ,
                base: (cur + 0.50 * typ_gain).clamp(MIN, MAX),
                prio: 2.0 * prop,
                other_prio: 0.0,
                fixed: p.fixed,
                uncertain: p.uncertain,
            });
        } else if is_pref(&p.name) {
            slots.push(Slot {
                name: p.name,
                cur,
                typ,
                base: (cur + 0.50 * typ_gain).clamp(MIN, MAX),
                prio: 1.25 * prop,
                other_prio: 0.0,
                fixed: p.fixed,
                uncertain: p.uncertain,
            });
        } else if is_unnec(&p.name) {
            slots.push(Slot {
                name: p.name,
                cur,
                typ,
                base: cur,
                prio: 0.0,
                other_prio: 0.25 * prop,
                fixed: p.fixed,
                uncertain: p.uncertain,
            });
        } else {
            // Non-role attribute: keep 30% of typical passive team-training drift.
            slots.push(Slot {
                name: p.name,
                cur,
                typ,
                base: (cur + 0.30 * typ_gain).clamp(MIN, MAX),
                prio: 0.0,
                other_prio: prop,
                fixed: p.fixed,
                uncertain: p.uncertain,
            });
        }
    }

    let build_map = |s_role: f64, s_other: f64| -> HashMap<String, f64> {
        let mut map = current.clone();
        for sl in &slots {
            let v = if sl.fixed {
                sl.cur
            } else if sl.prio > 0.0 {
                (sl.base + s_role * sl.prio).clamp(sl.cur.min(sl.typ), MAX)
            } else if sl.other_prio > 0.0 && s_other > 0.0 {
                (sl.base + s_other * sl.other_prio).clamp(sl.cur.min(sl.typ), MAX)
            } else {
                sl.base
            };
            map.insert(sl.name.clone(), v);
        }
        map
    };

    // Binary search s_role on [0, 30] to match goal_est exactly.
    let mut lo = 0.0_f64;
    let mut hi = 30.0_f64;
    let max_role_est = crate::ca::estimate_ca(positions, Some(position), &build_map(hi, 0.0)).unwrap_or(goal_est);
    let (s_role, s_other) = if max_role_est >= goal_est {
        for _ in 0..36 {
            let mid = 0.5 * (lo + hi);
            let est = crate::ca::estimate_ca(positions, Some(position), &build_map(mid, 0.0)).unwrap_or(goal_est);
            if est < goal_est {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        (0.5 * (lo + hi), 0.0)
    } else {
        // All key/preferable attributes maxed out; spill remaining CA into other attributes.
        let mut olo = 0.0_f64;
        let mut ohi = 30.0_f64;
        for _ in 0..36 {
            let mid = 0.5 * (olo + ohi);
            let est = crate::ca::estimate_ca(positions, Some(position), &build_map(hi, mid)).unwrap_or(goal_est);
            if est < goal_est {
                olo = mid;
            } else {
                ohi = mid;
            }
        }
        (hi, 0.5 * (olo + ohi))
    };

    let final_map = build_map(s_role, s_other);
    Some(
        slots
            .into_iter()
            .map(|sl| Projected {
                value: final_map[&sl.name],
                name: sl.name,
                fixed: sl.fixed,
                uncertain: sl.uncertain,
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_model_loads() {
        load(MODEL_JSON).expect("models/fm27-potential.json");
    }

    #[test]
    fn unknown_position_or_missing_attribute_gives_none() {
        assert!(project("SW", 20.0, 100.0, 150.0, &HashMap::new()).is_none());
        assert!(project("ST", 20.0, 100.0, 150.0, &HashMap::new()).is_none());
    }

    #[test]
    fn role_focused_projection_concentrates_growth_in_role_and_keeps_ca_budget() {
        let m = model().unwrap();
        let dc_attrs: Vec<String> = m.projection.weights["DC"].keys().cloned().collect();
        let mut current: HashMap<String, f64> = dc_attrs.iter().map(|a| (a.clone(), 12.0)).collect();
        current.insert("left_foot".into(), 10.0);
        current.insert("right_foot".into(), 20.0);
        current.insert("crossing".into(), 6.0);
        current.insert("finishing".into(), 7.0);
        let positions: HashMap<String, i64> = [("DC".into(), 20), ("DM".into(), 15)].into_iter().collect();

        let role = crate::roles::role_attributes("DC", "Ball-Playing Centre-Back")
            .or_else(|| crate::roles::role_attributes("DC", "Centre-Back"))
            .expect("DC role");

        let typ = project("DC", 19.0, 115.0, 155.0, &current).unwrap();
        let foc = project_for_role("DC", &role, &positions, 19.0, 115.0, 155.0, &current).unwrap();

        let typ_map: HashMap<&str, f64> = typ.iter().map(|p| (p.name.as_str(), p.value)).collect();
        let foc_map: HashMap<&str, f64> = foc.iter().map(|p| (p.name.as_str(), p.value)).collect();

        // Key attributes should grow MORE under role focus than typical.
        let key_typ_avg: f64 = role.key.iter().filter_map(|k| typ_map.get(k.as_str())).sum::<f64>() / role.key.len() as f64;
        let key_foc_avg: f64 = role.key.iter().filter_map(|k| foc_map.get(k.as_str())).sum::<f64>() / role.key.len() as f64;
        assert!(
            key_foc_avg > key_typ_avg + 0.5,
            "role focus should lift key attrs above typical: typ={key_typ_avg:.2} foc={key_foc_avg:.2}"
        );

        // Non-role crossing/finishing should grow LESS under role focus.
        assert!(foc_map["crossing"] <= typ_map["crossing"]);
        assert!(foc_map["finishing"] <= typ_map["finishing"]);

        // Exact CA budget conservation via fm27-ca.json!
        let mut foc_full = current.clone();
        for p in &foc {
            foc_full.insert(p.name.clone(), p.value);
        }
        let ca0 = crate::ca::estimate_ca(&positions, Some("DC"), &current).unwrap();
        let ca1 = crate::ca::estimate_ca(&positions, Some("DC"), &foc_full).unwrap();
        assert!(
            ((ca1 - ca0) - 40.0).abs() < 0.2,
            "role focus should spend exact +40 CA budget, spent {:.2}",
            ca1 - ca0
        );
    }
}
