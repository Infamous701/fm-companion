//! Stage 7: Hunt down the remaining ~0.85 MAE after the clamp(v_i - wmean, ±T) discovery!
//! Tests:
//!   1. Iterated ALS (updating w_i and wmean with the clamp term!) — does MAE drop further & do weights snap?
//!   2. Adaptive T: constant vs T = k*wmean vs T = k*w_std vs asymmetric [T_lo, T_hi] vs per-attribute T_i!
//!   3. Does weak_foot belong INSIDE wmean? What about zero-weight attributes?
//!   4. Residual diagnostics AFTER the clamp model: correlations with every attr, category means,
//!      min/max attr, CA, age, dCA, weak_foot, and top 15 largest remaining persistent residuals!
//!   5. Check what happens on ALL 12 snapshots of a single player (time series of e(t)) to see if
//!      FM27 has a ±1 or ±2 CA hysteresis/integer rounding floor!
//!
//! Usage:
//!   cargo run --release --bin ca_deep -- d:\Study\Code\fm-companion\research\growth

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

    for &(pi, pname, best_t_init) in &[(3usize, "DC", 1.6_f64), (12, "ST", 2.0), (0, "GK", 2.1)] {
        let idxs = if pname == "GK" { &gk_idxs[..] } else { &of_idxs[..] };
        let names = if pname == "GK" { &GK_VISIBLE[..] } else { &OUTFIELD_VISIBLE[..] };
        let sub: Vec<&Player> = pooled.iter().filter(|p| p.female == 0 && is_pure(p, pi, 10)).collect();
        let tr: Vec<&Player> = sub.iter().copied().filter(|p| p.uid.rem_euclid(5) != 0).collect();
        let te: Vec<&Player> = sub.iter().copied().filter(|p| p.uid.rem_euclid(5) == 0).collect();
        let tr_y: Vec<f64> = tr.iter().map(|p| p.ca).collect();
        let te_y: Vec<f64> = te.iter().map(|p| p.ca).collect();
        println!("\n========================================================");
        println!("PURE {} (tr={}, te={})", pname, tr.len(), te.len());

        // Start with linear weights
        let make_lin = |p: &Player| -> Vec<f64> {
            let mut x = vec![1.0];
            for &idx in idxs { x.push(p.attrs[idx] / 5.0); }
            x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
            x
        };
        let mut w_cur = fit_ridge(&tr.iter().map(|p| make_lin(p)).collect::<Vec<_>>(), &tr_y, 1e-4);

        // 1. Iterated ALS with clamp(d, -T, T)!
        let mut w_pos: Vec<f64> = (0..idxs.len()).map(|i| w_cur[1 + i].max(0.0)).collect();
        for iter in 0..6 {
            let w_sum: f64 = w_pos.iter().sum();
            let feat = |p: &Player| -> Vec<f64> {
                let mut x = make_lin(p);
                let wm: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0)).sum::<f64>() / w_sum;
                let s: f64 = idxs.iter().enumerate()
                    .map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0 - wm).clamp(-best_t_init, best_t_init))
                    .sum();
                x.push(s / w_sum);
                x
            };
            w_cur = fit_ridge(&tr.iter().map(|p| feat(p)).collect::<Vec<_>>(), &tr_y, 1e-4);
            let pr: Vec<f64> = te.iter().map(|p| dot(&w_cur, &feat(p))).collect();
            let (m, r) = mae_rmse(&te_y, &pr);
            w_pos = (0..idxs.len()).map(|i| w_cur[1 + i].max(0.0)).collect();
            if iter == 0 || iter == 5 {
                println!("  ALS iter {}: MAE={:.4} RMSE={:.4} c_clamp={:+.3} sum(w)={:.3} wf={:.3}",
                    iter, m, r, w_cur.last().unwrap(), w_pos.iter().sum::<f64>(), w_cur[1 + idxs.len()]);
            }
        }
        let w_sum: f64 = w_pos.iter().sum();

        // 2. Test adaptive T = k * w_std and T = k * wmean and asymmetric [T_lo, T_hi] and weak_foot inside wmean!
        let eval_t_mode = |label: &str, t_fn: &dyn Fn(&Player, f64, f64) -> (f64, f64), include_wf_in_wm: bool| {
            let feat = |p: &Player| -> Vec<f64> {
                let mut x = make_lin(p);
                let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
                let w_wf = w_cur[1 + idxs.len()].max(0.0);
                let (wm, den) = if include_wf_in_wm {
                    let s: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0)).sum::<f64>() + w_wf * wf;
                    (s / (w_sum + w_wf), w_sum + w_wf)
                } else {
                    let s: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0)).sum::<f64>();
                    (s / w_sum, w_sum)
                };
                let var: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0 - wm).powi(2)).sum::<f64>() / w_sum;
                let std = var.sqrt().max(0.1);
                let (tlo, thi) = t_fn(p, wm, std);
                let mut s: f64 = idxs.iter().enumerate()
                    .map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0 - wm).clamp(-tlo, thi))
                    .sum();
                if include_wf_in_wm {
                    s += w_wf * (wf - wm).clamp(-tlo, thi);
                }
                x.push(s / den);
                x
            };
            let w = fit_ridge(&tr.iter().map(|p| feat(p)).collect::<Vec<_>>(), &tr_y, 1e-4);
            let pr: Vec<f64> = te.iter().map(|p| dot(&w, &feat(p))).collect();
            let (m, r) = mae_rmse(&te_y, &pr);
            println!("    {:<44} MAE={:.4} RMSE={:.4}", label, m, r);
        };

        println!("  --- 2. Adaptive T & weak_foot-in-wmean tests ---");
        eval_t_mode(&format!("Fixed T={:.1}", best_t_init), &|_, _, _| (best_t_init, best_t_init), false);
        eval_t_mode(&format!("Fixed T={:.1} + weak_foot INSIDE wmean", best_t_init), &|_, _, _| (best_t_init, best_t_init), true);
        for k in [0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2] {
            eval_t_mode(&format!("T = {:.1} * w_std", k), &|_, _, std| (k * std, k * std), false);
        }
        for k in [0.12, 0.15, 0.18, 0.20, 0.25] {
            eval_t_mode(&format!("T = {:.2} * wmean", k), &|_, wm, _| (k * wm, k * wm), false);
        }

        // 3. WAIT A SECOND!! TEST: WHAT IF THE NONLINEAR FUNCTION IS ON `v_i - expected_i(CA)` OR `clamp(v_i - offset_i - wm)`?!
        // Compute each attribute's average offset from wmean across players: offset_i = mean(v_i - wmean)
        let mut attr_off = vec![0.0_f64; idxs.len()];
        for p in &tr {
            let wm: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0)).sum::<f64>() / w_sum;
            for (i, &idx) in idxs.iter().enumerate() {
                attr_off[i] += (p.attrs[idx] / 5.0) - wm;
            }
        }
        for o in &mut attr_off { *o /= tr.len() as f64; }
        {
            let feat_off = |p: &Player| -> Vec<f64> {
                let mut x = make_lin(p);
                let wm: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0)).sum::<f64>() / w_sum;
                let s: f64 = idxs.iter().enumerate()
                    .map(|(i, &idx)| w_pos[i] * ((p.attrs[idx] / 5.0) - wm - attr_off[i]).clamp(-best_t_init, best_t_init))
                    .sum();
                x.push(s / w_sum);
                x
            };
            let w = fit_ridge(&tr.iter().map(|p| feat_off(p)).collect::<Vec<_>>(), &tr_y, 1e-4);
            let pr: Vec<f64> = te.iter().map(|p| dot(&w, &feat_off(p))).collect();
            let (m, r) = mae_rmse(&te_y, &pr);
            println!("    {:<44} MAE={:.4} RMSE={:.4}", "Centered by position-typical offset_i", m, r);
        }

        // 4. WAIT A SECOND!! TEST: PER-ATTRIBUTE `clamp(v_i - wm, -T, T)` (36 separate clamp terms!)
        // Does FM apply this clamp equally to EVERY attribute, or ONLY to some attributes (e.g. physicals vs mentals vs technicals)?!
        {
            let feat_per = |p: &Player| -> Vec<f64> {
                let mut x = make_lin(p);
                let wm: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0)).sum::<f64>() / w_sum;
                for &idx in idxs {
                    x.push((p.attrs[idx] / 5.0 - wm).clamp(-best_t_init, best_t_init));
                }
                x
            };
            let w = fit_ridge(&tr.iter().map(|p| feat_per(p)).collect::<Vec<_>>(), &tr_y, 1e-2);
            let pr: Vec<f64> = te.iter().map(|p| dot(&w, &feat_per(p))).collect();
            let (m, r) = mae_rmse(&te_y, &pr);
            let w1 = 100.0 * te_y.iter().zip(pr.iter()).filter(|(y, p)| (*y - *p).abs() <= 1.0).count() as f64 / te_y.len() as f64;
            println!("  --- 3. PER-ATTRIBUTE clamp(v_i - wm, ±{:.1}): MAE={:.4} RMSE={:.4} <=1:{:.1}% ---", best_t_init, m, r, w1);
            // Print ratio (c_clamp_i / w_i) for top 15 weighted attributes!
            let off = 1 + idxs.len() + 1;
            let mut rows: Vec<(&str, f64, f64, f64)> = names.iter().enumerate()
                .map(|(i, &n)| (n, w[1 + i], w[off + i], if w[1 + i].abs() > 0.1 { w[off + i] / w[1 + i] } else { 0.0 }))
                .collect();
            rows.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            println!("    Top 15 attrs: (w_i, c_clamp_i, ratio c_clamp_i / w_i):");
            for (n, wi, ci, rat) in rows.iter().take(15) {
                println!("      {:<18} w={:>6.3}  c_clamp={:>+7.3}  ratio={:>+6.3}", n, wi, ci, rat);
            }
        }

        // 5. WAIT A SECOND!! TEST: WHAT IF IT'S `v_i` COMPARED TO `OTHER` ATTRIBUTES — e.g. `clamp(v_i - wmean, -T, T)` WITH DIFFERENT T FOR EACH ATTRIBUTE OR `v_i` ROUNDED?!
        // Actually, inspect what correlates with the residual `e = pred - CA` AFTER the single-clamp ALS model!
        {
            let feat = |p: &Player| -> Vec<f64> {
                let mut x = make_lin(p);
                let wm: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0)).sum::<f64>() / w_sum;
                let s: f64 = idxs.iter().enumerate()
                    .map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0 - wm).clamp(-best_t_init, best_t_init))
                    .sum();
                x.push(s / w_sum);
                x
            };
            let es: Vec<f64> = te.iter().map(|p| dot(&w_cur, &feat(p)) - p.ca).collect();
            let cas: Vec<f64> = te.iter().map(|p| p.ca).collect();
            let wfs: Vec<f64> = te.iter().map(|p| p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0).collect();
            let wstds: Vec<f64> = te.iter().map(|p| {
                let wm: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0)).sum::<f64>() / w_sum;
                let v: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0 - wm).powi(2)).sum::<f64>() / w_sum;
                v.sqrt()
            }).collect();
            let mins: Vec<f64> = te.iter().map(|p| idxs.iter().enumerate().filter(|(i, _)| w_pos[*i] > 0.3).map(|(_, &idx)| p.attrs[idx] / 5.0).fold(20.0_f64, f64::min)).collect();
            let maxs: Vec<f64> = te.iter().map(|p| idxs.iter().enumerate().filter(|(i, _)| w_pos[*i] > 0.3).map(|(_, &idx)| p.attrs[idx] / 5.0).fold(0.0_f64, f64::max)).collect();
            let pct_out: Vec<f64> = te.iter().map(|p| {
                let wm: f64 = idxs.iter().enumerate().map(|(i, &idx)| w_pos[i] * (p.attrs[idx] / 5.0)).sum::<f64>() / w_sum;
                idxs.iter().enumerate().map(|(i, &idx)| if (p.attrs[idx] / 5.0 - wm).abs() > best_t_init { w_pos[i] } else { 0.0 }).sum::<f64>() / w_sum
            }).collect();

            println!("  --- 4. RESIDUAL CORRELATIONS AFTER CLAMP MODEL ---");
            println!("    r(e, CA)={:+.4}  r(e, wf)={:+.4}  r(e, w_std)={:+.4}  r(e, min_key)={:+.4}  r(e, max_key)={:+.4}  r(e, frac_|d|>T)={:+.4}",
                corr(&es, &cas), corr(&es, &wfs), corr(&es, &wstds), corr(&es, &mins), corr(&es, &maxs), corr(&es, &pct_out));

            // Check residual bias by CA bucket after clamp model!
            println!("    Residual by CA bucket (after clamp):");
            let mut bins = vec![(0usize, 0.0, 0.0); 18];
            for (&e, &ca) in es.iter().zip(cas.iter()) {
                let b = ((ca / 10.0) as usize).min(17);
                bins[b].0 += 1; bins[b].1 += e; bins[b].2 += e.abs();
            }
            for b in 1..16 {
                if bins[b].0 >= 15 {
                    println!("      CA {:>3}-{:<3} (n={:<3}): bias={:+.3} MAE={:.3}", b * 10, b * 10 + 9, bins[b].0, bins[b].1 / bins[b].0 as f64, bins[b].2 / bins[b].0 as f64);
                }
            }

            // On DC, check residual vs dCA_1yr (108m->120m) and residual histogram!
            if pname == "DC" {
                let map108: HashMap<(i64, String), &Player> = p108.iter().map(|p| ((p.uid, p.dob.clone()), p)).collect();
                let mut e120 = Vec::new(); let mut dca = Vec::new();
                let mut hist = [0usize; 11]; // -5..+5
                for p in &p120 {
                    if p.female != 0 || !is_pure(p, 3, 10) { continue; }
                    let e = dot(&w_cur, &feat(p)) - p.ca;
                    let hb = ((e.round() as i32) + 5).clamp(0, 10) as usize;
                    hist[hb] += 1;
                    if let Some(p0) = map108.get(&(p.uid, p.dob.clone())) {
                        e120.push(e);
                        dca.push(p.ca - p0.ca);
                    }
                }
                println!("    DC 120m post-clamp r(e, dCA_1yr) = {:+.4}", corr(&e120, &dca));
                print!("    DC 120m residual hist [-5..+5]: ");
                for i in 0..11 { print!("{:+}:{}% ", i as i32 - 5, (100.0 * hist[i] as f64 / e120.len().max(1) as f64).round() as i32); }
                println!();

                // Print clean post-clamp weights divided by min unit to check if they snap to integers!!
                println!("    DC post-clamp weights (sorted, and scaled so decisions = 12.5 or marking = 10):");
                let mut rows: Vec<(&str, f64)> = names.iter().enumerate().map(|(i, &n)| (n, w_cur[1 + i])).collect();
                rows.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
                let scale = 10.0 / w_cur[1 + names.iter().position(|&x| x == "marking").unwrap()];
                for (n, wi) in rows.iter().take(20) {
                    println!("      {:<18} w={:>6.3}   w*scale={:>6.2}", n, wi, wi * scale);
                }
            }
        }
    }

    Ok(())
}
