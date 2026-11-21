//! Analyze player and staff growth across two or more simulation checkpoint databases.
//!
//! Usage:
//!   cargo run --release -p fm-store --example growth_analyze -- research/growth/sim-00m.db research/growth/sim-12m.db [sim-24m.db ...]

use std::collections::HashMap;
use rusqlite::{Connection, OpenFlags};

struct PlayerRow {
    uid: i64,
    age: f64,
    ca: i64,
    pa: i64,
    pos: String,
    prof: Option<i64>,
    amb: Option<i64>,
    det: Option<i64>,
    inj: Option<i64>,
    train_fac: Option<i64>,
    youth_fac: Option<i64>,
    club_rep: Option<i64>,
}

struct StaffRow {
    uid: i64,
    age: f64,
    ca: i64,
    pa: i64,
    job: Option<i64>,
}

struct Checkpoint {
    label: String,
    game_date: String,
    players: HashMap<i64, PlayerRow>,
    staff: HashMap<i64, StaffRow>,
}

fn parse_year_frac(date: &str) -> Option<f64> {
    let mut parts = date.split('-');
    let y: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let d: f64 = parts.next()?.parse().ok()?;
    Some(y + (m - 1.0) / 12.0 + (d - 1.0) / 365.25)
}

fn load_checkpoint(path: &str) -> Result<Checkpoint, Box<dyn std::error::Error>> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let game_date: String = conn.query_row(
        "SELECT COALESCE(game_date, '2026-07-01') FROM scan ORDER BY scan_id DESC LIMIT 1",
        [],
        |r| r.get(0),
    )?;
    let ref_yr = parse_year_frac(&game_date).unwrap_or(2026.5);

    // Map determination and injury_proneness attribute_ids for players
    let mut det_id: Option<i64> = None;
    let mut inj_id: Option<i64> = None;
    {
        let mut st = conn.prepare(
            "SELECT attribute_id, name FROM attribute WHERE applies_to = 'player' AND name IN ('determination','injury_proneness')",
        )?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        for r in rows {
            let (id, name) = r?;
            if name == "determination" {
                det_id = Some(id);
            } else if name == "injury_proneness" {
                inj_id = Some(id);
            }
        }
    }

    let mut det_map: HashMap<i64, i64> = HashMap::new();
    let mut inj_map: HashMap<i64, i64> = HashMap::new();
    if let Some(id) = det_id {
        let mut st = conn.prepare("SELECT person_uid, value FROM player_attribute WHERE attribute_id = ?1")?;
        for r in st.query_map([id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
            let (u, v) = r?;
            det_map.insert(u, v);
        }
    }
    if let Some(id) = inj_id {
        let mut st = conn.prepare("SELECT person_uid, value FROM player_attribute WHERE attribute_id = ?1")?;
        for r in st.query_map([id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
            let (u, v) = r?;
            inj_map.insert(u, v);
        }
    }

    let mut players = HashMap::new();
    {
        let mut st = conn.prepare(
            "SELECT pl.person_uid, p.birth_date, pl.current_ability, pl.potential_ability,
                    COALESCE(pl.best_position, ''), p.professionalism, p.ambition,
                    c.training_facilities, c.youth_facilities,
                    (SELECT MAX(t.reputation) FROM team t WHERE t.club_uid = c.club_uid AND t.team_type = 0)
             FROM player pl
             JOIN person p ON p.person_uid = pl.person_uid
             LEFT JOIN contract ct ON ct.person_uid = pl.person_uid
             LEFT JOIN club c ON c.club_uid = ct.club_uid",
        )?;
        let rows = st.query_map([], |r| {
            let uid: i64 = r.get(0)?;
            let dob: Option<String> = r.get(1)?;
            let age = dob
                .as_deref()
                .and_then(parse_year_frac)
                .map(|b| ref_yr - b)
                .unwrap_or(-1.0);
            Ok(PlayerRow {
                uid,
                age,
                ca: r.get(2)?,
                pa: r.get(3)?,
                pos: r.get(4)?,
                prof: r.get(5)?,
                amb: r.get(6)?,
                det: det_map.get(&uid).copied(),
                inj: inj_map.get(&uid).copied(),
                train_fac: r.get(7)?,
                youth_fac: r.get(8)?,
                club_rep: r.get(9)?,
            })
        })?;
        for r in rows {
            let pr = r?;
            players.insert(pr.uid, pr);
        }
    }

    let mut staff = HashMap::new();
    {
        let mut st = conn.prepare(
            "SELECT s.person_uid, p.birth_date, s.current_ability, s.potential_ability, s.preferred_job
             FROM staff s
             JOIN person p ON p.person_uid = s.person_uid",
        )?;
        let rows = st.query_map([], |r| {
            let uid: i64 = r.get(0)?;
            let dob: Option<String> = r.get(1)?;
            let age = dob
                .as_deref()
                .and_then(parse_year_frac)
                .map(|b| ref_yr - b)
                .unwrap_or(-1.0);
            Ok(StaffRow {
                uid,
                age,
                ca: r.get(2)?,
                pa: r.get(3)?,
                job: r.get(4)?,
            })
        })?;
        for r in rows {
            let sr = r?;
            staff.insert(sr.uid, sr);
        }
    }

    let label = std::path::Path::new(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(path)
        .to_string();

    Ok(Checkpoint {
        label,
        game_date,
        players,
        staff,
    })
}

fn percentile(sorted: &[i64], p: f64) -> i64 {
    if sorted.is_empty() {
        return 0;
    }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx]
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("Usage: growth_analyze <sim-00m.db> <sim-XXm.db> [...]");
        std::process::exit(1);
    }

    let mut cps = Vec::new();
    for p in &args {
        let cp = load_checkpoint(p)?;
        println!(
            "Loaded {:<12} date={}  players={}  staff={}",
            cp.label,
            cp.game_date,
            cp.players.len(),
            cp.staff.len()
        );
        cps.push(cp);
    }

    let start = &cps[0];
    let end = cps.last().unwrap();
    let years = parse_year_frac(&end.game_date).unwrap_or(0.0)
        - parse_year_frac(&start.game_date).unwrap_or(0.0);
    println!(
        "\n=== GROWTH SUMMARY: {} ({}) -> {} ({}) [{:.2} years] ===\n",
        start.label, start.game_date, end.label, end.game_date, years
    );

    // 1. Players by age band (matching uid, same PA check)
    let mut same_pa = 0usize;
    let mut matched = 0usize;
    let bands: &[(&str, f64, f64)] = &[
        ("15-17", 15.0, 18.0),
        ("18-20", 18.0, 21.0),
        ("21-23", 21.0, 24.0),
        ("24-26", 24.0, 27.0),
        ("27-29", 27.0, 30.0),
        ("30-32", 30.0, 33.0),
        ("33+", 33.0, 99.0),
    ];

    println!("PLAYERS BY START AGE (all matched players with headroom >= 5):");
    println!(
        "{:<8} {:>7} {:>7} {:>7} {:>6} {:>6} {:>6} {:>8} {:>8}",
        "Age", "n", "avg_hr", "avg_dCA", "p10", "p50", "p90", "hit<=2", "hit<=5"
    );
    for &(name, lo, hi) in bands {
        let mut dcas = Vec::new();
        let mut hr_sum = 0.0;
        let mut hit2 = 0usize;
        let mut hit5 = 0usize;
        for (uid, p0) in &start.players {
            let Some(p1) = end.players.get(uid) else { continue };
            if name == "15-17" {
                // count once outside? we'll count below
            }
            if p0.age >= lo && p0.age < hi && (p0.pa - p0.ca) >= 5 {
                let dca = p1.ca - p0.ca;
                dcas.push(dca);
                hr_sum += (p0.pa - p0.ca) as f64;
                if p1.pa - p1.ca <= 2 {
                    hit2 += 1;
                }
                if p1.pa - p1.ca <= 5 {
                    hit5 += 1;
                }
            }
        }
        dcas.sort_unstable();
        if dcas.is_empty() {
            continue;
        }
        let n = dcas.len() as f64;
        let avg_d = dcas.iter().sum::<i64>() as f64 / n;
        println!(
            "{:<8} {:>7} {:>7.1} {:>+7.1} {:>+6} {:>+6} {:>+6} {:>7.1}% {:>7.1}%",
            name,
            dcas.len(),
            hr_sum / n,
            avg_d,
            percentile(&dcas, 0.10),
            percentile(&dcas, 0.50),
            percentile(&dcas, 0.90),
            100.0 * hit2 as f64 / n,
            100.0 * hit5 as f64 / n
        );
    }

    for (uid, p0) in &start.players {
        if let Some(p1) = end.players.get(uid) {
            matched += 1;
            if p0.pa == p1.pa {
                same_pa += 1;
            }
        }
    }
    println!(
        "\nMatched players: {} (exact same PA: {} = {:.2}%)",
        matched,
        same_pa,
        100.0 * same_pa as f64 / matched.max(1) as f64
    );

    // 2. Young players (age 16-21, headroom >= 20) by Professionalism & Training Facilities
    println!("\nYOUNG PLAYERS (age 16-21, PA-CA >= 20) BY PROFESSIONALISM:");
    for &(label, lo, hi) in &[("Low (1-8)", 1, 8), ("Mid (9-13)", 9, 13), ("High (14-20)", 14, 20)] {
        let mut dcas = Vec::new();
        for (uid, p0) in &start.players {
            let Some(p1) = end.players.get(uid) else { continue };
            let Some(prof) = p0.prof else { continue };
            if p0.age >= 16.0 && p0.age < 22.0 && (p0.pa - p0.ca) >= 20 && prof >= lo && prof <= hi {
                dcas.push(p1.ca - p0.ca);
            }
        }
        dcas.sort_unstable();
        if !dcas.is_empty() {
            let avg = dcas.iter().sum::<i64>() as f64 / dcas.len() as f64;
            println!(
                "  {:<14} n={:<5} avg_dCA={:+.1}  p10={:+}  p50={:+}  p90={:+}",
                label,
                dcas.len(),
                avg,
                percentile(&dcas, 0.10),
                percentile(&dcas, 0.50),
                percentile(&dcas, 0.90)
            );
        }
    }

    println!("\nYOUNG PLAYERS (age 16-21, PA-CA >= 20) BY TRAINING FACILITIES:");
    for &(label, lo, hi) in &[("Poor (1-8)", 1, 8), ("Mid (9-14)", 9, 14), ("Top (15-20)", 15, 20)] {
        let mut dcas = Vec::new();
        for (uid, p0) in &start.players {
            let Some(p1) = end.players.get(uid) else { continue };
            let Some(tf) = p0.train_fac else { continue };
            if p0.age >= 16.0 && p0.age < 22.0 && (p0.pa - p0.ca) >= 20 && tf >= lo && tf <= hi {
                dcas.push(p1.ca - p0.ca);
            }
        }
        dcas.sort_unstable();
        if !dcas.is_empty() {
            let avg = dcas.iter().sum::<i64>() as f64 / dcas.len() as f64;
            println!(
                "  {:<14} n={:<5} avg_dCA={:+.1}  p10={:+}  p50={:+}  p90={:+}",
                label,
                dcas.len(),
                avg,
                percentile(&dcas, 0.10),
                percentile(&dcas, 0.50),
                percentile(&dcas, 0.90)
            );
        }
    }

    // 3. Staff growth by age band
    println!("\nSTAFF BY START AGE (all matched staff with headroom >= 5):");
    println!(
        "{:<8} {:>7} {:>7} {:>7} {:>6} {:>6} {:>6} {:>8} {:>8}",
        "Age", "n", "avg_hr", "avg_dCA", "p10", "p50", "p90", "grew>0", "hit<=2"
    );
    let sbands: &[(&str, f64, f64)] = &[
        ("<35", 18.0, 35.0),
        ("35-44", 35.0, 45.0),
        ("45-54", 45.0, 55.0),
        ("55-64", 55.0, 65.0),
        ("65+", 65.0, 99.0),
    ];
    for &(name, lo, hi) in sbands {
        let mut dcas = Vec::new();
        let mut hr_sum = 0.0;
        let mut grew = 0usize;
        let mut hit2 = 0usize;
        for (uid, s0) in &start.staff {
            let Some(s1) = end.staff.get(uid) else { continue };
            if s0.age >= lo && s0.age < hi && (s0.pa - s0.ca) >= 5 {
                let dca = s1.ca - s0.ca;
                dcas.push(dca);
                hr_sum += (s0.pa - s0.ca) as f64;
                if dca > 0 {
                    grew += 1;
                }
                if s1.pa - s1.ca <= 2 {
                    hit2 += 1;
                }
            }
        }
        dcas.sort_unstable();
        if dcas.is_empty() {
            continue;
        }
        let n = dcas.len() as f64;
        let avg_d = dcas.iter().sum::<i64>() as f64 / n;
        println!(
            "{:<8} {:>7} {:>7.1} {:>+7.1} {:>+6} {:>+6} {:>+6} {:>7.1}% {:>7.1}%",
            name,
            dcas.len(),
            hr_sum / n,
            avg_d,
            percentile(&dcas, 0.10),
            percentile(&dcas, 0.50),
            percentile(&dcas, 0.90),
            100.0 * grew as f64 / n,
            100.0 * hit2 as f64 / n
        );
    }

    // Silence unused fields warning for future extensions
    let _ = start.players.values().next().map(|p| (&p.pos, p.amb, p.det, p.inj, p.youth_fac, p.club_rep));
    let _ = start.staff.values().next().map(|s| s.job);

    Ok(())
}
