//! Stage 1 deep-dive into FM27's internal CA (RCA) formula using the 10-season raw 0-100 dumps.
//!
//! Usage:
//!   cargo run --release --bin ca_study -- ../../research/growth ../../models/fm27-potential.json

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

const HIDDEN_ATTRS: [&str; 5] = [
    "dirtiness", "consistency", "important_matches", "injury_proneness", "versatility",
];

#[derive(Clone)]
struct Player {
    uid: i64,
    dob: String,
    female: u8,
    ca: f64,
    pa: f64,
    pos: [u8; 15],
    attrs: Vec<f64>, // indexed by header attr order (raw 0..100)
}

struct CsvMeta {
    attr_names: Vec<String>,
    attr_idx: HashMap<String, usize>,
    n_trailing: usize,
}

fn load_csv(path: &str) -> Result<(CsvMeta, Vec<Player>), Box<dyn std::error::Error>> {
    let f = File::open(path)?;
    let mut r = BufReader::new(f);
    let mut header = String::new();
    r.read_line(&mut header)?;
    let cols: Vec<&str> = header.trim_end_matches(&['\r', '\n'][..]).split(',').collect();
    // cols: uid, name, birth_date, female, ca, pa, game_date, 15 pos, N attrs
    assert_eq!(cols[0], "uid");
    assert_eq!(cols[1], "name");
    assert_eq!(cols[7], "GK");
    assert_eq!(cols[21], "WBR");
    let attr_names: Vec<String> = cols[22..].iter().map(|s| s.to_string()).collect();
    let mut attr_idx = HashMap::new();
    for (i, n) in attr_names.iter().enumerate() {
        attr_idx.insert(n.clone(), i);
    }
    let n_trailing = cols.len() - 2; // everything after uid,name

    let mut players = Vec::with_capacity(120_000);
    let mut line = String::new();
    while r.read_line(&mut line)? > 0 {
        let s = line.trim_end_matches(&['\r', '\n'][..]);
        if s.is_empty() {
            line.clear();
            continue;
        }
        let parts: Vec<&str> = s.split(',').collect();
        if parts.len() < n_trailing + 2 {
            line.clear();
            continue;
        }
        let uid: i64 = match parts[0].parse() {
            Ok(v) => v,
            Err(_) => {
                line.clear();
                continue;
            }
        };
        let t = &parts[parts.len() - n_trailing..];
        let dob = t[0].to_string();
        let female: u8 = t[1].parse().unwrap_or(0);
        let ca: f64 = t[2].parse().unwrap_or(0.0);
        let pa: f64 = t[3].parse().unwrap_or(0.0);
        let mut pos = [0u8; 15];
        for i in 0..15 {
            pos[i] = t[5 + i].parse().unwrap_or(0);
        }
        let mut attrs = Vec::with_capacity(attr_names.len());
        for i in 0..attr_names.len() {
            attrs.push(t[20 + i].parse().unwrap_or(0.0));
        }
        if ca > 0.0 {
            players.push(Player { uid, dob, female, ca, pa, pos, attrs });
        }
        line.clear();
    }
    Ok((CsvMeta { attr_names, attr_idx, n_trailing }, players))
}

/// Solve (X^T X + lambda I) w = X^T y via Gaussian elimination with partial pivoting.
/// Intercept (index 0) is not regularized unless reg_all is true.
fn fit_ridge(xs: &[Vec<f64>], ys: &[f64], lambda: f64, reg_first: bool) -> Vec<f64> {
    let p = xs[0].len();
    let mut a = vec![vec![0.0_f64; p + 1]; p];
    for (x, &y) in xs.iter().zip(ys.iter()) {
        for i in 0..p {
            let xi = x[i];
            if xi == 0.0 {
                continue;
            }
            for j in i..p {
                a[i][j] += xi * x[j];
            }
            a[i][p] += xi * y;
        }
    }
    for i in 0..p {
        for j in 0..i {
            a[i][j] = a[j][i];
        }
        if reg_first || i > 0 {
            a[i][i] += lambda;
        }
    }
    for col in 0..p {
        let mut pivot = col;
        for row in (col + 1)..p {
            if a[row][col].abs() > a[pivot][col].abs() {
                pivot = row;
            }
        }
        a.swap(col, pivot);
        let div = a[col][col];
        if div.abs() < 1e-12 {
            continue;
        }
        for j in col..=p {
            a[col][j] /= div;
        }
        for row in 0..p {
            if row == col {
                continue;
            }
            let f = a[row][col];
            if f == 0.0 {
                continue;
            }
            for j in col..=p {
                a[row][j] -= f * a[col][j];
            }
        }
    }
    (0..p).map(|i| a[i][p]).collect()
}

