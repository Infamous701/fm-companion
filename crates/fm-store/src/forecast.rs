//! Realistic career peak CA forecast for young players.
//!
//! Embedded model: `models/fm27-player-forecast.json`, fitted on 10 seasons (747k annual player
//! transitions) of FM27 27.1 (`research/growth/REPORT.md`). Steps a per-integer-age 1-year ridge
//! regression forward through peak age, then applies empirical `[p10, p50, p90]` residual
//! calibration per `(age_band, headroom_band)`.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

const MODEL_JSON: &str = include_str!("../../../models/fm27-player-forecast.json");

const FEATURES: [&str; 21] = [
    "1",
    "hr",
    "sqrt_hr",
    "ca",
    "is_gk",
    "is_gk*hr",
    "prof-10",
    "amb-10",
    "det-10",
    "wr-10",
    "inj-10",
    "(prof-10)*hr/30",
    "(amb-10)*hr/30",
    "(det-10)*hr/30",
    "tf-12",
    "yf-12",
    "(tf-12)*hr/30",
    "(yf-12)*hr/30",
    "free_agent",
    "in_first_team",
    "ca_rel_club",
];

/// Above this age, average player growth is flat or negative in FM27, so no growth forecast is shown.
pub const MAX_FORECAST_AGE: f64 = 25.0;

#[derive(Debug, Deserialize)]
struct Model {
    features: Vec<String>,
    weights_by_age: HashMap<String, Vec<f64>>,
    peak_residual_calibration: HashMap<String, Calibration>,
}

#[derive(Debug, Deserialize)]
struct Calibration {
    q10: f64,
    q50: f64,
    q90: f64,
    sd: f64,
}

fn load(json: &str) -> Result<Model, String> {
    let m: Model = serde_json::from_str(json).map_err(|e| e.to_string())?;
    if m.features != FEATURES {
        return Err(format!("unexpected forecast features {:?}", m.features));
    }
    for (age, w) in &m.weights_by_age {
        if w.len() != FEATURES.len() {
            return Err(format!("age {age}: {} weights, expected {}", w.len(), FEATURES.len()));
        }
    }
    Ok(m)
}

fn model() -> Option<&'static Model> {
    static MODEL: OnceLock<Option<Model>> = OnceLock::new();
    MODEL.get_or_init(|| load(MODEL_JSON).ok()).as_ref()
}

/// Inputs for forecasting a player's realistic career peak CA.
#[derive(Debug, Clone, Copy)]
pub struct ForecastInput {
    pub age_years: f64,
    pub ca: i64,
    pub pa: i64,
    pub is_gk: bool,
    pub professionalism: f64,
    pub ambition: f64,
    pub determination: f64,
    pub work_rate: f64,
    pub injury_proneness: f64,
    pub training_facilities: f64,
    pub youth_facilities: f64,
    pub free_agent: bool,
    pub in_first_team: bool,
    /// `(ca - club_first_team_avg_ca) / 20.0`, clamped to `-2.5..=2.5`.
    pub ca_rel_club: f64,
}

/// Realistic career peak CA forecast for a player with room to grow (`pa > ca` and age < 25).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PeakForecast {
    /// Expected (median) career peak CA, clamped to `[ca, pa]`.
    pub expected: i64,
    /// 10th percentile peak CA (conservative outcome).
    pub low: i64,
    /// 90th percentile peak CA (upside outcome).
    pub high: i64,
    /// Expected age at peak.
    pub peak_age: i64,
    /// Estimated percentage chance (0-95) of reaching within 5 CA of PA.
    pub chance_pa: i64,
    /// Expected peak CA if developed at the user's club (when the player is elsewhere and it differs by >= 2 CA).
    pub at_my_club: Option<i64>,
    /// Name of the user's club when `at_my_club` is set.
    pub my_club_name: Option<String>,
}

fn norm_cdf(z: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.2316419 * z.abs());
    let d = 0.3989422804014327 * (-0.5 * z * z).exp();
    let p = d
        * t
        * (0.31938153
            + t * (-0.356563782 + t * (1.781477937 + t * (-1.821255978 + t * 1.330274429))));
    if z > 0.0 { 1.0 - p } else { p }
}

