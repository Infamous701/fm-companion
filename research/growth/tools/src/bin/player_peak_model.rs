//! 10-season Multi-Year Stepped Player CA Growth & Career Peak Forecast Model.
//!
//! - Loads all 11 annual checkpoints (sim-00m.db .. sim-120m.db).
//! - Matches players strictly by (person_uid, birth_date) so recycled UIDs are excluded.
//! - Splits 80/20 strictly by person_uid % 5 (a test player is never seen in any training year).
//! - Fits a per-integer-age (15..=36) 1-year ridge regression model on all 10 annual transitions
//!   (including newgens!).
//! - Steps the 1-year model forward to predict 1y, 3y, 5y, and Career Peak CA (max CA over horizon),
//!   with calibrated [p10, p90] intervals and P(peak >= PA - 5) / P(peak >= PA - 2).
//! - Compares against an age+headroom+CA+GK baseline on held-out 20% players.
//! - Exports research/growth/player-forecast-model.json.
//!
//! Usage: player_peak_model <dir_with_sim_dbs>

use std::collections::HashMap;
use rusqlite::{Connection, OpenFlags};

const LABELS: [&str; 11] = [
    "00m", "12m", "24m", "36m", "48m", "60m", "72m", "84m", "96m", "108m", "120m",
];

#[derive(Clone)]
struct SnapPlayer {
    dob: String,
    age: f64,
    ca: f64,
    pa: f64,
    is_gk: f64,
    prof: f64,
    amb: f64,
    det: f64,
    wr: f64,
    inj: f64,
    tf: f64,
    yf: f64,
    free: f64,
    first_team: f64,
    ca_rel_club: f64,
}

fn parse_yr(date: &str) -> Option<f64> {
    let mut it = date.split('-');
    let y: f64 = it.next()?.parse().ok()?;
    let m: f64 = it.next()?.parse().ok()?;
    let d: f64 = it.next()?.parse().ok()?;
    Some(y + (m - 1.0) / 12.0 + (d - 1.0) / 365.25)
}

fn load_attr(conn: &Connection, name: &str) -> HashMap<i64, f64> {
    let mut out = HashMap::new();
    let aid: Option<i64> = conn
        .query_row(
            "SELECT attribute_id FROM attribute WHERE applies_to='player' AND name=?1",
            [name],
            |r| r.get(0),
        )
        .ok();
    if let Some(id) = aid {
        let mut st = conn
            .prepare("SELECT person_uid, value FROM player_attribute WHERE attribute_id=?1")
            .unwrap();
        for r in st
            .query_map([id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?)))
            .unwrap()
        {
            let (u, v) = r.unwrap();
            out.insert(u, v);
        }
    }
    out
}

