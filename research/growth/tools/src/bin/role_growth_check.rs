//! Check whether player raw 0-100 attribute growth (00m -> 12m) aligns with Key / Preferable / Other
//! attributes from roles/fm27.json at each position.
//!
//! Usage: role_growth_check <raw0.csv> <raw1.csv> <roles/fm27.json>

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{BufRead, BufReader};

struct RawP {
    dob: String,
    ca: i32,
    pos: [i32; 15],
    attrs: Vec<i32>,
}

const POS_NAMES: [&str; 15] = [
    "GK", "SW", "DL", "DC", "DR", "DM", "ML", "MC", "MR", "AML", "AMC", "AMR", "ST", "WBL", "WBR",
];

fn load_raw(path: &str) -> Result<(Vec<String>, HashMap<i64, RawP>), Box<dyn std::error::Error>> {
    let f = File::open(path)?;
    let mut r = BufReader::new(f);
    let mut header = String::new();
    r.read_line(&mut header)?;
    let cols: Vec<String> = header.trim().split(',').map(|s| s.to_string()).collect();
    let attr_names: Vec<String> = cols[22..].to_vec();
    let mut map = HashMap::with_capacity(80_000);
    let mut line = String::new();
    while r.read_line(&mut line)? > 0 {
        let parts: Vec<&str> = line.trim_end().split(',').collect();
        if parts.len() < 76 {
            line.clear();
            continue;
        }
        let off = parts.len() - 76;
        let Ok(uid) = parts[0].parse::<i64>() else { line.clear(); continue };
        let dob = parts[2 + off].to_string();
        let Ok(ca) = parts[4 + off].parse::<i32>() else { line.clear(); continue };
        let mut pos = [0i32; 15];
        for i in 0..15 {
            pos[i] = parts[7 + off + i].parse().unwrap_or(0);
        }
        let mut attrs = Vec::with_capacity(attr_names.len());
        for i in 0..attr_names.len() {
            attrs.push(parts[22 + off + i].parse().unwrap_or(0));
        }
        map.insert(uid, RawP { dob, ca, pos, attrs });
        line.clear();
    }
    Ok((attr_names, map))
}

fn best_pos(pos: &[i32; 15]) -> &'static str {
    let mut best_i = 0;
    for i in 1..15 {
        if pos[i] > pos[best_i] {
            best_i = i;
        }
    }
    POS_NAMES[best_i]
}