struct Metrics {
    n: usize,
    mae: f64,
    rmse: f64,
    r2: f64,
    bias: f64,
    p90: f64,
    p99: f64,
    within_1: f64,
    within_2: f64,
}

fn eval_preds(ys: &[f64], preds: &[f64]) -> Metrics {
    let n = ys.len();
    let mean_y = ys.iter().sum::<f64>() / n as f64;
    let mut abs_errs = Vec::with_capacity(n);
    let mut sq = 0.0;
    let mut ss_tot = 0.0;
    let mut sum_err = 0.0;
    let mut w1 = 0usize;
    let mut w2 = 0usize;
    for (&y, &p) in ys.iter().zip(preds.iter()) {
        let e = p - y;
        let ae = e.abs();
        abs_errs.push(ae);
        sq += e * e;
        ss_tot += (y - mean_y).powi(2);
        sum_err += e;
        if ae <= 1.0 { w1 += 1; }
        if ae <= 2.0 { w2 += 1; }
    }
    abs_errs.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mae = abs_errs.iter().sum::<f64>() / n as f64;
    let rmse = (sq / n as f64).sqrt();
    let r2 = if ss_tot > 0.0 { 1.0 - sq / ss_tot } else { 0.0 };
    let p90 = abs_errs[(n * 90 / 100).min(n - 1)];
    let p99 = abs_errs[(n * 99 / 100).min(n - 1)];
    Metrics {
        n,
        mae,
        rmse,
        r2,
        bias: sum_err / n as f64,
        p90,
        p99,
        within_1: 100.0 * w1 as f64 / n as f64,
        within_2: 100.0 * w2 as f64 / n as f64,
    }
}

fn fmt_m(m: &Metrics) -> String {
    format!(
        "n={:<6} MAE={:.3} RMSE={:.3} R2={:.5} bias={:+.3} <=1:{:.1}% <=2:{:.1}% p90={:.2} p99={:.2}",
        m.n, m.mae, m.rmse, m.r2, m.bias, m.within_1, m.within_2, m.p90, m.p99
    )
}

fn best_pos(pos: &[u8; 15]) -> (usize, u8, u8) {
    let mut best_i = 0usize;
    let mut best_v = 0u8;
    let mut second_v = 0u8;
    for i in 0..15 {
        let v = pos[i];
        if v > best_v {
            second_v = best_v;
            best_v = v;
            best_i = i;
        } else if v > second_v {
            second_v = v;
        }
    }
    (best_i, best_v, second_v)
}

fn raw_to_20(raw: f64) -> f64 {
    // FM displays 1..20 from 1..100 via ceil(raw/5) or (raw/5).round()
    // Let's check exact rounding empirically too; standard FM display is (raw / 5.0).ceil().clamp(1.0, 20.0)
    // wait: in fm-scan, let's check 0-100 -> 1-20: raw 69 -> 14 => (69+4)/5 = 14 or round(69/5)=14?
    // Actually (raw / 5.0).round().clamp(1.0, 20.0) gives 69/5=13.8->14, 64/5=12.8->13, 14/5=2.8->3.
    (raw / 5.0).round().clamp(1.0, 20.0)
}

