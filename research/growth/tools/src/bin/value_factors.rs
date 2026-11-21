//! Analyze what determines player.value (FM's internal guide_value, in GBP) on sim-00m.db:
//! - Effect of contract years remaining (1yr vs 2yr vs 3yr vs 4+yr) for CA >= 140 players
//! - Effect of transfer-listed status
//! - Standardized regression on log(value) across CA, PA, age, contract years, wage, club rep, league rep, player rep
//!
//! Usage: value_factors <sim.db>

use rusqlite::{Connection, OpenFlags};

fn parse_yr(date: &str) -> Option<f64> {
    let mut it = date.split('-');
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
    let db = std::env::args().nth(1).unwrap_or_else(|| "research/growth/sim-00m.db".to_string());
    let conn = Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let gdate: String = conn.query_row("SELECT COALESCE(game_date,'2026-07-20') FROM scan ORDER BY scan_id DESC LIMIT 1", [], |r| r.get(0))?;
    let ref_yr = parse_yr(&gdate).unwrap_or(2026.55);

    struct Row {
        ca: f64,
        pa: f64,
        age: f64,
        yrs_left: f64,
        wage: f64,
        prep: f64,
        crep: f64,
        lrep: f64,
        listed: f64,
        val: f64,
    }
    let mut rows = Vec::new();
    {
        let mut st = conn.prepare(
            "SELECT pl.current_ability, pl.potential_ability, COALESCE(p.birth_date,''),
                    ct.expires_on, COALESCE(ct.weekly_wage,0),
                    COALESCE(pl.current_reputation,0),
                    COALESCE((SELECT MAX(t.reputation) FROM team t WHERE t.club_uid = c.club_uid AND t.team_type = 0), 0),
                    COALESCE((SELECT MAX(cp.reputation) FROM team t JOIN competition cp ON cp.competition_uid = t.competition_uid WHERE t.club_uid = c.club_uid AND t.team_type = 0), 0),
                    COALESCE(ct.transfer_listed, 0),
                    pl.value
             FROM player pl
             JOIN person p ON p.person_uid = pl.person_uid
             JOIN contract ct ON ct.person_uid = pl.person_uid
             JOIN club c ON c.club_uid = ct.club_uid
             WHERE pl.value IS NOT NULL AND pl.value > 0 AND pl.value < 300000000",
        )?;
        for r in st.query_map([], |r| {
            Ok((
                r.get::<_, f64>(0)?,
                r.get::<_, f64>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
                r.get::<_, f64>(4)?,
                r.get::<_, f64>(5)?,
                r.get::<_, f64>(6)?,
                r.get::<_, f64>(7)?,
                r.get::<_, i64>(8)?,
                r.get::<_, f64>(9)?,
            ))
        })? {
            let (ca, pa, dob, exp, wage, prep, crep, lrep, listed, val) = r?;
            let Some(byr) = parse_yr(&dob) else { continue };
            let Some(eyr) = exp.as_deref().and_then(parse_yr) else { continue };
            let yrs_left = (eyr - ref_yr).clamp(0.0, 6.0);
            if ca >= 110.0 && crep > 0.0 && lrep > 0.0 && wage > 0.0 {
                rows.push(Row {
                    ca,
                    pa,
                    age: ref_yr - byr,
                    yrs_left,
                    wage,
                    prep,
                    crep,
                    lrep,
                    listed: if listed != 0 { 1.0 } else { 0.0 },
                    val,
                });
            }
        }
    }

    // Standardized regression on ln(value)
    let names = [
        "CA",
        "PA",
        "age",
        "contract_years_left",
        "ln(weekly_wage)",
        "player_reputation",
        "club_reputation",
        "league_reputation",
        "transfer_listed",
    ];
    let raw_x: Vec<Vec<f64>> = rows.iter().map(|r| vec![
        r.ca, r.pa, r.age, r.yrs_left, r.wage.ln(), r.prep, r.crep, r.lrep, r.listed
    ]).collect();
    let ys: Vec<f64> = rows.iter().map(|r| r.val.ln()).collect();

    let n = raw_x.len();
    let p = names.len();
    let mut means = vec![0.0; p];
    let mut sds = vec![0.0; p];
    for row in &raw_x { for j in 0..p { means[j] += row[j]; } }
    for j in 0..p { means[j] /= n as f64; }
    for row in &raw_x { for j in 0..p { sds[j] += (row[j] - means[j]).powi(2); } }
    for j in 0..p { sds[j] = (sds[j] / n as f64).sqrt().max(1e-9); }

    let zx: Vec<Vec<f64>> = raw_x.iter().map(|row| {
        let mut z = Vec::with_capacity(p + 1);
        z.push(1.0);
        for j in 0..p { z.push((row[j] - means[j]) / sds[j]); }
        z
    }).collect();
    let w = fit_ridge(&zx, &ys, 1.0);
    let my = ys.iter().sum::<f64>() / n as f64;
    let (mut sse, mut tss) = (0.0, 0.0);
    for (x, &y) in zx.iter().zip(&ys) {
        let pred: f64 = x.iter().zip(&w).map(|(a, b)| a * b).sum();
        sse += (y - pred).powi(2);
        tss += (y - my).powi(2);
    }
    println!("DRIVERS OF guide_value (CA >= 110, excluding Not For Sale; n={}, R2={:.3}):\n", n, 1.0 - sse / tss);
    println!("{:<22} {:>14} {:>18}", "Factor", "ln(val) / +1SD", "Multiplier / +1SD");
    println!("{}", "-".repeat(58));
    let mut items: Vec<(&str, f64)> = (0..p).map(|j| (names[j], w[j + 1])).collect();
    items.sort_by(|a, b| b.1.abs().partial_cmp(&a.1.abs()).unwrap());
    for (k, b) in &items {
        println!("{:<22} {:>+14.3} {:>17.2}x", k, b, b.exp());
    }

    // Raw unstandardized effect of contract_years_left and transfer_listed
    let b_yr = w[4] / sds[3];
    let b_list = w[9] / sds[8];
    println!("\nHolding CA, PA, age, wage & reputations constant:");
    println!("  Each extra year on contract : {:+.1}% value (1yr vs 4yr = {:.0}% discount!)", (b_yr.exp() - 1.0) * 100.0, (1.0 - (-3.0 * b_yr).exp()) * 100.0);
    println!("  Transfer listed             : {:+.1}% value", (b_list.exp() - 1.0) * 100.0);

    // Concrete table for Elite players (CA 145-165, age 22-27) by contract years left
    println!("\nCONCRETE EXAMPLE: Prime Elite Players (CA 145-165, age 22-27, not listed) by Contract Left:");
    for &(lbl, lo, hi) in &[("<= 1 year", 0.0, 1.1), ("1-2 years", 1.1, 2.1), ("2-3 years", 2.1, 3.1), ("3+ years", 3.1, 10.0)] {
        let mut vals: Vec<f64> = rows.iter()
            .filter(|r| r.ca >= 145.0 && r.ca <= 165.0 && r.age >= 22.0 && r.age <= 27.0 && r.listed == 0.0 && r.yrs_left >= lo && r.yrs_left < hi)
            .map(|r| r.val)
            .collect();
        vals.sort_by(|a, b| a.partial_cmp(b).unwrap());
        if vals.is_empty() { continue; }
        let med = vals[vals.len() / 2] / 1e6;
        let avg = vals.iter().sum::<f64>() / vals.len() as f64 / 1e6;
        println!("  {:<12} n={:<4} median=£{:.1}M  avg=£{:.1}M", lbl, vals.len(), med, avg);
    }

    Ok(())
}