fn parse_yr(dob: &str) -> Option<f64> {
    let mut it = dob.split('-');
    let y: f64 = it.next()?.parse().ok()?;
    let m: f64 = it.next()?.parse().ok()?;
    let d: f64 = it.next()?.parse().ok()?;
    Some(y + (m - 1.0) / 12.0 + (d - 1.0) / 365.25)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        eprintln!("Usage: role_growth_check <raw0.csv> <raw1.csv> <roles/fm27.json>");
        std::process::exit(1);
    }

    let (attr_names, r0) = load_raw(&args[0])?;
    let (_, r1) = load_raw(&args[1])?;

    // Parse roles/fm27.json: collect per-position Key and Preferable attribute sets (in-possession)
    let roles_val: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&args[2])?)?;
    let mut pos_key: HashMap<String, HashSet<String>> = HashMap::new();
    let mut pos_pref: HashMap<String, HashSet<String>> = HashMap::new();
    let mut pos_unnec: HashMap<String, HashSet<String>> = HashMap::new();

    if let Some(arr) = roles_val.get("roles").and_then(|v| v.as_array()) {
        for role in arr {
            if role.get("phase").and_then(|v| v.as_str()) != Some("ip") {
                continue;
            }
            let positions: Vec<String> = role
                .get("positions")
                .and_then(|v| v.as_array())
                .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                .unwrap_or_default();
            let get_list = |k: &str| -> Vec<String> {
                role.get(k)
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect())
                    .unwrap_or_default()
            };
            let keys = get_list("key");
            let prefs = get_list("preferable");
            let unnecs = get_list("unnecessary");
            for p in positions {
                for a in &keys {
                    pos_key.entry(p.clone()).or_default().insert(a.clone());
                }
                for a in &prefs {
                    pos_pref.entry(p.clone()).or_default().insert(a.clone());
                }
                for a in &unnecs {
                    pos_unnec.entry(p.clone()).or_default().insert(a.clone());
                }
            }
        }
    }

    // Group matched growers (dCA >= 10) by best position
    let mut per_pos: HashMap<&str, (usize, Vec<f64>)> = HashMap::new();
    for (uid, p0) in &r0 {
        let Some(p1) = r1.get(uid) else { continue };
        if p0.dob != p1.dob {
            continue;
        }
        let dca = p1.ca - p0.ca;
        if dca < 10 {
            continue;
        }
        let bp = best_pos(&p0.pos);
        let entry = per_pos.entry(bp).or_insert_with(|| (0, vec![0.0; attr_names.len()]));
        entry.0 += 1;
        for i in 0..attr_names.len() {
            entry.1[i] += (p1.attrs[i] - p0.attrs[i]) as f64 * (10.0 / dca as f64);
        }
    }

    let outfield_skip: HashSet<&str> = [
        "handling", "aerial_reach", "command_of_area", "communication", "kicking", "throwing",
        "one_on_ones", "reflexes", "eccentricity", "rushing_out", "punching",
        "left_foot", "right_foot", "consistency", "important_matches", "injury_proneness",
        "versatility", "dirtiness",
    ].into_iter().collect();

    println!("RAW (0-100) GROWTH PER +10 CA BY ROLE ATTRIBUTE TIER (00m -> 12m, dCA >= 10):\n");
    println!("{:<6} {:>6} {:>10} {:>10} {:>10} {:>10}  Top 6 growing attributes", "Pos", "n", "Key", "PrefOnly", "Other", "Unnec");
    println!("{}", "-".repeat(120));

    for pos in ["GK", "DC", "DR", "DM", "MC", "AMR", "AMC", "ST"] {
        let Some((n, sums)) = per_pos.get(pos) else { continue };
        let kset = pos_key.get(pos).cloned().unwrap_or_default();
        let pset = pos_pref.get(pos).cloned().unwrap_or_default();
        let uset = pos_unnec.get(pos).cloned().unwrap_or_default();

        let (mut ks, mut kn) = (0.0, 0usize);
        let (mut ps, mut pn) = (0.0, 0usize);
        let (mut os, mut on) = (0.0, 0usize);
        let (mut us, mut un) = (0.0, 0usize);
        let mut ranked: Vec<(&str, f64, &str)> = Vec::new();

        for (i, name) in attr_names.iter().enumerate() {
            if pos != "GK" && outfield_skip.contains(name.as_str()) {
                continue;
            }
            if pos == "GK" && matches!(name.as_str(), "left_foot"|"right_foot"|"consistency"|"important_matches"|"injury_proneness"|"versatility"|"dirtiness") {
                continue;
            }
            let avg = sums[i] / (*n as f64);
            let tag = if kset.contains(name) {
                ks += avg; kn += 1; "K"
            } else if pset.contains(name) {
                ps += avg; pn += 1; "P"
            } else if uset.contains(name) {
                us += avg; un += 1; "U"
            } else {
                os += avg; on += 1; "-"
            };
            ranked.push((name.as_str(), avg, tag));
        }
        ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        let top6: Vec<String> = ranked
            .iter()
            .take(6)
            .map(|(a, v, t)| format!("{}[{}]({:+.1})", a, t, v))
            .collect();
        println!(
            "{:<6} {:>6} {:>+10.2} {:>+10.2} {:>+10.2} {:>+10.2}  {}",
            pos,
            n,
            ks / kn.max(1) as f64,
            ps / pn.max(1) as f64,
            os / on.max(1) as f64,
            if un > 0 { us / un as f64 } else { 0.0 },
            top6.join(", ")
        );
    }

    println!("\nOUTFIELD GROWTH PER +10 CA BY AGE BAND (dCA >= 5, pooled across DC/DR/DM/MC/AMR/AMC/ST):");
    let age_bands: &[(&str, f64, f64)] = &[
        ("Youth (15-19)", 15.0, 20.0),
        ("Pre-prime (20-23)", 20.0, 24.0),
        ("Prime (24-28)", 24.0, 29.0),
    ];
    for &(label, lo, hi) in age_bands {
        let mut n = 0usize;
        let mut attr_sums = vec![0.0_f64; attr_names.len()];
        let (mut ks, mut kn) = (0.0, 0usize);
        let (mut ps, mut pn) = (0.0, 0usize);
        let (mut os, mut on) = (0.0, 0usize);
        for (uid, p0) in &r0 {
            let Some(p1) = r1.get(uid) else { continue };
            if p0.dob != p1.dob { continue; }
            let Some(byr) = parse_yr(&p0.dob) else { continue };
            let age = 2026.55 - byr;
            if age < lo || age >= hi { continue; }
            let dca = p1.ca - p0.ca;
            if dca < 5 { continue; }
            let bp = best_pos(&p0.pos);
            if bp == "GK" { continue; }
            let Some(kset) = pos_key.get(bp) else { continue };
            let Some(pset) = pos_pref.get(bp) else { continue };
            n += 1;
            let scale = 10.0 / dca as f64;
            for (i, name) in attr_names.iter().enumerate() {
                if outfield_skip.contains(name.as_str()) { continue; }
                let g = (p1.attrs[i] - p0.attrs[i]) as f64 * scale;
                attr_sums[i] += g;
                if kset.contains(name) { ks += g; kn += 1; }
                else if pset.contains(name) { ps += g; pn += 1; }
                else { os += g; on += 1; }
            }
        }
        let mut ranked: Vec<(&str, f64)> = attr_names
            .iter()
            .enumerate()
            .filter(|(_, name)| !outfield_skip.contains(name.as_str()))
            .map(|(i, name)| (name.as_str(), attr_sums[i] / n.max(1) as f64))
            .collect();
        ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        let top8: Vec<String> = ranked.iter().take(8).map(|(a, v)| format!("{}({:+.1})", a, v)).collect();
        println!(
            "  {:<18} n={:<5} Key={:+.2}  Pref={:+.2}  Other={:+.2}\n    Top 8: {}",
            label,
            n,
            ks / kn.max(1) as f64,
            ps / pn.max(1) as f64,
            os / on.max(1) as f64,
            top8.join(", ")
        );
    }

    println!("\nPOST-PRIME 1-YEAR RAW (0-100) CHANGES (all outfielders, regardless of dCA):");
    for &(label, lo, hi) in &[("Late prime (29-31)", 29.0, 32.0), ("Veteran (32-34)", 32.0, 35.0), ("35+", 35.0, 60.0)] {
        let mut n = 0usize;
        let mut dca_sum = 0i64;
        let mut attr_sums = vec![0.0_f64; attr_names.len()];
        let (mut ks, mut kn) = (0.0, 0usize);
        let (mut ps, mut pn) = (0.0, 0usize);
        let (mut os, mut on) = (0.0, 0usize);
        for (uid, p0) in &r0 {
            let Some(p1) = r1.get(uid) else { continue };
            if p0.dob != p1.dob { continue; }
            let Some(byr) = parse_yr(&p0.dob) else { continue };
            let age = 2026.55 - byr;
            if age < lo || age >= hi { continue; }
            let bp = best_pos(&p0.pos);
            if bp == "GK" { continue; }
            let Some(kset) = pos_key.get(bp) else { continue };
            let Some(pset) = pos_pref.get(bp) else { continue };
            n += 1;
            dca_sum += (p1.ca - p0.ca) as i64;
            for (i, name) in attr_names.iter().enumerate() {
                if outfield_skip.contains(name.as_str()) { continue; }
                let g = (p1.attrs[i] - p0.attrs[i]) as f64;
                attr_sums[i] += g;
                if kset.contains(name) { ks += g; kn += 1; }
                else if pset.contains(name) { ps += g; pn += 1; }
                else { os += g; on += 1; }
            }
        }
        let mut ranked: Vec<(&str, f64)> = attr_names
            .iter()
            .enumerate()
            .filter(|(_, name)| !outfield_skip.contains(name.as_str()))
            .map(|(i, name)| (name.as_str(), attr_sums[i] / n.max(1) as f64))
            .collect();
        ranked.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap());
        let drops: Vec<String> = ranked.iter().take(6).map(|(a, v)| format!("{}({:+.1})", a, v)).collect();
        let rises: Vec<String> = ranked.iter().rev().take(4).map(|(a, v)| format!("{}({:+.1})", a, v)).collect();
        println!(
            "  {:<18} n={:<5} avg_dCA={:+.1}  Key={:+.2}  Pref={:+.2}  Other={:+.2}\n    Biggest drops: {}\n    Still rising : {}",
            label,
            n,
            dca_sum as f64 / n.max(1) as f64,
            ks / kn.max(1) as f64,
            ps / pn.max(1) as f64,
            os / on.max(1) as f64,
            drops.join(", "),
            rises.join(", ")
        );
    }

    // GK vs Outfield decline at 32+
    println!("\nPOST-PRIME (32+) 1-YEAR AVG dCA BY POSITION:");
    for pos in ["GK", "DC", "DM", "MC", "AMR", "ST"] {
        let mut n = 0usize;
        let mut dca_sum = 0i64;
        for (uid, p0) in &r0 {
            let Some(p1) = r1.get(uid) else { continue };
            if p0.dob != p1.dob { continue; }
            let Some(byr) = parse_yr(&p0.dob) else { continue };
            if 2026.55 - byr < 32.0 { continue; }
            if best_pos(&p0.pos) == pos {
                n += 1;
                dca_sum += (p1.ca - p0.ca) as i64;
            }
        }
        println!("  {:<4} n={:<5} avg_dCA={:+.2}", pos, n, dca_sum as f64 / n.max(1) as f64);
    }

    Ok(())
}
