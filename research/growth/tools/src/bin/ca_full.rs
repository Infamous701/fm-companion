//! Stage 9: Full FM27 CA (RCA) Reverse-Engineering & Validation
//!   1. Check freshly spawned regens vs older players (hysteresis floor check)
//!   2. Fit clean M1 (wmean + clamp with weak_foot inside) for all 10 distinct position groups
//!   3. Check male vs female with M1
//!   4. Crack the exact multi-position rule (familiarity discount curve + versatility cost)
//!   5. Full held-out benchmark on ALL players in raw-120m and raw-00m (both raw 0-100 AND rounded 1-20!)
//!
//! Usage:
//!   cargo run --release --bin ca_full -- d:\Study\Code\fm-companion\research\growth d:\Study\Code\fm-companion\models\fm27-potential.json

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader};

const POS_NAMES: [&str; 15] = [
    "GK", "SW", "DL", "DC", "DR", "DM", "ML", "MC", "MR", "AML", "AMC", "AMR", "ST", "WBL", "WBR",
];

const OUTFIELD_VISIBLE: [&str; 36] = [
    "crossing", "dribbling", "finishing", "heading", "long_shots", "marking", "off_the_ball",
    "passing", "penalty_taking", "tackling", "vision", "anticipation", "decisions", "positioning",
    "first_touch", "technique", "flair", "corners", "teamwork", "work_rate", "long_throws",
    "acceleration", "free_kicks", "strength", "stamina", "pace", "jumping_reach", "leadership",
    "balance", "bravery", "aggression", "agility", "natural_fitness", "determination", "composure",
    "concentration",
];

const GK_VISIBLE: [&str; 37] = [
    "handling", "aerial_reach", "command_of_area", "communication", "kicking", "throwing",
    "one_on_ones", "reflexes", "eccentricity", "rushing_out", "punching",
    "passing", "penalty_taking", "vision", "anticipation", "decisions", "positioning",
    "first_touch", "technique", "flair", "teamwork", "work_rate",
    "acceleration", "free_kicks", "strength", "stamina", "pace", "jumping_reach", "leadership",
    "balance", "bravery", "aggression", "agility", "natural_fitness", "determination", "composure",
    "concentration",
];

const SYM_GROUPS: [&str; 9] = ["DC", "FB", "WB", "DM", "MC", "WM", "AMC", "W", "ST"];

fn pos_to_sym(pi: usize) -> Option<&'static str> {
    match POS_NAMES[pi] {
        "DC" => Some("DC"),
        "DL" | "DR" => Some("FB"),
        "WBL" | "WBR" => Some("WB"),
        "DM" => Some("DM"),
        "MC" => Some("MC"),
        "ML" | "MR" => Some("WM"),
        "AMC" => Some("AMC"),
        "AML" | "AMR" => Some("W"),
        "ST" => Some("ST"),
        _ => None,
    }
}

fn pos_group_old(pi: usize) -> &'static str {
    match POS_NAMES[pi] {
        "GK" => "GK",
        "DC" | "SW" => "DC",
        "DL" | "DR" | "WBL" | "WBR" => "FB",
        "DM" => "DM",
        "MC" => "MC",
        "AMC" => "AMC",
        "ML" | "MR" | "AML" | "AMR" => "W",
        "ST" => "ST",
        _ => "MC",
    }
}

#[derive(Clone)]
struct Player {
    uid: i64,
    dob: String,
    female: u8,
    ca: f64,
    pos: [u8; 15],
    attrs: Vec<f64>,
}

fn load_csv(path: &str) -> Result<(HashMap<String, usize>, Vec<Player>), Box<dyn std::error::Error>> {
    let f = File::open(path)?;
    let mut r = BufReader::new(f);
    let mut header = String::new();
    r.read_line(&mut header)?;
    let cols: Vec<&str> = header.trim_end_matches(&['\r', '\n'][..]).split(',').collect();
    let mut attr_idx = HashMap::new();
    for (i, n) in cols[22..].iter().enumerate() {
        attr_idx.insert(n.to_string(), i);
    }
    let n_trailing = cols.len() - 2;
    let n_attrs = cols.len() - 22;

    let mut players = Vec::with_capacity(90_000);
    let mut line = String::new();
    while r.read_line(&mut line)? > 0 {
        let s = line.trim_end_matches(&['\r', '\n'][..]);
        if s.is_empty() { line.clear(); continue; }
        let parts: Vec<&str> = s.split(',').collect();
        if parts.len() < n_trailing + 2 { line.clear(); continue; }
        let Ok(uid) = parts[0].parse::<i64>() else { line.clear(); continue; };
        let t = &parts[parts.len() - n_trailing..];
        let dob = t[0].to_string();
        let female: u8 = t[1].parse().unwrap_or(0);
        let ca: f64 = t[2].parse().unwrap_or(0.0);
        let mut pos = [0u8; 15];
        for i in 0..15 { pos[i] = t[5 + i].parse().unwrap_or(0); }
        let mut attrs = Vec::with_capacity(n_attrs);
        for i in 0..n_attrs { attrs.push(t[20 + i].parse().unwrap_or(0.0)); }
        if ca > 0.0 {
            players.push(Player { uid, dob, female, ca, pos, attrs });
        }
        line.clear();
    }
    Ok((attr_idx, players))
}

