//! Stage 4: Recover the exact universal attribute transform g(raw) via Alternating Least Squares
//! independently on Pure DC, Pure ST, and Pure GK, and test absolute g(v) vs relative h(v - mean).
//!
//! Usage:
//!   cargo run --release --bin ca_curve -- d:\Study\Code\fm-companion\research\growth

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

fn mae_rmse(ys: &[f64], ps: &[f64]) -> (f64, f64) {
    let n = ys.len() as f64;
    let mut ae = 0.0; let mut se = 0.0;
    for (&y, &p) in ys.iter().zip(ps.iter()) {
        let e = p - y;
        ae += e.abs();
        se += e * e;
    }
    (ae / n, (se / n).sqrt())
}

/// Evaluate piecewise linear g(v) with slopes s[0..20] on intervals [0,1], [1,2], ..., [19,20].
fn eval_g(v: f64, slopes: &[f64]) -> f64 {
    let vc = v.clamp(0.0, 20.0);
    let mut out = 0.0;
    for k in 0..20 {
        let lo = k as f64;
        if vc <= lo { break; }
        let seg = (vc - lo).min(1.0);
        out += slopes[k] * seg;
    }
    out
}

/// Basis vector b[0..20] such that dot(slopes, b) == eval_g(v, slopes)
fn basis_g(v: f64) -> [f64; 20] {
    let vc = v.clamp(0.0, 20.0);
    let mut b = [0.0; 20];
    for k in 0..20 {
        let lo = k as f64;
        if vc <= lo { break; }
        b[k] = (vc - lo).min(1.0);
    }
    b
}

/// Evaluate piecewise linear g_raw on 100 bins (every 1 raw unit: 0..1, 1..2, ..., 99..100)
fn basis_raw_50(raw: f64) -> [f64; 50] {
    let rc = raw.clamp(0.0, 100.0);
    let mut b = [0.0; 50];
    for k in 0..50 {
        let lo = (k * 2) as f64;
        if rc <= lo { break; }
        b[k] = ((rc - lo).min(2.0)) / 5.0; // scaled to display-unit width
    }
    b
}

