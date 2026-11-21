//! Stage 10: Test FM's true multi-position weight-envelope formula (normalized max_p w + excess weight sum)
//! AND trace Roberto Manta & Denisa Rancová across snapshots to see why outliers happen!
//!
//! Usage:
//!   cargo run --release --bin ca_multipos -- d:\Study\Code\fm-companion\research\growth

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
        let female: u8 = t[1].parse().unwrap_or(0);
        let ca: f64 = t[2].parse().unwrap_or(0.0);
        let mut pos = [0u8; 15];
        for i in 0..15 { pos[i] = t[5 + i].parse().unwrap_or(0); }
        let mut attrs = Vec::with_capacity(n_attrs);
        for i in 0..n_attrs { attrs.push(t[20 + i].parse().unwrap_or(0.0)); }
        if ca > 0.0 { players.push(Player { uid, dob, female, ca, pos, attrs }); }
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

struct M1 {
    intercept: f64,
    w: Vec<f64>,
    w_wf: f64,
    w_pos: Vec<f64>,
    w_wf_pos: f64,
    w_sum: f64,
    t: f64,
    c_clamp: f64,
}

impl M1 {
    fn fit(tr: &[&Player], idxs: &[usize], lf_i: usize, rf_i: usize, t: f64) -> Self {
        let tr_y: Vec<f64> = tr.iter().map(|p| p.ca).collect();
        let tr_lin: Vec<Vec<f64>> = tr.iter().map(|p| {
            let mut x = vec![1.0];
            for &idx in idxs { x.push(p.attrs[idx] / 5.0); }
            x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
            x
        }).collect();
        let lam = if tr.len() < 400 { 1.0 } else { 1e-3 };
        let w0 = fit_ridge(&tr_lin, &tr_y, lam);
        let w_pos: Vec<f64> = (0..idxs.len()).map(|i| w0[1 + i].max(0.0)).collect();
        let w_wf_pos = w0[1 + idxs.len()].max(0.0);
        let w_sum = w_pos.iter().sum::<f64>() + w_wf_pos;

        let trx: Vec<Vec<f64>> = tr.iter().enumerate().map(|(k, p)| {
            let mut x = tr_lin[k].clone();
            let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
            let mut wm = w_wf_pos * wf;
            for (i, &idx) in idxs.iter().enumerate() { wm += w_pos[i] * (p.attrs[idx] / 5.0); }
            wm /= w_sum;
            let mut cs = w_wf_pos * (wf - wm).clamp(-t, t);
            for (i, &idx) in idxs.iter().enumerate() { cs += w_pos[i] * (p.attrs[idx] / 5.0 - wm).clamp(-t, t); }
            x.push(cs / w_sum);
            x
        }).collect();
        let w = fit_ridge(&trx, &tr_y, lam);
        M1 {
            intercept: w[0], w: w[1..1 + idxs.len()].to_vec(), w_wf: w[1 + idxs.len()],
            w_pos, w_wf_pos, w_sum, t, c_clamp: w[1 + idxs.len() + 1],
        }
    }

    fn predict(&self, p: &Player, idxs: &[usize], lf_i: usize, rf_i: usize) -> f64 {
        let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
        let mut lin = self.intercept + self.w_wf * wf;
        let mut wm = self.w_wf_pos * wf;
        for (i, &idx) in idxs.iter().enumerate() {
            let v = p.attrs[idx] / 5.0;
            lin += self.w[i] * v;
            wm += self.w_pos[i] * v;
        }
        wm /= self.w_sum;
        let mut cs = self.w_wf_pos * (wf - wm).clamp(-self.t, self.t);
        for (i, &idx) in idxs.iter().enumerate() {
            cs += self.w_pos[i] * (p.attrs[idx] / 5.0 - wm).clamp(-self.t, self.t);
        }
        lin + self.c_clamp * (cs / self.w_sum)
    }
}

