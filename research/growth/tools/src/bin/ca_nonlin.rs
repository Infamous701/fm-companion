//! Stage 3: Crack the exact per-attribute nonlinearity + persistent residual + exact multi-position rule!
//!
//! Usage:
//!   cargo run --release --bin ca_nonlin -- d:\Study\Code\fm-companion\research\growth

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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).expect("dir");
    let (attr_idx, p120) = load_csv(&format!("{dir}/raw-120m.csv"))?;
    let (_, p108) = load_csv(&format!("{dir}/raw-108m.csv"))?;
    let lf_i = attr_idx["left_foot"];
    let rf_i = attr_idx["right_foot"];
    let of_idxs: Vec<usize> = OUTFIELD_VISIBLE.iter().map(|n| attr_idx[*n]).collect();
    let gk_idxs: Vec<usize> = GK_VISIBLE.iter().map(|n| attr_idx[*n]).collect();

    // Load pooled unique players (latest snapshot first, excluding 00m to keep continuous 0..100 raw attrs!)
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
    println!("Pooled {} unique players from 12m..120m", pooled.len());

    // === PART A: INSPECT QUADRATIC & PIECEWISE SHAPE OF ATTRIBUTES ON PURE DC, ST, GK ===
    for &(pi, pname) in &[(3usize, "DC"), (12, "ST"), (0, "GK")] {
        let idxs = if pname == "GK" { &gk_idxs[..] } else { &of_idxs[..] };
        let names = if pname == "GK" { &GK_VISIBLE[..] } else { &OUTFIELD_VISIBLE[..] };
        let sub: Vec<&Player> = pooled.iter().filter(|p| p.female == 0 && is_pure(p, pi, 10)).collect();
        println!("\n=== PART A: NONLINEAR ATTRIBUTE SHAPE ON PURE {} (n={}) ===", pname, sub.len());

        // 1) Linear vs Quadratic vs Piecewise-linear (knots at 5, 10, 15 => 4 slopes per attr!)
        let run_model = |label: &str, feat_fn: &dyn Fn(&Player) -> Vec<f64>| -> Vec<f64> {
            let mut trx = Vec::new(); let mut try_ = Vec::new();
            let mut tex = Vec::new(); let mut tey = Vec::new();
            for p in &sub {
                let x = feat_fn(p);
                if p.uid.rem_euclid(5) == 0 { tex.push(x); tey.push(p.ca); }
                else { trx.push(x); try_.push(p.ca); }
            }
            let w = fit_ridge(&trx, &try_, 1e-2);
            let preds: Vec<f64> = tex.iter().map(|x| dot(&w, x)).collect();
            let (mae, rmse) = mae_rmse(&tey, &preds);
            println!("  {:<44} held-out MAE={:.4} RMSE={:.4}", label, mae, rmse);
            w
        };

        let _w_lin = run_model("1. Linear (raw/5 + wf)", &|p| {
            let mut x = vec![1.0];
            for &idx in idxs { x.push(p.attrs[idx] / 5.0); }
            x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
            x
        });

        let w_quad = run_model("2. Quadratic (v, v^2 per attr + wf)", &|p| {
            let mut x = vec![1.0];
            for &idx in idxs {
                let v = p.attrs[idx] / 5.0;
                x.push(v);
                x.push((v - 10.0) * (v - 10.0));
            }
            let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
            x.push(wf);
            x.push((wf - 10.0) * (wf - 10.0));
            x
        });

        let w_pw = run_model("3. Piecewise linear (knots 4,8,12,16)", &|p| {
            let mut x = vec![1.0];
            for &idx in idxs {
                let v = p.attrs[idx] / 5.0;
                x.push(v);
                x.push((v - 4.0).max(0.0));
                x.push((v - 8.0).max(0.0));
                x.push((v - 12.0).max(0.0));
                x.push((v - 16.0).max(0.0));
            }
            let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
            x.push(wf);
            x.push((wf - 5.0).max(0.0));
            x.push((wf - 10.0).max(0.0));
            x.push((wf - 15.0).max(0.0));
            x
        });

        // Test power law v^p for all attrs!
        for pow in [0.75_f64, 0.85, 0.90, 0.95, 1.05, 1.10, 1.15, 1.25] {
            run_model(&format!("   Uniform power v^{:.2}", pow), &|p| {
                let mut x = vec![1.0];
                for &idx in idxs { x.push((p.attrs[idx] / 5.0).max(0.01).powf(pow)); }
                x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
                x
            });
        }

        // Test piecewise linear ONLY on physicals vs ONLY on technicals vs ONLY on mentals!
        // Print the biggest quadratic terms from w_quad!
        let mut qrows: Vec<(&str, f64, f64)> = names.iter().enumerate()
            .map(|(i, &n)| (n, w_quad[1 + 2 * i], w_quad[1 + 2 * i + 1]))
            .collect();
        qrows.sort_by(|a, b| b.2.abs().partial_cmp(&a.2.abs()).unwrap());
        println!("  Top 15 attributes by |quadratic coeff| (slope at v=10, quad coeff c*(v-10)^2):");
        for (n, lin, q) in qrows.iter().take(15) {
            // Also show implied marginal slope at v=5, v=10, v=15: lin + 2*q*(v-10)
            println!("    {:<18} slope@5={:>6.3} slope@10={:>6.3} slope@15={:>6.3}  (quad={:+.4})",
                n, lin - 10.0 * q, lin, lin + 10.0 * q, q);
        }

        // Print piecewise slopes for the top 8 attributes by linear weight!
        let mut lrows: Vec<(usize, &str, f64)> = names.iter().enumerate()
            .map(|(i, &n)| (i, n, w_quad[1 + 2 * i]))
            .collect();
        lrows.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap());
        println!("  Piecewise slopes [0-4, 4-8, 8-12, 12-16, 16-20] for top 10 attributes:");
        for &(i, n, _) in lrows.iter().take(10) {
            let b = 1 + 5 * i;
            let s0 = w_pw[b];
            let s1 = s0 + w_pw[b + 1];
            let s2 = s1 + w_pw[b + 2];
            let s3 = s2 + w_pw[b + 3];
            let s4 = s3 + w_pw[b + 4];
            println!("    {:<18} [0-4]={:>6.3}  [4-8]={:>6.3}  [8-12]={:>6.3}  [12-16]={:>6.3}  [16-20]={:>6.3}",
                n, s0, s1, s2, s3, s4);
        }
        // Check autocorrelation of residuals after piecewise model on 120m vs 108m!
        if pname == "DC" {
            let map108: HashMap<(i64, String), &Player> = p108.iter().map(|p| ((p.uid, p.dob.clone()), p)).collect();
            let feat_pw = |p: &Player| -> Vec<f64> {
                let mut x = vec![1.0];
                for &idx in idxs {
                    let v = p.attrs[idx] / 5.0;
                    x.push(v);
                    x.push((v - 4.0).max(0.0));
                    x.push((v - 8.0).max(0.0));
                    x.push((v - 12.0).max(0.0));
                    x.push((v - 16.0).max(0.0));
                }
                let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
                x.push(wf);
                x.push((wf - 5.0).max(0.0));
                x.push((wf - 10.0).max(0.0));
                x.push((wf - 15.0).max(0.0));
                x
            };
            let mut e108 = Vec::new(); let mut e120 = Vec::new();
            let mut persistent: Vec<(f64, f64, f64, &Player)> = Vec::new();
            for p in &p120 {
                if p.female != 0 || !is_pure(p, 3, 10) { continue; }
                if let Some(p0) = map108.get(&(p.uid, p.dob.clone())) {
                    let r1 = dot(&w_pw, &feat_pw(p)) - p.ca;
                    let r0 = dot(&w_pw, &feat_pw(p0)) - p0.ca;
                    e120.push(r1); e108.push(r0);
                    if (p.ca - p0.ca).abs() < 0.5 {
                        persistent.push(((r1 + r0) * 0.5, r0, r1, p));
                    }
                }
            }
            println!("  DC piecewise residual autocorr r(e108, e120) = {:+.4}", corr(&e108, &e120));
            persistent.sort_by(|a, b| b.0.abs().partial_cmp(&a.0.abs()).unwrap());
            println!("  Top 8 PERSISTENT residuals (dCA==0 between 108m & 120m):");
            for &(avg, r0, r1, p) in persistent.iter().take(8) {
                let lf = p.attrs[lf_i]; let rf = p.attrs[rf_i];
                let pace = p.attrs[attr_idx["pace"]];
                let acc = p.attrs[attr_idx["acceleration"]];
                let dec = p.attrs[attr_idx["decisions"]];
                let mrk = p.attrs[attr_idx["marking"]];
                let pos = p.attrs[attr_idx["positioning"]];
                let jmp = p.attrs[attr_idx["jumping_reach"]];
                let strg = p.attrs[attr_idx["strength"]];
                println!("    uid={:<10} CA={:>3.0} e108={:+5.2} e120={:+5.2} avg={:+5.2} L/R={:.0}/{:.0} pac/acc={:.0}/{:.0} dec/mrk/pos={:.0}/{:.0}/{:.0} jmp/str={:.0}/{:.0}",
                    p.uid, p.ca, r0, r1, avg, lf, rf, pace, acc, dec, mrk, pos, jmp, strg);
            }
        }
    }

    // === PART B: EXACT MULTI-POSITION MECHANICS ON ALL 120m PLAYERS ===
    println!("\n=== PART B: EXACT MULTI-POSITION MECHANICS ===");
    // Fit quadratic pure models for all 9 outfield sym groups + GK!
    let make_q_of = |p: &Player| -> Vec<f64> {
        let mut x = vec![1.0];
        for &idx in &of_idxs {
            let v = p.attrs[idx] / 5.0;
            x.push(v);
            x.push((v - 10.0) * (v - 10.0));
        }
        let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
        x.push(wf);
        x.push((wf - 10.0) * (wf - 10.0));
        x
    };
    let sym_groups = ["DC", "FB", "WB", "DM", "MC", "WM", "AMC", "W", "ST"];
    let mut sym_wq: HashMap<&str, Vec<f64>> = HashMap::new();
    for &sg in &sym_groups {
        let mut trx = Vec::new(); let mut try_ = Vec::new();
        for p in &pooled {
            if p.female != 0 || p.uid.rem_euclid(5) == 0 { continue; }
            let (bi, bv, sv) = best_pos(&p.pos);
            if bv == 20 && sv <= 10 && pos_to_sym(bi) == Some(sg) {
                trx.push(make_q_of(p));
                try_.push(p.ca);
            }
        }
        // Use stronger ridge on quadratic terms for smaller groups (like WB)
        let lam = if trx.len() < 300 { 50.0 } else { 1.0 };
        sym_wq.insert(sg, fit_ridge(&trx, &try_, lam));
    }

    // 1) Look at 2-position players (best==20, 2nd in 11..20, 3rd<=10) where RCA_2 > RCA_1 + 3!
    // That directly reveals the EXACT threshold & discount curve for secondary position familiarity (11..20)!!
    println!("  1) Exact familiarity curve on 2-position players (3rd<=10, RCA_2 > RCA_1 + 3):");
    let mut fam_bins: HashMap<u8, (usize, f64, f64)> = HashMap::new(); // (n, sum(CA-RCA1), sum(RCA2-RCA1))
    let mut fam_err2: HashMap<u8, (usize, f64)> = HashMap::new(); // (n, sum(CA - RCA2))
    for p in &pooled {
        if p.female != 0 || p.pos[0] >= 15 { continue; }
        let mut rated: Vec<(usize, u8)> = (1..15).map(|i| (i, p.pos[i])).collect();
        rated.sort_by(|a, b| b.1.cmp(&a.1));
        if rated[0].1 != 20 || rated[2].1 > 10 || rated[1].1 < 11 { continue; }
        let (Some(g1), Some(g2)) = (pos_to_sym(rated[0].0), pos_to_sym(rated[1].0)) else { continue };
        if g1 == g2 { continue; } // skip mirrored pairs like DL+DR
        let x = make_q_of(p);
        let r1 = dot(&sym_wq[g1], &x);
        let r2 = dot(&sym_wq[g2], &x);
        if r2 - r1 > 3.0 {
            let f = rated[1].1;
            let e = fam_bins.entry(f).or_insert((0, 0.0, 0.0));
            e.0 += 1; e.1 += p.ca - r1; e.2 += r2 - r1;
            let e2 = fam_err2.entry(f).or_insert((0, 0.0));
            e2.0 += 1; e2.1 += p.ca - r2;
        }
    }
    for f in 11..=20u8 {
        if let Some(&(n, num, den)) = fam_bins.get(&f) {
            if n >= 10 {
                let alpha = num / den; // 0 = ignores pos2, 1 = full pos2 RCA!
                let diff2 = fam_err2[&f].1 / n as f64;
                println!("    2nd_fam={:>2} (n={:<4}): alpha = (CA-RCA1)/(RCA2-RCA1) = {:+.3}  | mean(CA - RCA2) = {:+.3}",
                    f, n, alpha, diff2);
            }
        }
    }

    // 2) Also check mirrored pairs (DL+DR, ML+MR, AML+AMR) with 3rd<=10: does being 20/20 on BOTH flanks cost extra CA?
    println!("  2) Mirrored flank pair test (DL+DR, ML+MR, AML+AMR, 3rd<=10):");
    for (p1, p2, lbl) in [(2usize, 4usize, "DL+DR"), (6, 8, "ML+MR"), (9, 11, "AML+AMR")] {
        let g = pos_to_sym(p1).unwrap();
        for (lo, hi, tag) in [(1, 10, "single (other<=10)"), (11, 14, "other 11-14"), (15, 17, "other 15-17"), (18, 19, "other 18-19"), (20, 20, "both 20")] {
            let mut sum_e = 0.0; let mut n = 0usize;
            for p in &pooled {
                if p.female != 0 || p.uid.rem_euclid(5) != 0 { continue; }
                let (a, b) = (p.pos[p1].max(p.pos[p2]), p.pos[p1].min(p.pos[p2]));
                if a != 20 || b < lo || b > hi { continue; }
                let other_max = (0..15).filter(|&i| i != p1 && i != p2).map(|i| p.pos[i]).max().unwrap_or(0);
                if other_max > 10 { continue; }
                let r = dot(&sym_wq[g], &make_q_of(p));
                sum_e += p.ca - r;
                n += 1;
            }
            if n >= 15 {
                println!("    {:<7} {:<20} (n={:<4}): mean(CA - RCA) = {:+.3}", lbl, tag, n, sum_e / n as f64);
            }
        }
    }

    // 3) Check multi-position cost when RCA_1 is ALREADY the max (i.e. 2nd/3rd/4th positions have LOWER RCA than primary!)
    println!("  3) Pure versatility cost (when primary pos ALREADY has the highest RCA; how much extra CA do extra pos>=15 add?):");
    let mut v_bins: HashMap<(usize, usize), (usize, f64)> = HashMap::new(); // (n_pos_ge15, n_pos_20)
    for p in &pooled {
        if p.female != 0 || p.pos[0] >= 15 { continue; }
        let x = make_q_of(p);
        let (bi, bv, _) = best_pos(&p.pos);
        if bv != 20 { continue; }
        let Some(g_best) = pos_to_sym(bi) else { continue };
        let r_best = dot(&sym_wq[g_best], &x);
        let mut r_max = r_best;
        let mut n15 = 0usize; let mut n20 = 0usize;
        for pi in 1..15 {
            if p.pos[pi] >= 15 {
                n15 += 1;
                if p.pos[pi] == 20 { n20 += 1; }
                if let Some(sg) = pos_to_sym(pi) {
                    r_max = r_max.max(dot(&sym_wq[sg], &x));
                }
            }
        }
        // Only players where primary pos is the max (no secondary RCA jump)
        if r_max <= r_best + 0.1 {
            let e = v_bins.entry((n15.min(7), n20.min(4))).or_insert((0, 0.0));
            e.0 += 1;
            e.1 += p.ca - r_best;
        }
    }
    let mut keys: Vec<(usize, usize)> = v_bins.keys().copied().collect();
    keys.sort();
    for k in keys {
        let (n, se) = v_bins[&k];
        if n >= 20 {
            println!("    n>=15: {}, n==20: {} (n={:<5}): mean(CA - RCA_primary) = {:+.3}",
                k.0, k.1, n, se / n as f64);
        }
    }

    Ok(())
}
