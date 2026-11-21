//! Rank all candidate factors driving young player CA growth (00m -> 24m)
//! by fitting a standardized multiple regression controlling for age, CA, headroom, and GK,
//! plus comparing Top 10% ("rocketship") vs Bottom 10% ("stalled") young growers.
//!
//! Usage: growth_factors <sim0.db> <sim1.db>

use std::collections::HashMap;
use rusqlite::{Connection, OpenFlags};

fn parse_yr(dob: &str) -> Option<f64> {
    let mut it = dob.split('-');
    let y: f64 = it.next()?.parse().ok()?;
    let m: f64 = it.next()?.parse().ok()?;
    let d: f64 = it.next()?.parse().ok()?;
    Some(y + (m - 1.0) / 12.0 + (d - 1.0) / 365.25)
}

fn fit_ridge(xs: &[Vec<f64>], ys: &[f64], lambda: f64) -> Vec<f64> {
    let p = xs[0].len();
    let mut a = vec![vec![0.0_f64; p + 1]; p];
    for (x, &y) in xs.iter().zip(ys) {
        for i in 0..p {
            let xi = x[i];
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
        if i > 0 {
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
        if div.abs() < 1e-12 { continue; }
        for j in col..=p { a[col][j] /= div; }
        for row in 0..p {
            if row == col { continue; }
            let f = a[row][col];
            if f != 0.0 {
                for j in col..=p { a[row][j] -= f * a[col][j]; }
            }
        }
    }
    (0..p).map(|i| a[i][p]).collect()
}

fn load_player_attrs(conn: &Connection, names: &[&str]) -> HashMap<String, HashMap<i64, f64>> {
    let mut out = HashMap::new();
    for &n in names {
        let mut m = HashMap::new();
        let aid: Option<i64> = conn
            .query_row("SELECT attribute_id FROM attribute WHERE applies_to='player' AND name=?1", [n], |r| r.get(0))
            .ok();
        if let Some(id) = aid {
            let mut st = conn.prepare("SELECT person_uid, value FROM player_attribute WHERE attribute_id=?1").unwrap();
            for r in st.query_map([id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?))).unwrap() {
                let (u, v) = r.unwrap();
                m.insert(u, v);
            }
        }
        out.insert(n.to_string(), m);
    }
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("Usage: growth_factors <sim0.db> <sim1.db>");
        std::process::exit(1);
    }
    let c0 = Connection::open_with_flags(&args[0], OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let c1 = Connection::open_with_flags(&args[1], OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let d0: String = c0.query_row("SELECT COALESCE(game_date,'2026-07-20') FROM scan ORDER BY scan_id DESC LIMIT 1", [], |r| r.get(0))?;
    let ref_yr = parse_yr(&d0).unwrap_or(2026.55);

    let extra_names = [
        "determination",
        "injury_proneness",
        "natural_fitness",
        "consistency",
        "important_matches",
        "versatility",
        "work_rate",
    ];
    let attrs = load_player_attrs(&c0, &extra_names);

    // Club first-team avg CA (proxy for squad strength / playing time!)
    let mut club_avg_ca: HashMap<i64, f64> = HashMap::new();
    {
        let mut st = c0.prepare(
            "SELECT ct.club_uid, AVG(pl.current_ability)
             FROM contract ct
             JOIN team t ON t.team_id = ct.team_id AND t.team_type = 0
             JOIN player pl ON pl.person_uid = ct.person_uid
             WHERE ct.club_uid IS NOT NULL
             GROUP BY ct.club_uid",
        )?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?)))? {
            let (cid, avg) = r?;
            club_avg_ca.insert(cid, avg);
        }
    }

    // Load end CA
    let mut p1: HashMap<i64, (String, f64)> = HashMap::new();
    {
        let mut st = c1.prepare("SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability FROM player pl JOIN person p ON p.person_uid = pl.person_uid")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?)))? {
            let (u, dob, ca) = r?;
            p1.insert(u, (dob, ca));
        }
    }

    let feature_names = [
        "age",
        "headroom (PA-CA)",
        "start_CA",
        "is_GK",
        "professionalism",
        "ambition",
        "determination",
        "loyalty",
        "pressure",
        "adaptability",
        "sportsmanship",
        "temperament",
        "controversy",
        "injury_proneness",
        "natural_fitness",
        "consistency",
        "important_matches",
        "versatility",
        "work_rate",
        "training_facilities",
        "youth_facilities",
        "club_reputation",
        "in_first_team",
        "CA_minus_club_avgCA",
    ];

    let mut raw_x: Vec<Vec<f64>> = Vec::new();
    let mut ys: Vec<f64> = Vec::new();

    {
        let mut st = c0.prepare(
            "SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability, pl.potential_ability,
                    COALESCE(pl.best_position,''),
                    p.professionalism, p.ambition, p.loyalty, p.pressure,
                    p.adaptability, p.sportsmanship, p.temperament, p.controversy,
                    ct.club_uid, COALESCE(t.team_type, 99),
                    c.training_facilities, c.youth_facilities,
                    (SELECT MAX(t2.reputation) FROM team t2 WHERE t2.club_uid = c.club_uid AND t2.team_type = 0)
             FROM player pl
             JOIN person p ON p.person_uid = pl.person_uid
             JOIN contract ct ON ct.person_uid = pl.person_uid
             JOIN club c ON c.club_uid = ct.club_uid
             LEFT JOIN team t ON t.team_id = ct.team_id",
        )?;
        for r in st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, f64>(2)?,
                r.get::<_, f64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<f64>>(5)?,
                r.get::<_, Option<f64>>(6)?,
                r.get::<_, Option<f64>>(7)?,
                r.get::<_, Option<f64>>(8)?,
                r.get::<_, Option<f64>>(9)?,
                r.get::<_, Option<f64>>(10)?,
                r.get::<_, Option<f64>>(11)?,
                r.get::<_, Option<f64>>(12)?,
                r.get::<_, i64>(13)?,
                r.get::<_, i64>(14)?,
                r.get::<_, Option<f64>>(15)?,
                r.get::<_, Option<f64>>(16)?,
                r.get::<_, Option<f64>>(17)?,
            ))
        })? {
            let (uid, dob, ca0, pa0, pos, prof, amb, loy, pres, adap, sport, temp, contr, cid, ttype, tf, yf, rep) = r?;
            let Some((dob1, ca1)) = p1.get(&uid) else { continue };
            if dob != *dob1 || dob.is_empty() { continue; }
            let Some(byr) = parse_yr(&dob) else { continue };
            let age = ref_yr - byr;
            let hr = pa0 - ca0;
            // Focus on contracted young players (15-21) with real room to grow (>= 20)
            if age < 15.0 || age >= 22.0 || hr < 20.0 { continue; }
            let (Some(prof), Some(amb), Some(loy), Some(pres), Some(adap), Some(sport), Some(temp), Some(contr)) =
                (prof, amb, loy, pres, adap, sport, temp, contr) else { continue };
            let (Some(tf), Some(yf), Some(rep), Some(&cavg)) = (tf, yf, rep, club_avg_ca.get(&cid)) else { continue };

            let g = |k: &str| *attrs[k].get(&uid).unwrap_or(&10.0);
            raw_x.push(vec![
                age,
                hr,
                ca0,
                if pos == "GK" { 1.0 } else { 0.0 },
                prof,
                amb,
                g("determination"),
                loy,
                pres,
                adap,
                sport,
                temp,
                contr,
                g("injury_proneness"),
                g("natural_fitness"),
                g("consistency"),
                g("important_matches"),
                g("versatility"),
                g("work_rate"),
                tf,
                yf,
                rep,
                if ttype == 0 { 1.0 } else { 0.0 },
                ca0 - cavg,
            ]);
            ys.push(ca1 - ca0);
        }
    }

    let n = raw_x.len();
    let p = feature_names.len();
    let mut means = vec![0.0; p];
    let mut sds = vec![0.0; p];
    for row in &raw_x {
        for j in 0..p { means[j] += row[j]; }
    }
    for j in 0..p { means[j] /= n as f64; }
    for row in &raw_x {
        for j in 0..p { sds[j] += (row[j] - means[j]).powi(2); }
    }
    for j in 0..p { sds[j] = (sds[j] / n as f64).sqrt().max(1e-9); }

    let mut std_x = Vec::with_capacity(n);
    for row in &raw_x {
        let mut z = Vec::with_capacity(p + 1);
        z.push(1.0);
        for j in 0..p {
            z.push((row[j] - means[j]) / sds[j]);
        }
        std_x.push(z);
    }

    let w = fit_ridge(&std_x, &ys, 1.0);

    // Compute R2
    let mean_y = ys.iter().sum::<f64>() / n as f64;
    let (mut sse, mut tss) = (0.0, 0.0);
    for (x, &y) in std_x.iter().zip(&ys) {
        let pred: f64 = x.iter().zip(&w).map(|(a, b)| a * b).sum();
        sse += (y - pred).powi(2);
        tss += (y - mean_y).powi(2);
    }
    println!(
        "STANDARDIZED EFFECT ON 2-YEAR CA GROWTH (age 15-21, headroom >= 20, contracted; n={}, R2={:.3}):\n",
        n,
        1.0 - sse / tss
    );
    println!("{:<24} {:>14} {:>16}", "Factor", "CA per +1 SD", "CA per +5 pts");
    println!("{}", "-".repeat(58));

    let mut items: Vec<(&str, f64, f64)> = (0..p)
        .map(|j| (feature_names[j], w[j + 1], w[j + 1] / sds[j] * 5.0))
        .collect();
    items.sort_by(|a, b| b.1.abs().partial_cmp(&a.1.abs()).unwrap());
    for (name, beta, per5) in &items {
        let per5_str = if matches!(*name, "age" | "headroom (PA-CA)" | "start_CA" | "is_GK" | "in_first_team" | "club_reputation" | "CA_minus_club_avgCA") {
            format!("(SD={:.1})", sds[feature_names.iter().position(|&x| x == *name).unwrap()])
        } else {
            format!("{:+.2} CA", per5)
        };
        println!("{:<24} {:>+14.2} {:>16}", name, beta, per5_str);
    }

    Ok(())
}
