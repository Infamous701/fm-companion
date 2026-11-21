//! Stage 2 diagnostics: dissect the remaining ~1.19 MAE residual on pure positions,
//! check pooled 12-snapshot pure weights (all 14 outfield positions + GK),
//! and analyze multi-position & weak-foot mechanics.
//!
//! Usage:
//!   cargo run --release --bin ca_diag -- d:\Study\Code\fm-companion\research\growth

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader};
use rusqlite::{Connection, OpenFlags};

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
    pa: f64,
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
        let pa: f64 = t[3].parse().unwrap_or(0.0);
        let mut pos = [0u8; 15];
        for i in 0..15 { pos[i] = t[5 + i].parse().unwrap_or(0); }
        let mut attrs = Vec::with_capacity(n_attrs);
        for i in 0..n_attrs { attrs.push(t[20 + i].parse().unwrap_or(0.0)); }
        if ca > 0.0 {
            players.push(Player { uid, dob, female, ca, pa, pos, attrs });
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

fn corr(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len() as f64;
    let ma = a.iter().sum::<f64>() / n;
    let mb = b.iter().sum::<f64>() / n;
    let mut num = 0.0;
    let mut da = 0.0;
    let mut db = 0.0;
    for (&x, &y) in a.iter().zip(b.iter()) {
        let xa = x - ma;
        let yb = y - mb;
        num += xa * yb;
        da += xa * xa;
        db += yb * yb;
    }
    if da <= 0.0 || db <= 0.0 { 0.0 } else { num / (da * db).sqrt() }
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

fn parse_year(dob: &str) -> f64 {
    dob.get(0..4).and_then(|s| s.parse::<f64>().ok()).unwrap_or(2005.0)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).expect("dir");
    let (attr_idx, p108) = load_csv(&format!("{dir}/raw-108m.csv"))?;
    let (_, p120) = load_csv(&format!("{dir}/raw-120m.csv"))?;
    let (_, p96) = load_csv(&format!("{dir}/raw-96m.csv"))?;

    let lf_i = attr_idx["left_foot"];
    let rf_i = attr_idx["right_foot"];
    let of_idxs: Vec<usize> = OUTFIELD_VISIBLE.iter().map(|n| attr_idx[*n]).collect();
    let gk_idxs: Vec<usize> = GK_VISIBLE.iter().map(|n| attr_idx[*n]).collect();

    // Fit pure DC on 120m (train uid%5 != 0)
    let make_x = |p: &Player, idxs: &[usize]| -> Vec<f64> {
        let mut x = Vec::with_capacity(idxs.len() + 3);
        x.push(1.0);
        for &idx in idxs { x.push(p.attrs[idx] / 5.0); }
        let lf = p.attrs[lf_i] / 5.0;
        let rf = p.attrs[rf_i] / 5.0;
        x.push(lf.min(rf));
        x.push(lf.max(rf));
        x
    };

    let dc_120: Vec<&Player> = p120.iter().filter(|p| p.female == 0 && is_pure(p, 3, 10)).collect();
    let mut tr_x = Vec::new(); let mut tr_y = Vec::new();
    for p in &dc_120 {
        if p.uid.rem_euclid(5) != 0 {
            tr_x.push(make_x(p, &of_idxs));
            tr_y.push(p.ca);
        }
    }
    let w_dc = fit_ridge(&tr_x, &tr_y, 1e-4);

    // 1. Residual distribution & autocorrelation (108m vs 120m and 96m vs 120m)
    println!("=== 1. RESIDUAL DISTRIBUTION & AUTOCORRELATION (Pure DC, 120m) ===");
    let map_108: HashMap<(i64, String), &Player> = p108.iter().map(|p| ((p.uid, p.dob.clone()), p)).collect();
    let map_96: HashMap<(i64, String), &Player> = p96.iter().map(|p| ((p.uid, p.dob.clone()), p)).collect();

    let mut e120_all = Vec::new();
    let mut e120_m = Vec::new();
    let mut e108_m = Vec::new();
    let mut e96_m = Vec::new();
    let mut e120_96 = Vec::new();
    let mut dca_1y = Vec::new();
    let mut e120_dca = Vec::new();
    let mut ages = Vec::new();
    let mut pas = Vec::new();
    let mut pa_gaps = Vec::new();
    let mut wfs = Vec::new();
    let mut wf_x_ca = Vec::new();
    let mut ca_sq = Vec::new();
    let mut other_sum = Vec::new();
    let mut other_max = Vec::new();
    let mut attr_sq_sum = Vec::new();
    let mut hist = [0usize; 13]; // -6..+6

    for p in &dc_120 {
        let pred = dot(&w_dc, &make_x(p, &of_idxs));
        let e = pred - p.ca;
        e120_all.push(e);
        let b = ((e.round() as i32) + 6).clamp(0, 12) as usize;
        hist[b] += 1;

        ages.push(2036.5 - parse_year(&p.dob));
        pas.push(p.pa);
        pa_gaps.push(p.pa - p.ca);
        let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
        wfs.push(wf);
        wf_x_ca.push(wf * p.ca);
        ca_sq.push(p.ca * p.ca);
        let mut os = 0.0; let mut om = 0u8;
        for i in 0..15 { if i != 3 { os += p.pos[i] as f64; om = om.max(p.pos[i]); } }
        other_sum.push(os);
        other_max.push(om as f64);
        let asq: f64 = of_idxs.iter().map(|&idx| (p.attrs[idx] / 5.0).powi(2)).sum();
        attr_sq_sum.push(asq);

        if let Some(p0) = map_108.get(&(p.uid, p.dob.clone())) {
            let pred0 = dot(&w_dc, &make_x(p0, &of_idxs));
            e120_m.push(e);
            e108_m.push(pred0 - p0.ca);
            dca_1y.push(p.ca - p0.ca);
            e120_dca.push(e);
        }
        if let Some(p0) = map_96.get(&(p.uid, p.dob.clone())) {
            let pred0 = dot(&w_dc, &make_x(p0, &of_idxs));
            e120_96.push(e);
            e96_m.push(pred0 - p0.ca);
        }
    }

    println!("  Residual histogram (pred - CA, n={}):", e120_all.len());
    for i in 0..13 {
        let lbl = (i as i32) - 6;
        println!("    {:>+2}: {:>5} ({:>5.1}%)", lbl, hist[i], 100.0 * hist[i] as f64 / e120_all.len() as f64);
    }
    println!("  Autocorrelation r(e_108m, e_120m) = {:+.4} (n={})", corr(&e108_m, &e120_m), e120_m.len());
    println!("  Autocorrelation r(e_96m,  e_120m) = {:+.4} (n={})", corr(&e96_m, &e120_96), e120_96.len());

    // Also check autocorrelation on players whose CA did NOT change between 108m and 120m!
    let mut eq_108 = Vec::new(); let mut eq_120 = Vec::new();
    let mut eq_diff = Vec::new();
    for i in 0..e120_m.len() {
        if dca_1y[i].abs() < 0.5 {
            eq_108.push(e108_m[i]);
            eq_120.push(e120_m[i]);
            eq_diff.push((e120_m[i] - e108_m[i]).abs());
        }
    }
    println!("  Autocorrelation when dCA==0 (n={}): r={:+.4}, mean|e120-e108|={:.4}",
        eq_120.len(), corr(&eq_108, &eq_120), eq_diff.iter().sum::<f64>() / eq_diff.len() as f64);

    println!("\n=== 2. CORRELATIONS WITH RESIDUAL e = (pred - CA) ON PURE DC ===");
    println!("  r(e, dCA_1yr)       = {:+.4}", corr(&e120_dca, &dca_1y));
    println!("  r(e, age)           = {:+.4}", corr(&e120_all, &ages));
    println!("  r(e, pa)            = {:+.4}", corr(&e120_all, &pas));
    println!("  r(e, pa - ca)       = {:+.4}", corr(&e120_all, &pa_gaps));
    println!("  r(e, weak_foot)     = {:+.4}", corr(&e120_all, &wfs));
    println!("  r(e, weak_foot*CA)  = {:+.4}", corr(&e120_all, &wf_x_ca));
    println!("  r(e, CA^2)          = {:+.4}", corr(&e120_all, &ca_sq));
    println!("  r(e, sum(attr^2))   = {:+.4}", corr(&e120_all, &attr_sq_sum));
    println!("  r(e, sum(other_pos))= {:+.4}", corr(&e120_all, &other_sum));
    println!("  r(e, max(other_pos))= {:+.4}", corr(&e120_all, &other_max));

    // Check residual vs sim-120m.db extra fields (height, weight, personality, rep, etc.)
    println!("\n=== 3. CORRELATIONS WITH EXTRA DB FIELDS (sim-120m.db) ON PURE DC ===");
    let conn = Connection::open_with_flags(format!("{dir}/sim-120m.db"), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut stmt = conn.prepare(
        "SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.height_cm, pl.morale,
                pl.current_reputation, pl.home_reputation, pl.world_reputation,
                p.adaptability, p.ambition, p.controversy, p.loyalty, p.pressure,
                p.professionalism, p.sportsmanship, p.temperament
         FROM player pl JOIN person p ON p.person_uid = pl.person_uid"
    )?;
    let mut db_extra: HashMap<(i64, String), Vec<f64>> = HashMap::new();
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1).unwrap_or_default(),
            vec![
                r.get::<_, Option<f64>>(2)?.unwrap_or(0.0),
                r.get::<_, Option<f64>>(3)?.unwrap_or(0.0),
                r.get::<_, Option<f64>>(4)?.unwrap_or(0.0),
                r.get::<_, Option<f64>>(5)?.unwrap_or(0.0),
                r.get::<_, Option<f64>>(6)?.unwrap_or(0.0),
                r.get::<_, Option<f64>>(7)?.unwrap_or(0.0),
                r.get::<_, Option<f64>>(8)?.unwrap_or(0.0),
                r.get::<_, Option<f64>>(9)?.unwrap_or(0.0),
                r.get::<_, Option<f64>>(10)?.unwrap_or(0.0),
                r.get::<_, Option<f64>>(11)?.unwrap_or(0.0),
                r.get::<_, Option<f64>>(12)?.unwrap_or(0.0),
                r.get::<_, Option<f64>>(13)?.unwrap_or(0.0),
                r.get::<_, Option<f64>>(14)?.unwrap_or(0.0),
            ],
        ))
    })?;
    for row in rows {
        if let Ok((u, d, v)) = row {
            db_extra.insert((u, d), v);
        }
    }
    let extra_names = [
        "height_cm", "morale", "current_rep", "home_rep", "world_rep",
        "adaptability", "ambition", "controversy", "loyalty", "pressure",
        "professionalism", "sportsmanship", "temperament",
    ];
    let mut ev = Vec::new();
    let mut cols: Vec<Vec<f64>> = vec![Vec::new(); extra_names.len()];
    for p in &dc_120 {
        if let Some(v) = db_extra.get(&(p.uid, p.dob.clone())) {
            let e = dot(&w_dc, &make_x(p, &of_idxs)) - p.ca;
            ev.push(e);
            for i in 0..extra_names.len() { cols[i].push(v[i]); }
        }
    }
    println!("  Matched {} pure DCs in sim-120m.db:", ev.len());
    for i in 0..extra_names.len() {
        println!("    r(e, {:<16}) = {:+.4}", extra_names[i], corr(&ev, &cols[i]));
    }

    // 4. Test nonlinear feature additions on Pure DC (held-out uid%5==0)
    println!("\n=== 4. NONLINEAR & FEATURE ABLATIONS ON PURE DC (120m held-out) ===");
    let eval_dc_feat = |label: &str, f: &dyn Fn(&Player) -> Vec<f64>| {
        let mut trx = Vec::new(); let mut try_ = Vec::new();
        let mut tex = Vec::new(); let mut tey = Vec::new();
        for p in &dc_120 {
            let x = f(p);
            if p.uid.rem_euclid(5) == 0 { tex.push(x); tey.push(p.ca); }
            else { trx.push(x); try_.push(p.ca); }
        }
        let w = fit_ridge(&trx, &try_, 1e-4);
        let preds: Vec<f64> = tex.iter().map(|x| dot(&w, x)).collect();
        let (mae, rmse) = mae_rmse(&tey, &preds);
        println!("  {:<46} MAE={:.4} RMSE={:.4}", label, mae, rmse);
    };

    eval_dc_feat("Linear raw/5 + min_foot + max_foot", &|p| make_x(p, &of_idxs));
    eval_dc_feat("+ floor(raw/5) instead of raw/5", &|p| {
        let mut x = vec![1.0];
        for &idx in &of_idxs { x.push((p.attrs[idx] / 5.0).floor()); }
        x.push(p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0);
        x
    });
    eval_dc_feat("+ weak_foot^2 & weak_foot^3", &|p| {
        let mut x = make_x(p, &of_idxs);
        let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
        x.push(wf * wf);
        x.push(wf * wf * wf);
        x
    });
    eval_dc_feat("+ weak_foot one-hot (20 bins)", &|p| {
        let mut x = vec![1.0];
        for &idx in &of_idxs { x.push(p.attrs[idx] / 5.0); }
        let b = ((p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0).round() as usize).clamp(1, 20);
        for k in 1..=20 { x.push(if b == k { 1.0 } else { 0.0 }); }
        x
    });
    eval_dc_feat("+ weak_foot * mean_attr (multiplicative wf)", &|p| {
        let mut x = make_x(p, &of_idxs);
        let wf = p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0;
        let mean_a: f64 = of_idxs.iter().map(|&idx| p.attrs[idx] / 5.0).sum::<f64>() / of_idxs.len() as f64;
        x.push(wf * mean_a);
        x.push(wf * wf);
        x
    });
    eval_dc_feat("+ all 36 attr^2 (quadratic attrs)", &|p| {
        let mut x = make_x(p, &of_idxs);
        for &idx in &of_idxs {
            let v = p.attrs[idx] / 5.0;
            x.push(v * v);
        }
        x
    });
    eval_dc_feat("+ all 15 pos ratings", &|p| {
        let mut x = make_x(p, &of_idxs);
        for i in 0..15 { x.push(p.pos[i] as f64); }
        x
    });
    eval_dc_feat("+ raw % 5 indicators (test sub-integer)", &|p| {
        let mut x = make_x(p, &of_idxs);
        let mean_mod: f64 = of_idxs.iter().map(|&idx| (p.attrs[idx] as usize % 5) as f64).sum::<f64>() / of_idxs.len() as f64;
        x.push(mean_mod);
        x
    });
    eval_dc_feat("+ attr_weighted_avg^2 (global CA curve)", &|p| {
        let mut x = make_x(p, &of_idxs);
        let s: f64 = of_idxs.iter().map(|&idx| p.attrs[idx] / 5.0).sum::<f64>() / of_idxs.len() as f64;
        x.push(s * s);
        x.push(s * s * s);
        x
    });
    eval_dc_feat("+ GK attrs on DC (check zero)", &|p| {
        let mut x = make_x(p, &of_idxs);
        for &idx in &gk_idxs { x.push(p.attrs[idx] / 5.0); }
        x
    });

    // 5. Inspect biggest residuals on pure DC!
    println!("\n=== 5. TOP 15 LARGEST |RESIDUAL| PURE DCs ON 120m ===");
    let mut big: Vec<(f64, f64, &Player)> = dc_120.iter().map(|p| {
        let pred = dot(&w_dc, &make_x(p, &of_idxs));
        ((pred - p.ca).abs(), pred, *p)
    }).collect();
    big.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    for (ae, pred, p) in big.iter().take(15) {
        let d108 = map_108.get(&(p.uid, p.dob.clone())).map(|p0| p.ca - p0.ca);
        let (_, _, sv) = best_pos(&p.pos);
        println!(
            "  uid={:<10} dob={} CA={:>3.0} PA={:>3.0} pred={:>6.2} err={:+6.2} dCA_1y={:?} wf={:>4.0}/{:>3.0} 2nd_pos={}",
            p.uid, p.dob, p.ca, p.pa, pred, pred - p.ca, d108,
            p.attrs[lf_i].min(p.attrs[rf_i]), p.attrs[lf_i].max(p.attrs[rf_i]), sv
        );
    }

    // 6. Check pure positions across ALL 12 snapshots (deduplicated by uid or pooled) to get clean weights for WBL/WBR/ML/MR/DM/MC/AMC/AML/AMR!
    println!("\n=== 6. POOLED ALL-12-SNAPSHOTS PURE POSITIONS (one latest snapshot per unique uid, male, other<=10) ===");
    let snaps = ["120m", "108m", "96m", "84m", "72m", "60m", "48m", "36m", "24m", "12m", "06m", "00m"];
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
    println!("  Total unique players pooled across 12 snapshots: {}", pooled.len());
    let mut pw: HashMap<&str, Vec<f64>> = HashMap::new();
    for (pi, &pname) in POS_NAMES.iter().enumerate() {
        let sub: Vec<&Player> = pooled.iter().filter(|p| p.female == 0 && is_pure(p, pi, 10)).collect();
        let idxs = if pname == "GK" { &gk_idxs[..] } else { &of_idxs[..] };
        let mut trx = Vec::new(); let mut try_ = Vec::new();
        let mut tex = Vec::new(); let mut tey = Vec::new();
        for p in &sub {
            let x = make_x(p, idxs);
            if p.uid.rem_euclid(5) == 0 { tex.push(x); tey.push(p.ca); }
            else { trx.push(x); try_.push(p.ca); }
        }
        if trx.len() >= 60 && tex.len() >= 15 {
            let w = fit_ridge(&trx, &try_, 1e-4);
            let preds: Vec<f64> = tex.iter().map(|x| dot(&w, x)).collect();
            let (mae, rmse) = mae_rmse(&tey, &preds);
            println!("  Pure {:<3} (tr={:<5}, te={:<4}): MAE={:.3} RMSE={:.3} intercept={:.2} wf={:.3}",
                pname, trx.len(), tex.len(), mae, rmse, w[0], w[1 + idxs.len()]);
            pw.insert(pname, w);
        } else {
            println!("  Pure {:<3}: too few (tr={}, te={})", pname, trx.len(), tex.len());
        }
    }

    // Check WBL/WBR vs DL/DR and ML/MR vs AML/AMR with pooled sample sizes!
    println!("\n=== 7. POOLED PAIR COMPARISONS ===");
    for (a, b) in [("DL", "DR"), ("WBL", "WBR"), ("DL", "WBL"), ("DR", "WBR"), ("ML", "MR"), ("AML", "AMR"), ("ML", "AML"), ("MR", "AMR")] {
        if let (Some(wa), Some(wb)) = (pw.get(a), pw.get(b)) {
            let mut max_d = 0.0; let mut max_n = ""; let mut sum_d = 0.0;
            for i in 0..OUTFIELD_VISIBLE.len() {
                let d = (wa[1 + i] - wb[1 + i]).abs();
                sum_d += d;
                if d > max_d { max_d = d; max_n = OUTFIELD_VISIBLE[i]; }
            }
            println!("  {:<3} vs {:<3}: mean|dw|={:.4} max|dw|={:.4} ({:<14}) wf={:.3} vs {:.3}",
                a, b, sum_d / OUTFIELD_VISIBLE.len() as f64, max_d, max_n,
                wa[1 + OUTFIELD_VISIBLE.len()], wb[1 + OUTFIELD_VISIBLE.len()]);
        }
    }

    // 8. Check multi-position players on 120m: how does CA relate to single-pos predictions?
    println!("\n=== 8. MULTI-POSITION DIAGNOSTIC ON 120m (male, outfield) ===");
    // Build merged symmetrical position weights: DC, FB(DL+DR), WB(WBL+WBR), DM, MC, WM(ML+MR), AMC, W(AML+AMR), ST
    let pos_to_sym = |pi: usize| -> Option<&'static str> {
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
    };
    let sym_groups = ["DC", "FB", "WB", "DM", "MC", "WM", "AMC", "W", "ST"];
    let mut sym_w: HashMap<&str, Vec<f64>> = HashMap::new();
    for &sg in &sym_groups {
        let mut trx = Vec::new(); let mut try_ = Vec::new();
        for p in &pooled {
            if p.female != 0 || p.uid.rem_euclid(5) == 0 { continue; }
            let (bi, bv, sv) = best_pos(&p.pos);
            if bv == 20 && sv <= 10 && pos_to_sym(bi) == Some(sg) {
                trx.push(make_x(p, &of_idxs));
                try_.push(p.ca);
            }
        }
        if trx.len() >= 60 {
            let w = fit_ridge(&trx, &try_, 1e-4);
            println!("  Sym group {:<3} pure train n={:<5} intercept={:.2} wf={:.3}", sg, trx.len(), w[0], w[1 + of_idxs.len()]);
            sym_w.insert(sg, w);
        }
    }

    // Evaluate multi-position strategies on ALL 120m held-out male outfielders!
    let of_120_te: Vec<&Player> = p120.iter()
        .filter(|p| p.female == 0 && p.uid.rem_euclid(5) == 0 && p.pos[0] < 15)
        .collect();
    println!("  Evaluating on {} held-out 120m male outfielders:", of_120_te.len());

    // Strategy A: primary position only (using pure-position sym_w)
    let eval_strat = |label: &str, pred_fn: &dyn Fn(&Player) -> f64| {
        let mut ys = Vec::new(); let mut ps = Vec::new();
        let mut ys_m = Vec::new(); let mut ps_m = Vec::new(); // multi-pos (2nd >= 15)
        for p in &of_120_te {
            let pr = pred_fn(p);
            ys.push(p.ca); ps.push(pr);
            let (_, _, sv) = best_pos(&p.pos);
            if sv >= 15 { ys_m.push(p.ca); ps_m.push(pr); }
        }
        let (mae, rmse) = mae_rmse(&ys, &ps);
        let (maem, rmsem) = mae_rmse(&ys_m, &ps_m);
        let bias = ps.iter().zip(ys.iter()).map(|(a, b)| a - b).sum::<f64>() / ys.len() as f64;
        let biasm = ps_m.iter().zip(ys_m.iter()).map(|(a, b)| a - b).sum::<f64>() / ys_m.len() as f64;
        println!("    {:<44} ALL: MAE={:.3} RMSE={:.3} bias={:+.3} | MULTI(2nd>=15, n={}): MAE={:.3} bias={:+.3}",
            label, mae, rmse, bias, ys_m.len(), maem, biasm);
    };

    eval_strat("A. Primary pos only (pure weights)", &|p| {
        let (bi, _, _) = best_pos(&p.pos);
        let sg = pos_to_sym(bi).unwrap_or("MC");
        dot(&sym_w[sg], &make_x(p, &of_idxs))
    });

    // Strategy B: max_p RCA_p across positions with fam >= T
    for thresh in [10u8, 12, 14, 15, 16, 18, 20] {
        eval_strat(&format!("B. max_p RCA_p (fam >= {:>2})", thresh), &|p| {
            let x = make_x(p, &of_idxs);
            let (bi, _, _) = best_pos(&p.pos);
            let mut best = dot(&sym_w[pos_to_sym(bi).unwrap_or("MC")], &x);
            for pi in 1..15 {
                if p.pos[pi] >= thresh {
                    if let Some(sg) = pos_to_sym(pi) {
                        best = best.max(dot(&sym_w[sg], &x));
                    }
                }
            }
            best
        });
    }

    // Strategy C: max_p w(p, attr) per attribute for fam >= T (classic FM rumor!)
    for thresh in [15u8, 18, 20] {
        eval_strat(&format!("C. max_p w(p,attr) per attr (fam >= {:>2})", thresh), &|p| {
            let x = make_x(p, &of_idxs);
            let (bi, _, _) = best_pos(&p.pos);
            let base = &sym_w[pos_to_sym(bi).unwrap_or("MC")];
            let mut eff = base.clone();
            for pi in 1..15 {
                if p.pos[pi] >= thresh {
                    if let Some(sg) = pos_to_sym(pi) {
                        let w = &sym_w[sg];
                        for j in 1..eff.len() {
                            eff[j] = eff[j].max(w[j]);
                        }
                    }
                }
            }
            dot(&eff, &x)
        });
    }

    // Strategy D: Check residual of Strategy B (fam >= 15) vs number of positions >= 15, >= 18, == 20!
    println!("\n=== 9. EXTRA-POSITION COST DIAGNOSTIC (CA - max_p RCA_p for fam>=15) ===");
    let mut buckets: HashMap<usize, (usize, f64, f64)> = HashMap::new();
    for p in &of_120_te {
        let x = make_x(p, &of_idxs);
        let (bi, _, _) = best_pos(&p.pos);
        let mut best = dot(&sym_w[pos_to_sym(bi).unwrap_or("MC")], &x);
        let mut n15 = 0usize;
        for pi in 1..15 {
            if p.pos[pi] >= 15 {
                n15 += 1;
                if let Some(sg) = pos_to_sym(pi) {
                    best = best.max(dot(&sym_w[sg], &x));
                }
            }
        }
        let e = p.ca - best; // positive = actual CA is HIGHER than max_p RCA_p (i.e. extra-position penalty!)
        let ent = buckets.entry(n15.min(7)).or_insert((0, 0.0, 0.0));
        ent.0 += 1;
        ent.1 += e;
        ent.2 += e.abs();
    }
    let mut keys: Vec<usize> = buckets.keys().copied().collect();
    keys.sort();
    for k in keys {
        let (n, se, sae) = buckets[&k];
        println!("  n_pos>=15 = {} (n={:<5}): mean(CA - max_RCA) = {:+.3}, MAE={:.3}",
            k, n, se / n as f64, sae / n as f64);
    }

    Ok(())
}
