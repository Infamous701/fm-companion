//! Final clean benchmark & clean 10-position FM27 CA weight table.
//! Compares on held-out uid%5==0 (raw-120m and raw-00m, both raw 0-100 and rounded 1-20):
//!   1. Old models/fm27-potential.json (8 groups, primary pos only, linear)
//!   2. 10-group Linear + Multi-position discounted max + versatility
//!   3. Full FM27 Formula: 10-group M1 (wmean + weak_foot + clamp) + Multi-position discounted max (fam>=12) + versatility
//!
//! Usage:
//!   cargo run --release --bin ca_final_bench -- d:\Study\Code\fm-companion\research\growth d:\Study\Code\fm-companion\models\fm27-potential.json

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
    for (i, n) in cols[22..].iter().enumerate() { attr_idx.insert(n.to_string(), i); }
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
        let ca: f64 = t[2].parse().unwrap_or(0.0);
        let mut pos = [0u8; 15];
        for i in 0..15 { pos[i] = t[5 + i].parse().unwrap_or(0); }
        let mut attrs = Vec::with_capacity(n_attrs);
        for i in 0..n_attrs { attrs.push(t[20 + i].parse().unwrap_or(0.0)); }
        if ca > 0.0 { players.push(Player { uid, dob, ca, pos, attrs }); }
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
        for row in (col + 1)..p { if a[row][col].abs() > a[pivot][col].abs() { pivot = row; } }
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

fn dot(w: &[f64], x: &[f64]) -> f64 { w.iter().zip(x.iter()).map(|(a, b)| a * b).sum() }
fn best_pos(pos: &[u8; 15]) -> (usize, u8, u8) {
    let mut bi = 0; let mut bv = 0; let mut sv = 0;
    for i in 0..15 { let v = pos[i]; if v > bv { sv = bv; bv = v; bi = i; } else if v > sv { sv = v; } }
    (bi, bv, sv)
}
fn raw_to_20(raw: f64) -> f64 { (((raw as i64 * 2 + 5) / 10).clamp(1, 20)) as f64 }

struct PosModel {
    intercept: f64,
    w: Vec<f64>,
    w_wf: f64,
    w_pos: Vec<f64>,
    w_wf_pos: f64,
    w_sum: f64,
    t: f64,
    c_clamp: f64,
}

impl PosModel {
    fn fit(tr: &[&Player], idxs: &[usize], lf_i: usize, rf_i: usize, use_raw: bool, use_clamp: bool, t: f64) -> Self {
        let val = |p: &Player, idx: usize| if use_raw { p.attrs[idx] / 5.0 } else { raw_to_20(p.attrs[idx]) };
        let wf_of = |p: &Player| {
            let m = p.attrs[lf_i].min(p.attrs[rf_i]);
            if use_raw { m / 5.0 } else { raw_to_20(m) }
        };
        let tr_y: Vec<f64> = tr.iter().map(|p| p.ca).collect();
        let tr_lin: Vec<Vec<f64>> = tr.iter().map(|p| {
            let mut x = vec![1.0];
            for &idx in idxs { x.push(val(p, idx)); }
            x.push(wf_of(p));
            x
        }).collect();
        let lam = if tr.len() < 400 { 1.0 } else { 1e-3 };
        let w0 = fit_ridge(&tr_lin, &tr_y, lam);
        let w_pos: Vec<f64> = (0..idxs.len()).map(|i| w0[1 + i].max(0.0)).collect();
        let w_wf_pos = w0[1 + idxs.len()].max(0.0);
        let w_sum = w_pos.iter().sum::<f64>() + w_wf_pos;
        if !use_clamp {
            return PosModel {
                intercept: w0[0], w: w0[1..1 + idxs.len()].to_vec(), w_wf: w0[1 + idxs.len()],
                w_pos, w_wf_pos, w_sum, t, c_clamp: 0.0,
            };
        }
        let trx: Vec<Vec<f64>> = tr.iter().enumerate().map(|(k, p)| {
            let mut x = tr_lin[k].clone();
            let wf = wf_of(p);
            let mut wm = w_wf_pos * wf;
            for (i, &idx) in idxs.iter().enumerate() { wm += w_pos[i] * val(p, idx); }
            wm /= w_sum;
            let mut cs = w_wf_pos * (wf - wm).clamp(-t, t);
            for (i, &idx) in idxs.iter().enumerate() { cs += w_pos[i] * (val(p, idx) - wm).clamp(-t, t); }
            x.push(cs / w_sum);
            x
        }).collect();
        let w = fit_ridge(&trx, &tr_y, lam);
        PosModel {
            intercept: w[0], w: w[1..1 + idxs.len()].to_vec(), w_wf: w[1 + idxs.len()],
            w_pos, w_wf_pos, w_sum, t, c_clamp: w[1 + idxs.len() + 1],
        }
    }