fn load_year(path: &str) -> Result<HashMap<i64, SnapPlayer>, Box<dyn std::error::Error>> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let gdate: String = conn.query_row(
        "SELECT COALESCE(game_date,'2026-07-20') FROM scan ORDER BY scan_id DESC LIMIT 1",
        [],
        |r| r.get(0),
    )?;
    let ref_yr = parse_yr(&gdate).unwrap_or(2026.55);

    let det_m = load_attr(&conn, "determination");
    let wr_m = load_attr(&conn, "work_rate");
    let inj_m = load_attr(&conn, "injury_proneness");

    // Club first-team avg CA
    let mut club_avg: HashMap<i64, f64> = HashMap::new();
    {
        let mut st = conn.prepare(
            "SELECT ct.club_uid, AVG(pl.current_ability)
             FROM contract ct
             JOIN team t ON t.team_id = ct.team_id AND t.team_type = 0
             JOIN player pl ON pl.person_uid = ct.person_uid
             WHERE ct.club_uid IS NOT NULL
             GROUP BY ct.club_uid",
        )?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?)))? {
            let (cid, avg) = r?;
            club_avg.insert(cid, avg);
        }
    }

    let mut out = HashMap::with_capacity(90_000);
    let mut st = conn.prepare(
        "SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability, pl.potential_ability,
                COALESCE(pl.best_position,''),
                COALESCE(p.professionalism, 10), COALESCE(p.ambition, 10),
                ct.club_uid, COALESCE(t.team_type, 99),
                c.training_facilities, c.youth_facilities
         FROM player pl
         JOIN person p ON p.person_uid = pl.person_uid
         LEFT JOIN contract ct ON ct.person_uid = pl.person_uid
         LEFT JOIN club c ON c.club_uid = ct.club_uid
         LEFT JOIN team t ON t.team_id = ct.team_id",
    )?;
    for r in st.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, f64>(2)?,
            r.get::<_, f64>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, f64>(5)?,
            r.get::<_, f64>(6)?,
            r.get::<_, Option<i64>>(7)?,
            r.get::<_, i64>(8)?,
            r.get::<_, Option<f64>>(9)?,
            r.get::<_, Option<f64>>(10)?,
        ))
    })? {
        let (uid, dob, ca, pa, pos, prof, amb, cid, ttype, tf, yf) = r?;
        if dob.is_empty() {
            continue;
        }
        let Some(byr) = parse_yr(&dob) else { continue };
        let age = ref_yr - byr;
        let free = if cid.is_none() { 1.0 } else { 0.0 };
        let first_team = if cid.is_some() && ttype == 0 { 1.0 } else { 0.0 };
        let ca_rel_club = cid
            .and_then(|id| club_avg.get(&id))
            .map(|&avg| ((ca - avg) / 20.0).clamp(-2.5, 2.5))
            .unwrap_or(0.0);
        out.insert(
            uid,
            SnapPlayer {
                dob,
                age,
                ca,
                pa,
                is_gk: if pos == "GK" { 1.0 } else { 0.0 },
                prof,
                amb,
                det: *det_m.get(&uid).unwrap_or(&10.0),
                wr: *wr_m.get(&uid).unwrap_or(&10.0),
                inj: *inj_m.get(&uid).unwrap_or(&10.0),
                tf: tf.unwrap_or(10.0),
                yf: yf.unwrap_or(10.0),
                free,
                first_team,
                ca_rel_club,
            },
        );
    }
    Ok(out)
}

fn fit_ridge(xs: &[Vec<f64>], ys: &[f64], lambda: f64) -> Vec<f64> {
    let p = xs[0].len();
    let mut a = vec![vec![0.0_f64; p + 1]; p];
    for (x, &y) in xs.iter().zip(ys) {
        for i in 0..p {
            let xi = x[i];
            for j in i..p {
                a[i][j] += xi * x[j];
            }
            a[i][p] += xi * y;
        }
    }
    for i in 0..p {
        for j in 0..i {
            a[i][j] = a[j][i];
        }
        if i > 0 {
            a[i][i] += lambda;
        }
    }
    for col in 0..p {
        let mut pivot = col;
        for row in (col + 1)..p {
            if a[row][col].abs() > a[pivot][col].abs() {
                pivot = row;
            }
        }
        a.swap(col, pivot);
        let div = a[col][col];
        if div.abs() < 1e-12 {
            continue;
        }
        for j in col..=p {
            a[col][j] /= div;
        }
        for row in 0..p {
            if row == col {
                continue;
            }
            let f = a[row][col];
            if f != 0.0 {
                for j in col..=p {
                    a[row][j] -= f * a[col][j];
                }
            }
        }
    }
    (0..p).map(|i| a[i][p]).collect()
}

fn dot(x: &[f64], w: &[f64]) -> f64 {
    x.iter().zip(w).map(|(a, b)| a * b).sum()
}

/// Baseline features (age-binned, so only state variables).
fn feat_base(ca: f64, pa: f64, is_gk: f64) -> Vec<f64> {
    let hr = (pa - ca).max(0.0);
    vec![1.0, hr, hr.sqrt(), ca, is_gk, is_gk * hr]
}

