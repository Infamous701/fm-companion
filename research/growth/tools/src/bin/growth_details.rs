//! Deep-dive analysis on two checkpoint DBs:
//! 1. All player growth levers (Prof, Amb, Det, Inj, TrainFac, YouthFac, ClubRep, GK vs Outfield)
//! 2. Staff attribute growth per +10 CA (global & top jobs) + employed vs unemployed staff growth
//! 3. Any PA changes (sanity check)
//!
//! Usage: cargo run --release -p fm-store --example growth_details -- research/growth/sim-00m.db research/growth/sim-06m.db

use std::collections::HashMap;
use rusqlite::{Connection, OpenFlags};

fn parse_year_frac(date: &str) -> Option<f64> {
    let mut parts = date.split('-');
    let y: f64 = parts.next()?.parse().ok()?;
    let m: f64 = parts.next()?.parse().ok()?;
    let d: f64 = parts.next()?.parse().ok()?;
    Some(y + (m - 1.0) / 12.0 + (d - 1.0) / 365.25)
}

fn load_player_attr(conn: &Connection, name: &str) -> HashMap<i64, i64> {
    let mut out = HashMap::new();
    let aid: Option<i64> = conn
        .query_row(
            "SELECT attribute_id FROM attribute WHERE applies_to='player' AND name=?1",
            [name],
            |r| r.get(0),
        )
        .ok();
    if let Some(id) = aid {
        let mut st = conn
            .prepare("SELECT person_uid, value FROM player_attribute WHERE attribute_id=?1")
            .unwrap();
        for r in st
            .query_map([id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))
            .unwrap()
        {
            let (u, v) = r.unwrap();
            out.insert(u, v);
        }
    }
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("Usage: growth_details <db0> <db1>");
        std::process::exit(1);
    }
    let c0 = Connection::open_with_flags(&args[0], OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let c1 = Connection::open_with_flags(&args[1], OpenFlags::SQLITE_OPEN_READ_ONLY)?;

    let d0: String = c0.query_row("SELECT COALESCE(game_date,'2026-07-20') FROM scan ORDER BY scan_id DESC LIMIT 1", [], |r| r.get(0))?;
    let d1: String = c1.query_row("SELECT COALESCE(game_date,'2027-01-20') FROM scan ORDER BY scan_id DESC LIMIT 1", [], |r| r.get(0))?;
    let ref_yr = parse_year_frac(&d0).unwrap_or(2026.5);
    println!("Comparing {} ({}) -> {} ({})\n", args[0], d0, args[1], d1);

    // --- 1. Player growth levers ---
    let det0 = load_player_attr(&c0, "determination");
    let inj0 = load_player_attr(&c0, "injury_proneness");

    struct P0 {
        name: String,
        age: f64,
        ca: i64,
        pa: i64,
        pos: String,
        prof: i64,
        amb: i64,
        det: i64,
        inj: i64,
        tf: Option<i64>,
        yf: Option<i64>,
        rep: Option<i64>,
    }
    let mut p0_map: HashMap<i64, P0> = HashMap::new();
    {
        let mut st = c0.prepare(
            "SELECT pl.person_uid, p.display_name, p.birth_date, pl.current_ability, pl.potential_ability,
                    COALESCE(pl.best_position,''), COALESCE(p.professionalism,0), COALESCE(p.ambition,0),
                    c.training_facilities, c.youth_facilities,
                    (SELECT MAX(t.reputation) FROM team t WHERE t.club_uid = c.club_uid AND t.team_type = 0)
             FROM player pl
             JOIN person p ON p.person_uid = pl.person_uid
             LEFT JOIN contract ct ON ct.person_uid = pl.person_uid
             LEFT JOIN club c ON c.club_uid = ct.club_uid",
        )?;
        for r in st.query_map([], |r| {
            let uid: i64 = r.get(0)?;
            let dob: Option<String> = r.get(2)?;
            let age = dob.as_deref().and_then(parse_year_frac).map(|b| ref_yr - b).unwrap_or(-1.0);
            Ok((
                uid,
                P0 {
                    name: r.get(1)?,
                    age,
                    ca: r.get(3)?,
                    pa: r.get(4)?,
                    pos: r.get(5)?,
                    prof: r.get(6)?,
                    amb: r.get(7)?,
                    det: *det0.get(&uid).unwrap_or(&0),
                    inj: *inj0.get(&uid).unwrap_or(&0),
                    tf: r.get(8)?,
                    yf: r.get(9)?,
                    rep: r.get(10)?,
                },
            ))
        })? {
            let (u, p) = r?;
            p0_map.insert(u, p);
        }
    }

    let mut p1_map: HashMap<i64, (i64, i64)> = HashMap::new();
    {
        let mut st = c1.prepare("SELECT person_uid, current_ability, potential_ability FROM player")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))? {
            let (u, ca, pa) = r?;
            p1_map.insert(u, (ca, pa));
        }
    }

    // Check any PA changes
    let mut pa_changed = Vec::new();
    let mut young: Vec<(&P0, i64)> = Vec::new();
    for (uid, p0) in &p0_map {
        if let Some(&(ca1, pa1)) = p1_map.get(uid) {
            if p0.pa != pa1 {
                pa_changed.push((uid, &p0.name, p0.pa, pa1, p0.ca, ca1));
            }
            if p0.age >= 16.0 && p0.age < 22.0 && (p0.pa - p0.ca) >= 20 {
                young.push((p0, ca1 - p0.ca));
            }
        }
    }
    println!("PA changes among matched players: {}", pa_changed.len());
    for (uid, name, pa0, pa1, ca0, ca1) in pa_changed.iter().take(10) {
        println!("  uid={} {} PA {} -> {} (CA {} -> {})", uid, name, pa0, pa1, ca0, ca1);
    }

    let bucket = |title: &str, f: &dyn Fn(&P0) -> Option<&'static str>| {
        let mut m: HashMap<&'static str, Vec<i64>> = HashMap::new();
        for &(p0, dca) in &young {
            if let Some(k) = f(p0) {
                m.entry(k).or_default().push(dca);
            }
        }
        println!("\nYOUNG (16-21, headroom>=20) BY {}:", title);
        let mut keys: Vec<&'static str> = m.keys().copied().collect();
        keys.sort();
        for k in keys {
            let v = &m[k];
            let avg = v.iter().sum::<i64>() as f64 / v.len() as f64;
            println!("  {:<18} n={:<6} avg_dCA={:+.2}", k, v.len(), avg);
        }
    };

    bucket("AMBITION", &|p| match p.amb {
        1..=8 => Some("1_Low (1-8)"),
        9..=13 => Some("2_Mid (9-13)"),
        14..=20 => Some("3_High (14-20)"),
        _ => None,
    });
    bucket("DETERMINATION", &|p| match p.det {
        1..=8 => Some("1_Low (1-8)"),
        9..=13 => Some("2_Mid (9-13)"),
        14..=20 => Some("3_High (14-20)"),
        _ => None,
    });
    bucket("INJURY PRONENESS", &|p| match p.inj {
        1..=7 => Some("1_Low (1-7)"),
        8..=13 => Some("2_Mid (8-13)"),
        14..=20 => Some("3_High (14-20)"),
        _ => None,
    });
    bucket("YOUTH FACILITIES", &|p| match p.yf {
        Some(1..=8) => Some("1_Poor (1-8)"),
        Some(9..=14) => Some("2_Mid (9-14)"),
        Some(15..=20) => Some("3_Top (15-20)"),
        _ => None,
    });
    bucket("CLUB REPUTATION", &|p| match p.rep {
        Some(r) if r < 3000 => Some("1_<3000"),
        Some(r) if r < 5500 => Some("2_3000-5499"),
        Some(r) if r < 7500 => Some("3_5500-7499"),
        Some(_) => Some("4_7500+"),
        None => Some("0_Free/None"),
    });
    bucket("GK vs OUTFIELD", &|p| {
        if p.pos == "GK" { Some("1_GK") } else { Some("2_Outfield") }
    });

    // --- 2. Staff employed vs unemployed + staff attribute changes ---
    let mut s0: HashMap<i64, (i64, i64, bool, Option<i64>)> = HashMap::new();
    {
        let mut st = c0.prepare(
            "SELECT s.person_uid, s.current_ability, s.potential_ability,
                    CASE WHEN ct.club_uid IS NOT NULL THEN 1 ELSE 0 END, s.preferred_job
             FROM staff s LEFT JOIN contract ct ON ct.person_uid = s.person_uid",
        )?;
        for r in st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)? == 1,
                r.get::<_, Option<i64>>(4)?,
            ))
        })? {
            let (u, ca, pa, emp, job) = r?;
            s0.insert(u, (ca, pa, emp, job));
        }
    }
    let mut s1: HashMap<i64, (i64, i64)> = HashMap::new();
    {
        let mut st = c1.prepare("SELECT person_uid, current_ability, potential_ability FROM staff")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))? {
            let (u, ca, pa) = r?;
            s1.insert(u, (ca, pa));
        }
    }

    let mut emp_d = Vec::new();
    let mut unemp_d = Vec::new();
    let mut staff_growers: HashMap<i64, i64> = HashMap::new();
    for (&u, &(ca0, pa0, emp, _)) in &s0 {
        if let Some(&(ca1, _)) = s1.get(&u) {
            if pa0 - ca0 >= 5 {
                let d = ca1 - ca0;
                if emp { emp_d.push(d); } else { unemp_d.push(d); }
                if d >= 5 {
                    staff_growers.insert(u, d);
                }
            }
        }
    }
    println!("\nSTAFF GROWTH (headroom >= 5) EMPLOYED vs UNEMPLOYED:");
    let show_s = |label: &str, v: &[i64]| {
        let avg = v.iter().sum::<i64>() as f64 / v.len().max(1) as f64;
        let grew = v.iter().filter(|&&x| x > 0).count() as f64 * 100.0 / v.len().max(1) as f64;
        println!("  {:<14} n={:<6} avg_dCA={:+.2}  grew>0={:.1}%", label, v.len(), avg, grew);
    };
    show_s("Employed", &emp_d);
    show_s("Unemployed", &unemp_d);

    // Staff attribute changes for staff who gained >= 5 CA
    println!("\nSTAFF ATTRIBUTE CHANGES (for {} staff who gained >= 5 CA):", staff_growers.len());
    let load_sa = |conn: &Connection| -> HashMap<(i64, String), i64> {
        let mut out = HashMap::new();
        let mut st = conn.prepare(
            "SELECT sa.person_uid, a.name, sa.value
             FROM staff_attribute sa JOIN attribute a ON a.attribute_id = sa.attribute_id
             WHERE a.applies_to = 'staff'",
        ).unwrap();
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))).unwrap() {
            let (u, n, v) = r.unwrap();
            if staff_growers.contains_key(&u) {
                out.insert((u, n), v);
            }
        }
        out
    };
    let sa0 = load_sa(&c0);
    let sa1 = load_sa(&c1);
    let mut attr_sum: HashMap<String, (f64, usize)> = HashMap::new();
    for ((u, name), v0) in &sa0 {
        if let Some(&v1) = sa1.get(&(*u, name.clone())) {
            let dca = staff_growers[u] as f64;
            let e = attr_sum.entry(name.clone()).or_default();
            // normalize per +10 CA
            e.0 += (v1 - v0) as f64 * (10.0 / dca);
            e.1 += 1;
        }
    }
    let mut rows: Vec<(String, f64)> = attr_sum.into_iter().map(|(k, (s, n))| (k, s / n as f64)).collect();
    rows.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    for (name, per10) in rows.iter().take(22) {
        println!("  {:<26} {:+.2} per +10 CA", name, per10);
    }

    Ok(())
}