    fn predict(&self, p: &Player, idxs: &[usize], lf_i: usize, rf_i: usize, use_raw: bool) -> f64 {
        let wf = {
            let m = p.attrs[lf_i].min(p.attrs[rf_i]);
            if use_raw { m / 5.0 } else { raw_to_20(m) }
        };
        let mut lin = self.intercept + self.w_wf * wf;
        if self.c_clamp == 0.0 {
            for (i, &idx) in idxs.iter().enumerate() {
                let v = if use_raw { p.attrs[idx] / 5.0 } else { raw_to_20(p.attrs[idx]) };
                lin += self.w[i] * v;
            }
            return lin;
        }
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

fn fmt_eval(ys: &[f64], ps: &[f64]) -> String {
    let n = ys.len();
    let mean_y = ys.iter().sum::<f64>() / n as f64;
    let mut aes = Vec::with_capacity(n);
    let mut se = 0.0; let mut ss = 0.0; let mut b = 0.0; let mut w1 = 0; let mut w2 = 0;
    for (&y, &p) in ys.iter().zip(ps.iter()) {
        let e = p - y; let ae = e.abs();
        aes.push(ae); se += e * e; ss += (y - mean_y).powi(2); b += e;
        if ae <= 1.0 { w1 += 1; }
        if ae <= 2.0 { w2 += 1; }
    }
    aes.sort_by(|a, b| a.partial_cmp(b).unwrap());
    format!("n={:<6} MAE={:.3} RMSE={:.3} R2={:.5} <=1:{:.1}% <=2:{:.1}% p90={:.2} p99={:.2}",
        n, aes.iter().sum::<f64>() / n as f64, (se / n as f64).sqrt(), 1.0 - se / ss,
        100.0 * w1 as f64 / n as f64, 100.0 * w2 as f64 / n as f64,
        aes[n * 90 / 100], aes[n * 99 / 100])
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).expect("dir");
    let model_path = std::env::args().nth(2).expect("model");

    // Old model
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
    let (_, p120) = load_csv(&format!("{dir}/raw-120m.csv"))?;
    let snaps = ["120m", "108m", "96m", "84m", "72m", "60m", "48m", "36m", "24m", "12m"];
    let mut seen: HashSet<(i64, String)> = HashSet::new();
    let mut pooled: Vec<Player> = Vec::new();
    for s in snaps {
        let (_, ps) = load_csv(&format!("{dir}/raw-{s}.csv"))?;
        for p in ps { if seen.insert((p.uid, p.dob.clone())) { pooled.push(p); } }
    }
    let lf_i = attr_idx["left_foot"];
    let rf_i = attr_idx["right_foot"];
    let of_idxs: Vec<usize> = OUTFIELD_VISIBLE.iter().map(|n| attr_idx[*n]).collect();
    let gk_idxs: Vec<usize> = GK_VISIBLE.iter().map(|n| attr_idx[*n]).collect();

    let t_map: HashMap<&str, f64> = [
        ("GK", 2.1), ("DC", 1.7), ("FB", 1.9), ("WB", 2.0), ("DM", 1.8),
        ("MC", 2.0), ("WM", 1.8), ("AMC", 2.1), ("W", 1.8), ("ST", 2.1),
    ].into_iter().collect();

    // Empirical constant discounts pen[fam] (fam 12..20)
    let pen: [f64; 21] = [
        99., 99., 99., 99., 99., 99., 99., 99., 99., 99., 99., 99.,
        5.2, 4.9, 3.7, 2.25, 0.95, 0.30, 0.0, 0.0, 0.0,
    ];

    let fit_suite = |use_raw: bool, use_clamp: bool| -> (HashMap<&'static str, PosModel>, Vec<f64>) {
        let mut ms: HashMap<&'static str, PosModel> = HashMap::new();
        let tr_gk: Vec<&Player> = pooled.iter().filter(|p| p.uid.rem_euclid(5) != 0 && p.pos[0] == 20).collect();
        ms.insert("GK", PosModel::fit(&tr_gk, &gk_idxs, lf_i, rf_i, use_raw, use_clamp, t_map["GK"]));
        for &sg in &SYM_GROUPS {
            let maxo = if sg == "WB" { 13 } else { 11 };
            let tr: Vec<&Player> = pooled.iter().filter(|p| {
                if p.uid.rem_euclid(5) == 0 || p.pos[0] >= 15 { return false; }
                let (bi, bv, sv) = best_pos(&p.pos);
                bv == 20 && sv <= maxo && pos_to_sym(bi) == Some(sg)
            }).collect();
            ms.insert(sg, PosModel::fit(&tr, &of_idxs, lf_i, rf_i, use_raw, use_clamp, t_map[sg]));
        }
        // Fit multi-position versatility combiner on p120 train (uid%5 != 0, outfield)
        let comb_x = |p: &Player| -> Vec<f64> {
            let (bi, _, _) = best_pos(&p.pos);
            let mut cache: HashMap<&str, f64> = HashMap::new();
            let mut best = {
                let g0 = pos_to_sym(bi).unwrap_or("MC");
                let v = ms[g0].predict(p, &of_idxs, lf_i, rf_i, use_raw);
                cache.insert(g0, v);
                v
            };
            let mut n15 = 0.0_f64; let mut n18 = 0.0_f64; let mut n20 = 0.0_f64;
            let mut sum14 = 0.0_f64; let mut grps15: HashSet<&str> = HashSet::new();
            for pi in 1..15 {
                let f = p.pos[pi];
                if f >= 12 {
                    if let Some(sg) = pos_to_sym(pi) {
                        let r = *cache.entry(sg).or_insert_with(|| ms[sg].predict(p, &of_idxs, lf_i, rf_i, use_raw));
                        best = best.max(r - pen[f as usize]);
                    }
                }
                if f >= 15 { n15 += 1.0; if let Some(g) = pos_to_sym(pi) { grps15.insert(g); } }
                if f >= 18 { n18 += 1.0; }
                if f == 20 { n20 += 1.0; }
                if pi != bi && f > 14 { sum14 += (f - 14) as f64; }
            }
            vec![
                1.0, best,
                (n15 - 1.0).max(0.0), (n15 - 2.0).max(0.0), (n15 - 3.0).max(0.0), (n15 - 4.0).max(0.0),
                (n18 - 1.0).max(0.0), (n20 - 1.0).max(0.0),
                (grps15.len() as f64 - 1.0).max(0.0), (grps15.len() as f64 - 2.0).max(0.0),
                sum14,
            ]
        };
        let mut trx = Vec::new(); let mut try_ = Vec::new();
        for p in &p120 {
            if p.uid.rem_euclid(5) != 0 && p.pos[0] < 15 {
                trx.push(comb_x(p));
                try_.push(p.ca);
            }
        }
        let wc = fit_ridge(&trx, &try_, 1.0);
        (ms, wc)
    };

    let (m_lin_raw, wc_lin_raw) = fit_suite(true, false);
    let (m_full_raw, wc_full_raw) = fit_suite(true, true);
    let (m_lin_r20, wc_lin_r20) = fit_suite(false, false);
    let (m_full_r20, wc_full_r20) = fit_suite(false, true);

    let predict_suite = |p: &Player, ms: &HashMap<&'static str, PosModel>, wc: &[f64], use_raw: bool| -> f64 {
        if p.pos[0] >= 15 {
            return ms["GK"].predict(p, &gk_idxs, lf_i, rf_i, use_raw).clamp(1.0, 200.0);
        }
        let (bi, _, _) = best_pos(&p.pos);
        let mut cache: HashMap<&str, f64> = HashMap::new();
        let mut best = {
            let g0 = pos_to_sym(bi).unwrap_or("MC");
            let v = ms[g0].predict(p, &of_idxs, lf_i, rf_i, use_raw);
            cache.insert(g0, v);
            v
        };
        let mut n15 = 0.0_f64; let mut n18 = 0.0_f64; let mut n20 = 0.0_f64;
        let mut sum14 = 0.0_f64; let mut grps15: HashSet<&str> = HashSet::new();
        for pi in 1..15 {
            let f = p.pos[pi];
            if f >= 12 {
                if let Some(sg) = pos_to_sym(pi) {
                    let r = *cache.entry(sg).or_insert_with(|| ms[sg].predict(p, &of_idxs, lf_i, rf_i, use_raw));
                    best = best.max(r - pen[f as usize]);
                }
            }
            if f >= 15 { n15 += 1.0; if let Some(g) = pos_to_sym(pi) { grps15.insert(g); } }
            if f >= 18 { n18 += 1.0; }
            if f == 20 { n20 += 1.0; }
            if pi != bi && f > 14 { sum14 += (f - 14) as f64; }
        }
        let x = [
            1.0, best,
            (n15 - 1.0).max(0.0), (n15 - 2.0).max(0.0), (n15 - 3.0).max(0.0), (n15 - 4.0).max(0.0),
            (n18 - 1.0).max(0.0), (n20 - 1.0).max(0.0),
            (grps15.len() as f64 - 1.0).max(0.0), (grps15.len() as f64 - 2.0).max(0.0),
            sum14,
        ];
        dot(wc, &x).clamp(1.0, 200.0)
    };