fn step_forward(m: &Model, inp: &ForecastInput, years: usize) -> Option<(f64, f64, f64)> {
    let mut ca = inp.ca as f64;
    let pa = inp.pa as f64;
    let mut peak_ca = ca;
    let mut peak_age = inp.age_years;
    let mut age = inp.age_years;
    let mut free = if inp.free_agent { 1.0 } else { 0.0 };
    let mut first_team = if inp.in_first_team { 1.0 } else { 0.0 };
    let mut ca_rel = inp.ca_rel_club.clamp(-2.5, 2.5);
    let is_gk = if inp.is_gk { 1.0 } else { 0.0 };
    let p_c = inp.professionalism - 10.0;
    let a_c = inp.ambition - 10.0;
    let d_c = inp.determination - 10.0;
    let w_c = inp.work_rate - 10.0;
    let i_c = inp.injury_proneness - 10.0;
    let tf_c = inp.training_facilities - 12.0;
    let yf_c = inp.youth_facilities - 12.0;

    for step in 0..years {
        let a_bin = (age.floor() as i32).clamp(15, 36);
        let w = m.weights_by_age.get(&a_bin.to_string())?;
        let hr = (pa - ca).max(0.0);
        let hr_s = hr / 30.0;
        let x = [
            1.0,
            hr,
            hr.sqrt(),
            ca,
            is_gk,
            is_gk * hr,
            p_c,
            a_c,
            d_c,
            w_c,
            i_c,
            p_c * hr_s,
            a_c * hr_s,
            d_c * hr_s,
            tf_c,
            yf_c,
            tf_c * hr_s,
            yf_c * hr_s,
            free,
            first_team,
            ca_rel,
        ];
        let dca: f64 = x.iter().zip(w).map(|(a, b)| a * b).sum();
        let next_ca = (ca + dca).clamp(1.0, pa);
        if step >= 1 {
            free *= 0.4;
            ca_rel = (ca_rel + dca / 25.0).clamp(-2.0, 2.0);
            if age >= 20.0 && first_team < 0.7 {
                first_team = (first_team + 0.25).min(0.85);
            }
        }
        ca = next_ca;
        age += 1.0;
        if ca > peak_ca {
            peak_ca = ca;
            peak_age = age;
        }
    }
    Some((ca, peak_ca, peak_age))
}

fn step_peak(m: &Model, inp: &ForecastInput) -> Option<(f64, f64)> {
    let years = ((28.0 - inp.age_years.floor()) as usize).clamp(1, 10);
    let (_, peak_ca, peak_age) = step_forward(m, inp, years)?;
    Some((peak_ca, peak_age))
}

/// Forecasts a player's expected CA `years` seasons from now (works for any age `>= 14.0`,
/// including prime stability and post-prime aging decline).
pub fn predict_in_years(inp: &ForecastInput, years: usize) -> Option<i64> {
    if inp.age_years < 14.0 || years == 0 {
        return None;
    }
    let m = model()?;
    let (end_ca, _, _) = step_forward(m, inp, years)?;
    Some(end_ca.round() as i64)
}

fn calibration(m: &Model, age: f64, hr: f64) -> (f64, f64, f64, f64) {
    let ab = if age < 18.0 { 0 } else if age < 21.0 { 1 } else { 2 };
    let hb = if hr < 25.0 { 0 } else if hr < 45.0 { 1 } else { 2 };
    m.peak_residual_calibration
        .get(&format!("age{ab}_hr{hb}"))
        .map(|c| (c.q10, c.q50, c.q90, c.sd))
        .unwrap_or((-8.0, 0.0, 8.0, 8.0))
}

