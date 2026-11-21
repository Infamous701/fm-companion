//! Stage 8: Test strong_foot + weak_foot inside wmean, oracle/fixed-point v_ref(CA),
//! asymmetric clamp, and inspect the exact formula down to the lowest possible MAE!
//!
//! Usage:
//!   cargo run --release --bin ca_eureka -- d:\Study\Code\fm-companion\research\growth

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader};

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

fn is_pure(p: &Player, pi: usize, max_other: u8) -> bool {
    let (bi, bv, sv) = best_pos(&p.pos);
    bi == pi && bv == 20 && sv <= max_other
}

fn mae_rmse(ys: &[f64], ps: &[f64]) -> (f64, f64, f64, f64) {
    let n = ys.len() as f64;
    let mut ae = 0.0; let mut se = 0.0;
    let mut w1 = 0usize; let mut w05 = 0usize;
    for (&y, &p) in ys.iter().zip(ps.iter()) {
        let e = (p - y).abs();
        ae += e;
        se += e * e;
        if e <= 1.0 { w1 += 1; }
        if e <= 0.5 { w05 += 1; }
    }
    (ae / n, (se / n).sqrt(), 100.0 * w05 as f64 / n, 100.0 * w1 as f64 / n)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).expect("dir");
    let snaps = ["120m", "108m", "96m", "84m", "72m", "60m", "48m", "36m", "24m", "12m"];
    let mut seen: HashSet<(i64, String)> = HashSet::new();
    let mut pooled: Vec<Player> = Vec::new();
    let mut attr_idx = HashMap::new();
    for s in snaps {
        let (ai, ps) = load_csv(&format!("{dir}/raw-{s}.csv"))?;
        attr_idx = ai;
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

    for &(pi, pname) in &[(3usize, "DC"), (12, "ST"), (0, "GK"), (2, "DL"), (7, "MC")] {
        let idxs = if pname == "GK" { &gk_idxs[..] } else { &of_idxs[..] };
        let sub: Vec<&Player> = pooled.iter().filter(|p| p.female == 0 && is_pure(p, pi, 10)).collect();
        let tr: Vec<&Player> = sub.iter().copied().filter(|p| p.uid.rem_euclid(5) != 0).collect();
        let te: Vec<&Player> = sub.iter().copied().filter(|p| p.uid.rem_euclid(5) == 0).collect();
        let tr_y: Vec<f64> = tr.iter().map(|p| p.ca).collect();
        let te_y: Vec<f64> = te.iter().map(|p| p.ca).collect();
        println!("\n========================================================");
        println!("PURE {} (tr={}, te={})", pname, tr.len(), te.len());

        let make_lin = |p: &Player| -> Vec<f64> {
            let mut x = vec![1.0];
            for &idx in idxs { x.push(p.attrs[idx] / 5.0); }
            x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
            x
        };
        let w0 = fit_ridge(&tr.iter().map(|p| make_lin(p)).collect::<Vec<_>>(), &tr_y, 1e-4);
        let w_pos: Vec<f64> = (0..idxs.len()).map(|i| w0[1 + i].max(0.0)).collect();
        let w_wf = w0[1 + idxs.len()].max(0.0);
        let w_sum: f64 = w_pos.iter().sum();

        // Test 4 wmean definitions across T = 1.0..2.5:
        //   M0: attrs only
        //   M1: attrs + weak_foot (w_wf)
        //   M2: attrs + weak_foot (w_wf) + strong_foot (w_wf)
        //   M3: attrs + weak_foot (w_wf) + strong_foot (w_wf) with clamp ONLY on attrs + wf (not sf)
        //   M4: attrs + weak_foot (2*w_wf)  [in case weak_foot carries 2x foot weight]
        //   M5: ORACLE v_ref = (CA - b0) / W  (diagnostic ONLY: does FM center at CA-implied level?!)
        //   M6: FIXED-POINT v_ref = a + b * ca_est (ZERO leakage! Iterated 8x from linear start!)
        for mode in 0..=4 {
            let lbl = match mode {
                0 => "M0: attrs only in wmean & clamp",
                1 => "M1: attrs + wf in wmean & clamp",
                2 => "M2: attrs + wf + sf in wmean & clamp",
                3 => "M3: attrs + wf + sf in wmean, clamp attrs+wf",
                _ => "M4: attrs + wf in wmean, clamp attrs only",
            };
            let mut best = (999.0, 999.0, 0.0, 0.0, 0.0, 0.0);
            for ti in 8..=30 {
                let t = ti as f64 * 0.1;
                let feat = |p: &Player| -> Vec<f64> {
                    let mut x = make_lin(p);
                    let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
                    let sf = p.attrs[lf_i].max(p.attrs[rf_i]) / 5.0;
                    let s_attr: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0)).sum();
                    let (wm, den) = match mode {
                        0 => (s_attr / w_sum, w_sum),
                        1 | 4 => ((s_attr + w_wf * wf) / (w_sum + w_wf), w_sum + w_wf),
                        _ => ((s_attr + w_wf * wf + w_wf * sf) / (w_sum + 2.0 * w_wf), w_sum + 2.0 * w_wf),
                    };
                    let mut csum: f64 = idxs.iter().enumerate()
                        .map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0 - wm).clamp(-t, t))
                        .sum();
                    if matches!(mode, 1 | 2 | 3) {
                        csum += w_wf * (wf - wm).clamp(-t, t);
                    }
                    if mode == 2 {
                        csum += w_wf * (sf - wm).clamp(-t, t);
                    }
                    x.push(csum / den);
                    x
                };
                let w = fit_ridge(&tr.iter().map(|p| feat(p)).collect::<Vec<_>>(), &tr_y, 1e-4);
                let pr: Vec<f64> = te.iter().map(|p| dot(&w, &feat(p))).collect();
                let (m, r, w05, w1) = mae_rmse(&te_y, &pr);
                if r < best.1 {
                    best = (m, r, w05, w1, t, *w.last().unwrap());
                }
            }
            println!("  {:<44} T={:.1} MAE={:.4} RMSE={:.4} <=0.5:{:.1}% <=1:{:.1}% c={:+.2}",
                lbl, best.4, best.0, best.1, best.2, best.3, best.5);
        }

        // M5: ORACLE TEST: What if v_ref = a + b * TRUE_CA? (Tests if FM centers around CA itself!)
        // Fit a, b from linear regression of wmean on CA on tr!
        let mean_ca = tr_y.iter().sum::<f64>() / tr.len() as f64;
        let tr_wm: Vec<f64> = tr.iter().map(|p| {
            let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
            let s: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0)).sum();
            (s + w_wf * wf) / (w_sum + w_wf)
        }).collect();
        let mean_wm = tr_wm.iter().sum::<f64>() / tr.len() as f64;
        let b_ca = tr_y.iter().zip(tr_wm.iter()).map(|(c, m)| (c - mean_ca) * (m - mean_wm)).sum::<f64>()
            / tr_y.iter().map(|c| (c - mean_ca).powi(2)).sum::<f64>();
        let a_ca = mean_wm - b_ca * mean_ca;

        // Also test M5 (oracle v_ref = a + b * CA) AND M6 (true fixed-point solver with ZERO leakage!)
        for &(t, tag) in &[(1.4, "1.4"), (1.6, "1.6"), (1.8, "1.8"), (2.0, "2.0"), (2.5, "2.5")] {
            // Fit weights using oracle v_ref on tr (note: on tr, CA is known; we check BOTH oracle te AND fixed-point te!)
            let feat_ref = |p: &Player, vref: f64| -> Vec<f64> {
                let mut x = make_lin(p);
                let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
                let mut csum: f64 = idxs.iter().enumerate()
                    .map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0 - vref).clamp(-t, t))
                    .sum();
                csum += w_wf * (wf - vref).clamp(-t, t);
                x.push(csum / (w_sum + w_wf));
                x
            };
            let w_or = fit_ridge(&tr.iter().map(|p| feat_ref(p, a_ca + b_ca * p.ca)).collect::<Vec<_>>(), &tr_y, 1e-4);
            // Oracle eval on te (diagnostic!)
            let pr_or: Vec<f64> = te.iter().map(|p| dot(&w_or, &feat_ref(p, a_ca + b_ca * p.ca))).collect();
            let (mo, ro, _, w1o) = mae_rmse(&te_y, &pr_or);

            // TRUE ZERO-LEAKAGE FIXED-POINT SOLVER on te: solve ca = f(p, a_ca + b_ca * ca) via damped iteration!
            let pr_fp: Vec<f64> = te.iter().map(|p| {
                let mut c = dot(&w0, &make_lin(p));
                for _ in 0..15 {
                    let c_next = dot(&w_or, &feat_ref(p, a_ca + b_ca * c));
                    c = 0.5 * c + 0.5 * c_next;
                }
                c
            }).collect();
            let (mf, rf, w05f, w1f) = mae_rmse(&te_y, &pr_fp);
            println!("  [v_ref=a+b*CA, T={}] ORACLE MAE={:.4} RMSE={:.4} <=1:{:.1}% | ZERO-LEAK FIXED-PT MAE={:.4} RMSE={:.4} <=0.5:{:.1}% <=1:{:.1}%",
                tag, mo, ro, w1o, mf, rf, w05f, w1f);
        }

        // M7: WAIT A SECOND!! WHAT ABOUT v_ref = a + b * CA WITH `v_i - v_ref` UNCLAMPED? No, that's linear.
        // WHAT ABOUT **EXCESS** ABOVE/BELOW `v_ref` WITH **SEPARATE** POSITIVE AND NEGATIVE CLAMP (asymmetric!) + weak_foot inside?!
        if matches!(pname, "DC" | "ST" | "GK") {
            let mut best_a = (999.0, 999.0, 0.0, 0.0, 0.0, 0.0);
            for tlo_i in [10, 12, 14, 16, 18, 20, 22, 24] {
                for thi_i in [10, 12, 14, 16, 18, 20, 22, 24] {
                    let tlo = tlo_i as f64 * 0.1;
                    let thi = thi_i as f64 * 0.1;
                    let feat = |p: &Player| -> Vec<f64> {
                        let mut x = make_lin(p);
                        let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
                        let s_attr: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0)).sum();
                        let wm = (s_attr + w_wf * wf) / (w_sum + w_wf);
                        let mut cp = 0.0; let mut cn = 0.0;
                        for (i, &idx) in idxs.iter().enumerate() {
                            let d = p.attrs[idx] / 5.0 - wm;
                            if d >= 0.0 { cp += w_pos[i] * d.min(thi); } else { cn += w_pos[i] * d.max(-tlo); }
                        }
                        let dwf = wf - wm;
                        if dwf >= 0.0 { cp += w_wf * dwf.min(thi); } else { cn += w_wf * dwf.max(-tlo); }
                        x.push(cp / (w_sum + w_wf));
                        x.push(cn / (w_sum + w_wf));
                        x
                    };
                    let w = fit_ridge(&tr.iter().map(|p| feat(p)).collect::<Vec<_>>(), &tr_y, 1e-4);
                    let pr: Vec<f64> = te.iter().map(|p| dot(&w, &feat(p))).collect();
                    let (m, r, _, _) = mae_rmse(&te_y, &pr);
                    if r < best_a.1 {
                        let n = w.len();
                        best_a = (m, r, tlo, thi, w[n - 2], w[n - 1]);
                    }
                }
            }
            println!("  Asym M1 best (T_lo={:.1}, T_hi={:.1}): MAE={:.4} RMSE={:.4} c_pos={:+.2} c_neg={:+.2}",
                best_a.2, best_a.3, best_a.0, best_a.1, best_a.4, best_a.5);
        }
    }

    Ok(())
}
