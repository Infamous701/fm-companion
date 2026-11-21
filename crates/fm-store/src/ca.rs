//! FM27 Current Ability (RCA) model from attributes and position familiarity.
//!
//! Embedded from `models/fm27-ca.json` (reverse-engineered from 10-season FM27 raw 0-100 dumps;
//! see `research/growth/REPORT.md` section 6). Uses 10 distinct position tables (`GK`, `DC`, `FB`,
//! `WB`, `DM`, `MC`, `WM`, `AMC`, `W`, `ST`), a relative spread/clamp nonlinearity around each
//! player's weighted attribute average (including weak foot), and FM27's multi-position discounted
//! max + versatility rule.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use serde::Deserialize;

const MODEL_JSON: &str = include_str!("../../../models/fm27-ca.json");

#[derive(Debug, Deserialize)]
struct Model {
    groups: HashMap<String, String>,
    positions: HashMap<String, PosModel>,
    multi_position: MultiPos,
}

#[derive(Debug, Deserialize)]
struct PosModel {
    intercept: f64,
    attributes: Vec<String>,
    weights: Vec<f64>,
    weak_foot: f64,
    clamp_weights: Vec<f64>,
    clamp_weak_foot: f64,
    clamp_t: f64,
    clamp_c: f64,
}

#[derive(Debug, Deserialize)]
struct MultiPos {
    min_familiarity: i64,
    familiarity_penalty: HashMap<String, f64>,
    versatility_weights: Vec<f64>,
}

fn load(json: &str) -> Result<Model, String> {
    let m: Model = serde_json::from_str(json).map_err(|e| e.to_string())?;
    for (g, pm) in &m.positions {
        if pm.attributes.len() != pm.weights.len() || pm.attributes.len() != pm.clamp_weights.len() {
            return Err(format!("{g}: mismatched attribute/weight lengths"));
        }
    }
    for (p, g) in &m.groups {
        if !m.positions.contains_key(g) {
            return Err(format!("position {p} maps to missing group {g}"));
        }
    }
    if m.multi_position.versatility_weights.len() != 11 {
        return Err(format!(
            "expected 11 versatility weights, got {}",
            m.multi_position.versatility_weights.len()
        ));
    }
    Ok(m)
}

fn model() -> Option<&'static Model> {
    static MODEL: OnceLock<Option<Model>> = OnceLock::new();
    MODEL.get_or_init(|| load(MODEL_JSON).ok()).as_ref()
}

fn weak_foot(attrs: &HashMap<String, f64>) -> f64 {
    let l = attrs.get("left_foot").copied().unwrap_or(10.0);
    let r = attrs.get("right_foot").copied().unwrap_or(10.0);
    l.min(r)
}

fn eval_group(pm: &PosModel, attrs: &HashMap<String, f64>) -> Option<f64> {
    let wf = weak_foot(attrs);
    let mut lin = pm.intercept + pm.weak_foot * wf;
    let mut wm = pm.clamp_weak_foot * wf;
    let mut w_sum = pm.clamp_weak_foot;
    for i in 0..pm.attributes.len() {
        let v = attrs.get(&pm.attributes[i]).copied()?;
        lin += pm.weights[i] * v;
        wm += pm.clamp_weights[i] * v;
        w_sum += pm.clamp_weights[i];
    }
    if w_sum <= 0.0 {
        return Some(lin);
    }
    wm /= w_sum;
    let t = pm.clamp_t;
    let mut cs = pm.clamp_weak_foot * (wf - wm).clamp(-t, t);
    for i in 0..pm.attributes.len() {
        let v = attrs.get(&pm.attributes[i]).copied()?;
        cs += pm.clamp_weights[i] * (v - wm).clamp(-t, t);
    }
    Some(lin + pm.clamp_c * (cs / w_sum))
}

/// Estimates FM27 RCA for a single position (e.g. `"DC"`, `"WBL"`, `"GK"`), unclamped.
pub fn estimate_ca_for_position(position: &str, attrs: &HashMap<String, f64>) -> Option<f64> {
    let m = model()?;
    let g = m.groups.get(position)?;
    let pm = m.positions.get(g)?;
    eval_group(pm, attrs)
}

