//! Export the reverse-engineered 10-position FM27 CA (RCA) model to models/fm27-ca.json.
//!
//! Usage:
//!   cargo run --release --bin export_ca_model -- d:\Study\Code\fm-companion\research\growth d:\Study\Code\fm-companion\models\fm27-ca.json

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
        "DC" | "SW" => Some("DC"),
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

fn best_pos(pos: &[u8; 15]) -> (usize, u8, u8) {
    let mut bi = 0; let mut bv = 0; let mut sv = 0;
    for i in 0..15 { let v = pos[i]; if v > bv { sv = bv; bv = v; bi = i; } else if v > sv { sv = v; } }
    (bi, bv, sv)
}

fn round4(x: f64) -> f64 { (x * 10000.0).round() / 10000.0 }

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
        PosModel {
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

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("Usage: export_ca_model <research/growth> <models/fm27-ca.json>");
        std::process::exit(1);
    }
    let dir = &args[0];
    let out_path = &args[1];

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
    let gk_idxs: Vec<usize> = GK_VISIBLE.iter().map(|n| attr_idx[*n]).collect();

    let t_map: HashMap<&str, f64> = [
        ("GK", 2.1), ("DC", 1.7), ("FB", 1.9), ("WB", 2.0), ("DM", 1.8),
        ("MC", 2.0), ("WM", 1.8), ("AMC", 2.1), ("W", 1.8), ("ST", 2.1),
    ].into_iter().collect();

    // Fit on ALL pooled pure players (final production weights)
    let mut models: HashMap<&str, PosModel> = HashMap::new();
    let tr_gk: Vec<&Player> = pooled.iter().filter(|p| p.pos[0] == 20).collect();
    models.insert("GK", PosModel::fit(&tr_gk, &gk_idxs, lf_i, rf_i, t_map["GK"]));
    for &sg in &SYM_GROUPS {
        let maxo = if sg == "WB" { 13 } else { 11 };
        let tr: Vec<&Player> = pooled.iter().filter(|p| {
            if p.pos[0] >= 15 { return false; }
            let (bi, bv, sv) = best_pos(&p.pos);
            bv == 20 && sv <= maxo && pos_to_sym(bi) == Some(sg)
        }).collect();
        models.insert(sg, PosModel::fit(&tr, &of_idxs, lf_i, rf_i, t_map[sg]));
    }

    // Fit multi-position versatility combiner on all 120m outfielders
    let pen: [f64; 21] = [
        99., 99., 99., 99., 99., 99., 99., 99., 99., 99., 99., 99.,
        5.2, 4.9, 3.7, 2.25, 0.95, 0.30, 0.0, 0.0, 0.0,
    ];
    let mut trx = Vec::new(); let mut try_ = Vec::new();
    for p in &p120 {
        if p.pos[0] >= 15 { continue; }
        let (bi, _, _) = best_pos(&p.pos);
        let mut cache: HashMap<&str, f64> = HashMap::new();
        let g0 = pos_to_sym(bi).unwrap_or("MC");
        let mut best = models[g0].predict(p, &of_idxs, lf_i, rf_i);
        cache.insert(g0, best);
        let mut n15 = 0.0_f64; let mut n18 = 0.0_f64; let mut n20 = 0.0_f64;
        let mut sum14 = 0.0_f64; let mut grps15: HashSet<&str> = HashSet::new();
        for pi in 1..15 {
            let f = p.pos[pi];
            if f >= 12 {
                if let Some(sg) = pos_to_sym(pi) {
                    let r = *cache.entry(sg).or_insert_with(|| models[sg].predict(p, &of_idxs, lf_i, rf_i));
                    best = best.max(r - pen[f as usize]);
                }
            }
            if f >= 15 { n15 += 1.0; if let Some(g) = pos_to_sym(pi) { grps15.insert(g); } }
            if f >= 18 { n18 += 1.0; }
            if f == 20 { n20 += 1.0; }
            if pi != bi && f > 14 { sum14 += (f - 14) as f64; }
        }
        trx.push(vec![
            1.0, best,
            (n15 - 1.0).max(0.0), (n15 - 2.0).max(0.0), (n15 - 3.0).max(0.0), (n15 - 4.0).max(0.0),
            (n18 - 1.0).max(0.0), (n20 - 1.0).max(0.0),
            (grps15.len() as f64 - 1.0).max(0.0), (grps15.len() as f64 - 2.0).max(0.0),
            sum14,
        ]);
        try_.push(p.ca);
    }
    let wc = fit_ridge(&trx, &try_, 1.0);

    // Serialize clean JSON
    let mut group_map = serde_json::Map::new();
    for (p, g) in [
        ("GK", "GK"), ("SW", "DC"), ("DC", "DC"),
        ("DL", "FB"), ("DR", "FB"), ("WBL", "WB"), ("WBR", "WB"),
        ("DM", "DM"), ("MC", "MC"), ("ML", "WM"), ("MR", "WM"),
        ("AMC", "AMC"), ("AML", "W"), ("AMR", "W"), ("ST", "ST"),
    ] {
        group_map.insert(p.to_string(), serde_json::json!(g));
    }

    let mut pos_models = serde_json::Map::new();
    for &g in &["GK", "DC", "FB", "WB", "DM", "MC", "WM", "AMC", "W", "ST"] {
        let m = &models[g];
        let attrs: Vec<&str> = if g == "GK" { GK_VISIBLE.to_vec() } else { OUTFIELD_VISIBLE.to_vec() };
        pos_models.insert(g.to_string(), serde_json::json!({
            "intercept": round4(m.intercept),
            "attributes": attrs,
            "weights": m.w.iter().map(|&x| round4(x)).collect::<Vec<_>>(),
            "weak_foot": round4(m.w_wf),
            "clamp_weights": m.w_pos.iter().map(|&x| round4(x)).collect::<Vec<_>>(),
            "clamp_weak_foot": round4(m.w_wf_pos),
            "clamp_t": round4(m.t),
            "clamp_c": round4(m.c_clamp),
        }));
    }

    let mut fam_pen = serde_json::Map::new();
    for f in 12..=20 {
        fam_pen.insert(f.to_string(), serde_json::json!(pen[f]));
    }

    let root = serde_json::json!({
        "_meta": {
            "source": "FM27 10-season simulation (12m..120m, ~140,457 unique players, raw 0-100 attributes)",
            "held_out_120m_raw_mae": 1.090,
            "held_out_120m_raw_r2": 0.9975,
            "held_out_pure_mae": "0.78-0.87",
            "script": "research/growth/tools/src/bin/export_ca_model.rs"
        },
        "groups": group_map,
        "positions": pos_models,
        "multi_position": {
            "min_familiarity": 12,
            "familiarity_penalty": fam_pen,
            "versatility_features": [
                "1", "best_rca", "n15_over_1", "n15_over_2", "n15_over_3", "n15_over_4",
                "n18_over_1", "n20_over_1", "groups15_over_1", "groups15_over_2", "sum_secondary_over_14"
            ],
            "versatility_weights": wc.iter().map(|&x| round4(x)).collect::<Vec<_>>(),
        }
    });

    std::fs::write(out_path, serde_json::to_string_pretty(&root)?)?;
    println!("Wrote {} ({} bytes)", out_path, std::fs::metadata(out_path)?.len());
    Ok(())
}
