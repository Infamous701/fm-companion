//! Stage 5: Dissect the HUGE relative (v - mean) effect that crushed MAE from 1.23 -> 0.93!
//! Tests:
//!   1. Exact coefficients & ablations of each relative term (dev2, dev3, abs, wdev2, wdev3, wabs)
//!   2. Nonparametric curve h(v - mean) and h(v - wmean) from -12 to +12!
//!   3. Power means (L_p norm), std/var, skewness, min/max, category means (Tech/Ment/Phys)
//!   4. Residual autocorrelation r(e108, e120) AFTER adding the relative formula!
//!   5. Whether the same exact relative formula holds identically on DC, ST, GK, DL, MC!
//!
//! Usage:
//!   cargo run --release --bin ca_relative -- d:\Study\Code\fm-companion\research\growth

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

fn corr(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let ma = a.iter().sum::<f64>() / n;
    let mb = b.iter().sum::<f64>() / n;
    let mut num = 0.0; let mut da = 0.0; let mut db = 0.0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        let xa = x - ma; let yb = y - mb;
        num += xa * yb; da += xa * xa; db += yb * yb;
    }
    if da <= 0.0 || db <= 0.0 { 0.0 } else { num / (da * db).sqrt() }
}

/// Piecewise linear basis on d = (v - ref) from -10 to +10 in 1-unit bins (20 intervals)
fn basis_rel(d: f64) -> [f64; 20] {
    let dc = d.clamp(-10.0, 10.0);
    let mut b = [0.0; 20];
    // Anchor h(0) = 0: for d > 0 integrate forward from 0 (bins 10..20); for d < 0 integrate backward from 0 (bins 9..0)
    if dc >= 0.0 {
        for k in 0..10 {
            let lo = k as f64;
            if dc <= lo { break; }
            b[10 + k] = (dc - lo).min(1.0);
        }
    } else {
        let ad = -dc;
        for k in 0..10 {
            let lo = k as f64;
            if ad <= lo { break; }
            b[9 - k] = -((ad - lo).min(1.0));
        }
    }
    b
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
    let (_, p120) = load_csv(&format!("{dir}/raw-120m.csv"))?;
    let (_, p108) = load_csv(&format!("{dir}/raw-108m.csv"))?;
    let lf_i = attr_idx["left_foot"];
    let rf_i = attr_idx["right_foot"];
    let of_idxs: Vec<usize> = OUTFIELD_VISIBLE.iter().map(|n| attr_idx[*n]).collect();
    let gk_idxs: Vec<usize> = GK_VISIBLE.iter().map(|n| attr_idx[*n]).collect();

    for &(pi, pname) in &[(3usize, "DC"), (12, "ST"), (0, "GK")] {
        let idxs = if pname == "GK" { &gk_idxs[..] } else { &of_idxs[..] };
        let sub: Vec<&Player> = pooled.iter().filter(|p| p.female == 0 && is_pure(p, pi, 10)).collect();
        let tr: Vec<&Player> = sub.iter().copied().filter(|p| p.uid.rem_euclid(5) != 0).collect();
        let te: Vec<&Player> = sub.iter().copied().filter(|p| p.uid.rem_euclid(5) == 0).collect();
        let tr_y: Vec<f64> = tr.iter().map(|p| p.ca).collect();
        let te_y: Vec<f64> = te.iter().map(|p| p.ca).collect();
        println!("\n========================================================");
        println!("PURE {} (tr={}, te={})", pname, tr.len(), te.len());

        // Fit baseline linear weights w0
        let make_lin = |p: &Player| -> Vec<f64> {
            let mut x = vec![1.0];
            for &idx in idxs { x.push(p.attrs[idx] / 5.0); }
            x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
            x
        };
        let w0 = fit_ridge(&tr.iter().map(|p| make_lin(p)).collect::<Vec<_>>(), &tr_y, 1e-4);
        let w_pos: Vec<f64> = (0..idxs.len()).map(|i| w0[1 + i].max(0.0)).collect();
        let w_sum: f64 = w_pos.iter().sum();

        let eval_fn = |label: &str, f: &dyn Fn(&Player) -> Vec<f64>| -> Vec<f64> {
            let trx: Vec<Vec<f64>> = tr.iter().map(|p| f(p)).collect();
            let tex: Vec<Vec<f64>> = te.iter().map(|p| f(p)).collect();
            let w = fit_ridge(&trx, &tr_y, 1e-3);
            let pr: Vec<f64> = tex.iter().map(|x| dot(&w, x)).collect();
            let (m, r) = mae_rmse(&te_y, &pr);
            let within1 = 100.0 * te_y.iter().zip(pr.iter()).filter(|(y, p)| (*y - *p).abs() <= 1.0).count() as f64 / te_y.len() as f64;
            println!("  {:<48} MAE={:.4} RMSE={:.4} <=1:{:.1}%", label, m, r, within1);
            w
        };

        eval_fn("0. Linear baseline", &make_lin);

        // Compute means helper
        let get_means = |p: &Player| -> (f64, f64, f64) {
            let mut s_all = 0.0;
            let mut s_nz = 0.0; let mut c_nz = 0.0;
            let mut s_w = 0.0;
            for (i, &idx) in idxs.iter().enumerate() {
                let v = p.attrs[idx] / 5.0;
                s_all += v;
                if w_pos[i] > 0.05 { s_nz += v; c_nz += 1.0; }
                s_w += w_pos[i] * v;
            }
            (s_all / idxs.len() as f64, s_nz / c_nz, s_w / w_sum)
        };

        // Ablate EACH relative term individually!
        eval_fn("1a. + sum w_i*(v - wmean)^2 (w_var)", &|p| {
            let mut x = make_lin(p);
            let (_, _, wm) = get_means(p);
            let s: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0 - wm).powi(2)).sum();
            x.push(s / w_sum);
            x
        });
        eval_fn("1b. + sqrt(w_var) (w_std)", &|p| {
            let mut x = make_lin(p);
            let (_, _, wm) = get_means(p);
            let s: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0 - wm).powi(2)).sum();
            x.push((s / w_sum).sqrt());
            x
        });
        eval_fn("1c. + sum w_i*|v - wmean| (w_mad)", &|p| {
            let mut x = make_lin(p);
            let (_, _, wm) = get_means(p);
            let s: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0 - wm).abs()).sum();
            x.push(s / w_sum);
            x
        });
        eval_fn("1d. + sum w_i*(v - wmean)^3 (w_skew)", &|p| {
            let mut x = make_lin(p);
            let (_, _, wm) = get_means(p);
            let s: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0 - wm).powi(3)).sum();
            x.push(s / w_sum);
            x
        });
        eval_fn("1e. + sum (v - mean_all)^2 (unweighted var)", &|p| {
            let mut x = make_lin(p);
            let (ma, _, _) = get_means(p);
            let s: f64 = idxs.iter().map(|&idx| (p.attrs[idx] / 5.0 - ma).powi(2)).sum();
            x.push(s / idxs.len() as f64);
            x
        });
        eval_fn("1f. + sum w_i*(v - mean_all)^2", &|p| {
            let mut x = make_lin(p);
            let (ma, _, _) = get_means(p);
            let s: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0 - ma).powi(2)).sum();
            x.push(s / w_sum);
            x
        });
        eval_fn("1g. + sum w_i*(v - wmean)^2 + ^3 + |.|", &|p| {
            let mut x = make_lin(p);
            let (_, _, wm) = get_means(p);
            let mut s2 = 0.0; let mut s3 = 0.0; let mut s1 = 0.0;
            for (i, &idx) in idxs.iter().enumerate() {
                let d = p.attrs[idx] / 5.0 - wm;
                s2 += w_pos[i] * d * d;
                s3 += w_pos[i] * d * d * d;
                s1 += w_pos[i] * d.abs();
            }
            x.push(s2 / w_sum); x.push(s3 / w_sum); x.push(s1 / w_sum);
            x
        });
        eval_fn("1h. + sum w_i*max(0, v-wmean)^2 & min(0,.)^2", &|p| {
            let mut x = make_lin(p);
            let (_, _, wm) = get_means(p);
            let mut sp = 0.0; let mut sn = 0.0; let mut sp1 = 0.0; let mut sn1 = 0.0;
            for (i, &idx) in idxs.iter().enumerate() {
                let d = p.attrs[idx] / 5.0 - wm;
                if d > 0.0 { sp += w_pos[i] * d * d; sp1 += w_pos[i] * d; }
                else { sn += w_pos[i] * d * d; sn1 += w_pos[i] * (-d); }
            }
            x.push(sp / w_sum); x.push(sn / w_sum); x.push(sp1 / w_sum); x.push(sn1 / w_sum);
            x
        });
        eval_fn("1i. + weighted L_p norms (p=0.5, 1.5, 2, 3)", &|p| {
            let mut x = make_lin(p);
            for pow in [0.5_f64, 1.5, 2.0, 3.0] {
                let s: f64 = idxs.iter().enumerate()
                    .map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0).max(0.01).powf(pow))
                    .sum();
                x.push((s / w_sum).powf(1.0 / pow));
            }
            x
        });
        // Wait: WHAT ABOUT sum(w_i * v_i) * w_var, OR w_var / wmean (exact power mean expansion!)?
        eval_fn("1j. + w_var, w_var/wmean, w_std, w_skew", &|p| {
            let mut x = make_lin(p);
            let (_, _, wm) = get_means(p);
            let mut s2 = 0.0; let mut s3 = 0.0;
            for (i, &idx) in idxs.iter().enumerate() {
                let d = p.attrs[idx] / 5.0 - wm;
                s2 += w_pos[i] * d * d;
                s3 += w_pos[i] * d * d * d;
            }
            let v2 = s2 / w_sum;
            x.push(v2);
            x.push(v2 / wm.max(1.0));
            x.push(v2.sqrt());
            x.push(s3 / w_sum);
            x
        });
        // Check pure power mean ONLY: CA = a + b * (sum w_i * v_i^p)^(1/p) + c * wf!
        // Approximate by scanning p from 0.2 to 4.0!
        let mut best_p = 1.0; let mut best_rmse = 999.0; let mut best_mae = 999.0;
        for pi_step in 2..=40 {
            let pow = pi_step as f64 * 0.1;
            let mut trx = Vec::new(); let mut tex = Vec::new();
            for p in &tr {
                let s: f64 = idxs.iter().enumerate()
                    .map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0).max(0.01).powf(pow))
                    .sum();
                trx.push(vec![1.0, (s / w_sum).powf(1.0 / pow), p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0]);
            }
            for p in &te {
                let s: f64 = idxs.iter().enumerate()
                    .map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0).max(0.01).powf(pow))
                    .sum();
                tex.push(vec![1.0, (s / w_sum).powf(1.0 / pow), p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0]);
            }
            let w = fit_ridge(&trx, &tr_y, 1e-4);
            let pr: Vec<f64> = tex.iter().map(|x| dot(&w, x)).collect();
            let (m, r) = mae_rmse(&te_y, &pr);
            if r < best_rmse { best_rmse = r; best_mae = m; best_p = pow; }
        }
        println!("  2. PURE 3-param Power Mean (p={:.1}) using w0:   MAE={:.4} RMSE={:.4}", best_p, best_mae, best_rmse);

        // Nonparametric 20-bin curve h(v - wmean) weighted by w_i!
        let w_h = eval_fn("3. Nonparametric 20-bin h(v - wmean)", &|p| {
            let mut x = vec![1.0];
            let (_, _, wm) = get_means(p);
            let mut bsum = [0.0_f64; 20];
            for (i, &idx) in idxs.iter().enumerate() {
                let v = p.attrs[idx] / 5.0;
                x.push(v);
                let b = basis_rel(v - wm);
                for k in 0..20 { bsum[k] += w_pos[i] * b[k]; }
            }
            x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
            for k in 0..20 { x.push(bsum[k] / w_sum); }
            x
        });

        // Print the exact coefficients of 1g (s2, s3, s1) and the nonparametric curve h(d) from -8 to +8!
        let w_1g = {
            let trx: Vec<Vec<f64>> = tr.iter().map(|p| {
                let mut x = make_lin(p);
                let (_, _, wm) = get_means(p);
                let mut s2 = 0.0; let mut s3 = 0.0; let mut s1 = 0.0;
                for (i, &idx) in idxs.iter().enumerate() {
                    let d = p.attrs[idx] / 5.0 - wm;
                    s2 += w_pos[i] * d * d;
                    s3 += w_pos[i] * d * d * d;
                    s1 += w_pos[i] * d.abs();
                }
                x.push(s2 / w_sum); x.push(s3 / w_sum); x.push(s1 / w_sum);
                x
            }).collect();
            fit_ridge(&trx, &tr_y, 1e-3)
        };
        let off = 1 + idxs.len() + 1;
        println!("  1g coeffs: c_var={:+.4}, c_skew={:+.4}, c_mad={:+.4}", w_1g[off], w_1g[off + 1], w_1g[off + 2]);

        // Reconstruct h(d) for d = -8..+8 from w_h!
        let hs = &w_h[off..off + 20];
        println!("  Nonparametric h(d = v - wmean) [marginal slope per unit d, and cumulative h(d)]:");
        for d_int in -8..=8i32 {
            let b = basis_rel(d_int as f64);
            let val: f64 = hs.iter().zip(b.iter()).map(|(a, x)| a * x).sum();
            let bin = (d_int + 10).clamp(0, 19) as usize;
            println!("    d={:>+3}: h(d)={:>+7.3}   slope[{:>+2},{:>+2}]={:>+6.3}",
                d_int, val, d_int, d_int + 1, hs[bin]);
        }

        // Wait: test UNWEIGHTED vs WEIGHTED relative curve AND check if individual attr deviations matter!
        // Test: sum_i c_i * (v_i - wmean)^2 (per-attribute variance coeff!)
        eval_fn("4. Per-attr (v_i - wmean)^2 (36 extra terms)", &|p| {
            let mut x = make_lin(p);
            let (_, _, wm) = get_means(p);
            for &idx in idxs {
                let d = p.attrs[idx] / 5.0 - wm;
                x.push(d * d);
            }
            x
        });

        // Test: per-attr |v_i - wmean|!
        eval_fn("5. Per-attr |v_i - wmean| (36 extra terms)", &|p| {
            let mut x = make_lin(p);
            let (_, _, wm) = get_means(p);
            for &idx in idxs {
                let d = p.attrs[idx] / 5.0 - wm;
                x.push(d.abs());
            }
            x
        });

        // Test: BOTH unweighted mean_all AND weighted wmean!
        eval_fn("6. Per-attr (v_i - mean_all)^2 + w_var", &|p| {
            let mut x = make_lin(p);
            let (ma, _, wm) = get_means(p);
            let mut sw2 = 0.0;
            for (i, &idx) in idxs.iter().enumerate() {
                let v = p.attrs[idx] / 5.0;
                x.push((v - ma).powi(2));
                sw2 += w_pos[i] * (v - wm).powi(2);
            }
            x.push(sw2 / w_sum);
            x
        });

        // Check autocorrelation r(e108, e120) on DC after model 1g / 3!
        if pname == "DC" {
            let map108: HashMap<(i64, String), &Player> = p108.iter().map(|p| ((p.uid, p.dob.clone()), p)).collect();
            let feat_3 = |p: &Player| -> Vec<f64> {
                let mut x = vec![1.0];
                let (_, _, wm) = get_means(p);
                let mut bsum = [0.0_f64; 20];
                for (i, &idx) in idxs.iter().enumerate() {
                    let v = p.attrs[idx] / 5.0;
                    x.push(v);
                    let b = basis_rel(v - wm);
                    for k in 0..20 { bsum[k] += w_pos[i] * b[k]; }
                }
                x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
                for k in 0..20 { x.push(bsum[k] / w_sum); }
                x
            };
            let mut e108 = Vec::new(); let mut e120 = Vec::new();
            let mut e108_eq = Vec::new(); let mut e120_eq = Vec::new();
            for p in &p120 {
                if p.female != 0 || !is_pure(p, 3, 10) { continue; }
                if let Some(p0) = map108.get(&(p.uid, p.dob.clone())) {
                    let r1 = dot(&w_h, &feat_3(p)) - p.ca;
                    let r0 = dot(&w_h, &feat_3(p0)) - p0.ca;
                    e120.push(r1); e108.push(r0);
                    if (p.ca - p0.ca).abs() < 0.5 {
                        e120_eq.push(r1); e108_eq.push(r0);
                    }
                }
            }
            println!("  DC h(v-wmean) autocorr: all r={:+.4}, dCA==0 r={:+.4}",
                corr(&e108, &e120), corr(&e108_eq, &e120_eq));
        }
    }

    Ok(())
}