/// Estimates FM27 RCA across all of a player's positions (10-position M1 + multi-position rule).
/// Falls back to `fallback_position` if `positions` is empty.
pub fn estimate_ca(
    positions: &HashMap<String, i64>,
    fallback_position: Option<&str>,
    attrs: &HashMap<String, f64>,
) -> Option<f64> {
    let m = model()?;
    if positions.get("GK").copied().unwrap_or(0) >= 15 {
        return eval_group(m.positions.get("GK")?, attrs);
    }

    // Find best outfield position
    let mut best_pos: Option<(&str, i64)> = None;
    for (p, &r) in positions {
        if p == "GK" || !m.groups.contains_key(p) {
            continue;
        }
        if best_pos.map_or(true, |(_, br)| r > br) {
            best_pos = Some((p.as_str(), r));
        }
    }
    let Some((bp, _)) = best_pos else {
        return fallback_position.and_then(|p| estimate_ca_for_position(p, attrs));
    };

    let mut group_rca: HashMap<&str, f64> = HashMap::new();
    let g0 = m.groups.get(bp)?.as_str();
    let r0 = eval_group(m.positions.get(g0)?, attrs)?;
    group_rca.insert(g0, r0);
    let mut best_rca = r0;

    let min_fam = m.multi_position.min_familiarity;
    let mut n15 = 0.0_f64;
    let mut n18 = 0.0_f64;
    let mut n20 = 0.0_f64;
    let mut sum14 = 0.0_f64;
    let mut grps15: HashSet<&str> = HashSet::new();

    for (p, &f) in positions {
        if p == "GK" {
            continue;
        }
        let Some(g) = m.groups.get(p).map(String::as_str) else {
            continue;
        };
        if f >= min_fam {
            let r = if let Some(&v) = group_rca.get(g) {
                v
            } else {
                let v = eval_group(m.positions.get(g)?, attrs)?;
                group_rca.insert(g, v);
                v
            };
            let pen = m
                .multi_position
                .familiarity_penalty
                .get(&f.to_string())
                .copied()
                .unwrap_or(0.0);
            best_rca = best_rca.max(r - pen);
        }
        if f >= 15 {
            n15 += 1.0;
            grps15.insert(g);
        }
        if f >= 18 {
            n18 += 1.0;
        }
        if f >= 20 {
            n20 += 1.0;
        }
        if p != bp && f > 14 {
            sum14 += (f - 14) as f64;
        }
    }

    let feats = [
        1.0,
        best_rca,
        (n15 - 1.0).max(0.0),
        (n15 - 2.0).max(0.0),
        (n15 - 3.0).max(0.0),
        (n15 - 4.0).max(0.0),
        (n18 - 1.0).max(0.0),
        (n20 - 1.0).max(0.0),
        (grps15.len() as f64 - 1.0).max(0.0),
        (grps15.len() as f64 - 2.0).max(0.0),
        sum14,
    ];
    let out: f64 = feats
        .iter()
        .zip(&m.multi_position.versatility_weights)
        .map(|(x, w)| x * w)
        .sum();
    Some(out)
}

/// Returns the positive CA weight (CA points per +1 attribute) for `attr` at `position`.
pub fn attribute_weight(position: &str, attr: &str) -> Option<f64> {
    let m = model()?;
    let g = m.groups.get(position)?;
    let pm = m.positions.get(g)?;
    if attr == "left_foot" || attr == "right_foot" {
        return Some(pm.weak_foot.max(0.0));
    }
    pm.attributes
        .iter()
        .position(|a| a == attr)
        .map(|i| pm.weights[i].max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_outfield(val: f64) -> HashMap<String, f64> {
        let m = model().expect("fm27-ca.json");
        let pm = &m.positions["DC"];
        let mut attrs: HashMap<String, f64> = pm.attributes.iter().map(|a| (a.clone(), val)).collect();
        attrs.insert("left_foot".into(), val);
        attrs.insert("right_foot".into(), 20.0);
        attrs
    }

    #[test]
    fn embedded_ca_model_loads() {
        load(MODEL_JSON).expect("models/fm27-ca.json");
    }

    #[test]
    fn balanced_player_levels_and_free_attributes() {
        let a10 = flat_outfield(10.0);
        let c10 = estimate_ca_for_position("DC", &a10).unwrap();
        assert!((c10 - 75.0).abs() < 8.0, "expected ~75-80 CA for all-10 DC, got {c10}");

        let mut a10_det = a10.clone();
        a10_det.insert("determination".into(), 20.0);
        a10_det.insert("aggression".into(), 20.0);
        a10_det.insert("natural_fitness".into(), 20.0);
        let c10_det = estimate_ca_for_position("DC", &a10_det).unwrap();
        assert!(
            (c10_det - c10).abs() < 0.5,
            "free attributes should not change CA: {c10} vs {c10_det}"
        );

        let a15 = flat_outfield(15.0);
        let c15 = estimate_ca_for_position("DC", &a15).unwrap();
        assert!((c15 - 175.0).abs() < 10.0, "expected ~175 CA for all-15 DC, got {c15}");
    }

    #[test]
    fn multi_position_respects_higher_secondary_and_versatility() {
        let mut attrs = flat_outfield(10.0);
        attrs.insert("finishing".into(), 18.0);
        attrs.insert("off_the_ball".into(), 18.0);
        attrs.insert("acceleration".into(), 17.0);

        let pure_dc: HashMap<String, i64> = [("DC".into(), 20)].into_iter().collect();
        let dc_st: HashMap<String, i64> = [("DC".into(), 20), ("ST".into(), 18)].into_iter().collect();
        let c_dc = estimate_ca(&pure_dc, Some("DC"), &attrs).unwrap();
        let c_dc_st = estimate_ca(&dc_st, Some("DC"), &attrs).unwrap();
        assert!(
            c_dc_st > c_dc + 8.0,
            "ST:18 with 18 finishing/otb should raise CA above pure DC: {c_dc} vs {c_dc_st}"
        );
    }
}
