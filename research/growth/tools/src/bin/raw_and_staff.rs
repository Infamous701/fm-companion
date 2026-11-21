//! Analyze raw 0-100 player attribute changes (00m -> 12m) and per-job staff attribute growth.
//! Usage: raw_and_staff <raw0.csv> <raw1.csv> <sim0.db> <sim1.db>

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};
use rusqlite::{Connection, OpenFlags};

struct RawPlayer {
    dob: String,
    ca: i32,
    pa: i32,
    pos: [i32; 15],
    attrs: Vec<i32>,
}

fn load_raw(path: &str) -> Result<(Vec<String>, HashMap<i64, RawPlayer>), Box<dyn std::error::Error>> {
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
        // Name might contain a comma in rare cases; take from end!
        if parts.len() < 76 {
            line.clear();
            continue;
        }
        let off = parts.len() - 76;
        let Ok(uid) = parts[0].parse::<i64>() else {
            line.clear();
            continue;
        };
        let dob = parts[2 + off].to_string();
        let Ok(ca) = parts[4 + off].parse::<i32>() else {
            line.clear();
            continue;
        };
        let Ok(pa) = parts[5 + off].parse::<i32>() else {
            line.clear();
            continue;
        };
        let mut pos = [0i32; 15];
        for i in 0..15 {
            pos[i] = parts[7 + off + i].parse().unwrap_or(0);
        }
        let mut attrs = Vec::with_capacity(attr_names.len());
        for i in 0..attr_names.len() {
            attrs.push(parts[22 + off + i].parse().unwrap_or(0));
        }
        map.insert(uid, RawPlayer { dob, ca, pa, pos, attrs });
        line.clear();
    }
    Ok((attr_names, map))
}