    let predict_old = |p: &Player, use_raw: bool| -> f64 {
        let (bi, _, _) = best_pos(&p.pos);
        let g = pos_group_old(bi);
        let names = &old_attrs[g];
        let w = &old_w[g];
        let mut pred = w[0];
        for (i, n) in names.iter().enumerate() {
            let raw = p.attrs[attr_idx[n]];
            pred += w[i + 1] * if use_raw { raw / 5.0 } else { raw_to_20(raw) };
        }
        pred.clamp(1.0, 200.0)
    };

    println!("=== GRAND FINAL BENCHMARK (ALL HELD-OUT PLAYERS uid%5==0, GK + OUTFIELD, MALE + FEMALE) ===");
    for (ds_name, ps) in [("raw-120m (10yr sim + regens)", &p120), ("raw-00m (Day-1 DB players)", &p00)] {
        println!("\n  --- {} ---", ds_name);
        let te: Vec<&Player> = ps.iter().filter(|p| p.uid.rem_euclid(5) == 0).collect();
        let ys: Vec<f64> = te.iter().map(|p| p.ca).collect();
        println!("    [RAW 0-100] 1. Old (8-grp linear, primary):        {}", fmt_eval(&ys, &te.iter().map(|p| predict_old(p, true)).collect::<Vec<_>>()));
        println!("    [RAW 0-100] 2. 10-grp Linear + MultiPos:           {}", fmt_eval(&ys, &te.iter().map(|p| predict_suite(p, &m_lin_raw, &wc_lin_raw, true)).collect::<Vec<_>>()));
        println!("    [RAW 0-100] 3. 10-grp M1 Clamp + MultiPos:         {}", fmt_eval(&ys, &te.iter().map(|p| predict_suite(p, &m_full_raw, &wc_full_raw, true)).collect::<Vec<_>>()));
        println!("    [R20 1-20 ] 1. Old (8-grp linear, primary):        {}", fmt_eval(&ys, &te.iter().map(|p| predict_old(p, false)).collect::<Vec<_>>()));
        println!("    [R20 1-20 ] 2. 10-grp Linear + MultiPos:           {}", fmt_eval(&ys, &te.iter().map(|p| predict_suite(p, &m_lin_r20, &wc_lin_r20, false)).collect::<Vec<_>>()));
        println!("    [R20 1-20 ] 3. 10-grp M1 Clamp + MultiPos:         {}", fmt_eval(&ys, &te.iter().map(|p| predict_suite(p, &m_full_r20, &wc_full_r20, false)).collect::<Vec<_>>()));
    }

