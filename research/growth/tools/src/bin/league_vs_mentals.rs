//! Compare 5-year growth (00m -> 60m) of young players (age 15-19, headroom >= 30)
//! across Starting Competition Reputation (Lower / Mid / Top) x Mentality (Weak / Avg / Elite),
//! and check Stayed in Lower League vs Moved Up.
//!
//! Usage: league_vs_mentals <sim00.db> <sim60.db>

use std::collections::HashMap;
use rusqlite::{Connection, OpenFlags};

fn parse_yr(dob: &str) -> Option<f64> {
    let mut it = dob.split('-');
    let y: f64 = it.next()?.parse().ok()?;
    let m: f64 = it.next()?.parse().ok()?;
    let d: f64 = it.next()?.parse().ok()?;
    Some(y + (m - 1.0) / 12.0 + (d - 1.0) / 365.25)
}

fn load_det(conn: &Connection) -> HashMap<i64, i64> {
    let mut out = HashMap::new();
    if let Ok(aid) = conn.query_row::<i64, _, _>(
        "SELECT attribute_id FROM attribute WHERE applies_to='player' AND name='determination'",
        [],
        |r| r.get(0),
    ) {
        let mut st = conn.prepare("SELECT person_uid, value FROM player_attribute WHERE attribute_id=?1").unwrap();
        for r in st.query_map([aid], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))).unwrap() {
            let (u, v) = r.unwrap();
            out.insert(u, v);
        }
    }
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("Usage: league_vs_mentals <sim00.db> <sim60.db>");
        std::process::exit(1);
    }
    let c0 = Connection::open_with_flags(&args[0], OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let c1 = Connection::open_with_flags(&args[1], OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let det0 = load_det(&c0);

    // Load end CA & end club's comp_rep
    let mut p1: HashMap<i64, (String, i64, i64)> = HashMap::new();
    {
        let mut st = c1.prepare(
            "SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability,
                    COALESCE((SELECT MAX(cp.reputation) FROM team t JOIN competition cp ON cp.competition_uid = t.competition_uid WHERE t.club_uid = ct.club_uid AND t.team_type = 0), 0)
             FROM player pl
             JOIN person p ON p.person_uid = pl.person_uid
             LEFT JOIN contract ct ON ct.person_uid = pl.person_uid",
        )?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)))? {
            let (u, dob, ca, lrep) = r?;
            p1.insert(u, (dob, ca, lrep));
        }
    }

    struct Row {
        ca0: i64,
        pa0: i64,
        ca1: i64,
        lrep0: i64,
        lrep1: i64,
        tf0: i64,
        prof: i64,
        amb: i64,
        det: i64,
    }
    let mut rows = Vec::new();
    {
        let mut st = c0.prepare(
            "SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability, pl.potential_ability,
                    COALESCE(p.professionalism, 0), COALESCE(p.ambition, 0),
                    COALESCE(c.training_facilities, 0),
                    COALESCE((SELECT MAX(cp.reputation) FROM team t JOIN competition cp ON cp.competition_uid = t.competition_uid WHERE t.club_uid = c.club_uid AND t.team_type = 0), 0)
             FROM player pl
             JOIN person p ON p.person_uid = pl.person_uid
             JOIN contract ct ON ct.person_uid = pl.person_uid
             JOIN club c ON c.club_uid = ct.club_uid",
        )?;
        for r in st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, i64>(4)?,
                r.get::<_, i64>(5)?,
                r.get::<_, i64>(6)?,
                r.get::<_, i64>(7)?,
            ))
        })? {
            let (u, dob, ca0, pa0, prof, amb, tf0, lrep0) = r?;
            let Some((dob1, ca1, lrep1)) = p1.get(&u) else { continue };
            if dob != *dob1 || lrep0 <= 0 || prof == 0 { continue };
            let Some(byr) = parse_yr(&dob) else { continue };
            let age = 2026.55 - byr;
            if age < 15.0 || age >= 20.0 || (pa0 - ca0) < 30 { continue; }
            let det = *det0.get(&u).unwrap_or(&10);
            rows.push(Row { ca0, pa0, ca1: *ca1, lrep0, lrep1: *lrep1, tf0, prof, amb, det });
        }
    }

    let tier = |lrep: i64| -> &'static str {
        if lrep < 4500 { "1_Lower (<4500)" }
        else if lrep < 6500 { "2_Mid (4500-6499)" }
        else { "3_Top (6500+)" }
    };
    let mental = |r: &Row| -> &'static str {
        if r.prof >= 14 && r.amb >= 12 && r.det >= 12 { "3_Elite (P>=14,A>=12,D>=12)" }
        else if r.prof <= 8 { "1_LowProf (P<=8)" }
        else { "2_Average" }
    };

    println!("5-YEAR GROWTH (00m -> 60m) FOR YOUNGSTERS (age 15-19, headroom >= 30; n={}):\n", rows.len());
    println!("{:<18} {:<28} {:>5} {:>7} {:>7} {:>8} {:>8} {:>8}", "Start League", "Mentality", "n", "avg_TF", "avg_hr", "avg_dCA", "%hr_cls", "hit<=5");
    println!("{}", "-".repeat(96));

    for t in ["1_Lower (<4500)", "2_Mid (4500-6499)", "3_Top (6500+)"] {
        for m in ["1_LowProf (P<=8)", "2_Average", "3_Elite (P>=14,A>=12,D>=12)"] {
            let sub: Vec<&Row> = rows.iter().filter(|r| tier(r.lrep0) == t && mental(r) == m).collect();
            if sub.is_empty() { continue; }
            let n = sub.len() as f64;
            let avg_tf = sub.iter().map(|r| r.tf0 as f64).sum::<f64>() / n;
            let avg_hr = sub.iter().map(|r| (r.pa0 - r.ca0) as f64).sum::<f64>() / n;
            let avg_d = sub.iter().map(|r| (r.ca1 - r.ca0) as f64).sum::<f64>() / n;
            let pct_cls = 100.0 * avg_d / avg_hr;
            let hit5 = 100.0 * sub.iter().filter(|r| r.pa0 - r.ca1 <= 5).count() as f64 / n;
            println!("{:<18} {:<28} {:>5} {:>7.1} {:>7.1} {:>+8.1} {:>7.1}% {:>7.1}%", t, m, sub.len(), avg_tf, avg_hr, avg_d, pct_cls, hit5);
        }
    }

    // Lower-league Elite-mental split: stayed in lower league (<5000) vs moved up (>=5500)
    println!("\nLOWER-LEAGUE ELITE-MENTAL KIDS (start comp < 4500, P>=14, A>=12, D>=12):");
    let lower_elite: Vec<&Row> = rows.iter().filter(|r| r.lrep0 < 4500 && r.prof >= 14 && r.amb >= 12 && r.det >= 12).collect();
    for (lbl, pred) in [
        ("Stayed in lower league (end comp < 5000)", (|r: &&Row| r.lrep1 > 0 && r.lrep1 < 5000) as fn(&&Row) -> bool),
        ("Moved up to mid/top league (end comp >= 5000)", (|r: &&Row| r.lrep1 >= 5000) as fn(&&Row) -> bool),
    ] {
        let sub: Vec<&Row> = lower_elite.iter().copied().filter(|r| pred(r)).collect();
        if sub.is_empty() { continue; }
        let n = sub.len() as f64;
        let avg_hr = sub.iter().map(|r| (r.pa0 - r.ca0) as f64).sum::<f64>() / n;
        let avg_d = sub.iter().map(|r| (r.ca1 - r.ca0) as f64).sum::<f64>() / n;
        println!("  {:<46} n={:<4} avg_hr={:.1}  avg_5yr_dCA={:+.1}  ({:.1}% of headroom)", lbl, sub.len(), avg_hr, avg_d, 100.0 * avg_d / avg_hr);
    }

    Ok(())
}