fn job_name(job: Option<i64>) -> &'static str {
    match job {
        Some(0) => "Head Coach",
        Some(1) => "Assistant Manager",
        Some(2) => "Coach",
        Some(3) => "Physio",
        Some(4) => "Scout",
        Some(5) => "Goalkeeper Coach",
        Some(6) => "Fitness Coach",
        Some(7) => "Set Piece Coach",
        Some(10) => "Head of Youth Dev",
        Some(12) => "Performance Analyst",
        Some(13) => "Sports Scientist",
        _ => "Other",
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 4 {
        eprintln!("Usage: raw_and_staff <raw0.csv> <raw1.csv> <sim0.db> <sim1.db>");
        std::process::exit(1);
    }

    let (attr_names, r0) = load_raw(&args[0])?;
    let (_, r1) = load_raw(&args[1])?;

    // Check hidden/rare attributes & position learning on matched players (same uid + same dob)
    let mut matched = 0usize;
    let mut pa_diff_same_dob = 0usize;
    let special = [
        "left_foot",
        "right_foot",
        "consistency",
        "important_matches",
        "injury_proneness",
        "versatility",
        "natural_fitness",
        "dirtiness",
        "determination",
        "leadership",
        "aggression",
        "flair",
    ];
    let special_idx: Vec<(usize, &str)> = special
        .iter()
        .filter_map(|&s| attr_names.iter().position(|n| n == s).map(|i| (i, s)))
        .collect();
    let mut changed_cnt = vec![0usize; special_idx.len()];
    let mut delta_sum = vec![0i64; special_idx.len()];
    let mut abs_sum = vec![0i64; special_idx.len()];

    // Position learning cost among outfield growers (dCA >= 10)
    let mut no_new_pos_sum = 0.0_f64;
    let mut no_new_pos_n = 0usize;
    let mut new_pos_sum = 0.0_f64;
    let mut new_pos_n = 0usize;

    // Raw attribute delta per +10 CA for outfield growers (dCA >= 10, start CA < 150)
    let mut raw_per10 = vec![0.0_f64; attr_names.len()];
    let mut raw_n = 0usize;

    for (uid, p0) in &r0 {
        let Some(p1) = r1.get(uid) else { continue };
        if p0.dob != p1.dob {
            continue;
        }
        matched += 1;
        if p0.pa != p1.pa {
            pa_diff_same_dob += 1;
        }
        for (k, &(idx, _)) in special_idx.iter().enumerate() {
            let d = p1.attrs[idx] - p0.attrs[idx];
            if d != 0 {
                changed_cnt[k] += 1;
                delta_sum[k] += d as i64;
                abs_sum[k] += d.abs() as i64;
            }
        }
        let dca = p1.ca - p0.ca;
        let is_gk = p0.pos[0] >= 15;
        if !is_gk && dca >= 10 {
            let mut sum_d = 0i32;
            for i in 0..attr_names.len() {
                let d = p1.attrs[i] - p0.attrs[i];
                raw_per10[i] += (d as f64) * (10.0 / dca as f64);
                // exclude GK-only & feet & hidden from raw sum
                let name = attr_names[i].as_str();
                if !matches!(
                    name,
                    "handling" | "aerial_reach" | "command_of_area" | "communication"
                    | "kicking" | "throwing" | "one_on_ones" | "reflexes"
                    | "eccentricity" | "rushing_out" | "punching"
                    | "left_foot" | "right_foot" | "consistency" | "important_matches"
                    | "injury_proneness" | "versatility" | "dirtiness"
                ) {
                    sum_d += d;
                }
            }
            raw_n += 1;

            let pos15_0 = p0.pos.iter().filter(|&&v| v >= 15).count();
            let pos15_1 = p1.pos.iter().filter(|&&v| v >= 15).count();
            let ratio = sum_d as f64 / dca as f64;
            if pos15_1 > pos15_0 {
                new_pos_sum += ratio;
                new_pos_n += 1;
            } else if pos15_1 == pos15_0 {
                no_new_pos_sum += ratio;
                no_new_pos_n += 1;
            }
        }
    }

    println!("Matched players (uid + birth_date): {} (PA changed: {})\n", matched, pa_diff_same_dob);

    println!("SPECIAL / HIDDEN ATTRIBUTE CHANGES OVER 1 YEAR (raw 0-100 scale, /5 for 1-20):");
    println!("{:<20} {:>10} {:>10} {:>12} {:>12}", "Attribute", "Changed%", "AvgDelta", "Avg|Delta|", "Avg|ChgOnly|");
    for (k, &(_, name)) in special_idx.iter().enumerate() {
        let pct = 100.0 * changed_cnt[k] as f64 / matched as f64;
        let avg_d = delta_sum[k] as f64 / matched as f64;
        let avg_abs = abs_sum[k] as f64 / matched as f64;
        let avg_chg = if changed_cnt[k] > 0 {
            abs_sum[k] as f64 / changed_cnt[k] as f64
        } else {
            0.0
        };
        println!("{:<20} {:>9.2}% {:>+10.2} {:>12.2} {:>12.2}", name, pct, avg_d, avg_abs, avg_chg);
    }

    println!("\nPOSITION-LEARNING COST (outfielders gaining >=10 CA, sum of raw 0-100 outfield attr gains per +1 CA):");
    println!("  No new 15+ position: n={:<5} avg raw_attr_gain / CA = {:.2}", no_new_pos_n, no_new_pos_sum / no_new_pos_n.max(1) as f64);
    println!("  Gained 15+ position: n={:<5} avg raw_attr_gain / CA = {:.2}", new_pos_n, new_pos_sum / new_pos_n.max(1) as f64);

    let mut top_raw: Vec<(&str, f64)> = attr_names
        .iter()
        .enumerate()
        .map(|(i, n)| (n.as_str(), raw_per10[i] / raw_n.max(1) as f64))
        .collect();
    top_raw.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    println!("\nTOP 12 GROWING RAW (0-100) ATTRIBUTES PER +10 CA (outfield growers, n={}):", raw_n);
    for (n, v) in top_raw.iter().take(12) {
        println!("  {:<20} {:+.2} raw ({:+.2} displayed 1-20)", n, v, v / 5.0);
    }

    // --- Per-job staff attribute growth ---
    let c0 = Connection::open_with_flags(&args[2], OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let c1 = Connection::open_with_flags(&args[3], OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut s0: HashMap<i64, (i64, Option<i64>)> = HashMap::new();
    {
        let mut st = c0.prepare("SELECT person_uid, current_ability, preferred_job FROM staff")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, Option<i64>>(2)?)))? {
            let (u, ca, job) = r?;
            s0.insert(u, (ca, job));
        }
    }
    let mut growers: HashMap<i64, (i64, Option<i64>)> = HashMap::new();
    {
        let mut st = c1.prepare("SELECT person_uid, current_ability FROM staff")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
            let (u, ca1) = r?;
            if let Some(&(ca0, job)) = s0.get(&u) {
                if ca1 - ca0 >= 5 {
                    growers.insert(u, (ca1 - ca0, job));
                }
            }
        }
    }

    let load_sa = |conn: &Connection| -> HashMap<(i64, String), i64> {
        let mut out = HashMap::new();
        let mut st = conn.prepare(
            "SELECT sa.person_uid, a.name, sa.value
             FROM staff_attribute sa JOIN attribute a ON a.attribute_id = sa.attribute_id
             WHERE a.applies_to = 'staff'",
        ).unwrap();
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))).unwrap() {
            let (u, n, v) = r.unwrap();
            if growers.contains_key(&u) {
                out.insert((u, n), v);
            }
        }
        out
    };
    let sa0 = load_sa(&c0);
    let sa1 = load_sa(&c1);

    // Group by job
    let mut per_job: HashMap<Option<i64>, HashMap<String, (f64, usize)>> = HashMap::new();
    let mut job_counts: HashMap<Option<i64>, usize> = HashMap::new();
    for (&u, &(_, job)) in &growers {
        *job_counts.entry(job).or_default() += 1;
    }
    for ((u, name), v0) in &sa0 {
        if let Some(&v1) = sa1.get(&(*u, name.clone())) {
            let (dca, job) = growers[u];
            let e = per_job.entry(job).or_default().entry(name.clone()).or_default();
            e.0 += (v1 - v0) as f64 * (10.0 / dca as f64);
            e.1 += 1;
        }
    }

    println!("\nPER-JOB STAFF ATTRIBUTE GROWTH (per +10 CA gained, staff with dCA >= 5):");
    for job_id in [Some(0), Some(1), Some(2), Some(3), Some(4), Some(5), Some(6), Some(12)] {
        let n = *job_counts.get(&job_id).unwrap_or(&0);
        let Some(m) = per_job.get(&job_id) else { continue };
        let mut v: Vec<(&str, f64)> = m.iter().map(|(k, &(s, c))| (k.as_str(), s / c as f64)).collect();
        v.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        let top: Vec<String> = v.iter().take(5).map(|(k, val)| format!("{}({:+.2})", k, val)).collect();
        println!("  {:<20} (n={:<4}): {}", job_name(job_id), n, top.join(", "));
    }

    Ok(())
}