fn pos_group_old(pos_idx: usize) -> &'static str {
    match POS_NAMES[pos_idx] {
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

fn dot(w: &[f64], x: &[f64]) -> f64 {
    w.iter().zip(x.iter()).map(|(a, b)| a * b).sum()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("Usage: ca_study <research/growth> <models/fm27-potential.json>");
        std::process::exit(1);
    }
    let dir = &args[0];
    let model_path = &args[1];

    // Load current model CA weights
    let model_json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(model_path)?)?;
    let mut old_ca_attrs: HashMap<String, Vec<String>> = HashMap::new();
    let mut old_ca_w: HashMap<String, Vec<f64>> = HashMap::new();
    for (g, v) in model_json["ca"]["attributes"].as_object().unwrap() {
        old_ca_attrs.insert(
            g.clone(),
            v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect(),
        );
    }
    for (g, v) in model_json["ca"]["weights"].as_object().unwrap() {
        old_ca_w.insert(
            g.clone(),
            v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect(),
        );
    }

    println!("Loading raw-00m, raw-108m, raw-120m ...");
    let (meta, p00) = load_csv(&format!("{dir}/raw-00m.csv"))?;
    let (_, p108) = load_csv(&format!("{dir}/raw-108m.csv"))?;
    let (_, p120) = load_csv(&format!("{dir}/raw-120m.csv"))?;
    println!("  00m: {}, 108m: {}, 120m: {}", p00.len(), p108.len(), p120.len());

    let uids_00: HashSet<i64> = p00.iter().map(|p| p.uid).collect();
    let ca_108: HashMap<(i64, String), f64> = p108.iter().map(|p| ((p.uid, p.dob.clone()), p.ca)).collect();

    // --- 0. Check raw % 5 distribution in 00m vs 120m ---
    println!("\n=== 0. RAW ATTRIBUTE MOD-5 DISTRIBUTION (passing) ===");
    let idx_pass = meta.attr_idx["passing"];
    for (label, ps) in [("raw-00m", &p00), ("raw-120m all", &p120)] {
        let mut hist = [0usize; 5];
        for p in ps {
            hist[(p.attrs[idx_pass] as usize) % 5] += 1;
        }
        let tot = ps.len() as f64;
        println!(
            "  {:<14} mod0:{:.1}% mod1:{:.1}% mod2:{:.1}% mod3:{:.1}% mod4:{:.1}%",
            label,
            100.0 * hist[0] as f64 / tot,
            100.0 * hist[1] as f64 / tot,
            100.0 * hist[2] as f64 / tot,
            100.0 * hist[3] as f64 / tot,
            100.0 * hist[4] as f64 / tot,
        );
    }

    // --- 1. Baseline: evaluate existing fm27-potential.json CA formula ---
    println!("\n=== 1. BASELINE: CURRENT models/fm27-potential.json CA FORMULA ===");
    let eval_old = |ps: &[Player], use_raw: bool, filter: &dyn Fn(&Player) -> bool| -> Metrics {
        let mut ys = Vec::new();
        let mut preds = Vec::new();
        for p in ps {
            if p.uid.rem_euclid(5) != 0 || !filter(p) {
                continue;
            }
            let (bi, _, _) = best_pos(&p.pos);
            let g = pos_group_old(bi);
            let names = &old_ca_attrs[g];
            let w = &old_ca_w[g];
            let mut pred = w[0];
            for (i, n) in names.iter().enumerate() {
                let raw = p.attrs[meta.attr_idx[n]];
                let val = if use_raw { raw / 5.0 } else { raw_to_20(raw) };
                pred += w[i + 1] * val;
            }
            ys.push(p.ca);
            preds.push(pred);
        }
        eval_preds(&ys, &preds)
    };
    println!("  00m held-out (rounded 1-20): {}", fmt_m(&eval_old(&p00, false, &|_| true)));
    println!("  00m held-out (raw/5.0):      {}", fmt_m(&eval_old(&p00, true, &|_| true)));
    println!("  00m male only (raw/5):       {}", fmt_m(&eval_old(&p00, true, &|p| p.female == 0)));
    println!("  00m female only (raw/5):     {}", fmt_m(&eval_old(&p00, true, &|p| p.female == 1)));
    println!("  120m all held-out (raw/5):   {}", fmt_m(&eval_old(&p120, true, &|_| true)));
    println!("  120m regens (raw/5):         {}", fmt_m(&eval_old(&p120, true, &|p| !uids_00.contains(&p.uid))));
    println!("  120m male regens (raw/5):    {}", fmt_m(&eval_old(&p120, true, &|p| !uids_00.contains(&p.uid) && p.female == 0)));
    println!("  120m female regens (raw/5):  {}", fmt_m(&eval_old(&p120, true, &|p| !uids_00.contains(&p.uid) && p.female == 1)));

    // --- 2. Test dataset tightness: pure DC on 00m vs 120m vs 120m regens vs 120m equilibrium ---
    println!("\n=== 2. COHORT TIGHTNESS TEST (Pure DC: DC==20, max_other<=10, male) ===");
    let lf_i = meta.attr_idx["left_foot"];
    let rf_i = meta.attr_idx["right_foot"];
    let of_idxs: Vec<usize> = OUTFIELD_VISIBLE.iter().map(|n| meta.attr_idx[*n]).collect();
    let gk_idxs: Vec<usize> = GK_VISIBLE.iter().map(|n| meta.attr_idx[*n]).collect();
    let hid_idxs: Vec<usize> = HIDDEN_ATTRS.iter().map(|n| meta.attr_idx[*n]).collect();

    let fit_eval_subset = |label: &str, ps: &[&Player], use_raw: bool, idxs: &[usize], include_hidden: bool| {
        let mut tr_x = Vec::new();
        let mut tr_y = Vec::new();
        let mut te_x = Vec::new();
        let mut te_y = Vec::new();
        for p in ps {
            let mut x = Vec::with_capacity(idxs.len() + 10);
            x.push(1.0);
            for &idx in idxs {
                let raw = p.attrs[idx];
                x.push(if use_raw { raw / 5.0 } else { raw_to_20(raw) });
            }
            let lf = p.attrs[lf_i] / 5.0;
            let rf = p.attrs[rf_i] / 5.0;
            x.push(lf.min(rf));
            x.push(lf.max(rf));
            if include_hidden {
                for &idx in &hid_idxs {
                    x.push(p.attrs[idx] / 5.0);
                }
            }
            if p.uid.rem_euclid(5) == 0 {
                te_x.push(x);
                te_y.push(p.ca);
            } else {
                tr_x.push(x);
                tr_y.push(p.ca);
            }
        }
        if tr_x.len() < 80 || te_x.len() < 20 {
            println!("  {:<42} too few (tr={}, te={})", label, tr_x.len(), te_x.len());
            return None;
        }
        let w = fit_ridge(&tr_x, &tr_y, 1e-4, false);
        let preds: Vec<f64> = te_x.iter().map(|x| dot(&w, x)).collect();
        let m = eval_preds(&te_y, &preds);
        println!("  {:<42} {}", label, fmt_m(&m));
        Some(w)
    };

    let is_pure = |p: &Player, pos_i: usize, max_other: u8| -> bool {
        let (bi, bv, sv) = best_pos(&p.pos);
        bi == pos_i && bv == 20 && sv <= max_other
    };

    let dc_00: Vec<&Player> = p00.iter().filter(|p| p.female == 0 && is_pure(p, 3, 10)).collect();
    let dc_120: Vec<&Player> = p120.iter().filter(|p| p.female == 0 && is_pure(p, 3, 10)).collect();
    let dc_120_reg: Vec<&Player> = p120.iter().filter(|p| p.female == 0 && !uids_00.contains(&p.uid) && is_pure(p, 3, 10)).collect();
    let dc_120_eq: Vec<&Player> = p120.iter().filter(|p| {
        p.female == 0 && is_pure(p, 3, 10)
            && ca_108.get(&(p.uid, p.dob.clone())).map(|&c| (c - p.ca).abs() < 0.5).unwrap_or(false)
    }).collect();
    let dc_120_pure1: Vec<&Player> = p120.iter().filter(|p| p.female == 0 && is_pure(p, 3, 1)).collect();
    let dc_120_fem: Vec<&Player> = p120.iter().filter(|p| p.female == 1 && is_pure(p, 3, 10)).collect();

    fit_eval_subset("00m pure DC (rounded 1-20)", &dc_00, false, &of_idxs, false);
    fit_eval_subset("00m pure DC (raw/5)", &dc_00, true, &of_idxs, false);
    fit_eval_subset("120m pure DC (rounded 1-20)", &dc_120, false, &of_idxs, false);
    let w_dc_120 = fit_eval_subset("120m pure DC (raw/5)", &dc_120, true, &of_idxs, false);
    fit_eval_subset("120m pure DC (raw/5 + hidden)", &dc_120, true, &of_idxs, true);
    fit_eval_subset("120m pure DC regens (raw/5)", &dc_120_reg, true, &of_idxs, false);
    fit_eval_subset("120m pure DC equilibrium (raw/5)", &dc_120_eq, true, &of_idxs, false);
    fit_eval_subset("120m ULTRA-pure DC (other<=1, raw/5)", &dc_120_pure1, true, &of_idxs, false);
    fit_eval_subset("120m FEMALE pure DC (raw/5)", &dc_120_fem, true, &of_idxs, false);

    // Score female pure DC with male pure DC model!
    if let Some(ref wm) = w_dc_120 {
        let mut ys = Vec::new();
        let mut preds = Vec::new();
        for p in &dc_120_fem {
            let mut x = vec![1.0];
            for &idx in &of_idxs { x.push(p.attrs[idx] / 5.0); }
            let lf = p.attrs[lf_i] / 5.0;
            let rf = p.attrs[rf_i] / 5.0;
            x.push(lf.min(rf));
            x.push(lf.max(rf));
            ys.push(p.ca);
            preds.push(dot(wm, &x));
        }
        println!("  {:<42} {}", "120m FEMALE pure DC scored by MALE w", fmt_m(&eval_preds(&ys, &preds)));
    }

    // Check hidden attribute weights on 120m pure DC
    println!("\n=== 3. HIDDEN ATTRIBUTE PARTIAL WEIGHTS (120m pure DC, raw/5) ===");
    if let Some(w_hid) = fit_eval_subset("120m pure DC + hidden (check)", &dc_120, true, &of_idxs, true) {
        let off = 1 + of_idxs.len() + 2;
        for (i, &name) in HIDDEN_ATTRS.iter().enumerate() {
            println!("  {:<20} w = {:+.5}", name, w_hid[off + i]);
        }
    }

    // --- 4. Pure single-position weights for ALL 15 positions on 120m (both genders combined if same, let's use male first) ---
    println!("\n=== 4. PURE SINGLE-POSITION MODELS (120m, pos==20, max_other<=10, male, raw/5) ===");
    let mut pos_weights: HashMap<&str, Vec<f64>> = HashMap::new();
    for (pi, &pname) in POS_NAMES.iter().enumerate() {
        let sub: Vec<&Player> = p120.iter().filter(|p| p.female == 0 && is_pure(p, pi, 10)).collect();
        let idxs = if pname == "GK" { &gk_idxs[..] } else { &of_idxs[..] };
        let label = format!("120m pure {:<3} (other<=10)", pname);
        if let Some(w) = fit_eval_subset(&label, &sub, true, idxs, false) {
            pos_weights.insert(pname, w);
        }
    }

    // Compare mirrored / paired positions: DL vs DR, WBL vs WBR, DL vs WBL, ML vs MR, AML vs AMR, ML vs AML
    println!("\n=== 5. POSITION PAIR COMPARISONS (max |w_a - w_b| & correlation) ===");
    let pairs = [
        ("DL", "DR"), ("WBL", "WBR"), ("DL", "WBL"), ("DR", "WBR"),
        ("ML", "MR"), ("AML", "AMR"), ("ML", "AML"), ("MR", "AMR"),
        ("DM", "MC"), ("MC", "AMC"), ("DC", "DM"), ("AMC", "ST"),
    ];
    for (a, b) in pairs {
        if let (Some(wa), Some(wb)) = (pos_weights.get(a), pos_weights.get(b)) {
            let mut max_d = 0.0_f64;
            let mut max_name = "";
            let mut sum_d = 0.0;
            for i in 0..OUTFIELD_VISIBLE.len() {
                let d = (wa[1 + i] - wb[1 + i]).abs();
                sum_d += d;
                if d > max_d { max_d = d; max_name = OUTFIELD_VISIBLE[i]; }
            }
            let mean_d = sum_d / OUTFIELD_VISIBLE.len() as f64;
            let wf_d = (wa[1 + OUTFIELD_VISIBLE.len()] - wb[1 + OUTFIELD_VISIBLE.len()]).abs();
            println!(
                "  {:<3} vs {:<3}: intercept {:+.2} vs {:+.2} | mean|dw|={:.4} | max|dw|={:.4} ({}) | weak_foot {:.3} vs {:.3} (d={:.3})",
                a, b, wa[0], wb[0], mean_d, max_d, max_name,
                wa[1 + OUTFIELD_VISIBLE.len()], wb[1 + OUTFIELD_VISIBLE.len()], wf_d
            );
        } else {
            println!("  {:<3} vs {:<3}: missing one of the positions", a, b);
        }
    }

    // Print full weight table for key distinct positions (DC, DL, WBL, DM, MC, ML, AMC, AML, ST, GK)
    println!("\n=== 6. CLEAN PURE-POSITION WEIGHTS (120m raw/5, CA per 1 display point) ===");
    let show_of = ["DC", "DL", "WBL", "DM", "MC", "ML", "AMC", "AML", "ST"];
    print!("  {:<18}", "Attribute");
    for p in &show_of {
        if pos_weights.contains_key(p) { print!(" {:>6}", p); }
    }
    println!();
    print!("  {:<18}", "INTERCEPT");
    for p in &show_of {
        if let Some(w) = pos_weights.get(p) { print!(" {:>6.1}", w[0]); }
    }
    println!();
    for (i, &attr) in OUTFIELD_VISIBLE.iter().enumerate() {
        print!("  {:<18}", attr);
        for p in &show_of {
            if let Some(w) = pos_weights.get(p) { print!(" {:>6.3}", w[1 + i]); }
        }
        println!();
    }
    for (k, lbl) in [(0, "weak_foot"), (1, "strong_foot")] {
        print!("  {:<18}", lbl);
        for p in &show_of {
            if let Some(w) = pos_weights.get(p) { print!(" {:>6.3}", w[1 + OUTFIELD_VISIBLE.len() + k]); }
        }
        println!();
    }
    print!("  {:<18}", "SUM(visible)");
    for p in &show_of {
        if let Some(w) = pos_weights.get(p) {
            let s: f64 = w[1..1 + OUTFIELD_VISIBLE.len()].iter().sum();
            print!(" {:>6.2}", s);
        }
    }
    println!();

    if let Some(wgk) = pos_weights.get("GK") {
        println!("\n  --- Pure GK weights (intercept: {:.2}, sum_vis: {:.2}) ---",
            wgk[0], wgk[1..1 + GK_VISIBLE.len()].iter().sum::<f64>());
        let mut pairs: Vec<(&str, f64)> = GK_VISIBLE.iter().enumerate().map(|(i, &n)| (n, wgk[1 + i])).collect();
        pairs.push(("weak_foot", wgk[1 + GK_VISIBLE.len()]));
        pairs.push(("strong_foot", wgk[1 + GK_VISIBLE.len() + 1]));
        pairs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        for (n, v) in pairs {
            println!("    {:<18} {:>7.4}", n, v);
        }
    }

    // --- 7. Weak foot nonlinearity check (pure DC + pure ST + pure MC on 120m) ---
    println!("\n=== 7. WEAK FOOT CURVE (residual when weak_foot is omitted, binned by min(L,R) raw 0..100) ===");
    for &(pi, pname) in &[(3usize, "DC"), (7, "MC"), (12, "ST")] {
        let sub: Vec<&Player> = p120.iter().filter(|p| p.female == 0 && is_pure(p, pi, 10)).collect();
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for p in &sub {
            let mut x = vec![1.0];
            for &idx in &of_idxs { x.push(p.attrs[idx] / 5.0); }
            xs.push(x);
            ys.push(p.ca);
        }
        let w = fit_ridge(&xs, &ys, 1e-4, false);
        let mut bins: Vec<(usize, f64, f64)> = vec![(0, 0.0, 0.0); 21]; // 0..20 (raw/5 rounded)
        for (p, x) in sub.iter().zip(xs.iter()) {
            let wf = p.attrs[lf_i].min(p.attrs[rf_i]);
            let b = ((wf / 5.0).round() as usize).min(20);
            let resid = p.ca - dot(&w, x); // positive => actual CA is HIGHER than attr-only pred
            bins[b].0 += 1;
            bins[b].1 += resid;
            bins[b].2 += wf;
        }
        println!("  Position {} (n={}):", pname, sub.len());
        for b in 0..=20 {
            if bins[b].0 >= 15 {
                println!(
                    "    weak_foot ~{:>2} (mean raw {:>5.1}, n={:<4}): mean(CA - attr_only) = {:+.3}",
                    b, bins[b].2 / bins[b].0 as f64, bins[b].0, bins[b].1 / bins[b].0 as f64
                );
            }
        }
    }

    // --- 8. Residual vs CA bucket (check linearity across CA 20..190) ---
    println!("\n=== 8. RESIDUAL VS CA BUCKET (120m pure DC & MC, raw/5 + feet) ===");
    for &(pi, pname) in &[(3usize, "DC"), (7, "MC"), (12, "ST"), (0, "GK")] {
        let Some(w) = pos_weights.get(pname) else { continue };
        let idxs = if pname == "GK" { &gk_idxs[..] } else { &of_idxs[..] };
        let sub: Vec<&Player> = p120.iter().filter(|p| p.female == 0 && is_pure(p, pi, 10)).collect();
        let mut bins: Vec<(usize, f64, f64)> = vec![(0, 0.0, 0.0); 21];
        for p in &sub {
            let mut x = vec![1.0];
            for &idx in idxs { x.push(p.attrs[idx] / 5.0); }
            let lf = p.attrs[lf_i] / 5.0;
            let rf = p.attrs[rf_i] / 5.0;
            x.push(lf.min(rf));
            x.push(lf.max(rf));
            let err = dot(w, &x) - p.ca;
            let b = ((p.ca / 10.0) as usize).min(20);
            bins[b].0 += 1;
            bins[b].1 += err;
            bins[b].2 += err.abs();
        }
        println!("  Pure {}:", pname);
        for b in 0..20 {
            if bins[b].0 >= 20 {
                println!(
                    "    CA {:>3}-{:<3} (n={:<4}): bias={:+.3} MAE={:.3}",
                    b * 10, b * 10 + 9, bins[b].0,
                    bins[b].1 / bins[b].0 as f64,
                    bins[b].2 / bins[b].0 as f64
                );
            }
        }
    }

    // --- 9. Within-player longitudinal diffs (dCA vs dAttrs, fixed pos & fixed feet!) ---
    println!("\n=== 9. LONGITUDINAL WITHIN-PLAYER DIFFS (00m -> 120m, fixed pos & fixed feet, |dCA|>=5) ===");
    let map_00: HashMap<(i64, String), &Player> = p00.iter().map(|p| ((p.uid, p.dob.clone()), p)).collect();
    for &(pi, pname) in &[(0usize, "GK"), (3, "DC"), (7, "MC"), (12, "ST")] {
        let idxs = if pname == "GK" { &gk_idxs[..] } else { &of_idxs[..] };
        let attr_names = if pname == "GK" { &GK_VISIBLE[..] } else { &OUTFIELD_VISIBLE[..] };
        let mut tr_x = Vec::new();
        let mut tr_y = Vec::new();
        let mut te_x = Vec::new();
        let mut te_y = Vec::new();
        for p1 in &p120 {
            if p1.female != 0 || !is_pure(p1, pi, 10) { continue; }
            let Some(p0) = map_00.get(&(p1.uid, p1.dob.clone())) else { continue };
            if p0.pos != p1.pos { continue; }
            if (p0.attrs[lf_i] - p1.attrs[lf_i]).abs() > 0.1 || (p0.attrs[rf_i] - p1.attrs[rf_i]).abs() > 0.1 { continue; }
            let dca = p1.ca - p0.ca;
            if dca.abs() < 5.0 { continue; }
            let mut x = Vec::with_capacity(idxs.len() + 1);
            x.push(1.0);
            for &idx in idxs {
                x.push((p1.attrs[idx] - p0.attrs[idx]) / 5.0);
            }
            if p1.uid.rem_euclid(5) == 0 {
                te_x.push(x);
                te_y.push(dca);
            } else {
                tr_x.push(x);
                tr_y.push(dca);
            }
        }
        if tr_x.len() >= 100 && te_x.len() >= 20 {
            let w = fit_ridge(&tr_x, &tr_y, 1e-3, false);
            let preds: Vec<f64> = te_x.iter().map(|x| dot(&w, x)).collect();
            let m = eval_preds(&te_y, &preds);
            println!("  Diff pure {:<3} (tr={:<4}, te={:<4}): {}", pname, tr_x.len(), te_x.len(), fmt_m(&m));
            // Compare top 10 diff weights vs static weights
            if let Some(ws) = pos_weights.get(pname) {
                let mut rows: Vec<(&str, f64, f64)> = attr_names.iter().enumerate()
                    .map(|(i, &n)| (n, ws[1 + i], w[1 + i])).collect();
                rows.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
                println!("    Top 10 (static vs diff): {}",
                    rows.iter().take(10)
                        .map(|(n, s, d)| format!("{}:{:.2}/{:.2}", n, s, d))
                        .collect::<Vec<_>>().join(", "));
            }
        } else {
            println!("  Diff pure {:<3}: too few (tr={}, te={})", pname, tr_x.len(), te_x.len());
        }
    }

    Ok(())
}
