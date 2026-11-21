//! Analyze how position ratings and best role scores change over 1 year (00m -> 12m).
//! Usage: pos_role_growth <sim0.db> <sim1.db>

use std::collections::HashMap;
use rusqlite::{Connection, OpenFlags};

fn parse_yr(dob: &str) -> Option<f64> {
    let mut it = dob.split('-');
    let y: f64 = it.next()?.parse().ok()?;
    let m: f64 = it.next()?.parse().ok()?;
    let d: f64 = it.next()?.parse().ok()?;
    Some(y + (m - 1.0) / 12.0 + (d - 1.0) / 365.25)
}

fn load_best_roles(conn: &Connection) -> Result<HashMap<i64, (String, String, f64, f64)>, Box<dyn std::error::Error>> {
    // person_uid -> (best_pos, best_role, best_score, best_pa_score)
    let mut out: HashMap<i64, (String, String, f64, f64)> = HashMap::new();
    let mut st = conn.prepare(
        "SELECT person_uid, position, role, score, COALESCE(score_at_pa, score)
         FROM player_role",
    )?;
    for r in st.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, f64>(3)?,
            r.get::<_, f64>(4)?,
        ))
    })? {
        let (u, pos, role, sc, pa_sc) = r?;
        let replace = match out.get(&u) {
            None => true,
            Some(cur) => sc > cur.2,
        };
        if replace {
            out.insert(u, (pos, role, sc, pa_sc));
        }
    }
    Ok(out)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("Usage: pos_role_growth <sim0.db> <sim1.db>");
        std::process::exit(1);
    }
    let c0 = Connection::open_with_flags(&args[0], OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let c1 = Connection::open_with_flags(&args[1], OpenFlags::SQLITE_OPEN_READ_ONLY)?;

    // Matched players (uid + dob)
    let mut p0: HashMap<i64, (String, f64, i64, i64)> = HashMap::new();
    {
        let mut st = c0.prepare(
            "SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability, pl.potential_ability
             FROM player pl JOIN person p ON p.person_uid = pl.person_uid",
        )?;
        for r in st.query_map([], |r| {
            let u: i64 = r.get(0)?;
            let dob: String = r.get(1)?;
            let age = parse_yr(&dob).map(|b| 2026.55 - b).unwrap_or(-1.0);
            Ok((u, dob, age, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?))
        })? {
            let (u, dob, age, ca, pa) = r?;
            p0.insert(u, (dob, age, ca, pa));
        }
    }
    let mut matched: HashMap<i64, (f64, i64, i64)> = HashMap::new();
    {
        let mut st = c1.prepare(
            "SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability
             FROM player pl JOIN person p ON p.person_uid = pl.person_uid",
        )?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))? {
            let (u, dob, ca1) = r?;
            if let Some((dob0, age, ca0, _)) = p0.get(&u) {
                if dob == *dob0 {
                    matched.insert(u, (*age, *ca0, ca1));
                }
            }
        }
    }

    // 1. Position rating changes
    let load_pos = |conn: &Connection| -> HashMap<(i64, String), i64> {
        let mut m = HashMap::new();
        let mut st = conn.prepare("SELECT person_uid, position, rating FROM player_position WHERE rating > 1").unwrap();
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))).unwrap() {
            let (u, pos, val) = r.unwrap();
            if matched.contains_key(&u) {
                m.insert((u, pos), val);
            }
        }
        m
    };
    let pos0 = load_pos(&c0);
    let pos1 = load_pos(&c1);

    let mut pos_up = 0usize;
    let mut pos_down = 0usize;
    let mut new_15 = 0usize;
    let mut lost_15 = 0usize;
    let mut new_20 = 0usize;
    let mut learned_by_pos: HashMap<String, usize> = HashMap::new();

    for ((u, pos), &v1) in &pos1 {
        let v0 = *pos0.get(&(*u, pos.clone())).unwrap_or(&1);
        if v1 > v0 {
            pos_up += 1;
            if v0 < 15 && v1 >= 15 {
                new_15 += 1;
                *learned_by_pos.entry(pos.clone()).or_default() += 1;
            }
            if v0 < 20 && v1 == 20 {
                new_20 += 1;
            }
        }
    }
    for ((u, pos), &v0) in &pos0 {
        let v1 = *pos1.get(&(*u, pos.clone())).unwrap_or(&1);
        if v1 < v0 {
            pos_down += 1;
            if v0 >= 15 && v1 < 15 {
                lost_15 += 1;
            }
        }
    }

    println!("POSITION RATING CHANGES OVER 1 YEAR ({} matched players):", matched.len());
    println!("  (player, pos) pairs that increased: {}  (new 15+: {}, new 20 Natural: {})", pos_up, new_15, new_20);
    println!("  (player, pos) pairs that decreased: {}  (dropped below 15: {})", pos_down, lost_15);
    let mut top_learned: Vec<(String, usize)> = learned_by_pos.into_iter().collect();
    top_learned.sort_by(|a, b| b.1.cmp(&a.1));
    let tl: Vec<String> = top_learned.iter().take(8).map(|(p, c)| format!("{}({})", p, c)).collect();
    println!("  Most commonly newly-Accomplished (15+) positions: {}\n", tl.join(", "));

    // 2. Best role score & role-change rate by age band
    let br0 = load_best_roles(&c0)?;
    let br1 = load_best_roles(&c1)?;

    println!("BEST ROLE SCORE CHANGE & ROLE TURNOVER OVER 1 YEAR BY AGE:");
    println!("{:<12} {:>7} {:>8} {:>9} {:>12} {:>12}", "Age", "n", "avg_dCA", "avg_dRole", "roleChanged%", "posChanged%");
    let bands: &[(&str, f64, f64)] = &[
        ("15-17", 15.0, 18.0),
        ("18-20", 18.0, 21.0),
        ("21-23", 21.0, 24.0),
        ("24-28", 24.0, 29.0),
        ("29-31", 29.0, 32.0),
        ("32-34", 32.0, 35.0),
        ("35+", 35.0, 60.0),
    ];
    for &(label, lo, hi) in bands {
        let mut n = 0usize;
        let mut dca_sum = 0.0;
        let mut dsc_sum = 0.0;
        let mut role_chg = 0usize;
        let mut pos_chg = 0usize;
        for (&u, &(age, ca0, ca1)) in &matched {
            if age < lo || age >= hi { continue; }
            let (Some(r0), Some(r1)) = (br0.get(&u), br1.get(&u)) else { continue };
            n += 1;
            dca_sum += (ca1 - ca0) as f64;
            dsc_sum += r1.2 - r0.2;
            if r0.1 != r1.1 { role_chg += 1; }
            if r0.0 != r1.0 { pos_chg += 1; }
        }
        if n == 0 { continue; }
        let nf = n as f64;
        println!(
            "{:<12} {:>7} {:>+8.2} {:>+9.2} {:>11.1}% {:>11.1}%",
            label,
            n,
            dca_sum / nf,
            dsc_sum / nf,
            100.0 * role_chg as f64 / nf,
            100.0 * pos_chg as f64 / nf
        );
    }

    Ok(())
}
