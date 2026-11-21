//! Prototype Staff Attributes-at-PA projection model (per-job regression), tested on 00m -> 24m (or 36m/48m).
//! Compares "no change" baseline vs per-job linear regression on held-out 20% of staff.
//!
//! Usage: staff_project <sim0.db> <sim1.db>

use std::collections::HashMap;
use rusqlite::{Connection, OpenFlags};

const ATTRS: &[&str] = &[
    "coaching_attacking",
    "coaching_defending",
    "coaching_fitness",
    "coaching_possession",
    "coaching_set_pieces",
    "coaching_tactical",
    "coaching_technical",
    "gk_shot_stopping",
    "determination",
    "motivating",
    "people_management",
    "tactical_knowledge",
    "judging_player_ability",
    "judging_player_potential",
    "judging_staff_ability",
    "negotiating",
    "analysing_data",
    "physiotherapy",
    "sports_science",
];

fn job_name(job: i64) -> &'static str {
    match job {
        0 => "Head Coach",
        1 => "Assistant Manager",
        2 => "Coach",
        3 => "Physio",
        4 => "Scout",
        5 => "Goalkeeper Coach",
        6 => "Fitness Coach",
        7 => "Set Piece Coach",
        8 => "Chairperson",
        9 => "General Manager",
        10 => "Head of Youth Dev",
        11 => "Loan Manager",
        12 => "Performance Analyst",
        13 => "Sports Scientist",
        14 => "Technical Director",
        _ => "Other",
    }
}

fn parse_yr(dob: &str) -> Option<f64> {
    let mut it = dob.split('-');
    let y: f64 = it.next()?.parse().ok()?;
    let m: f64 = it.next()?.parse().ok()?;
    let d: f64 = it.next()?.parse().ok()?;
    Some(y + (m - 1.0) / 12.0 + (d - 1.0) / 365.25)
}

/// Solve (X^T X + lambda I) w = X^T y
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
        if div.abs() < 1e-12 {
            continue;
        }
        for j in col..=p {
            a[col][j] /= div;
        }
        for row in 0..p {
            if row == col {
                continue;
            }
            let f = a[row][col];
            if f != 0.0 {
                for j in col..=p {
                    a[row][j] -= f * a[col][j];
                }
            }
        }
    }
    (0..p).map(|i| a[i][p]).collect()
}

struct StaffSnap {
    job: i64,
    age: f64,
    ca: f64,
    attrs: [f64; 19],
}

fn load_staff(path: &str) -> Result<HashMap<i64, StaffSnap>, Box<dyn std::error::Error>> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let gdate: String = conn.query_row(
        "SELECT COALESCE(game_date,'2026-07-20') FROM scan ORDER BY scan_id DESC LIMIT 1",
        [],
        |r| r.get(0),
    )?;
    let ref_yr = parse_yr(&gdate).unwrap_or(2026.55);

    let mut aid_map: HashMap<i64, usize> = HashMap::new();
    {
        let mut st = conn.prepare("SELECT attribute_id, name FROM attribute WHERE applies_to='staff'")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (id, name) = r?;
            if let Some(idx) = ATTRS.iter().position(|&a| a == name) {
                aid_map.insert(id, idx);
            }
        }
    }

    let mut out = HashMap::new();
    {
        let mut st = conn.prepare(
            "SELECT s.person_uid, COALESCE(s.preferred_job, -1), p.birth_date, s.current_ability
             FROM staff s JOIN person p ON p.person_uid = s.person_uid",
        )?;
        for r in st.query_map([], |r| {
            let u: i64 = r.get(0)?;
            let job: i64 = r.get(1)?;
            let dob: Option<String> = r.get(2)?;
            let age = dob.as_deref().and_then(parse_yr).map(|b| ref_yr - b).unwrap_or(40.0);
            let ca: f64 = r.get(3)?;
            Ok((u, job, age, ca))
        })? {
            let (u, job, age, ca) = r?;
            out.insert(u, StaffSnap { job, age, ca, attrs: [0.0; 19] });
        }
    }
    {
        let mut st = conn.prepare("SELECT person_uid, attribute_id, value FROM staff_attribute")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, f64>(2)?)))? {
            let (u, aid, val) = r?;
            if let (Some(&idx), Some(s)) = (aid_map.get(&aid), out.get_mut(&u)) {
                s.attrs[idx] = val;
            }
        }
    }
    Ok(out)
}

