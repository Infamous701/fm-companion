//! Staff attributes projected to potential ability (PA).
//!
//! Embedded model: `models/fm27-staff-potential.json`, fitted on 10 seasons (2026-2036) of FM27
//! 27.1 (`research/growth/REPORT.md`). Per-job ridge regression on the 19 CA-bearing staff
//! attributes (`MAE 0.40-0.55` on 10-year held-out staff, ~88-92% within ±1).

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::ProjectedValue;

const MODEL_JSON: &str = include_str!("../../../models/fm27-staff-potential.json");

const FEATURES: [&str; 8] = ["1", "a0", "mean0", "age", "dca_clamped", "dca*a0", "dca*mean0", "dca*age"];

#[derive(Debug, Deserialize)]
struct Model {
    attributes: Vec<String>,
    projection_features: Vec<String>,
    projection_dca_limits: [f64; 2],
    projection_by_job: HashMap<String, HashMap<String, Vec<f64>>>,
}

fn load(json: &str) -> Result<Model, String> {
    let m: Model = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if m.projection_features != FEATURES {
        return Err(format!("unexpected staff projection features {:?}", m.projection_features));
    }
    for (job, attrs) in &m.projection_by_job {
        for (name, w) in attrs {
            if w.len() != FEATURES.len() {
                return Err(format!("job {job}.{name}: {} weights, expected {}", w.len(), FEATURES.len()));
            }
        }
    }
    Ok(m)
}

fn model() -> Option<&'static Model> {
    static MODEL: OnceLock<Option<Model>> = OnceLock::new();
    MODEL.get_or_init(|| load(MODEL_JSON).ok()).as_ref()
}

/// Projects a staff member's 19 CA-bearing attributes to `pa`.
/// Returns `None` when `pa <= ca` or the model has no entry for `preferred_job`.
pub fn project(
    preferred_job: i64,
    age_years: f64,
    ca: i64,
    pa: i64,
    current: &HashMap<String, f64>,
) -> Option<Vec<ProjectedValue>> {
    if pa <= ca {
        return None;
    }
    let m = model()?;
    let job_w = m.projection_by_job.get(&preferred_job.to_string())?;

    let mut sum = 0.0;
    let mut cnt = 0usize;
    for name in &m.attributes {
        if let Some(&v) = current.get(name) {
            sum += v;
            cnt += 1;
        }
    }
    let mean0 = if cnt > 0 { sum / cnt as f64 } else { 10.0 };
    let d_eff = ((pa - ca) as f64).clamp(m.projection_dca_limits[0], m.projection_dca_limits[1]);

    let mut out = Vec::with_capacity(m.attributes.len());
    for name in &m.attributes {
        let Some(w) = job_w.get(name) else { continue };
        let a0 = current.get(name).copied().unwrap_or(mean0);
        let x = [
            1.0,
            a0,
            mean0,
            age_years,
            d_eff,
            d_eff * a0,
            d_eff * mean0,
            d_eff * age_years,
        ];
        let pred: f64 = x.iter().zip(w).map(|(a, b)| a * b).sum();
        out.push(ProjectedValue {
            name: name.clone(),
            value: pred.clamp(1.0, 20.0).round() as i64,
            fixed: false,
            uncertain: false,
        });
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_staff_model_loads() {
        assert!(model().is_some());
    }

    #[test]
    fn projects_core_job_attributes_upward() {
        let mut cur = HashMap::new();
        for k in [
            "coaching_attacking",
            "coaching_defending",
            "coaching_fitness",
            "coaching_possession",
            "coaching_set_pieces",
            "coaching_tactical",
            "coaching_technical",
            "gk_shot_stopping",
            "determination",
            "motivating",
            "people_management",
            "tactical_knowledge",
            "judging_player_ability",
            "judging_player_potential",
            "judging_staff_ability",
            "negotiating",
            "analysing_data",
            "physiotherapy",
            "sports_science",
        ] {
            cur.insert(k.to_string(), 10.0);
        }
        // Physio (job 3), age 35, CA 80 -> PA 120
        let proj = project(3, 35.0, 80, 120, &cur).unwrap();
        let physio = proj.iter().find(|p| p.name == "physiotherapy").unwrap().value;
        assert!(physio > 10, "expected physiotherapy to grow, got {physio}");
        assert!(project(3, 35.0, 120, 120, &cur).is_none());
    }
}