/// Full features at one annual step.
fn feat_full(
    ca: f64,
    pa: f64,
    is_gk: f64,
    prof: f64,
    amb: f64,
    det: f64,
    wr: f64,
    inj: f64,
    tf: f64,
    yf: f64,
    free: f64,
    first_team: f64,
    ca_rel_club: f64,
) -> Vec<f64> {
    let hr = (pa - ca).max(0.0);
    let hr_s = hr / 30.0;
    let p_c = prof - 10.0;
    let a_c = amb - 10.0;
    let d_c = det - 10.0;
    let w_c = wr - 10.0;
    let i_c = inj - 10.0;
    let tf_c = tf - 12.0;
    let yf_c = yf - 12.0;
    vec![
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
        ca_rel_club,
    ]
}

/// Step a player forward `years` annual transitions using per-age weight tables.
/// Returns (ca_at_end, peak_ca_over_horizon, peak_age).
fn step_player(
    p: &SnapPlayer,
    years: usize,
    w_by_age: &HashMap<i32, Vec<f64>>,
    full: bool,
) -> (f64, f64, f64) {
    let mut ca = p.ca;
    let mut peak_ca = ca;
    let mut peak_age = p.age;
    let mut age = p.age;
    // Slight realistic mean-reversion of free_agent status over multi-year steps (uncontracted youth usually sign within 1-2 yrs)
    let mut free = p.free;
    let mut first_team = p.first_team;
    let mut ca_rel = p.ca_rel_club;

    for step in 0..years {
        let a_bin = (age.floor() as i32).clamp(15, 36);
        let Some(w) = w_by_age.get(&a_bin) else { break };
        let x = if full {
            feat_full(
                ca, p.pa, p.is_gk, p.prof, p.amb, p.det, p.wr, p.inj, p.tf, p.yf,
                free, first_team, ca_rel,
            )
        } else {
            feat_base(ca, p.pa, p.is_gk)
        };
        let dca = dot(&x, w);
        let next_ca = (ca + dca).clamp(1.0, p.pa);
        // Update dynamic state slightly for later steps
        if step >= 1 {
            free *= 0.4;
            // As CA rises toward club level, player is more likely to enter first team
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
    (ca, peak_ca, peak_age)
}

fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let idx = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted[idx]
}

/// Normal CDF approximation (Abramowitz & Stegun) for P(peak >= target)
fn norm_cdf(z: f64) -> f64 {
    let t = 1.0 / (1.0 + 0.2316419 * z.abs());
    let d = 0.3989422804014327 * (-0.5 * z * z).exp();
    let p = d * t * (0.31938153 + t * (-0.356563782 + t * (1.781477937 + t * (-1.821255978 + t * 1.330274429))));
    if z > 0.0 { 1.0 - p } else { p }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "research/growth".to_string());

    println!("Loading 11 annual checkpoints from {} ...", dir);
    let mut snaps = Vec::with_capacity(LABELS.len());
    for lbl in LABELS {
        let p = format!("{}/sim-{}.db", dir, lbl);
        let m = load_year(&p)?;
        println!("  sim-{:<4} -> {} players", lbl, m.len());
        snaps.push(m);
    }

    // 1. Collect all 1-year transitions (t -> t+1) split by uid % 5
    let mut tr_base_x: HashMap<i32, Vec<Vec<f64>>> = HashMap::new();
    let mut tr_full_x: HashMap<i32, Vec<Vec<f64>>> = HashMap::new();
    let mut tr_y: HashMap<i32, Vec<f64>> = HashMap::new();
    let mut te_trans: Vec<(i32, &SnapPlayer, f64)> = Vec::new();
    let mut total_tr = 0usize;

    for t in 0..10 {
        for (&uid, p0) in &snaps[t] {
            let Some(p1) = snaps[t + 1].get(&uid) else { continue };
            if p0.dob != p1.dob {
                continue;
            }
            let a_bin = p0.age.floor() as i32;
            if a_bin < 15 || a_bin > 36 {
                continue;
            }
            let dca = p1.ca - p0.ca;
            if uid.rem_euclid(5) != 0 {
                tr_base_x.entry(a_bin).or_default().push(feat_base(p0.ca, p0.pa, p0.is_gk));
                tr_full_x.entry(a_bin).or_default().push(feat_full(
                    p0.ca, p0.pa, p0.is_gk, p0.prof, p0.amb, p0.det, p0.wr, p0.inj,
                    p0.tf, p0.yf, p0.free, p0.first_team, p0.ca_rel_club,
                ));
                tr_y.entry(a_bin).or_default().push(dca);
                total_tr += 1;
            } else {
                te_trans.push((a_bin, p0, dca));
            }
        }
    }

    println!("\n1-Year transitions collected: train={}, test={}", total_tr, te_trans.len());

    let mut w_base: HashMap<i32, Vec<f64>> = HashMap::new();
    let mut w_full: HashMap<i32, Vec<f64>> = HashMap::new();
    for a in 15..=36 {
        if let (Some(xb), Some(xf), Some(y)) = (tr_base_x.get(&a), tr_full_x.get(&a), tr_y.get(&a)) {
            w_base.insert(a, fit_ridge(xb, y, 5.0));
            w_full.insert(a, fit_ridge(xf, y, 5.0));
        }
    }

    // Evaluate 1-year step accuracy on held-out test set
    let eval_1y = |full: bool, wmap: &HashMap<i32, Vec<f64>>, min_a: i32, max_a: i32, min_hr: f64| {
        let (mut mae, mut mse, mut tss, mut cnt) = (0.0, 0.0, 0.0, 0usize);
        let ys: Vec<f64> = te_trans
            .iter()
            .filter(|(a, p, _)| *a >= min_a && *a <= max_a && (p.pa - p.ca) >= min_hr)
            .map(|(_, _, y)| *y)
            .collect();
        let mean_y = ys.iter().sum::<f64>() / ys.len().max(1) as f64;
        for &(a, p, y) in &te_trans {
            if a < min_a || a > max_a || (p.pa - p.ca) < min_hr {
                continue;
            }
            let x = if full {
                feat_full(
                    p.ca, p.pa, p.is_gk, p.prof, p.amb, p.det, p.wr, p.inj,
                    p.tf, p.yf, p.free, p.first_team, p.ca_rel_club,
                )
            } else {
                feat_base(p.ca, p.pa, p.is_gk)
            };
            let pred = dot(&x, &wmap[&a]).min(p.pa - p.ca);
            mae += (y - pred).abs();
            mse += (y - pred).powi(2);
            tss += (y - mean_y).powi(2);
            cnt += 1;
        }
        let n = cnt.max(1) as f64;
        (cnt, mae / n, (mse / n).sqrt(), 1.0 - mse / tss)
    };

    println!("\n=== 1-YEAR STEP ACCURACY (held-out 20% players across all 10 seasons) ===");
    let (n1, mb1, rb1, r2b1) = eval_1y(false, &w_base, 15, 36, 0.0);
    let (_, mf1, rf1, r2f1) = eval_1y(true, &w_full, 15, 36, 0.0);
    println!("  All ages (15-36, n={}): Base MAE={:.2} RMSE={:.2} R2={:.3} | Full MAE={:.2} RMSE={:.2} R2={:.3}", n1, mb1, rb1, r2b1, mf1, rf1, r2f1);
    let (n2, mb2, rb2, r2b2) = eval_1y(false, &w_base, 15, 23, 10.0);
    let (_, mf2, rf2, r2f2) = eval_1y(true, &w_full, 15, 23, 10.0);
    println!("  Young (15-23, hr>=10, n={}): Base MAE={:.2} RMSE={:.2} R2={:.3} | Full MAE={:.2} RMSE={:.2} R2={:.3}", n2, mb2, rb2, r2b2, mf2, rf2, r2f2);

    // 2. Multi-year stepped horizon validation on players from t=0 (and newgens at t=1,2,3 -> 5y)
    println!("\n=== MULTI-YEAR STEPPED FORECAST VALIDATION (held-out 20% players, start age 15-23, hr >= 10) ===");
    println!("{:<14} {:>7} {:>10} {:>10} {:>10} {:>10} {:>8} {:>8}", "Horizon", "n_test", "Base MAE", "Full MAE", "Base R2", "Full R2", "Bias", "RMSE");
    for h in [1usize, 3, 5, 7, 10] {
        let (mut b_ae, mut f_ae, mut b_se, mut f_se, mut bias, mut n) = (0.0, 0.0, 0.0, 0.0, 0.0, 0usize);
        let mut ys = Vec::new();
        for (&uid, p0) in &snaps[0] {
            if uid.rem_euclid(5) != 0 { continue; }
            if p0.age < 15.0 || p0.age >= 24.0 || (p0.pa - p0.ca) < 10.0 { continue; }
            let Some(ph) = snaps[h].get(&uid) else { continue };
            if p0.dob != ph.dob { continue; }
            ys.push(ph.ca - p0.ca);
        }
        let mean_y = ys.iter().sum::<f64>() / ys.len().max(1) as f64;
        let mut tss = 0.0;
        for (&uid, p0) in &snaps[0] {
            if uid.rem_euclid(5) != 0 { continue; }
            if p0.age < 15.0 || p0.age >= 24.0 || (p0.pa - p0.ca) < 10.0 { continue; }
            let Some(ph) = snaps[h].get(&uid) else { continue };
            if p0.dob != ph.dob { continue; }
            let actual = ph.ca - p0.ca;
            let (pb_ca, _, _) = step_player(p0, h, &w_base, false);
            let (pf_ca, _, _) = step_player(p0, h, &w_full, true);
            let eb = actual - (pb_ca - p0.ca);
            let ef = actual - (pf_ca - p0.ca);
            b_ae += eb.abs();
            f_ae += ef.abs();
            b_se += eb * eb;
            f_se += ef * ef;
            bias += (pf_ca - p0.ca) - actual;
            tss += (actual - mean_y).powi(2);
            n += 1;
        }
        let nf = n.max(1) as f64;
        println!(
            "+{:<2} yr (t={:<2}) {:>7} {:>10.2} {:>10.2} {:>10.3} {:>10.3} {:>+8.2} {:>8.2}",
            h, h, n, b_ae / nf, f_ae / nf, 1.0 - b_se / tss, 1.0 - f_se / tss, bias / nf, (f_se / nf).sqrt()
        );
    }

    // 3. TRUE CAREER PEAK CA VALIDATION (players starting age 15-22 at t=0, tracked across ALL 11 checkpoints 0..=10!)
    // Observed Career Peak CA = max CA across all checkpoints where player exists!
    // Predicted Career Peak CA = step_player(p0, 10, &w_full, true).1
    let mut tr_peak_res: HashMap<(i32, i32), Vec<f64>> = HashMap::new(); // (age_band, hr_band) -> residuals
    let age_band = |age: f64| -> i32 {
        if age < 18.0 { 0 } else if age < 21.0 { 1 } else { 2 }
    };
    let hr_band = |hr: f64| -> i32 {
        if hr < 25.0 { 0 } else if hr < 45.0 { 1 } else { 2 }
    };

    // Also compute actual peak age for Outfield vs GK (among players starting age 16-20 with hr >= 15 who survive to at least t=8)
    let mut peak_ages_out = Vec::new();
    let mut peak_ages_gk = Vec::new();

    // Train residuals on uid % 5 != 0
    for (&uid, p0) in &snaps[0] {
        if p0.age < 15.0 || p0.age >= 23.0 || (p0.pa - p0.ca) < 10.0 { continue; }
        let mut obs_peak = p0.ca;
        let mut obs_peak_age = p0.age;
        let mut last_t = 0usize;
        for t in 1..=10 {
            if let Some(pt) = snaps[t].get(&uid) {
                if pt.dob == p0.dob {
                    last_t = t;
                    if pt.ca > obs_peak {
                        obs_peak = pt.ca;
                        obs_peak_age = pt.age;
                    }
                }
            }
        }
        if last_t < 7 { continue; } // need at least 7 years observed to see real career peak
        if p0.age >= 16.0 && p0.age < 20.0 && (p0.pa - p0.ca) >= 15.0 && last_t >= 9 {
            if p0.is_gk > 0.5 { peak_ages_gk.push(obs_peak_age); } else { peak_ages_out.push(obs_peak_age); }
        }
        if uid.rem_euclid(5) != 0 {
            let (_, pred_peak, _) = step_player(p0, last_t, &w_full, true);
            tr_peak_res
                .entry((age_band(p0.age), hr_band(p0.pa - p0.ca)))
                .or_default()
                .push(obs_peak - pred_peak);
        }
    }

    // Fit residual quantiles & sigma per (age_band, hr_band)
    let mut cal: HashMap<(i32, i32), (f64, f64, f64, f64)> = HashMap::new(); // (q10, q50, q90, sd)
    for (k, v) in &mut tr_peak_res {
        v.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let mean = v.iter().sum::<f64>() / v.len() as f64;
        let sd = (v.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
        cal.insert(*k, (quantile(v, 0.10), quantile(v, 0.50), quantile(v, 0.90), sd));
    }

    // Evaluate Career Peak CA + [p10, p90] coverage + P(hit PA <= 5) calibration on held-out 20%!
    let mut te_n = 0usize;
    let mut b_ae = 0.0;
    let mut f_ae = 0.0;
    let mut f_se = 0.0;
    let mut b_se = 0.0;
    let mut in_80 = 0usize;
    let mut ys_peak = Vec::new();
    let mut prob_bins: Vec<(usize, f64, usize)> = vec![(0, 0.0, 0); 5]; // (count, sum_pred_p, actual_hits) for hit <= 5
    let mut actual_hit5_tot = 0usize;
    let mut pred_hit5_tot = 0.0;

    for (&uid, p0) in &snaps[0] {
        if uid.rem_euclid(5) != 0 { continue; }
        if p0.age < 15.0 || p0.age >= 23.0 || (p0.pa - p0.ca) < 10.0 { continue; }
        let mut obs_peak = p0.ca;
        let mut last_t = 0usize;
        for t in 1..=10 {
            if let Some(pt) = snaps[t].get(&uid) {
                if pt.dob == p0.dob {
                    last_t = t;
                    if pt.ca > obs_peak { obs_peak = pt.ca; }
                }
            }
        }
        if last_t < 7 { continue; }
        let (_, pred_b, _) = step_player(p0, last_t, &w_base, false);
        let (_, pred_f, _) = step_player(p0, last_t, &w_full, true);
        let &(q10, q50, q90, sd) = cal.get(&(age_band(p0.age), hr_band(p0.pa - p0.ca))).unwrap_or(&(-10.0, 0.0, 10.0, 9.0));
        let med_f = (pred_f + q50).clamp(p0.ca, p0.pa);
        let lo = (pred_f + q10).clamp(p0.ca, p0.pa);
        let hi = (pred_f + q90).clamp(p0.ca, p0.pa);

        b_ae += (obs_peak - pred_b).abs();
        f_ae += (obs_peak - med_f).abs();
        b_se += (obs_peak - pred_b).powi(2);
        f_se += (obs_peak - med_f).powi(2);
        if obs_peak >= lo - 0.5 && obs_peak <= hi + 0.5 {
            in_80 += 1;
        }
        ys_peak.push(obs_peak);

        // Probability of reaching within 5 of PA: P(obs_peak >= pa - 5) using normal approx around pred_f + q50 with sd
        let target = p0.pa - 5.0;
        let z = (med_f - target) / sd.max(1.0);
        let p_hit5 = norm_cdf(z);
        let actual_hit5 = obs_peak >= target;
        let bin = ((p_hit5 * 5.0).floor() as usize).min(4);
        prob_bins[bin].0 += 1;
        prob_bins[bin].1 += p_hit5;
        if actual_hit5 {
            prob_bins[bin].2 += 1;
            actual_hit5_tot += 1;
        }
        pred_hit5_tot += p_hit5;
        te_n += 1;
    }

    let mean_pk = ys_peak.iter().sum::<f64>() / ys_peak.len().max(1) as f64;
    let tss_pk: f64 = ys_peak.iter().map(|y| (y - mean_pk).powi(2)).sum();
    let tnf = te_n.max(1) as f64;
    println!("\n=== TRUE CAREER PEAK CA FORECAST (held-out 20%, start age 15-22, hr >= 10, observed 7-10 yrs; n={}) ===", te_n);
    println!("  Baseline (age + hr + CA + GK): MAE = {:.2} CA | RMSE = {:.2} CA | R2 = {:.3}", b_ae / tnf, (b_se / tnf).sqrt(), 1.0 - b_se / tss_pk);
    println!("  Full (+ mentals + facilities): MAE = {:.2} CA | RMSE = {:.2} CA | R2 = {:.3}", f_ae / tnf, (f_se / tnf).sqrt(), 1.0 - f_se / tss_pk);
    println!("  Calibrated [p10, p90] coverage: {:.1}% (target: 80.0%)", 100.0 * in_80 as f64 / tnf);
    println!("  Hit within 5 of PA: predicted avg {:.1}% vs actual {:.1}%", 100.0 * pred_hit5_tot / tnf, 100.0 * actual_hit5_tot as f64 / tnf);
    println!("  Calibration by predicted probability bin (Hit <= 5 of PA):");
    for (i, &(cnt, sum_p, hits)) in prob_bins.iter().enumerate() {
        if cnt == 0 { continue; }
        println!(
            "    {:>2}%-{:<3}% : n={:<5} pred={:>5.1}%  actual={:>5.1}%",
            i * 20, (i + 1) * 20, cnt, 100.0 * sum_p / cnt as f64, 100.0 * hits as f64 / cnt as f64
        );
    }

    peak_ages_out.sort_by(|a, b| a.partial_cmp(b).unwrap());
    peak_ages_gk.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!(
        "\nOBSERVED CAREER PEAK AGE (start age 16-19, hr >= 15, survived 9-10 yrs):\n  Outfield (n={}): p25={:.1}  median={:.1}  p75={:.1}\n  GK       (n={}): p25={:.1}  median={:.1}  p75={:.1}",
        peak_ages_out.len(), quantile(&peak_ages_out, 0.25), quantile(&peak_ages_out, 0.50), quantile(&peak_ages_out, 0.75),
        peak_ages_gk.len(), quantile(&peak_ages_gk, 0.25), quantile(&peak_ages_gk, 0.50), quantile(&peak_ages_gk, 0.75)
    );

    // Export model JSON
    let mut ages_json = serde_json::Map::new();
    for a in 15..=36 {
        if let Some(w) = w_full.get(&a) {
            let rounded: Vec<f64> = w.iter().map(|v| (v * 10000.0).round() / 10000.0).collect();
            ages_json.insert(a.to_string(), serde_json::json!(rounded));
        }
    }
    let mut cal_json = serde_json::Map::new();
    for ((ab, hb), &(q10, q50, q90, sd)) in &cal {
        cal_json.insert(
            format!("age{}_hr{}", ab, hb),
            serde_json::json!({
                "q10": (q10 * 100.0).round() / 100.0,
                "q50": (q50 * 100.0).round() / 100.0,
                "q90": (q90 * 100.0).round() / 100.0,
                "sd":  (sd  * 100.0).round() / 100.0,
            }),
        );
    }
    let model_json = serde_json::json!({
        "_note": "10-season stepped 1-year Player CA Growth & Career Peak forecast model fitted on FM27 27.1 (sim-00m .. sim-120m, 80/20 split by uid % 5). Isolated research artifact.",
        "features": [
            "1", "hr", "sqrt_hr", "ca", "is_gk", "is_gk*hr",
            "prof-10", "amb-10", "det-10", "wr-10", "inj-10",
            "(prof-10)*hr/30", "(amb-10)*hr/30", "(det-10)*hr/30",
            "tf-12", "yf-12", "(tf-12)*hr/30", "(yf-12)*hr/30",
            "free_agent", "in_first_team", "ca_rel_club"
        ],
        "weights_by_age": ages_json,
        "peak_residual_calibration": cal_json
    });
    let out_path = format!("{}/player-forecast-model.json", dir);
    std::fs::write(&out_path, serde_json::to_string_pretty(&model_json)?)?;
    println!("\nWrote {}", out_path);

    Ok(())
}