fn features(a0: f64, mean0: f64, age: f64, dca: f64) -> Vec<f64> {
    vec![1.0, a0, mean0, age, dca, dca * a0, dca * mean0, dca * age]
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("Usage: staff_project <sim0.db> <sim1.db>");
        std::process::exit(1);
    }
    let s0 = load_staff(&args[0])?;
    let s1 = load_staff(&args[1])?;

    struct Pair {
        uid: i64,
        job: i64,
        age: f64,
        dca: f64,
        a0: [f64; 19],
        a1: [f64; 19],
        mean0: f64,
    }
    let mut pairs = Vec::new();
    for (&uid, p0) in &s0 {
        let Some(p1) = s1.get(&uid) else { continue };
        let mean0 = p0.attrs.iter().sum::<f64>() / 19.0;
        pairs.push(Pair {
            uid,
            job: p0.job,
            age: p0.age,
            dca: p1.ca - p0.ca,
            a0: p0.attrs,
            a1: p1.attrs,
            mean0,
        });
    }

    println!("Matched staff: {}\n", pairs.len());
    println!(
        "{:<22} {:>6} {:>10} {:>10} {:>10} {:>10}",
        "Job", "n_big", "NoChg MAE", "Model MAE", "Exact%", "Within1%"
    );
    println!("{}", "-".repeat(74));

    let (mut all_base, mut all_mod, mut all_exact, mut all_w1, mut all_cnt) = (0.0, 0.0, 0usize, 0usize, 0usize);
    let (mut big_base, mut big_mod, mut big_exact, mut big_w1, mut big_cnt) = (0.0, 0.0, 0usize, 0usize, 0usize);

    for job in 0..=14 {
        let tr: Vec<&Pair> = pairs.iter().filter(|p| p.job == job && p.uid.rem_euclid(5) != 0).collect();
        let te: Vec<&Pair> = pairs.iter().filter(|p| p.job == job && p.uid.rem_euclid(5) == 0).collect();
        if tr.len() < 40 || te.is_empty() {
            continue;
        }
        // Fit 19 attribute models for this job
        let mut weights: Vec<Vec<f64>> = Vec::with_capacity(19);
        for k in 0..19 {
            let xs: Vec<Vec<f64>> = tr.iter().map(|p| features(p.a0[k], p.mean0, p.age, p.dca)).collect();
            let ys: Vec<f64> = tr.iter().map(|p| p.a1[k]).collect();
            weights.push(fit_ridge(&xs, &ys, 1e-2));
        }

        let (mut jb, mut jm, mut jex, mut jw1, mut jn) = (0.0, 0.0, 0usize, 0usize, 0usize);
        let mut n_big_staff = 0usize;
        for p in &te {
            let is_big = p.dca >= 10.0;
            if is_big { n_big_staff += 1; }
            for k in 0..19 {
                let x = features(p.a0[k], p.mean0, p.age, p.dca);
                let pred: f64 = x.iter().zip(&weights[k]).map(|(a, b)| a * b).sum();
                let pred_r = pred.round().clamp(1.0, 20.0);
                let err_b = (p.a1[k] - p.a0[k]).abs();
                let err_m = (p.a1[k] - pred_r).abs();

                all_base += err_b;
                all_mod += err_m;
                if err_m < 0.5 { all_exact += 1; }
                if err_m <= 1.0 { all_w1 += 1; }
                all_cnt += 1;

                if is_big {
                    jb += err_b;
                    jm += err_m;
                    if err_m < 0.5 { jex += 1; }
                    if err_m <= 1.0 { jw1 += 1; }
                    jn += 1;

                    big_base += err_b;
                    big_mod += err_m;
                    if err_m < 0.5 { big_exact += 1; }
                    if err_m <= 1.0 { big_w1 += 1; }
                    big_cnt += 1;
                }
            }
        }
        if jn > 0 {
            let jnf = jn as f64;
            println!(
                "{:<22} {:>6} {:>10.2} {:>10.2} {:>9.1}% {:>9.1}%",
                job_name(job),
                n_big_staff,
                jb / jnf,
                jm / jnf,
                100.0 * jex as f64 / jnf,
                100.0 * jw1 as f64 / jnf
            );
        }
    }

    println!("{}", "-".repeat(74));
    let ac = all_cnt as f64;
    let bc = big_cnt.max(1) as f64;
    println!(
        "{:<22} {:>6} {:>10.2} {:>10.2} {:>9.1}% {:>9.1}%",
        "ALL STAFF (all dCA)",
        all_cnt / 19,
        all_base / ac,
        all_mod / ac,
        100.0 * all_exact as f64 / ac,
        100.0 * all_w1 as f64 / ac
    );
    println!(
        "{:<22} {:>6} {:>10.2} {:>10.2} {:>9.1}% {:>9.1}%",
        "GROWERS (dCA >= 10)",
        big_cnt / 19,
        big_base / bc,
        big_mod / bc,
        100.0 * big_exact as f64 / bc,
        100.0 * big_w1 as f64 / bc
    );

    Ok(())
}
