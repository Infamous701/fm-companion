//! Check:
//! 1. Staff growth factors (what drives max staff CA growth over 4 years, 00m -> 48m)
//! 2. Loaned youngsters vs non-loaned youngsters (00m -> 12m -> 24m)
//! 3. Year-1 newgens (12m -> 48m) vs real starting players of same age (15-17)
//!
//! Usage: staff_and_loans <sim00.db> <sim12.db> <sim24.db> <sim48.db>

use std::collections::{HashMap, HashSet};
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
            if f != 0.0 {
                for j in col..=p { a[row][j] -= f * a[col][j]; }
            }
        }
    }
    (0..p).map(|i| a[i][p]).collect()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 4 {
        eprintln!("Usage: staff_and_loans <sim00.db> <sim12.db> <sim24.db> <sim48.db>");
        std::process::exit(1);
    }
    let c00 = Connection::open_with_flags(&args[0], OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let c12 = Connection::open_with_flags(&args[1], OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let c24 = Connection::open_with_flags(&args[2], OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let c48 = Connection::open_with_flags(&args[3], OpenFlags::SQLITE_OPEN_READ_ONLY)?;

    // --- 1. Staff growth factors (00m -> 48m, headroom >= 10) ---
    let mut det_s: HashMap<i64, f64> = HashMap::new();
    if let Ok(aid) = c00.query_row::<i64, _, _>(
        "SELECT attribute_id FROM attribute WHERE applies_to='staff' AND name='determination'",
        [],
        |r| r.get(0),
    ) {
        let mut st = c00.prepare("SELECT person_uid, value FROM staff_attribute WHERE attribute_id=?1")?;
        for r in st.query_map([aid], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?)))? {
            let (u, v) = r?;
            det_s.insert(u, v);
        }
    }

    let mut s48: HashMap<i64, f64> = HashMap::new();
    {
        let mut st = c48.prepare("SELECT person_uid, current_ability FROM staff")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?)))? {
            let (u, ca) = r?;
            s48.insert(u, ca);
        }
    }

    let fnames = [
        "headroom (PA-CA)",
        "age",
        "start_CA",
        "employed",
        "club_reputation",
        "professionalism",
        "ambition",
        "determination",
        "adaptability",
        "loyalty",
    ];
    let mut rx: Vec<Vec<f64>> = Vec::new();
    let mut ry: Vec<f64> = Vec::new();
    {
        let mut st = c00.prepare(
            "SELECT s.person_uid, COALESCE(p.birth_date,''), s.current_ability, s.potential_ability,
                    CASE WHEN ct.club_uid IS NOT NULL THEN 1.0 ELSE 0.0 END,
                    COALESCE((SELECT MAX(t.reputation) FROM team t WHERE t.club_uid = ct.club_uid AND t.team_type = 0), 0),
                    p.professionalism, p.ambition, p.adaptability, p.loyalty
             FROM staff s
             JOIN person p ON p.person_uid = s.person_uid
             LEFT JOIN contract ct ON ct.person_uid = s.person_uid",
        )?;
        for r in st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, f64>(2)?,
                r.get::<_, f64>(3)?,
                r.get::<_, f64>(4)?,
                r.get::<_, f64>(5)?,
                r.get::<_, Option<f64>>(6)?,
                r.get::<_, Option<f64>>(7)?,
                r.get::<_, Option<f64>>(8)?,
                r.get::<_, Option<f64>>(9)?,
            ))
        })? {
            let (u, dob, ca0, pa0, emp, rep, prof, amb, adap, loy) = r?;
            let Some(&ca1) = s48.get(&u) else { continue };
            let Some(byr) = parse_yr(&dob) else { continue };
            let age = 2026.55 - byr;
            let hr = pa0 - ca0;
            if hr < 10.0 || age < 20.0 || age > 65.0 { continue; }
            let (Some(prof), Some(amb), Some(adap), Some(loy)) = (prof, amb, adap, loy) else { continue };
            let det = *det_s.get(&u).unwrap_or(&10.0);
            rx.push(vec![hr, age, ca0, emp, rep, prof, amb, det, adap, loy]);
            ry.push(ca1 - ca0);
        }
    }

    let n = rx.len();
    let p = fnames.len();
    let mut means = vec![0.0; p];
    let mut sds = vec![0.0; p];
    for row in &rx { for j in 0..p { means[j] += row[j]; } }
    for j in 0..p { means[j] /= n as f64; }
    for row in &rx { for j in 0..p { sds[j] += (row[j] - means[j]).powi(2); } }
    for j in 0..p { sds[j] = (sds[j] / n as f64).sqrt().max(1e-9); }
    let zx: Vec<Vec<f64>> = rx.iter().map(|row| {
        let mut z = Vec::with_capacity(p + 1);
        z.push(1.0);
        for j in 0..p { z.push((row[j] - means[j]) / sds[j]); }
        z
    }).collect();
    let w = fit_ridge(&zx, &ry, 1.0);
    let my = ry.iter().sum::<f64>() / n as f64;
    let (mut sse, mut tss) = (0.0, 0.0);
    for (x, &y) in zx.iter().zip(&ry) {
        let pred: f64 = x.iter().zip(&w).map(|(a, b)| a * b).sum();
        sse += (y - pred).powi(2);
        tss += (y - my).powi(2);
    }
    println!("STAFF 4-YEAR GROWTH FACTORS (headroom >= 10, age 20-65; n={}, R2={:.3}):", n, 1.0 - sse / tss);
    let mut items: Vec<(&str, f64)> = (0..p).map(|j| (fnames[j], w[j + 1])).collect();
    items.sort_by(|a, b| b.1.abs().partial_cmp(&a.1.abs()).unwrap());
    for (k, b) in items {
        println!("  {:<20} {:+.2} CA per +1 SD", k, b);
    }

    // --- 2. Loaned vs Stayed Put (18-21yo, headroom >= 20, contracted at 00m, check 00m -> 24m) ---
    let mut p00_uids: HashSet<i64> = HashSet::new();
    let mut p00_young: HashMap<i64, (String, i64, i64, bool)> = HashMap::new();
    {
        let mut st = c00.prepare(
            "SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability, pl.potential_ability,
                    CASE WHEN ct.loan_from_club_uid IS NOT NULL THEN 1 ELSE 0 END
             FROM player pl
             JOIN person p ON p.person_uid = pl.person_uid
             JOIN contract ct ON ct.person_uid = pl.person_uid
             WHERE ct.club_uid IS NOT NULL",
        )?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?, r.get::<_, i64>(4)? == 1)))? {
            let (u, dob, ca, pa, loaned) = r?;
            p00_uids.insert(u);
            if let Some(byr) = parse_yr(&dob) {
                let age = 2026.55 - byr;
                if age >= 18.0 && age < 22.0 && (pa - ca) >= 20 {
                    p00_young.insert(u, (dob, ca, pa, loaned));
                }
            }
        }
    }
    let mut loaned12: HashSet<i64> = HashSet::new();
    {
        let mut st = c12.prepare("SELECT person_uid FROM contract WHERE loan_from_club_uid IS NOT NULL")?;
        for r in st.query_map([], |r| r.get::<_, i64>(0))? { loaned12.insert(r?); }
    }
    let mut p24_ca: HashMap<i64, (String, i64)> = HashMap::new();
    {
        let mut st = c24.prepare("SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability FROM player pl JOIN person p ON p.person_uid = pl.person_uid")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))? {
            let (u, dob, ca) = r?;
            p24_ca.insert(u, (dob, ca));
        }
    }
    let (mut l_sum, mut l_n, mut l_hr) = (0i64, 0usize, 0i64);
    let (mut s_sum, mut s_n, mut s_hr) = (0i64, 0usize, 0i64);
    for (u, (dob0, ca0, pa0, loaned0)) in &p00_young {
        let Some((dob1, ca1)) = p24_ca.get(u) else { continue };
        if dob0 != dob1 { continue; }
        let was_loaned = *loaned0 || loaned12.contains(u);
        if was_loaned {
            l_sum += ca1 - ca0; l_hr += pa0 - ca0; l_n += 1;
        } else {
            s_sum += ca1 - ca0; s_hr += pa0 - ca0; s_n += 1;
        }
    }
    println!("\nLOANED vs NOT LOANED (age 18-21, headroom >= 20, 00m -> 24m):");
    println!("  Loaned (at 00m or 12m): n={:<5} avg_hr={:.1}  avg_dCA={:+.2}", l_n, l_hr as f64 / l_n.max(1) as f64, l_sum as f64 / l_n.max(1) as f64);
    println!("  Not loaned            : n={:<5} avg_hr={:.1}  avg_dCA={:+.2}", s_n, s_hr as f64 / s_n.max(1) as f64, s_sum as f64 / s_n.max(1) as f64);

    // --- 3. Year-1 Newgens (in 12m but NOT 00m, age 15-17 at 12m) vs Real players (in 00m, age 15-17 at 12m) over 12m -> 48m ---
    let mut p48_ca: HashMap<i64, (String, i64)> = HashMap::new();
    {
        let mut st = c48.prepare("SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability FROM player pl JOIN person p ON p.person_uid = pl.person_uid")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)))? {
            let (u, dob, ca) = r?;
            p48_ca.insert(u, (dob, ca));
        }
    }
    let (mut ng_sum, mut ng_hr, mut ng_ca, mut ng_n) = (0i64, 0i64, 0i64, 0usize);
    let (mut rl_sum, mut rl_hr, mut rl_ca, mut rl_n) = (0i64, 0i64, 0i64, 0usize);
    {
        let mut st = c12.prepare("SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability, pl.potential_ability FROM player pl JOIN person p ON p.person_uid = pl.person_uid")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?, r.get::<_, i64>(3)?)))? {
            let (u, dob, ca12, pa12) = r?;
            let Some((dob48, ca48)) = p48_ca.get(&u) else { continue };
            if dob != *dob48 { continue };
            let Some(byr) = parse_yr(&dob) else { continue };
            let age12 = 2027.55 - byr;
            if age12 < 15.0 || age12 >= 18.0 || (pa12 - ca12) < 20 { continue; }
            if !p00_uids.contains(&u) {
                ng_sum += ca48 - ca12; ng_hr += pa12 - ca12; ng_ca += ca12; ng_n += 1;
            } else {
                rl_sum += ca48 - ca12; rl_hr += pa12 - ca12; rl_ca += ca12; rl_n += 1;
            }
        }
    }
    println!("\nYEAR-1 NEWGENS vs REAL PLAYERS (age 15-17 at 12m, headroom >= 20, 3-yr growth 12m -> 48m):");
    println!("  Newgens     : n={:<5} avg_CA12={:.1}  avg_hr={:.1}  avg_3yr_dCA={:+.2}", ng_n, ng_ca as f64 / ng_n.max(1) as f64, ng_hr as f64 / ng_n.max(1) as f64, ng_sum as f64 / ng_n.max(1) as f64);
    println!("  Real players: n={:<5} avg_CA12={:.1}  avg_hr={:.1}  avg_3yr_dCA={:+.2}", rl_n, rl_ca as f64 / rl_n.max(1) as f64, rl_hr as f64 / rl_n.max(1) as f64, rl_sum as f64 / rl_n.max(1) as f64);

    Ok(())
}