fn fit_ridge(xs: &[Vec<f64>], ys: &[f64], lambda: f64) -> Vec<f64> {
    let p = xs[0].len();
    let mut a = vec![vec![0.0_f64; p + 1]; p];
    for (x, &y) in xs.iter().zip(ys.iter()) {
        for i in 0..p {
            let xi = x[i];
            if xi == 0.0 { continue; }
            for j in i..p { a[i][j] += xi * x[j]; }
            a[i][p] += xi * y;
        }
    }
    for i in 0..p {
        for j in 0..i { a[i][j] = a[j][i]; }
        if i > 0 { a[i][i] += lambda; }
    }
    for col in 0..p {
        let mut pivot = col;
        for row in (col + 1)..p {
            if a[row][col].abs() > a[pivot][col].abs() { pivot = row; }
        }
        a.swap(col, pivot);
        let div = a[col][col];
        if div.abs() < 1e-12 { continue; }
        for j in col..=p { a[col][j] /= div; }
        for row in 0..p {
            if row == col { continue; }
            let f = a[row][col];
            if f == 0.0 { continue; }
            for j in col..=p { a[row][j] -= f * a[col][j]; }
        }
    }
    (0..p).map(|i| a[i][p]).collect()
}

fn dot(w: &[f64], x: &[f64]) -> f64 {
    w.iter().zip(x.iter()).map(|(a, b)| a * b).sum()
}

fn best_pos(pos: &[u8; 15]) -> (usize, u8, u8) {
    let mut bi = 0; let mut bv = 0; let mut sv = 0;
    for i in 0..15 {
        let v = pos[i];
        if v > bv { sv = bv; bv = v; bi = i; } else if v > sv { sv = v; }
    }
    (bi, bv, sv)
}

fn raw_to_20(raw: f64) -> f64 {
    (raw / 5.0).round().clamp(1.0, 20.0)
}

struct M1Model {
    intercept: f64,
    w: Vec<f64>,       // visible attrs
    w_wf: f64,
    w_pos: Vec<f64>,   // non-negative weights used for wmean & clamp
    w_wf_pos: f64,
    w_sum: f64,
    t: f64,
    c_clamp: f64,
}

impl M1Model {
    fn fit(tr: &[&Player], idxs: &[usize], lf_i: usize, rf_i: usize, use_raw: bool, t_grid: &[f64]) -> Self {
        let val = |p: &Player, idx: usize| -> f64 {
            if use_raw { p.attrs[idx] / 5.0 } else { raw_to_20(p.attrs[idx]) }
        };
        let wf_of = |p: &Player| -> f64 {
            let l = p.attrs[lf_i]; let r = p.attrs[rf_i];
            if use_raw { l.min(r) / 5.0 } else { raw_to_20(l.min(r)) }
        };
        let tr_y: Vec<f64> = tr.iter().map(|p| p.ca).collect();
        let tr_lin: Vec<Vec<f64>> = tr.iter().map(|p| {
            let mut x = Vec::with_capacity(idxs.len() + 2);
            x.push(1.0);
            for &idx in idxs { x.push(val(p, idx)); }
            x.push(wf_of(p));
            x
        }).collect();
        let lam = if tr.len() < 400 { 1.0 } else { 1e-3 };
        let w0 = fit_ridge(&tr_lin, &tr_y, lam);
        let w_pos: Vec<f64> = (0..idxs.len()).map(|i| w0[1 + i].max(0.0)).collect();
        let w_wf_pos = w0[1 + idxs.len()].max(0.0);
        let w_sum = w_pos.iter().sum::<f64>() + w_wf_pos;

        // Pick best T via simple 80/20 internal split of tr
        let mut best_t = 1.9;
        let mut best_mse = f64::INFINITY;
        for &t in t_grid {
            let mut itx = Vec::new(); let mut ity = Vec::new();
            let mut ivx = Vec::new(); let mut ivy = Vec::new();
            for (k, p) in tr.iter().enumerate() {
                let mut x = tr_lin[k].clone();
                let wf = wf_of(p);
                let mut wm = w_wf_pos * wf;
                for (i, &idx) in idxs.iter().enumerate() { wm += w_pos[i] * val(p, idx); }
                wm /= w_sum;
                let mut cs = w_wf_pos * (wf - wm).clamp(-t, t);
                for (i, &idx) in idxs.iter().enumerate() { cs += w_pos[i] * (val(p, idx) - wm).clamp(-t, t); }
                x.push(cs / w_sum);
                if k % 5 == 0 { ivx.push(x); ivy.push(p.ca); } else { itx.push(x); ity.push(p.ca); }
            }
            let w = fit_ridge(&itx, &ity, lam);
            let mse: f64 = ivx.iter().zip(ivy.iter()).map(|(x, y)| (dot(&w, x) - y).powi(2)).sum::<f64>() / ivy.len() as f64;
            if mse < best_mse { best_mse = mse; best_t = t; }
        }

        // Refit on all tr with best_t
        let trx: Vec<Vec<f64>> = tr.iter().enumerate().map(|(k, p)| {
            let mut x = tr_lin[k].clone();
            let wf = wf_of(p);
            let mut wm = w_wf_pos * wf;
            for (i, &idx) in idxs.iter().enumerate() { wm += w_pos[i] * val(p, idx); }
            wm /= w_sum;
            let mut cs = w_wf_pos * (wf - wm).clamp(-best_t, best_t);
            for (i, &idx) in idxs.iter().enumerate() { cs += w_pos[i] * (val(p, idx) - wm).clamp(-best_t, best_t); }
            x.push(cs / w_sum);
            x
        }).collect();
        let w = fit_ridge(&trx, &tr_y, lam);

        M1Model {
            intercept: w[0],
            w: w[1..1 + idxs.len()].to_vec(),
            w_wf: w[1 + idxs.len()],
            w_pos,
            w_wf_pos,
            w_sum,
            t: best_t,
            c_clamp: w[1 + idxs.len() + 1],
        }
    }