fn eval_str(ys: &[f64], ps: &[f64]) -> String {
    let n = ys.len();
    let mut aes = Vec::with_capacity(n);
    let mut se = 0.0; let mut w1 = 0; let mut w2 = 0; let mut b = 0.0;
    for (&y, &p) in ys.iter().zip(ps.iter()) {
        let e = p - y; let ae = e.abs();
        aes.push(ae); se += e * e; b += e;
        if ae <= 1.0 { w1 += 1; }
        if ae <= 2.0 { w2 += 1; }
    }
    aes.sort_by(|a, b| a.partial_cmp(b).unwrap());
    format!("MAE={:.3} RMSE={:.3} bias={:+.3} <=1:{:.1}% <=2:{:.1}% p90={:.2} p99={:.2}",
        aes.iter().sum::<f64>() / n as f64, (se / n as f64).sqrt(), b / n as f64,
        100.0 * w1 as f64 / n as f64, 100.0 * w2 as f64 / n as f64,
        aes[n * 90 / 100], aes[n * 99 / 100])
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).expect("dir");
    // 1. Trace Roberto Manta (2002142520) & Denisa Rancová (2000443315) across 72m..120m!
    println!("=== 1. TRACE OUTLIERS ACROSS SNAPSHOTS ===");
    for s in ["72m", "84m", "96m", "108m", "120m"] {
        let (ai, ps) = load_csv(&format!("{dir}/raw-{s}.csv"))?;
        for uid in [2002142520_i64, 2000443315, 2002141560] {
            if let Some(p) = ps.iter().find(|x| x.uid == uid) {
                let mean_raw: f64 = OUTFIELD_VISIBLE.iter().map(|n| p.attrs[ai[*n]]).sum::<f64>() / 36.0;
                let pos_s: Vec<String> = (0..15).filter(|&i| p.pos[i] >= 12).map(|i| format!("{}:{}", POS_NAMES[i], p.pos[i])).collect();
                println!("  {} uid={} CA={:>3.0} mean_raw={:.1} pos=[{}]", s, uid, p.ca, mean_raw, pos_s.join(" "));
            }
        }
    }

    // 2. Load pooled 12m..120m and fit clean M1 models
    let snaps = ["120m", "108m", "96m", "84m", "72m", "60m", "48m", "36m", "24m", "12m"];
    let mut seen: HashSet<(i64, String)> = HashSet::new();
    let mut pooled: Vec<Player> = Vec::new();
    let mut attr_idx = HashMap::new();
    let mut p120 = Vec::new();
    for s in snaps {
        let (ai, ps) = load_csv(&format!("{dir}/raw-{s}.csv"))?;
        attr_idx = ai;
        if s == "120m" { p120 = ps.clone(); }
        for p in ps { if seen.insert((p.uid, p.dob.clone())) { pooled.push(p); } }
    }
    let lf_i = attr_idx["left_foot"];
    let rf_i = attr_idx["right_foot"];
    let of_idxs: Vec<usize> = OUTFIELD_VISIBLE.iter().map(|n| attr_idx[*n]).collect();

    let t_by_g: HashMap<&str, f64> = [
        ("DC", 1.7), ("FB", 1.9), ("WB", 2.0), ("DM", 1.8), ("MC", 2.0), ("WM", 1.8), ("AMC", 2.1), ("W", 1.8), ("ST", 2.1)
    ].into_iter().collect();
    let mut models: HashMap<&str, M1> = HashMap::new();
    for &sg in &SYM_GROUPS {
        let max_oth = if sg == "WB" { 13 } else { 11 };
        let tr: Vec<&Player> = pooled.iter().filter(|p| {
            if p.uid.rem_euclid(5) == 0 || p.pos[0] >= 15 { return false; }
            let (bi, bv, sv) = best_pos(&p.pos);
            bv == 20 && sv <= max_oth && pos_to_sym(bi) == Some(sg)
        }).collect();
        models.insert(sg, M1::fit(&tr, &of_idxs, lf_i, rf_i, t_by_g[sg]));
    }

    let tr_of: Vec<&Player> = p120.iter().filter(|p| p.uid.rem_euclid(5) != 0 && p.pos[0] < 15).collect();
    let te_of: Vec<&Player> = p120.iter().filter(|p| p.uid.rem_euclid(5) == 0 && p.pos[0] < 15).collect();

    // Empirical constant discounts pen[fam] from Stage 9
    let pen: [f64; 21] = [
        99., 99., 99., 99., 99., 99., 99., 99., 99., 99., 99., 99.,
        5.2, 4.9, 3.7, 2.25, 0.95, 0.30, 0.0, 0.0, 0.0,
    ];

    // Weight-envelope helper for a player!
    // For each active position with familiarity >= thresh (or weighted by fam_scale[f]),
    // compute w_env[i] = max_p (fam_scale[f] * w_p[i]) and excess = sum(w_env) - 20.0!
    let eval_envelope = |p: &Player, thresh: u8, use_fam_scale: bool| -> (f64, f64, f64) {
        let fam_scale: [f64; 21] = [
            0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0., 0.,
            0.35, 0.50, 0.65, 0.80, 0.90, 0.96, 1.0, 1.0, 1.0,
        ];
        let (bi, _, _) = best_pos(&p.pos);
        let g0 = pos_to_sym(bi).unwrap_or("MC");
        let m0 = &models[g0];
        let mut w_env = m0.w_pos.clone();
        let mut w_wf_env = m0.w_wf_pos;
        let mut sum_base = m0.w_sum;
        let mut best_disc_rca = m0.predict(p, &of_idxs, lf_i, rf_i);

        for pi in 1..15 {
            let f = p.pos[pi];
            if f < thresh { continue; }
            let Some(sg) = pos_to_sym(pi) else { continue };
            let m = &models[sg];
            if f >= 12 {
                best_disc_rca = best_disc_rca.max(m.predict(p, &of_idxs, lf_i, rf_i) - pen[f as usize]);
            }
            let sc = if use_fam_scale { fam_scale[f as usize] } else { 1.0 };
            for i in 0..of_idxs.len() {
                w_env[i] = w_env[i].max(sc * m.w_pos[i]);
            }
            w_wf_env = w_wf_env.max(sc * m.w_wf_pos);
            if m.w_sum > sum_base { sum_base = m.w_sum; }
        }
        let env_sum: f64 = w_env.iter().sum::<f64>() + w_wf_env;
        let excess = (env_sum - sum_base).max(0.0);

        // Compute normalized M1 using w_env (renormalized to sum_base ~ 20.0)!
        let norm = sum_base / env_sum;
        let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
        let mut wm = w_wf_env * wf;
        for (i, &idx) in of_idxs.iter().enumerate() { wm += w_env[i] * (p.attrs[idx] / 5.0); }
        wm /= env_sum;
        let mut cs = w_wf_env * (wf - wm).clamp(-1.9, 1.9);
        for (i, &idx) in of_idxs.iter().enumerate() { cs += w_env[i] * (p.attrs[idx] / 5.0 - wm).clamp(-1.9, 1.9); }
        let env_rca = -117.5 + sum_base * wm - 9.2 * (cs / env_sum);
        // Also compute raw unnormalized delta: sum((w_env - w_best_pos) * v) - excess * mean_v? No, env_rca - best_disc_rca!
        let _ = norm;
        (best_disc_rca, env_rca, excess)
    };

    println!("\n=== 2. TEST WEIGHT-ENVELOPE & DISSIMILARITY MULTI-POSITION MODELS (120m held-out outfield, n={}) ===", te_of.len());
    let te_y: Vec<f64> = te_of.iter().map(|p| p.ca).collect();
    let tr_y: Vec<f64> = tr_of.iter().map(|p| p.ca).collect();

    // Test various thresholds for weight-envelope + excess!
    for (lbl, thresh, use_sc) in [
        ("Env thresh>=15 (binary)", 15u8, false),
        ("Env thresh>=16 (binary)", 16, false),
        ("Env thresh>=18 (binary)", 18, false),
        ("Env thresh>=12 (fam_scale)", 12, true),
        ("Env thresh>=15 (fam_scale)", 15, true),
    ] {
        // Pure 3-param: a + b*best_disc_rca + c*env_rca + d*excess
        let make_x = |p: &Player| -> Vec<f64> {
            let (disc, env, exc) = eval_envelope(p, thresh, use_sc);
            let mut n15 = 0.0_f64; let mut n18 = 0.0_f64; let mut n20 = 0.0_f64; let mut sum14 = 0.0_f64;
            let (bi, _, _) = best_pos(&p.pos);
            for pi in 1..15 {
                let f = p.pos[pi];
                if f >= 15 { n15 += 1.0; }
                if f >= 18 { n18 += 1.0; }
                if f == 20 { n20 += 1.0; }
                if pi != bi && f > 14 { sum14 += (f - 14) as f64; }
            }
            vec![1.0, disc, env, exc, exc * exc, (n15 - 1.0).max(0.0), (n15 - 2.0).max(0.0), (n15 - 3.0).max(0.0), (n18 - 1.0).max(0.0), (n20 - 1.0).max(0.0), sum14]
        };
        let trx: Vec<Vec<f64>> = tr_of.iter().map(|p| make_x(p)).collect();
        let tex: Vec<Vec<f64>> = te_of.iter().map(|p| make_x(p)).collect();
        let w = fit_ridge(&trx, &tr_y, 1.0);
        let pr: Vec<f64> = tex.iter().map(|x| dot(&w, x)).collect();
        println!("  {:<28} {}  | w_disc={:.2} w_env={:.2} w_exc={:+.2}",
            lbl, eval_str(&te_y, &pr), w[1], w[2], w[3]);

        // Also check Denisa Rancová (2000443315) specifically!
        if thresh == 15 && use_sc {
            if let Some(dr) = p120.iter().find(|x| x.uid == 2000443315) {
                let (disc, env, exc) = eval_envelope(dr, thresh, use_sc);
                let pred = dot(&w, &make_x(dr));
                println!("    -> Denisa Rancová (CA=153): disc={:.2}, env={:.2}, exc={:.2} => pred={:.2} (err={:+.2})",
                    disc, env, exc, pred, pred - dr.ca);
            }
        }
    }

    // Also test: What is the MAE on players with CA >= 15 (excluding the floor-clamped CA=1..14 edge case)?
    println!("\n=== 3. ERROR BREAKDOWN BY CA BAND & # OF POSITIONS (using Env>=15 fam_scale) ===");
    let make_x_best = |p: &Player| -> Vec<f64> {
        let (disc, env, exc) = eval_envelope(p, 15, true);
        let mut n15 = 0.0_f64; let mut n18 = 0.0_f64; let mut n20 = 0.0_f64; let mut sum14 = 0.0_f64;
        let (bi, _, _) = best_pos(&p.pos);
        for pi in 1..15 {
            let f = p.pos[pi];
            if f >= 15 { n15 += 1.0; }
            if f >= 18 { n18 += 1.0; }
            if f == 20 { n20 += 1.0; }
            if pi != bi && f > 14 { sum14 += (f - 14) as f64; }
        }
        vec![1.0, disc, env, exc, exc * exc, (n15 - 1.0).max(0.0), (n15 - 2.0).max(0.0), (n15 - 3.0).max(0.0), (n18 - 1.0).max(0.0), (n20 - 1.0).max(0.0), sum14]
    };
    let w_best = fit_ridge(&tr_of.iter().map(|p| make_x_best(p)).collect::<Vec<_>>(), &tr_y, 1.0);
    for (lbl, filt) in [
        ("All outfielders", &(|_: &Player| true) as &dyn Fn(&Player) -> bool),
        ("CA >= 20 (non-floored)", &(|p: &Player| p.ca >= 20.0)),
        ("CA >= 80 (senior/playable)", &(|p: &Player| p.ca >= 80.0)),
        ("1 pos >= 15 (pure)", &(|p: &Player| (1..15).filter(|&i| p.pos[i] >= 15).count() == 1)),
        ("2 pos >= 15", &(|p: &Player| (1..15).filter(|&i| p.pos[i] >= 15).count() == 2)),
        ("3 pos >= 15", &(|p: &Player| (1..15).filter(|&i| p.pos[i] >= 15).count() == 3)),
        ("4+ pos >= 15 (versatile)", &(|p: &Player| (1..15).filter(|&i| p.pos[i] >= 15).count() >= 4)),
    ] {
        let mut ys = Vec::new(); let mut ps = Vec::new();
        for p in &te_of {
            if filt(p) {
                ys.push(p.ca);
                ps.push(dot(&w_best, &make_x_best(p)).clamp(1.0, 200.0));
            }
        }
        println!("  {:<28} (n={:<5}) {}", lbl, ys.len(), eval_str(&ys, &ps));
    }

    // Print 15 biggest positive and 15 biggest negative errors among CA>=30 multi-pos players, showing ALL active RCA_p!
    println!("\n=== 4. INSPECT BIGGEST CA>=30 ERRORS WITH ALL ACTIVE RCA_p ===");
    let mut big_pos: Vec<(f64, f64, &Player)> = Vec::new();
    for p in &te_of {
        if p.ca < 30.0 { continue; }
        let pr = dot(&w_best, &make_x_best(p));
        big_pos.push((pr - p.ca, pr, *p));
    }
    big_pos.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    println!("  Top 10 OVER-predictions (pred >> CA):");
    for &(err, pr, p) in big_pos.iter().take(10) {
        let mut rstr = Vec::new();
        for pi in 1..15 {
            if p.pos[pi] >= 12 {
                if let Some(sg) = pos_to_sym(pi) {
                    let r = models[sg].predict(p, &of_idxs, lf_i, rf_i);
                    rstr.push(format!("{}:{}({:.1})", POS_NAMES[pi], p.pos[pi], r));
                }
            }
        }
        println!("    uid={:<10} CA={:>3.0} pred={:>6.1} err={:+6.1}  active=[{}]", p.uid, p.ca, pr, err, rstr.join(" "));
    }
    println!("  Top 10 UNDER-predictions (pred << CA):");
    for &(err, pr, p) in big_pos.iter().rev().take(10) {
        let mut rstr = Vec::new();
        for pi in 1..15 {
            if p.pos[pi] >= 12 {
                if let Some(sg) = pos_to_sym(pi) {
                    let r = models[sg].predict(p, &of_idxs, lf_i, rf_i);
                    rstr.push(format!("{}:{}({:.1})", POS_NAMES[pi], p.pos[pi], r));
                }
            }
        }
        println!("    uid={:<10} CA={:>3.0} pred={:>6.1} err={:+6.1}  active=[{}]", p.uid, p.ca, pr, err, rstr.join(" "));
    }

    Ok(())
}