    // Print clean 10-position M1 weight table!
    println!("\n=== CLEAN 10-POSITION FM27 CA WEIGHT TABLE (M1, CA per +1 display point) ===");
    print!("  {:<18}", "Attribute");
    for sg in &SYM_GROUPS { print!(" {:>5}", sg); }
    println!();
    for (i, &attr) in OUTFIELD_VISIBLE.iter().enumerate() {
        print!("  {:<18}", attr);
        for sg in &SYM_GROUPS { print!(" {:>5.2}", m_full_raw[sg].w[i]); }
        println!();
    }
    print!("  {:<18}", "weak_foot");
    for sg in &SYM_GROUPS { print!(" {:>5.2}", m_full_raw[sg].w_wf); }
    println!();
    print!("  {:<18}", "T (clamp band)");
    for sg in &SYM_GROUPS { print!(" {:>5.1}", m_full_raw[sg].t); }
    println!();
    print!("  {:<18}", "c_clamp");
    for sg in &SYM_GROUPS { print!(" {:>5.2}", m_full_raw[sg].c_clamp); }
    println!();
    print!("  {:<18}", "intercept");
    for sg in &SYM_GROUPS { print!(" {:>5.1}", m_full_raw[sg].intercept); }
    println!();
    print!("  {:<18}", "SUM(w + wf)");
    for sg in &SYM_GROUPS { print!(" {:>5.2}", m_full_raw[sg].w_sum); }
    println!();

    Ok(())
}