    fn predict(&self, p: &Player, idxs: &[usize], lf_i: usize, rf_i: usize, use_raw: bool) -> f64 {
        let wf = {
            let m = p.attrs[lf_i].min(p.attrs[rf_i]);
            if use_raw { m / 5.0 } else { raw_to_20(m) }
        };
        let mut lin = self.intercept + self.w_wf * wf;
        let mut wm = self.w_wf_pos * wf;
        for (i, &idx) in idxs.iter().enumerate() {
            let v = if use_raw { p.attrs[idx] / 5.0 } else { raw_to_20(p.attrs[idx]) };
            lin += self.w[i] * v;
            wm += self.w_pos[i] * v;
        }
        wm /= self.w_sum;
        let mut cs = self.w_wf_pos * (wf - wm).clamp(-self.t, self.t);
        for (i, &idx) in idxs.iter().enumerate() {
            let v = if use_raw { p.attrs[idx] / 5.0 } else { raw_to_20(p.attrs[idx]) };
            cs += self.w_pos[i] * (v - wm).clamp(-self.t, self.t);
        }
        lin + self.c_clamp * (cs / self.w_sum)
    }
}

struct Metrics {
    n: usize,
    mae: f64,
    rmse: f64,
    r2: f64,
    bias: f64,
    w1: f64,
    w2: f64,
    p90: f64,
    p99: f64,
}

fn eval_m(ys: &[f64], ps: &[f64]) -> Metrics {
    let n = ys.len();
    let mean_y = ys.iter().sum::<f64>() / n as f64;
    let mut aes = Vec::with_capacity(n);
    let mut se = 0.0; let mut ss = 0.0; let mut b = 0.0;
    let mut w1 = 0; let mut w2 = 0;
    for (&y, &p) in ys.iter().zip(ps.iter()) {
        let e = p - y;
        let ae = e.abs();
        aes.push(ae);
        se += e * e;
        ss += (y - mean_y).powi(2);
        b += e;
        if ae <= 1.0 { w1 += 1; }
        if ae <= 2.0 { w2 += 1; }
    }
    aes.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Metrics {
        n,
        mae: aes.iter().sum::<f64>() / n as f64,
        rmse: (se / n as f64).sqrt(),
        r2: 1.0 - se / ss,
        bias: b / n as f64,
        w1: 100.0 * w1 as f64 / n as f64,
        w2: 100.0 * w2 as f64 / n as f64,
        p90: aes[(n * 90 / 100).min(n - 1)],
        p99: aes[(n * 99 / 100).min(n - 1)],
    }
}