/// Forecasts a player's realistic career peak CA. Returns `None` when `pa <= ca`, age is 25+,
/// or the model cannot be loaded.
pub fn predict(inp: &ForecastInput) -> Option<PeakForecast> {
    if inp.pa <= inp.ca || inp.age_years < 14.0 || inp.age_years >= MAX_FORECAST_AGE {
        return None;
    }
    let m = model()?;
    let (raw_peak, peak_age) = step_peak(m, inp)?;
    let hr = (inp.pa - inp.ca) as f64;
    let (q10, q50, q90, sd) = calibration(m, inp.age_years, hr);

    let ca_f = inp.ca as f64;
    let pa_f = inp.pa as f64;
    let med = (raw_peak + q50).clamp(ca_f, pa_f);
    let lo = (raw_peak + q10).clamp(ca_f, med);
    let hi = (raw_peak + q90).clamp(med, pa_f);

    let expected = med.round() as i64;
    let low = (lo.round() as i64).min(expected);
    let high = (hi.round() as i64).max(expected);

    let target = pa_f - 5.0;
    let chance = if ca_f >= target {
        95
    } else {
        let p = norm_cdf((med - target) / sd.max(1.0));
        (p * 100.0).round().clamp(0.0, 95.0) as i64
    };

    Some(PeakForecast {
        expected,
        low,
        high,
        peak_age: peak_age.round() as i64,
        chance_pa: chance,
        at_my_club: None,
        my_club_name: None,
    })
}

/// 75th-percentile career peak CA ("good development" / human-managed outcome with regular
/// minutes and mentoring). Interpolates between `q50` and `q90` using the normal-quantile ratio
/// `z_0.75 / z_0.90 = 0.526`.
pub fn predict_p75(inp: &ForecastInput) -> Option<i64> {
    if inp.pa <= inp.ca || inp.age_years < 14.0 || inp.age_years >= MAX_FORECAST_AGE {
        return None;
    }
    let m = model()?;
    let (raw_peak, _) = step_peak(m, inp)?;
    let hr = (inp.pa - inp.ca) as f64;
    let (_, q50, q90, _) = calibration(m, inp.age_years, hr);
    let q75 = q50 + 0.526 * (q90 - q50);
    let p75 = (raw_peak + q75).clamp(inp.ca as f64, inp.pa as f64);
    Some(p75.round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wonderkid(prof: f64, tf: f64) -> ForecastInput {
        ForecastInput {
            age_years: 17.0,
            ca: 110,
            pa: 180,
            is_gk: false,
            professionalism: prof,
            ambition: 15.0,
            determination: 15.0,
            work_rate: 13.0,
            injury_proneness: 8.0,
            training_facilities: tf,
            youth_facilities: tf,
            free_agent: false,
            in_first_team: false,
            ca_rel_club: -0.5,
        }
    }

    #[test]
    fn embedded_model_loads() {
        assert!(model().is_some());
    }

    #[test]
    fn none_when_at_pa_or_past_growth_age() {
        let mut at_ceiling = wonderkid(15.0, 16.0);
        at_ceiling.ca = 180;
        assert!(predict(&at_ceiling).is_none());

        let mut older = wonderkid(15.0, 16.0);
        older.age_years = 26.0;
        assert!(predict(&older).is_none());
    }

    #[test]
    fn professionalism_and_facilities_raise_expected_peak() {
        let low = predict(&wonderkid(6.0, 8.0)).unwrap();
        let high = predict(&wonderkid(18.0, 18.0)).unwrap();
        assert!(low.low <= low.expected && low.expected <= low.high);
        assert!(low.low >= 110 && low.high <= 180);
        assert!(high.expected > low.expected + 10, "high={high:?} vs low={low:?}");
        assert!(high.chance_pa > low.chance_pa);
        let p75 = predict_p75(&wonderkid(18.0, 18.0)).unwrap();
        assert!(p75 >= high.expected && p75 <= high.high);
    }

    #[test]
    fn three_year_horizon_grows_youth_and_declines_veterans() {
        let young = wonderkid(16.0, 16.0);
        let y3 = predict_in_years(&young, 3).unwrap();
        assert!(y3 > young.ca + 15 && y3 <= young.pa, "expected strong 3y growth, got {y3}");

        let mut vet = wonderkid(13.0, 15.0);
        vet.age_years = 32.0;
        vet.ca = 160;
        vet.pa = 175;
        vet.in_first_team = true;
        let v3 = predict_in_years(&vet, 3).unwrap();
        assert!(v3 < vet.ca - 5, "expected 32yo decline over 3y, got {v3}");
    }
}
