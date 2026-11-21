//! Inspect the 12 biggest outliers from ca_full + why Pure WM (R20) had MAE 3.304 + refine the exact multi-position rule!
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
    name: String,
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
        let name = parts[1..parts.len() - n_trailing].join(",");
        let t = &parts[parts.len() - n_trailing..];
        let dob = t[0].to_string();
        let female: u8 = t[1].parse().unwrap_or(0);
        let ca: f64 = t[2].parse().unwrap_or(0.0);
        let mut pos = [0u8; 15];
        for i in 0..15 { pos[i] = t[5 + i].parse().unwrap_or(0); }
        let mut attrs = Vec::with_capacity(n_attrs);
        for i in 0..n_attrs { attrs.push(t[20 + i].parse().unwrap_or(0.0)); }
        if ca > 0.0 {
            players.push(Player { uid, name, dob, female, ca, pos, attrs });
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

fn dot(w: &[f64], x: &[f64]) -> f64 { w.iter().zip(x.iter()).map(|(a, b)| a * b).sum() }
fn best_pos(pos: &[u8; 15]) -> (usize, u8, u8) {
    let mut bi = 0; let mut bv = 0; let mut sv = 0;
    for i in 0..15 { let v = pos[i]; if v > bv { sv = bv; bv = v; bi = i; } else if v > sv { sv = v; } }
    (bi, bv, sv)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).expect("dir");
    let (attr_idx, p120) = load_csv(&format!("{dir}/raw-120m.csv"))?;
    let lf_i = attr_idx["left_foot"];
    let rf_i = attr_idx["right_foot"];
    let of_idxs: Vec<usize> = OUTFIELD_VISIBLE.iter().map(|n| attr_idx[*n]).collect();

    // Load pooled for pure models
    let snaps = ["120m", "108m", "96m", "84m", "72m", "60m", "48m", "36m", "24m", "12m"];
    let mut seen: HashSet<(i64, String)> = HashSet::new();
    let mut pooled: Vec<Player> = Vec::new();
    for s in snaps {
        let (_, ps) = load_csv(&format!("{dir}/raw-{s}.csv"))?;
        for p in ps { if seen.insert((p.uid, p.dob.clone())) { pooled.push(p); } }
    }

    // Check why Pure WM had big error on R20! Print distribution of WM raw values & CA!
    println!("=== 1. CHECK PURE WM SAMPLES ===");
    let wms: Vec<&Player> = pooled.iter().filter(|p| {
        if p.pos[0] >= 15 { return false; }
        let (bi, bv, sv) = best_pos(&p.pos);
        bv == 20 && sv <= 11 && pos_to_sym(bi) == Some("WM")
    }).collect();
    let n_ca_lt10 = wms.iter().filter(|p| p.ca < 10.0).count();
    let n_female = wms.iter().filter(|p| p.female == 1).count();
    println!("  Total pure WM: {}, CA<10: {}, female: {}", wms.len(), n_ca_lt10, n_female);
    // Check raw%5 on pure WM!
    let mut mod0 = 0; let mut mod4 = 0;
    for p in &wms {
        let m = (p.attrs[attr_idx["passing"]] as usize) % 5;
        if m == 0 { mod0 += 1; } else if m == 4 { mod4 += 1; }
    }
    println!("  Pure WM passing mod0={}%, mod4={}%", 100 * mod0 / wms.len(), 100 * mod4 / wms.len());
    // Check linear R20 MAE on Pure WM!
    let mut trx = Vec::new(); let mut try_ = Vec::new();
    let mut tex = Vec::new(); let mut tey = Vec::new();
    for p in &wms {
        let mut x = vec![1.0];
        for &idx in &of_idxs { x.push((p.attrs[idx] / 5.0).round().clamp(1.0, 20.0)); }
        x.push((p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0).round().clamp(1.0, 20.0));
        if p.uid.rem_euclid(5) == 0 { tex.push(x); tey.push(p.ca); }
        else { trx.push(x); try_.push(p.ca); }
    }
    let w = fit_ridge(&trx, &try_, 1e-3);
    let mut errs: Vec<f64> = tex.iter().zip(tey.iter()).map(|(x, y)| (dot(&w, x) - y).abs()).collect();
    println!("  Pure WM linear R20 MAE = {:.3}", errs.iter().sum::<f64>() / errs.len() as f64);
    // Print 5 biggest Pure WM R20 errors!
    let mut big_wm: Vec<(f64, f64, &Player)> = Vec::new();
    for p in &wms {
        if p.uid.rem_euclid(5) != 0 { continue; }
        let mut x = vec![1.0];
        for &idx in &of_idxs { x.push((p.attrs[idx] / 5.0).round().clamp(1.0, 20.0)); }
        x.push((p.attrs[lf_i].min(p.attrs[rf_i]) / 5.0).round().clamp(1.0, 20.0));
        let pr = dot(&w, &x);
        big_wm.push(((pr - p.ca).abs(), pr, *p));
    }
    big_wm.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    for (_, pr, p) in big_wm.iter().take(5) {
        let mean_raw: f64 = of_idxs.iter().map(|&i| p.attrs[i]).sum::<f64>() / of_idxs.len() as f64;
        let mean_r20: f64 = of_idxs.iter().map(|&i| (p.attrs[i] / 5.0).round().clamp(1.0, 20.0)).sum::<f64>() / of_idxs.len() as f64;
        println!("    uid={} name={} CA={:.0} pred={:.1} mean_raw={:.1} (raw/5={:.2}) mean_r20={:.2} L/R={:.0}/{:.0}",
            p.uid, p.name, p.ca, pr, mean_raw, mean_raw / 5.0, mean_r20, p.attrs[lf_i], p.attrs[rf_i]);
    }

    // Inspect the specific outliers from ca_full Section 5!
    println!("\n=== 2. INSPECT BIGGEST OUTLIERS FROM 120m ===");
    let targets: HashSet<i64> = [
        2002156850, 2002255775, 2002142520, 2002142315, 2002215855, 2000443315, 2002141560, 2002203120
    ].into_iter().collect();
    for p in &p120 {
        if !targets.contains(&p.uid) { continue; }
        let pos_str: Vec<String> = (0..15).filter(|&i| p.pos[i] >= 10).map(|i| format!("{}:{}", POS_NAMES[i], p.pos[i])).collect();
        let mean_raw: f64 = of_idxs.iter().map(|&i| p.attrs[i]).sum::<f64>() / of_idxs.len() as f64;
        let min_raw: f64 = of_idxs.iter().map(|&i| p.attrs[i]).fold(100.0, f64::min);
        let max_raw: f64 = of_idxs.iter().map(|&i| p.attrs[i]).fold(0.0, f64::max);
        println!("  uid={} ({}) fem={} CA={:.0} L/R={:.0}/{:.0} mean_raw={:.1} [min={:.0}, max={:.0}] pos=[{}]",
            p.uid, p.name, p.female, p.ca, p.attrs[lf_i], p.attrs[rf_i], mean_raw, min_raw, max_raw, pos_str.join(" "));
        println!("    dec={:.0} mrk={:.0} pos={:.0} tck={:.0} pas={:.0} vis={:.0} fin={:.0} acc={:.0} pac={:.0} agi={:.0} str={:.0} sta={:.0}",
            p.attrs[attr_idx["decisions"]], p.attrs[attr_idx["marking"]], p.attrs[attr_idx["positioning"]],
            p.attrs[attr_idx["tackling"]], p.attrs[attr_idx["passing"]], p.attrs[attr_idx["vision"]],
            p.attrs[attr_idx["finishing"]], p.attrs[attr_idx["acceleration"]], p.attrs[attr_idx["pace"]],
            p.attrs[attr_idx["agility"]], p.attrs[attr_idx["strength"]], p.attrs[attr_idx["stamina"]]);
    }
    errs.clear();

    // Check how many 120m players have CA <= 15 or huge gap between raw attrs and CA!
    println!("\n=== 3. CHECK CA <= 15 FLOOR CLAMPING EFFECT ON 120m ===");
    let n_low = p120.iter().filter(|p| p.ca <= 10.0).count();
    println!("  120m players with CA <= 10: {} ({:.2}%)", n_low, 100.0 * n_low as f64 / p120.len() as f64);

    // Check Pure DC + Pure ST + Pure GK with M1 on raw-00m vs raw-120m for BOTH round(raw/5) AND floor((raw+4)/5) AND floor(raw/5)+1!
    println!("\n=== 4. CHECK 0..100 -> 1..20 ROUNDING CONVENTION ON raw-00m vs sim-00m.db ===");
    // Compare sim-00m.db stored 1-20 values against raw-00m.csv!
    let conn = rusqlite::Connection::open_with_flags(format!("{dir}/sim-00m.db"), rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let aid_pass: i64 = conn.query_row("SELECT attribute_id FROM attribute WHERE applies_to='player' AND name='passing'", [], |r| r.get(0))?;
    let mut db_pass: HashMap<i64, i64> = HashMap::new();
    {
        let mut st = conn.prepare("SELECT person_uid, value FROM player_attribute WHERE attribute_id=?1")?;
        for r in st.query_map([aid_pass], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
            let (u, v) = r?; db_pass.insert(u, v);
        }
    }
    let (_, p00) = load_csv(&format!("{dir}/raw-00m.csv"))?;
    let mut mismatches_round = 0; let mut mismatches_ceil = 0; let mut checked = 0;
    for p in p00.iter().take(5000) {
        if let Some(&dbv) = db_pass.get(&p.uid) {
            let raw = p.attrs[attr_idx["passing"]] as i64;
            let r_half = ((raw * 2 + 5) / 10).min(20).max(1);
            let r_ceil = ((raw + 4) / 5).min(20).max(1);
            if dbv != r_half { mismatches_round += 1; }
            if dbv != r_ceil { mismatches_ceil += 1; }
            checked += 1;
        }
    }
    println!("  sim-00m.db passing vs raw-00m.csv (n={}): round_half_up mismatches={}, ceil mismatches={}",
        checked, mismatches_round, mismatches_ceil);

    Ok(())
}