fn fmt_m(m: &Metrics) -> String {
    format!(
        "n={:<6} MAE={:.3} RMSE={:.3} R2={:.5} bias={:+.3} <=1:{:.1}% <=2:{:.1}% p90={:.2} p99={:.2}",
        m.n, m.mae, m.rmse, m.r2, m.bias, m.w1, m.w2, m.p90, m.p99
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).expect("dir");
    let model_path = std::env::args().nth(2).expect("model");

    // Load old model
    let mj: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(model_path)?)?;
    let mut old_attrs: HashMap<String, Vec<String>> = HashMap::new();
    let mut old_w: HashMap<String, Vec<f64>> = HashMap::new();
    for (g, v) in mj["ca"]["attributes"].as_object().unwrap() {
        old_attrs.insert(g.clone(), v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect());
    }
    for (g, v) in mj["ca"]["weights"].as_object().unwrap() {
        old_w.insert(g.clone(), v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect());
    }

    let (attr_idx, p00) = load_csv(&format!("{dir}/raw-00m.csv"))?;
    let (_, p108) = load_csv(&format!("{dir}/raw-108m.csv"))?;
    let (_, p120) = load_csv(&format!("{dir}/raw-120m.csv"))?;
    let uids_108: HashSet<i64> = p108.iter().map(|p| p.uid).collect();
    let uids_00: HashSet<i64> = p00.iter().map(|p| p.uid).collect();

    // Pooled 12m..120m unique players (latest first)
    let snaps = ["120m", "108m", "96m", "84m", "72m", "60m", "48m", "36m", "24m", "12m"];
    let mut seen: HashSet<(i64, String)> = HashSet::new();
    let mut pooled: Vec<Player> = Vec::new();
    for s in snaps {
        let (_, ps) = load_csv(&format!("{dir}/raw-{s}.csv"))?;
        for p in ps {
            if seen.insert((p.uid, p.dob.clone())) {
                pooled.push(p);
            }
        }
    }

    let lf_i = attr_idx["left_foot"];
    let rf_i = attr_idx["right_foot"];
    let of_idxs: Vec<usize> = OUTFIELD_VISIBLE.iter().map(|n| attr_idx[*n]).collect();
    let gk_idxs: Vec<usize> = GK_VISIBLE.iter().map(|n| attr_idx[*n]).collect();
    let t_grid = [1.4, 1.6, 1.7, 1.8, 1.9, 2.0, 2.1, 2.2, 2.4];

    // === 1. Fit M1 models for ALL 10 distinct groups (raw 0-100 AND rounded 1-20!) ===
    println!("=== 1. FIT M1 (wmean+wf+clamp) FOR ALL 10 PURE POSITION GROUPS (train uid%5 != 0) ===");
    let mut m1_raw: HashMap<&str, M1Model> = HashMap::new();
    let mut m1_r20: HashMap<&str, M1Model> = HashMap::new();

    // GK
    {
        let tr: Vec<&Player> = pooled.iter().filter(|p| p.uid.rem_euclid(5) != 0 && p.pos[0] == 20).collect();
        let te: Vec<&Player> = pooled.iter().filter(|p| p.uid.rem_euclid(5) == 0 && p.pos[0] == 20).collect();
        let mr = M1Model::fit(&tr, &gk_idxs, lf_i, rf_i, true, &t_grid);
        let m20 = M1Model::fit(&tr, &gk_idxs, lf_i, rf_i, false, &t_grid);
        let ys: Vec<f64> = te.iter().map(|p| p.ca).collect();
        let pr: Vec<f64> = te.iter().map(|p| mr.predict(p, &gk_idxs, lf_i, rf_i, true)).collect();
        let pr20: Vec<f64> = te.iter().map(|p| m20.predict(p, &gk_idxs, lf_i, rf_i, false)).collect();
        println!("  Pure {:<3} (tr={:<5} T={:.1} c={:+.2} wf={:.2}): RAW {}", "GK", tr.len(), mr.t, mr.c_clamp, mr.w_wf, fmt_m(&eval_m(&ys, &pr)));
        println!("  Pure {:<3} (rounded 1-20):                R20 {}", "GK", fmt_m(&eval_m(&ys, &pr20)));
        m1_raw.insert("GK", mr);
        m1_r20.insert("GK", m20);
    }

    // 9 Outfield groups (using BOTH male & female in pure train? Let's check male-only fit first, then check female bias!)
    for &sg in &SYM_GROUPS {
        // Use max_other <= 11 so WB gets enough samples (~200+)
        let max_oth = if sg == "WB" { 13 } else { 11 };
        let tr: Vec<&Player> = pooled.iter().filter(|p| {
            if p.uid.rem_euclid(5) == 0 || p.pos[0] >= 15 { return false; }
            let (bi, bv, sv) = best_pos(&p.pos);
            bv == 20 && sv <= max_oth && pos_to_sym(bi) == Some(sg)
        }).collect();
        let te: Vec<&Player> = pooled.iter().filter(|p| {
            if p.uid.rem_euclid(5) != 0 || p.pos[0] >= 15 { return false; }
            let (bi, bv, sv) = best_pos(&p.pos);
            bv == 20 && sv <= max_oth && pos_to_sym(bi) == Some(sg)
        }).collect();
        let mr = M1Model::fit(&tr, &of_idxs, lf_i, rf_i, true, &t_grid);
        let m20 = M1Model::fit(&tr, &of_idxs, lf_i, rf_i, false, &t_grid);
        let ys: Vec<f64> = te.iter().map(|p| p.ca).collect();
        let pr: Vec<f64> = te.iter().map(|p| mr.predict(p, &of_idxs, lf_i, rf_i, true)).collect();
        let pr20: Vec<f64> = te.iter().map(|p| m20.predict(p, &of_idxs, lf_i, rf_i, false)).collect();
        println!("  Pure {:<3} (tr={:<5} T={:.1} c={:+.2} wf={:.2}): RAW {}", sg, tr.len(), mr.t, mr.c_clamp, mr.w_wf, fmt_m(&eval_m(&ys, &pr)));
        println!("  Pure {:<3} (rounded 1-20):                R20 {}", sg, fmt_m(&eval_m(&ys, &pr20)));
        m1_raw.insert(sg, mr);
        m1_r20.insert(sg, m20);
    }

    // === 2. Freshly spawned regens (not in 108m!) vs older regens vs original DB players on 120m pure DC ===
    println!("\n=== 2. HYSTERESIS FLOOR CHECK (120m Pure DC held-out, M1 raw) ===");
    let dc_m = &m1_raw["DC"];
    for (lbl, pred_filter) in [
        ("Brand-new 120m regens (not in 108m)", &(|p: &Player| !uids_108.contains(&p.uid)) as &dyn Fn(&Player) -> bool),
        ("Existing regens (in 108m, not 00m)", &(|p: &Player| uids_108.contains(&p.uid) && !uids_00.contains(&p.uid))),
        ("Original DB players (still in 120m)", &(|p: &Player| uids_00.contains(&p.uid))),
        ("Male pure DC (120m)", &(|p: &Player| p.female == 0)),
        ("Female pure DC (120m)", &(|p: &Player| p.female == 1)),
    ] {
        let mut ys = Vec::new(); let mut ps = Vec::new();
        for p in &p120 {
            let (bi, bv, sv) = best_pos(&p.pos);
            if bi == 3 && bv == 20 && sv <= 11 && p.uid.rem_euclid(5) == 0 && pred_filter(p) {
                ys.push(p.ca);
                ps.push(dc_m.predict(p, &of_idxs, lf_i, rf_i, true));
            }
        }
        if !ys.is_empty() {
            println!("  {:<38} {}", lbl, fmt_m(&eval_m(&ys, &ps)));
        }
    }

    // === 3. CRACK THE EXACT MULTI-POSITION FORMULA ON POOLED OUTFIELDERS ===
    println!("\n=== 3. MULTI-POSITION FORMULA OPTIMIZATION (train on pooled uid%5!=0, eval on 120m held-out) ===");
    // Precompute all 9 sym group M1 RCA predictions for every outfield player in 120m!
    let eval_of_120: Vec<&Player> = p120.iter().filter(|p| p.uid.rem_euclid(5) == 0 && p.pos[0] < 15).collect();
    let tr_of_120: Vec<&Player> = p120.iter().filter(|p| p.uid.rem_euclid(5) != 0 && p.pos[0] < 15).collect();

    // First: Measure exact discount penalty pen[fam] for fam = 11..20 on 2-position players!
    // If RCA_eff(p) = RCA_p - pen[fam_p], then for players where RCA_2 - RCA_1 > 5,
    // mean(RCA_2 - CA) directly measures pen[fam_2]!!
    println!("  3a. Empirical discount pen[fam] on 2-pos players (3rd<=11, RCA_2 > RCA_1 + 5):");
    let mut pen_est = [99.0_f64; 21];
    pen_est[20] = 0.0;
    for fam in 10..=20u8 {
        let mut diffs = Vec::new();
        for p in &pooled {
            if p.uid.rem_euclid(5) == 0 || p.pos[0] >= 15 { continue; }
            let mut rated: Vec<(usize, u8)> = (1..15).map(|i| (i, p.pos[i])).collect();
            rated.sort_by(|a, b| b.1.cmp(&a.1));
            if rated[0].1 != 20 || rated[1].1 != fam || rated[2].1 > 11 { continue; }
            let (Some(g1), Some(g2)) = (pos_to_sym(rated[0].0), pos_to_sym(rated[1].0)) else { continue };
            if g1 == g2 { continue; }
            let r1 = m1_raw[g1].predict(p, &of_idxs, lf_i, rf_i, true);
            let r2 = m1_raw[g2].predict(p, &of_idxs, lf_i, rf_i, true);
            if r2 - r1 > 5.0 {
                diffs.push(r2 - p.ca);
            }
        }
        if diffs.len() >= 15 {
            diffs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            let mean = diffs.iter().sum::<f64>() / diffs.len() as f64;
            let med = diffs[diffs.len() / 2];
            println!("    fam={:>2} (n={:<4}): mean(RCA2 - CA)={:+.3}  median={:+.3}", fam, diffs.len(), mean, med);
            pen_est[fam as usize] = med.max(0.0);
        }
    }

    // Also test BLEND vs DISCOUNTED-MAX vs SOFTMAX!
    // Wait: let's check whether for a given fam (e.g. fam=15), (RCA2 - CA) is CONSTANT (discounted max)
    // OR PROPORTIONAL to (RCA2 - RCA1) (linear blend)!
    println!("  3b. Constant discount vs proportional blend check at fam=15 (binned by gap = RCA2 - RCA1):");
    for (lo, hi) in [(2.0, 5.0), (5.0, 8.0), (8.0, 12.0), (12.0, 18.0), (18.0, 35.0)] {
        let mut s_diff = 0.0; let mut s_alpha = 0.0; let mut n = 0usize;
        for p in &pooled {
            if p.uid.rem_euclid(5) == 0 || p.pos[0] >= 15 { continue; }
            let mut rated: Vec<(usize, u8)> = (1..15).map(|i| (i, p.pos[i])).collect();
            rated.sort_by(|a, b| b.1.cmp(&a.1));
            if rated[0].1 != 20 || rated[1].1 != 15 || rated[2].1 > 11 { continue; }
            let (Some(g1), Some(g2)) = (pos_to_sym(rated[0].0), pos_to_sym(rated[1].0)) else { continue };
            if g1 == g2 { continue; }
            let r1 = m1_raw[g1].predict(p, &of_idxs, lf_i, rf_i, true);
            let r2 = m1_raw[g2].predict(p, &of_idxs, lf_i, rf_i, true);
            let gap = r2 - r1;
            if gap >= lo && gap < hi {
                s_diff += r2 - p.ca;
                s_alpha += (p.ca - r1) / gap;
                n += 1;
            }
        }
        if n >= 15 {
            println!("    gap [{:>4.1}, {:>4.1}) (n={:<4}): mean(RCA2 - CA) = {:+.3} | alpha = (CA-RCA1)/gap = {:+.3}",
                lo, hi, n, s_diff / n as f64, s_alpha / n as f64);
        }
    }

    // Same check at fam=16 and fam=18!
    for fam in [16u8, 18] {
        println!("  3c. Constant discount vs proportional blend check at fam={} (binned by gap):", fam);
        for (lo, hi) in [(2.0, 6.0), (6.0, 12.0), (12.0, 25.0)] {
            let mut s_diff = 0.0; let mut s_alpha = 0.0; let mut n = 0usize;
            for p in &pooled {
                if p.uid.rem_euclid(5) == 0 || p.pos[0] >= 15 { continue; }
                let mut rated: Vec<(usize, u8)> = (1..15).map(|i| (i, p.pos[i])).collect();
                rated.sort_by(|a, b| b.1.cmp(&a.1));
                if rated[0].1 != 20 || rated[1].1 != fam || rated[2].1 > 11 { continue; }
                let (Some(g1), Some(g2)) = (pos_to_sym(rated[0].0), pos_to_sym(rated[1].0)) else { continue };
                if g1 == g2 { continue; }
                let r1 = m1_raw[g1].predict(p, &of_idxs, lf_i, rf_i, true);
                let r2 = m1_raw[g2].predict(p, &of_idxs, lf_i, rf_i, true);
                let gap = r2 - r1;
                if gap >= lo && gap < hi {
                    s_diff += r2 - p.ca;
                    s_alpha += (p.ca - r1) / gap;
                    n += 1;
                }
            }
            if n >= 15 {
                println!("    gap [{:>4.1}, {:>4.1}) (n={:<4}): mean(RCA2 - CA) = {:+.3} | alpha = {:+.3}",
                    lo, hi, n, s_diff / n as f64, s_alpha / n as f64);
            }
        }
    }

    // Fit multi-position combiner + versatility cost on tr_of_120 and evaluate on eval_of_120!
    // Precompute per-player 9-group RCA vector for speed
    let calc_rcas = |p: &Player, models: &HashMap<&str, M1Model>, use_raw: bool| -> [f64; 15] {
        let mut out = [0.0; 15];
        let mut cache: HashMap<&str, f64> = HashMap::new();
        for pi in 1..15 {
            if let Some(sg) = pos_to_sym(pi) {
                let v = *cache.entry(sg).or_insert_with(|| models[sg].predict(p, &of_idxs, lf_i, rf_i, use_raw));
                out[pi] = v;
            }
        }
        out
    };

    // Test candidate multi-position combiners:
    //   C1: max_p RCA_p for fam >= 15
    //   C2: max_p (RCA_p - pen[fam])
    //   C3: RCA_primary + max_{p} alpha[fam] * max(0, RCA_p - RCA_primary)
    //   C4: C3 + learned versatility cost from pos ratings (counts of >=12, >=15, >=18, ==20, distinct groups >=15, sum excess)
    //   C5: C2 + learned versatility cost
    //   C6: Full per-fam alpha[11..20] + versatility features fitted on tr_of_120!
    let alpha_tbl: [f64; 21] = [
        0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        0.05, 0.22, 0.45, 0.52, 0.55, 0.78, 0.80, 0.85, 0.88, 0.96,
    ];

    let base_c3 = |p: &Player, rcas: &[f64; 15]| -> f64 {
        let (bi, _, _) = best_pos(&p.pos);
        let r0 = rcas[bi];
        let mut best_jump = 0.0_f64;
        for pi in 1..15 {
            let f = p.pos[pi] as usize;
            if f >= 11 && rcas[pi] > r0 {
                best_jump = best_jump.max(alpha_tbl[f] * (rcas[pi] - r0));
            }
        }
        r0 + best_jump
    };

    let base_c2 = |p: &Player, rcas: &[f64; 15]| -> f64 {
        let (bi, _, _) = best_pos(&p.pos);
        let mut best = rcas[bi];
        for pi in 1..15 {
            let f = p.pos[pi] as usize;
            if f >= 12 {
                best = best.max(rcas[pi] - pen_est[f]);
            }
        }
        best
    };

    let vers_feats = |p: &Player, rcas: &[f64; 15], base: f64| -> Vec<f64> {
        // Count positions at each level, distinct sym groups >= 15, sum of secondary fam above thresholds, and 2nd/3rd jumps
        let mut n12 = 0.0_f64; let mut n15 = 0.0_f64; let mut n16 = 0.0_f64; let mut n18 = 0.0_f64; let mut n20 = 0.0_f64;
        let mut sum_over11 = 0.0; let mut sum_over14 = 0.0;
        let mut grps15: HashSet<&str> = HashSet::new();
        let (bi, _, _) = best_pos(&p.pos);
        let mut jumps: Vec<f64> = Vec::new();
        for pi in 1..15 {
            let f = p.pos[pi];
            if f >= 12 { n12 += 1.0; }
            if f >= 15 { n15 += 1.0; if let Some(g) = pos_to_sym(pi) { grps15.insert(g); } }
            if f >= 16 { n16 += 1.0; }
            if f >= 18 { n18 += 1.0; }
            if f == 20 { n20 += 1.0; }
            if pi != bi {
                if f > 11 { sum_over11 += (f - 11) as f64; }
                if f > 14 { sum_over14 += (f - 14) as f64; }
                if f >= 12 && rcas[pi] > rcas[bi] {
                    jumps.push(alpha_tbl[f as usize] * (rcas[pi] - rcas[bi]));
                }
            }
        }
        jumps.sort_by(|a, b| b.partial_cmp(a).unwrap());
        let j2 = jumps.get(1).copied().unwrap_or(0.0);
        let mut x = vec![
            1.0,
            base,
            (n15 - 1.0).max(0.0),
            (n15 - 2.0).max(0.0),
            (n15 - 3.0).max(0.0),
            (n15 - 4.0).max(0.0),
            (n18 - 1.0).max(0.0),
            (n20 - 1.0).max(0.0),
            (n12 - n15).max(0.0),
            (n16 - 1.0).max(0.0),
            (grps15.len() as f64 - 1.0).max(0.0),
            (grps15.len() as f64 - 2.0).max(0.0),
            sum_over11,
            sum_over14,
            j2,
            p.female as f64,
        ];
        // Also add per-familiarity max(0, rca_p - r0) directly so ridge learns exact alpha[12..20]!
        let r0 = rcas[bi];
        for f_target in 12..=20u8 {
            let mut mx = 0.0_f64;
            for pi in 1..15 {
                if pi != bi && p.pos[pi] == f_target && rcas[pi] > r0 {
                    mx = mx.max(rcas[pi] - r0);
                }
            }
            x.push(mx);
        }
        x
    };

    // Fit C4 (blend+versatility) and C5 (disc-max+versatility) on tr_of_120 (raw)
    let mut trx4 = Vec::new(); let mut trx5 = Vec::new(); let mut try_of = Vec::new();
    for p in &tr_of_120 {
        let rcas = calc_rcas(p, &m1_raw, true);
        trx4.push(vers_feats(p, &rcas, base_c3(p, &rcas)));
        trx5.push(vers_feats(p, &rcas, base_c2(p, &rcas)));
        try_of.push(p.ca);
    }
    let wc4 = fit_ridge(&trx4, &try_of, 1.0);
    let wc5 = fit_ridge(&trx5, &try_of, 1.0);

    // Also fit on rounded 1-20!
    let mut trx4_20 = Vec::new();
    for p in &tr_of_120 {
        let rcas = calc_rcas(p, &m1_r20, false);
        trx4_20.push(vers_feats(p, &rcas, base_c3(p, &rcas)));
    }
    let wc4_20 = fit_ridge(&trx4_20, &try_of, 1.0);

    // Evaluate ALL outfield strategies on eval_of_120!
    let mut ys_of = Vec::new();
    let mut p_c0 = Vec::new(); // primary only M1
    let mut p_c1 = Vec::new(); // max fam>=15 M1
    let mut p_c2 = Vec::new(); // discounted max M1
    let mut p_c3 = Vec::new(); // blended max M1
    let mut p_c4 = Vec::new(); // C3 + versatility
    let mut p_c5 = Vec::new(); // C2 + versatility
    for p in &eval_of_120 {
        let rcas = calc_rcas(p, &m1_raw, true);
        let (bi, _, _) = best_pos(&p.pos);
        let mut mx15 = rcas[bi];
        for pi in 1..15 { if p.pos[pi] >= 15 { mx15 = mx15.max(rcas[pi]); } }
        let b2 = base_c2(p, &rcas);
        let b3 = base_c3(p, &rcas);
        ys_of.push(p.ca);
        p_c0.push(rcas[bi]);
        p_c1.push(mx15);
        p_c2.push(b2);
        p_c3.push(b3);
        p_c4.push(dot(&wc4, &vers_feats(p, &rcas, b3)));
        p_c5.push(dot(&wc5, &vers_feats(p, &rcas, b2)));
    }
    println!("  Held-out 120m ALL OUTFIELD (raw 0-100, male+female):");
    println!("    C0. Primary pos only (M1):          {}", fmt_m(&eval_m(&ys_of, &p_c0)));
    println!("    C1. max_p RCA_p (fam>=15):          {}", fmt_m(&eval_m(&ys_of, &p_c1)));
    println!("    C2. Discounted max (pen[fam]):      {}", fmt_m(&eval_m(&ys_of, &p_c2)));
    println!("    C3. Blended max (alpha[fam]):       {}", fmt_m(&eval_m(&ys_of, &p_c3)));
    println!("    C4. Blended max + versatility:      {}", fmt_m(&eval_m(&ys_of, &p_c4)));
    println!("    C5. Discounted max + versatility:   {}", fmt_m(&eval_m(&ys_of, &p_c5)));
    println!("  Learned versatility weights (C4): female={:+.3}, (n15-1)={:+.2}, (n15-2)={:+.2}, (n15-3)={:+.2}, (n15-4)={:+.2}, (n18-1)={:+.2}, (n20-1)={:+.2}, sum>14={:+.3}, j2={:+.2}",
        wc4[15], wc4[2], wc4[3], wc4[4], wc4[5], wc4[6], wc4[7], wc4[13], wc4[14]);

    // === 4. GRAND HEAD-TO-HEAD BENCHMARK: OLD MODEL vs NEW MODEL (ALL PLAYERS: GK + OUTFIELD, MALE + FEMALE) ===
    println!("\n======================================================================");
    println!("=== 4. GRAND HEAD-TO-HEAD BENCHMARK (ALL HELD-OUT PLAYERS uid%5==0) ===");
    println!("======================================================================");
    let eval_old = |ps: &[Player], use_raw: bool| -> Metrics {
        let mut ys = Vec::new(); let mut pr = Vec::new();
        for p in ps {
            if p.uid.rem_euclid(5) != 0 { continue; }
            let (bi, _, _) = best_pos(&p.pos);
            let g = pos_group_old(bi);
            let names = &old_attrs[g];
            let w = &old_w[g];
            let mut pred = w[0];
            for (i, n) in names.iter().enumerate() {
                let raw = p.attrs[attr_idx[n]];
                pred += w[i + 1] * if use_raw { raw / 5.0 } else { raw_to_20(raw) };
            }
            ys.push(p.ca); pr.push(pred);
        }
        eval_m(&ys, &pr)
    };
    let eval_new = |ps: &[Player], use_raw: bool| -> Metrics {
        let models = if use_raw { &m1_raw } else { &m1_r20 };
        let wc = if use_raw { &wc4 } else { &wc4_20 };
        let mut ys = Vec::new(); let mut pr = Vec::new();
        for p in ps {
            if p.uid.rem_euclid(5) != 0 { continue; }
            let pred = if p.pos[0] >= 15 {
                models["GK"].predict(p, &gk_idxs, lf_i, rf_i, use_raw)
            } else {
                let rcas = calc_rcas(p, models, use_raw);
                let b = base_c3(p, &rcas);
                dot(wc, &vers_feats(p, &rcas, b))
            };
            ys.push(p.ca); pr.push(pred);
        }
        eval_m(&ys, &pr)
    };

    println!("  --- raw-120m (10 years simulated, continuous 0-100 + regens) ---");
    println!("    OLD (rounded 1-20):   {}", fmt_m(&eval_old(&p120, false)));
    println!("    NEW (rounded 1-20):   {}", fmt_m(&eval_new(&p120, false)));
    println!("    OLD (raw 0-100):      {}", fmt_m(&eval_old(&p120, true)));
    println!("    NEW (raw 0-100):      {}", fmt_m(&eval_new(&p120, true)));

    println!("  --- raw-00m (Day 1 real database players) ---");
    println!("    OLD (rounded 1-20):   {}", fmt_m(&eval_old(&p00, false)));
    println!("    NEW (rounded 1-20):   {}", fmt_m(&eval_new(&p00, false)));
    println!("    OLD (raw 0-100):      {}", fmt_m(&eval_old(&p00, true)));
    println!("    NEW (raw 0-100):      {}", fmt_m(&eval_new(&p00, true)));

    // Print worst 10 residuals of NEW (raw 0-100) on 120m to see what's STILL causing the p99 tail!
    println!("\n=== 5. TOP 10 BIGGEST REMAINING ERRORS OF NEW MODEL ON 120m HELD-OUT (raw 0-100) ===");
    let mut errs: Vec<(f64, f64, &Player)> = Vec::new();
    for p in &p120 {
        if p.uid.rem_euclid(5) != 0 { continue; }
        let pred = if p.pos[0] >= 15 {
            m1_raw["GK"].predict(p, &gk_idxs, lf_i, rf_i, true)
        } else {
            let rcas = calc_rcas(p, &m1_raw, true);
            let b = base_c3(p, &rcas);
            dot(&wc4, &vers_feats(p, &rcas, b))
        };
        errs.push(((pred - p.ca).abs(), pred, p));
    }
    errs.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    for (_, pred, p) in errs.iter().take(12) {
        let pos_str: Vec<String> = (0..15).filter(|&i| p.pos[i] >= 12).map(|i| format!("{}:{}", POS_NAMES[i], p.pos[i])).collect();
        println!("  uid={:<10} fem={} CA={:>3.0} pred={:>6.2} err={:+6.2} L/R={:.0}/{:.0} pos=[{}]",
            p.uid, p.female, p.ca, pred, pred - p.ca, p.attrs[lf_i], p.attrs[rf_i], pos_str.join(" "));
    }

    Ok(())
}