fn eval_g50(raw: f64, slopes: &[f64]) -> f64 {
    let b = basis_raw_50(raw);
    slopes.iter().zip(b.iter()).map(|(s, x)| s * x).sum()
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

    let mut learned_curves: HashMap<&str, Vec<f64>> = HashMap::new();

    for &(pi, pname) in &[(3usize, "DC"), (12, "ST"), (0, "GK"), (2, "DL"), (7, "MC")] {
        let idxs = if pname == "GK" { &gk_idxs[..] } else { &of_idxs[..] };
        let sub: Vec<&Player> = pooled.iter().filter(|p| p.female == 0 && is_pure(p, pi, 10)).collect();
        let tr: Vec<&Player> = sub.iter().copied().filter(|p| p.uid.rem_euclid(5) != 0).collect();
        let te: Vec<&Player> = sub.iter().copied().filter(|p| p.uid.rem_euclid(5) == 0).collect();
        println!("\n========================================================");
        println!("PURE {} (tr={}, te={})", pname, tr.len(), te.len());

        // Baseline linear
        let make_lin = |p: &Player| -> Vec<f64> {
            let mut x = vec![1.0];
            for &idx in idxs { x.push(p.attrs[idx] / 5.0); }
            x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
            x
        };
        let w0 = fit_ridge(&tr.iter().map(|p| make_lin(p)).collect::<Vec<_>>(), &tr.iter().map(|p| p.ca).collect::<Vec<_>>(), 1e-4);
        let p0: Vec<f64> = te.iter().map(|p| dot(&w0, &make_lin(p))).collect();
        let tey: Vec<f64> = te.iter().map(|p| p.ca).collect();
        let (m0, r0) = mae_rmse(&tey, &p0);
        println!("  0. Baseline linear:                    MAE={:.4} RMSE={:.4}", m0, r0);

        // ALS: Universal 20-segment curve g(v) shared across ALL attributes!
        // Model: CA = b0 + sum_i w_i * g(v_i) + w_wf * wf
        let mut slopes = vec![1.0_f64; 20];
        let mut w = w0.clone();
        for iter in 0..8 {
            // Step A: fix w, fit slopes[0..20] + intercept + w_wf
            let mut xs = Vec::with_capacity(tr.len());
            let mut ys = Vec::with_capacity(tr.len());
            for p in &tr {
                let mut x = vec![0.0_f64; 22]; // [1, s0..s19, wf]
                x[0] = 1.0;
                for (i, &idx) in idxs.iter().enumerate() {
                    let wi = w[1 + i];
                    let b = basis_g(p.attrs[idx] / 5.0);
                    for k in 0..20 {
                        x[1 + k] += wi * b[k];
                    }
                }
                x[21] = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
                xs.push(x);
                ys.push(p.ca);
            }
            let sol = fit_ridge(&xs, &ys, 1e-2);
            slopes = sol[1..21].to_vec();
            // Normalize so mean slope on [5..15] == 1.0
            let mean_s: f64 = slopes[5..15].iter().sum::<f64>() / 10.0;
            for s in &mut slopes { *s /= mean_s; }

            // Step B: fix slopes, refit w[0..], w_wf
            let mut xs2 = Vec::with_capacity(tr.len());
            for p in &tr {
                let mut x = Vec::with_capacity(idxs.len() + 2);
                x.push(1.0);
                for &idx in idxs { x.push(eval_g(p.attrs[idx] / 5.0, &slopes)); }
                x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
                xs2.push(x);
            }
            w = fit_ridge(&xs2, &ys, 1e-4);

            if iter == 7 {
                let preds: Vec<f64> = te.iter().map(|p| {
                    let mut x = Vec::with_capacity(idxs.len() + 2);
                    x.push(1.0);
                    for &idx in idxs { x.push(eval_g(p.attrs[idx] / 5.0, &slopes)); }
                    x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
                    dot(&w, &x)
                }).collect();
                let (m, r) = mae_rmse(&tey, &preds);
                println!("  1. Universal 20-seg g(v) (ALS):        MAE={:.4} RMSE={:.4}", m, r);
            }
        }
        learned_curves.insert(pname, slopes.clone());

        // Test 50-segment (2-raw-unit) universal curve on DC, ST, GK!
        if matches!(pname, "DC" | "ST" | "GK") {
            let mut s50 = vec![1.0_f64; 50];
            let mut w50 = w0.clone();
            for iter in 0..6 {
                let mut xs = Vec::with_capacity(tr.len());
                let mut ys = Vec::with_capacity(tr.len());
                for p in &tr {
                    let mut x = vec![0.0_f64; 52];
                    x[0] = 1.0;
                    for (i, &idx) in idxs.iter().enumerate() {
                        let wi = w50[1 + i];
                        let b = basis_raw_50(p.attrs[idx]);
                        for k in 0..50 { x[1 + k] += wi * b[k]; }
                    }
                    x[51] = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
                    xs.push(x);
                    ys.push(p.ca);
                }
                let sol = fit_ridge(&xs, &ys, 0.1);
                s50 = sol[1..51].to_vec();
                let mean_s: f64 = s50[12..37].iter().sum::<f64>() / 25.0;
                for s in &mut s50 { *s /= mean_s; }

                let mut xs2 = Vec::with_capacity(tr.len());
                for p in &tr {
                    let mut x = Vec::with_capacity(idxs.len() + 2);
                    x.push(1.0);
                    for &idx in idxs { x.push(eval_g50(p.attrs[idx], &s50)); }
                    x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
                    xs2.push(x);
                }
                w50 = fit_ridge(&xs2, &ys, 1e-4);
                if iter == 5 {
                    let preds: Vec<f64> = te.iter().map(|p| {
                        let mut x = Vec::with_capacity(idxs.len() + 2);
                        x.push(1.0);
                        for &idx in idxs { x.push(eval_g50(p.attrs[idx], &s50)); }
                        x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
                        dot(&w50, &x)
                    }).collect();
                    let (m, r) = mae_rmse(&tey, &preds);
                    println!("  2. Universal 50-seg g(raw) (ALS):      MAE={:.4} RMSE={:.4}", m, r);
                }
            }

            // Test deviation-from-player-mean hypothesis: CA = b0 + sum w_i * v_i + c2 * sum w_i * (v_i - mean)^2 + c3 * sum w_i * (v_i - mean)^3 + c_abs * sum w_i * |v_i - mean|
            let mut trx_rel = Vec::new(); let mut tex_rel = Vec::new();
            let make_rel = |p: &Player| -> Vec<f64> {
                let mut x = vec![1.0];
                let mean_v: f64 = idxs.iter().map(|&idx| p.attrs[idx] / 5.0).sum::<f64>() / idxs.len() as f64;
                let mut w_mean_num = 0.0; let mut w_den = 0.0;
                for (i, &idx) in idxs.iter().enumerate() {
                    let v = p.attrs[idx] / 5.0;
                    x.push(v);
                    w_mean_num += w0[1 + i].max(0.0) * v;
                    w_den += w0[1 + i].max(0.0);
                }
                let wmean = w_mean_num / w_den;
                let mut s_dev2 = 0.0; let mut s_dev3 = 0.0; let mut s_abs = 0.0;
                let mut s_wdev2 = 0.0; let mut s_wdev3 = 0.0; let mut s_wabs = 0.0;
                for (i, &idx) in idxs.iter().enumerate() {
                    let v = p.attrs[idx] / 5.0;
                    let wi = w0[1 + i];
                    let d = v - mean_v;
                    let dw = v - wmean;
                    s_dev2 += wi * d * d;
                    s_dev3 += wi * d * d * d;
                    s_abs += wi * d.abs();
                    s_wdev2 += wi * dw * dw;
                    s_wdev3 += wi * dw * dw * dw;
                    s_wabs += wi * dw.abs();
                }
                x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
                x.push(s_dev2); x.push(s_dev3); x.push(s_abs);
                x.push(s_wdev2); x.push(s_wdev3); x.push(s_wabs);
                x
            };
            for p in &tr { trx_rel.push(make_rel(p)); }
            for p in &te { tex_rel.push(make_rel(p)); }
            let wr = fit_ridge(&trx_rel, &tr.iter().map(|p| p.ca).collect::<Vec<_>>(), 1e-3);
            let pr: Vec<f64> = tex_rel.iter().map(|x| dot(&wr, x)).collect();
            let (mr, rr) = mae_rmse(&tey, &pr);
            println!("  3. Linear + relative (v - mean) terms: MAE={:.4} RMSE={:.4}", mr, rr);

            // Test simple universal cubic g(v) = v + c2*(v-10)^2 + c3*(v-10)^3 + c4*(v-10)^4!
            let make_poly = |p: &Player| -> Vec<f64> {
                let mut x = vec![1.0];
                for &idx in idxs { x.push(p.attrs[idx] / 5.0); }
                x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
                let mut p2 = 0.0; let mut p3 = 0.0; let mut p4 = 0.0;
                for (i, &idx) in idxs.iter().enumerate() {
                    let d = p.attrs[idx] / 5.0 - 10.0;
                    let wi = w0[1 + i];
                    p2 += wi * d * d;
                    p3 += wi * d * d * d;
                    p4 += wi * d * d * d * d;
                }
                x.push(p2); x.push(p3); x.push(p4);
                x
            };
            let trp: Vec<Vec<f64>> = tr.iter().map(|p| make_poly(p)).collect();
            let tep: Vec<Vec<f64>> = te.iter().map(|p| make_poly(p)).collect();
            let wp = fit_ridge(&trp, &tr.iter().map(|p| p.ca).collect::<Vec<_>>(), 1e-4);
            let pp: Vec<f64> = tep.iter().map(|x| dot(&wp, x)).collect();
            let (mp, rp) = mae_rmse(&tey, &pp);
            println!("  4. Universal poly (v-10)^(2,3,4):      MAE={:.4} RMSE={:.4}", mp, rp);

            // Test BOTH universal g(v) AND relative (v - wmean)!
            let make_both = |p: &Player| -> Vec<f64> {
                let mut x = vec![1.0];
                let mut w_mean_num = 0.0; let mut w_den = 0.0;
                for (i, &idx) in idxs.iter().enumerate() {
                    let v = p.attrs[idx] / 5.0;
                    x.push(eval_g(v, &slopes));
                    w_mean_num += w[1 + i].max(0.0) * v;
                    w_den += w[1 + i].max(0.0);
                }
                let wmean = w_mean_num / w_den;
                let mut s_wdev2 = 0.0; let mut s_wdev3 = 0.0; let mut s_wabs = 0.0;
                for (i, &idx) in idxs.iter().enumerate() {
                    let v = p.attrs[idx] / 5.0;
                    let wi = w[1 + i];
                    let dw = v - wmean;
                    s_wdev2 += wi * dw * dw;
                    s_wdev3 += wi * dw * dw * dw;
                    s_wabs += wi * dw.abs();
                }
                x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
                x.push(s_wdev2); x.push(s_wdev3); x.push(s_wabs);
                x
            };
            let trb: Vec<Vec<f64>> = tr.iter().map(|p| make_both(p)).collect();
            let teb: Vec<Vec<f64>> = te.iter().map(|p| make_both(p)).collect();
            let wb = fit_ridge(&trb, &tr.iter().map(|p| p.ca).collect::<Vec<_>>(), 1e-4);
            let pb: Vec<f64> = teb.iter().map(|x| dot(&wb, x)).collect();
            let (mb, rb) = mae_rmse(&tey, &pb);
            println!("  5. Universal g(v) + relative dev:      MAE={:.4} RMSE={:.4}", mb, rb);

            // Print 50-seg slopes for DC so we can see exact raw breakpoints!
            if pname == "DC" {
                println!("\n  --- DC 50-segment slopes g'(raw) [every 2 raw units = 0.4 display units] ---");
                for k in 0..50 {
                    print!("  [{:>2}-{:>3}]:{:>5.2}", k * 2, (k + 1) * 2, s50[k]);
                    if k % 5 == 4 { println!(); }
                }
            }
        }
    }

    // Print side-by-side comparison of 20-seg slopes g'(v) across DC, ST, GK, DL, MC!
    println!("\n========================================================");
    println!("SIDE-BY-SIDE UNIVERSAL CURVE SLOPES g'(v) ACROSS POSITIONS:");
    println!("  interval     DC      ST      GK      DL      MC    MEAN");
    for k in 0..20 {
        let dc = learned_curves["DC"][k];
        let st = learned_curves["ST"][k];
        let gk = learned_curves["GK"][k];
        let dl = learned_curves["DL"][k];
        let mc = learned_curves["MC"][k];
        let avg = (dc + st + gk) / 3.0;
        println!("  [{:>2}-{:>2}]  {:>7.3} {:>7.3} {:>7.3} {:>7.3} {:>7.3}  {:>7.3}",
            k, k + 1, dc, st, gk, dl, mc, avg);
    }

    Ok(())
}
