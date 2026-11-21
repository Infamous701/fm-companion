//! Check how much the 8 hidden personality traits change over 3 years (00m -> 36m) for players and staff.
//! Usage: personality_drift <sim0.db> <sim1.db>

use std::collections::HashMap;
use rusqlite::{Connection, OpenFlags};

const NAMES: [&str; 8] = [
    "adaptability",
    "ambition",
    "loyalty",
    "pressure",
    "professionalism",
    "sportsmanship",
    "temperament",
    "controversy",
];

fn parse_yr(dob: &str) -> Option<f64> {
    let mut it = dob.split('-');
    let y: f64 = it.next()?.parse().ok()?;
    let m: f64 = it.next()?.parse().ok()?;
    let d: f64 = it.next()?.parse().ok()?;
    Some(y + (m - 1.0) / 12.0 + (d - 1.0) / 365.25)
}

struct Pers {
    kind: String,
    dob: String,
    age: f64,
    v: [i64; 8],
}

fn load(path: &str) -> Result<HashMap<i64, Pers>, Box<dyn std::error::Error>> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut out = HashMap::new();
    let mut st = conn.prepare(
        "SELECT person_uid, kind, COALESCE(birth_date,''),
                adaptability, ambition, loyalty, pressure,
                professionalism, sportsmanship, temperament, controversy
         FROM person
         WHERE professionalism IS NOT NULL",
    )?;
    for r in st.query_map([], |r| {
        let u: i64 = r.get(0)?;
        let kind: String = r.get(1)?;
        let dob: String = r.get(2)?;
        let age = parse_yr(&dob).map(|b| 2026.55 - b).unwrap_or(-1.0);
        let v = [
            r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?,
            r.get(7)?, r.get(8)?, r.get(9)?, r.get(10)?,
        ];
        Ok((u, Pers { kind, dob, age, v }))
    })? {
        let (u, p) = r?;
        out.insert(u, p);
    }
    Ok(out)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("Usage: personality_drift <sim0.db> <sim1.db>");
        std::process::exit(1);
    }
    let m0 = load(&args[0])?;
    let m1 = load(&args[1])?;

    let report = |title: &str, filter: &dyn Fn(&Pers) -> bool| {
        let mut n = 0usize;
        let mut chg = [0usize; 8];
        let mut sum_d = [0i64; 8];
        let mut sum_abs = [0i64; 8];
        let mut max_abs = [0i64; 8];
        for (u, p0) in &m0 {
            let Some(p1) = m1.get(u) else { continue };
            if p0.dob != p1.dob || !filter(p0) { continue; }
            n += 1;
            for i in 0..8 {
                let d = p1.v[i] - p0.v[i];
                if d != 0 {
                    chg[i] += 1;
                    sum_d[i] += d;
                    sum_abs[i] += d.abs();
                    if d.abs() > max_abs[i] { max_abs[i] = d.abs(); }
                }
            }
        }
        println!("{} (n={}):", title, n);
        println!("  {:<18} {:>9} {:>9} {:>11} {:>6}", "Trait", "Changed%", "AvgDelta", "Avg|Chg|", "Max");
        for i in 0..8 {
            let pct = 100.0 * chg[i] as f64 / n.max(1) as f64;
            let avg_d = sum_d[i] as f64 / n.max(1) as f64;
            let avg_c = if chg[i] > 0 { sum_abs[i] as f64 / chg[i] as f64 } else { 0.0 };
            println!("  {:<18} {:>8.1}% {:>+9.2} {:>11.2} {:>6}", NAMES[i], pct, avg_d, avg_c, max_abs[i]);
        }
        println!();
    };

    report("YOUNG PLAYERS (age 15-21) OVER 3 YEARS", &|p| p.kind == "player" && p.age >= 15.0 && p.age < 22.0);
    report("OLDER PLAYERS (age 22+) OVER 3 YEARS", &|p| p.kind == "player" && p.age >= 22.0);
    report("STAFF OVER 3 YEARS", &|p| p.kind == "staff");

    Ok(())
}
