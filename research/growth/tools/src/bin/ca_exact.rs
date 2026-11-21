//! Stage 6: Test the exact functional form of h(v - ref), check longitudinal dCA causality,
//! print exact 1-raw-unit resolution of h(d_raw) from -25..+25, and inspect w_h weights!
//!
//! Usage:
//!   cargo run --release --bin ca_exact -- d:\Study\Code\fm-companion\research\growth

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

/// 40 bins of width 0.25 display units (= 1.25 raw units) from -5.0 to +5.0!
fn basis_fine(d: f64) -> [f64; 40] {
    let dc = d.clamp(-5.0, 5.0);
    let mut b = [0.0; 40];
    if dc >= 0.0 {
        for k in 0..20 {
            let lo = k as f64 * 0.25;
            if dc <= lo { break; }
            b[20 + k] = (dc - lo).min(0.25);
        }
    } else {
        let ad = -dc;
        for k in 0..20 {
            let lo = k as f64 * 0.25;
            if ad <= lo { break; }
            b[19 - k] = -((ad - lo).min(0.25));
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
    let (_, p00) = load_csv(&format!("{dir}/raw-00m.csv"))?;
    let (_, p120) = load_csv(&format!("{dir}/raw-120m.csv"))?;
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

        let ref_wmean = |p: &Player| -> f64 {
            let s: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0)).sum();
            s / w_sum
        };
        let ref_mean_all = |p: &Player| -> f64 {
            idxs.iter().map(|&idx| p.attrs[idx] / 5.0).sum::<f64>() / idxs.len() as f64
        };
        let ref_median = |p: &Player| -> f64 {
            let mut v: Vec<f64> = idxs.iter().map(|&idx| p.attrs[idx] / 5.0).collect();
            v.sort_by(|a, b| a.partial_cmp(b).unwrap());
            v[v.len() / 2]
        };
        let ref_wmedian = |p: &Player| -> f64 {
            let mut v: Vec<(f64, f64)> = idxs.iter().enumerate().map(|(i, &idx)| (p.attrs[idx] / 5.0, w_pos[i])).collect();
            v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
            let mut acc = 0.0;
            for (val, wt) in v {
                acc += wt;
                if acc >= w_sum * 0.5 { return val; }
            }
            10.0
        };
        let ref_ca_lin = |p: &Player| -> f64 {
            // CA-implied average attribute (using linear pred including wf!)
            let pred = dot(&w0, &make_lin(p));
            (pred - w0[0]) / w_sum
        };

        // 1. Compare reference points using simple -clamp(d, -T, T) and -tanh(d/s)!
        println!("  --- 1. Reference point comparison (using 1 single scalar feature: sum w_i * clamp(v_i - ref, -T, T)) ---");
        for (rname, rfn) in [
            ("wmean (weighted mean)", &ref_wmean as &dyn Fn(&Player) -> f64),
            ("mean_all (unweighted)", &ref_mean_all as &dyn Fn(&Player) -> f64),
            ("median (unweighted)", &ref_median as &dyn Fn(&Player) -> f64),
            ("wmedian (weighted median)", &ref_wmedian as &dyn Fn(&Player) -> f64),
            ("ca_lin (pred - b0)/wsum", &ref_ca_lin as &dyn Fn(&Player) -> f64),
        ] {
            let mut best_t = 0.0; let mut best_m = 999.0; let mut best_r = 999.0; let mut best_c = 0.0;
            for ti in 4..=40 {
                let t = ti as f64 * 0.1;
                let feat = |p: &Player| -> Vec<f64> {
                    let mut x = make_lin(p);
                    let r = rfn(p);
                    let s: f64 = idxs.iter().enumerate()
                        .map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0 - r).clamp(-t, t))
                        .sum();
                    x.push(s / w_sum);
                    x
                };
                let trx: Vec<Vec<f64>> = tr.iter().map(|p| feat(p)).collect();
                let tex: Vec<Vec<f64>> = te.iter().map(|p| feat(p)).collect();
                let w = fit_ridge(&trx, &tr_y, 1e-4);
                let pr: Vec<f64> = tex.iter().map(|x| dot(&w, x)).collect();
                let (m, r) = mae_rmse(&te_y, &pr);
                if r < best_r { best_r = r; best_m = m; best_t = t; best_c = *w.last().unwrap(); }
            }
            println!("    {:<26} best T={:.1} (raw {:.0}): MAE={:.4} RMSE={:.4} (coeff={:+.2})",
                rname, best_t, best_t * 5.0, best_m, best_r, best_c);
        }

        // 2. Compare analytical shapes for d = v - wmean (1 single extra parameter!)
        println!("  --- 2. Analytical shape scan on d = v_i - wmean (1 single scalar extra feature!) ---");
        // 2a. clamp(d, -T, T)
        for t in [1.0, 1.4, 1.6, 1.8, 2.0, 2.2, 2.5, 3.0] {
            let feat = |p: &Player| -> Vec<f64> {
                let mut x = make_lin(p);
                let r = ref_wmean(p);
                let s: f64 = idxs.iter().enumerate()
                    .map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0 - r).clamp(-t, t))
                    .sum();
                x.push(s / w_sum);
                x
            };
            let w = fit_ridge(&tr.iter().map(|p| feat(p)).collect::<Vec<_>>(), &tr_y, 1e-4);
            let pr: Vec<f64> = te.iter().map(|p| dot(&w, &feat(p))).collect();
            let (m, r) = mae_rmse(&te_y, &pr);
            let wsum_new: f64 = w[1..1 + idxs.len()].iter().sum();
            println!("    clamp(d, ±{:.1} = ±{:>4.1} raw): MAE={:.4} RMSE={:.4}  c={:+6.2}  sum(w)={:.2}",
                t, t * 5.0, m, r, w.last().unwrap(), wsum_new);
        }
        // 2b. tanh(d / s)
        for s_scale in [0.8, 1.0, 1.2, 1.4, 1.6, 1.8, 2.0, 2.5] {
            let feat = |p: &Player| -> Vec<f64> {
                let mut x = make_lin(p);
                let r = ref_wmean(p);
                let s: f64 = idxs.iter().enumerate()
                    .map(|(i, &idx)| w_pos[i] * ((p.attrs[idx] / 5.0 - r) / s_scale).tanh())
                    .sum();
                x.push(s / w_sum);
                x
            };
            let w = fit_ridge(&tr.iter().map(|p| feat(p)).collect::<Vec<_>>(), &tr_y, 1e-4);
            let pr: Vec<f64> = te.iter().map(|p| dot(&w, &feat(p))).collect();
            let (m, r) = mae_rmse(&te_y, &pr);
            println!("    tanh(d / {:.1}):              MAE={:.4} RMSE={:.4}  c={:+6.2}",
                s_scale, m, r, w.last().unwrap());
        }
        // 2c. WAIT A SECOND: WHAT ABOUT sign(d) * |d|^p (e.g. p = 2, 1.5, 0.5) OR Huber / soft-deadzone?
        for pow in [0.5, 1.5, 2.0, 2.5, 3.0] {
            let feat = |p: &Player| -> Vec<f64> {
                let mut x = make_lin(p);
                let r = ref_wmean(p);
                let s: f64 = idxs.iter().enumerate()
                    .map(|(i, &idx)| {
                        let d = p.attrs[idx] / 5.0 - r;
                        w_pos[i] * d.signum() * d.abs().powf(pow)
                    })
                    .sum();
                x.push(s / w_sum);
                x
            };
            let w = fit_ridge(&tr.iter().map(|p| feat(p)).collect::<Vec<_>>(), &tr_y, 1e-4);
            let pr: Vec<f64> = te.iter().map(|p| dot(&w, &feat(p))).collect();
            let (m, r) = mae_rmse(&te_y, &pr);
            println!("    sign(d)*|d|^{:.1}:            MAE={:.4} RMSE={:.4}  c={:+6.3}",
                pow, m, r, w.last().unwrap());
        }
        // 2d. WAIT A SECOND!! WHAT ABOUT PURE WEIGHTED MEDIAN (L1 location) or TRIMMED MEAN?!
        // Notice: `wmean - sum w_i * sign(v_i - wmean)` IS ONE NEWTON/GRADIENT STEP TOWARD THE **WEIGHTED MEDIAN**!!
        // WHOA!! STOP AND TEST WEIGHTED MEDIAN & WEIGHTED TRIMMED MEAN & HUBER M-ESTIMATOR!!
        {
            let make_wmed = |p: &Player| -> Vec<f64> {
                let wm = ref_wmedian(p);
                let wmn = ref_wmean(p);
                let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
                vec![1.0, wm, wmn, wf]
            };
            let w = fit_ridge(&tr.iter().map(|p| make_wmed(p)).collect::<Vec<_>>(), &tr_y, 1e-4);
            let pr: Vec<f64> = te.iter().map(|p| dot(&w, &make_wmed(p))).collect();
            let (m, r) = mae_rmse(&te_y, &pr);
            println!("    [CHECK!] 4-param (wmedian, wmean, wf): MAE={:.4} RMSE={:.4}  w_med={:+.2} w_mean={:+.2}",
                m, r, w[1], w[2]);
        }
        // Test weighted Huber / M-estimator and weighted quantile average!
        {
            let make_quants = |p: &Player| -> Vec<f64> {
                let mut v: Vec<(f64, f64)> = idxs.iter().enumerate().map(|(i, &idx)| (p.attrs[idx] / 5.0, w_pos[i])).collect();
                v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
                let mut x = make_lin(p);
                // Add weighted quantiles q10, q25, q50, q75, q90!
                for q in [0.10, 0.25, 0.50, 0.75, 0.90] {
                    let mut acc = 0.0;
                    let mut val = v.last().unwrap().0;
                    for &(a, wt) in &v {
                        acc += wt;
                        if acc >= w_sum * q { val = a; break; }
                    }
                    x.push(val);
                }
                x
            };
            let w = fit_ridge(&tr.iter().map(|p| make_quants(p)).collect::<Vec<_>>(), &tr_y, 1e-4);
            let pr: Vec<f64> = te.iter().map(|p| dot(&w, &make_quants(p))).collect();
            let (m, r) = mae_rmse(&te_y, &pr);
            let off = 1 + idxs.len() + 1;
            println!("    Linear + weighted quantiles (q10..q90): MAE={:.4} RMSE={:.4}  q=[{:+.2},{:+.2},{:+.2},{:+.2},{:+.2}]",
                m, r, w[off], w[off+1], w[off+2], w[off+3], w[off+4]);
        }

        // 3. Test: what if WE DO NOT WEIGHT clamp(d, -T, T) by w_pos[i], vs weighting by w_pos[i], vs w_pos[i]^2?
        println!("  --- 3. Weighting of clamp(d, -1.8, 1.8) term ---");
        for (lbl, mode) in [("unweighted (1.0)", 0), ("w_i (linear weight)", 1), ("w_i > 0.05 indicator", 2), ("w_i^2", 3)] {
            let feat = |p: &Player| -> Vec<f64> {
                let mut x = make_lin(p);
                let r = ref_wmean(p);
                let mut num = 0.0; let mut den = 0.0;
                for (i, &idx) in idxs.iter().enumerate() {
                    let wt = match mode {
                        0 => 1.0,
                        1 => w_pos[i],
                        2 => if w_pos[i] > 0.05 { 1.0 } else { 0.0 },
                        _ => w_pos[i] * w_pos[i],
                    };
                    num += wt * (p.attrs[idx] / 5.0 - r).clamp(-1.8, 1.8);
                    den += wt;
                }
                x.push(num / den);
                x
            };
            let w = fit_ridge(&tr.iter().map(|p| feat(p)).collect::<Vec<_>>(), &tr_y, 1e-4);
            let pr: Vec<f64> = te.iter().map(|p| dot(&w, &feat(p))).collect();
            let (m, r) = mae_rmse(&te_y, &pr);
            println!("    {:<24}: MAE={:.4} RMSE={:.4}", lbl, m, r);
        }

        // 4. Fine 0.25-unit resolution curve on DC only!
        if pname == "DC" {
            let feat_fine = |p: &Player| -> Vec<f64> {
                let mut x = make_lin(p);
                let r = ref_wmean(p);
                let mut bsum = [0.0_f64; 40];
                for (i, &idx) in idxs.iter().enumerate() {
                    let b = basis_fine(p.attrs[idx] / 5.0 - r);
                    for k in 0..40 { bsum[k] += w_pos[i] * b[k]; }
                }
                for k in 0..40 { x.push(bsum[k] / w_sum); }
                x
            };
            let wf = fit_ridge(&tr.iter().map(|p| feat_fine(p)).collect::<Vec<_>>(), &tr_y, 1e-2);
            let pr: Vec<f64> = te.iter().map(|p| dot(&wf, &feat_fine(p))).collect();
            let (m, r) = mae_rmse(&te_y, &pr);
            let wsum_new: f64 = wf[1..1 + idxs.len()].iter().sum();
            println!("\n  --- 4. FINE 0.25-UNIT (=1.25 raw) CURVE ON PURE DC (MAE={:.4} RMSE={:.4}, sum(w)={:.2}) ---", m, r, wsum_new);
            let hs = &wf[1 + idxs.len() + 1..];
            for k in 0..40 {
                let lo = -5.0 + k as f64 * 0.25;
                let hi = lo + 0.25;
                if lo >= -3.5 && hi <= 3.5 {
                    println!("    [{:>+5.2}, {:>+5.2}] (raw {:>+5.1}..{:>+5.1}): h'(d) = {:>+7.2}  => eff_slope_ratio = {:.3}",
                        lo, hi, lo * 5.0, hi * 5.0, hs[k], (wsum_new + hs[k]) / wsum_new);
                }
            }
        }

        // 5. SMOKING-GUN CAUSALITY TEST: LONGITUDINAL DIFFS (00m -> 120m, fixed pos & fixed feet!)
        let map00: HashMap<(i64, String), &Player> = p00.iter().map(|p| ((p.uid, p.dob.clone()), p)).collect();
        let mut ys_d = Vec::new();
        let mut pr_lin_d = Vec::new();
        let mut pr_cl_d = Vec::new();
        // Fit clamp(d, -1.8, 1.8) on pooled tr
        let feat_cl = |p: &Player| -> Vec<f64> {
            let mut x = make_lin(p);
            let r = ref_wmean(p);
            let s: f64 = idxs.iter().enumerate()
                .map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0 - r).clamp(-1.8, 1.8))
                .sum();
            x.push(s / w_sum);
            x
        };
        let w_cl = fit_ridge(&tr.iter().map(|p| feat_cl(p)).collect::<Vec<_>>(), &tr_y, 1e-4);
        for p1 in &p120 {
            if p1.female != 0 || p1.uid.rem_euclid(5) != 0 || !is_pure(p1, pi, 10) { continue; }
            let Some(p0) = map00.get(&(p1.uid, p1.dob.clone())) else { continue };
            if p0.pos != p1.pos { continue; }
            if (p0.attrs[lf_i] - p1.attrs[lf_i]).abs() > 0.1 || (p0.attrs[rf_i] - p1.attrs[rf_i]).abs() > 0.1 { continue; }
            let dca = p1.ca - p0.ca;
            if dca.abs() < 5.0 { continue; }
            ys_d.push(dca);
            pr_lin_d.push(dot(&w0, &make_lin(p1)) - dot(&w0, &make_lin(p0)));
            pr_cl_d.push(dot(&w_cl, &feat_cl(p1)) - dot(&w_cl, &feat_cl(p0)));
        }
        if !ys_d.is_empty() {
            let (ml, rl) = mae_rmse(&ys_d, &pr_lin_d);
            let (mc, rc) = mae_rmse(&ys_d, &pr_cl_d);
            println!("  --- 5. LONGITUDINAL CAUSALITY TEST (held-out 00m->120m diffs, n={}) ---", ys_d.len());
            println!("    Linear dCA pred:     MAE={:.4} RMSE={:.4}", ml, rl);
            println!("    Clamp(±1.8) dCA:     MAE={:.4} RMSE={:.4}", mc, rc);
        }
    }

    Ok(())
}
