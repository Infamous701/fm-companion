//! Prototype Player CA Growth Forecast model (baseline vs personality + facilities), tested on 00m -> 24m (or 36m/48m).
//! Usage: forecast_fit <sim0.db> <sim1.db>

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

fn load_attr(conn: &Connection, name: &str) -> HashMap<i64, f64> {
    let mut out = HashMap::new();
    let aid: Option<i64> = conn
        .query_row("SELECT attribute_id FROM attribute WHERE applies_to='player' AND name=?1", [name], |r| r.get(0))
        .ok();
    if let Some(id) = aid {
        let mut st = conn.prepare("SELECT person_uid, value FROM player_attribute WHERE attribute_id=?1").unwrap();
        for r in st.query_map([id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?))).unwrap() {
            let (u, v) = r.unwrap();
            out.insert(u, v);
        }
    }
    out
}

struct Rec {
    uid: i64,
    age: f64,
    ca0: f64,
    hr: f64,
    dca: f64,
    is_gk: f64,
    prof: f64,
    amb: f64,
    det: f64,
    inj: f64,
    tf: f64,
    yf: f64,
    rep: f64,
    free: f64,
}

fn feat_base(r: &Rec) -> Vec<f64> {
    let a = r.age - 19.0;
    vec![1.0, a, a * a, r.hr, r.ca0, a * r.hr, r.is_gk]
}

fn feat_full(r: &Rec) -> Vec<f64> {
    let a = r.age - 19.0;
    vec![
        1.0, a, a * a, r.hr, r.ca0, a * r.hr, r.is_gk,
        r.prof, r.amb, r.det, r.inj, r.tf, r.yf, r.rep / 1000.0, r.free,
        r.prof * r.hr / 50.0,
        r.tf * r.hr / 50.0,
    ]
}

fn eval(rows: &[&Rec], f: fn(&Rec) -> Vec<f64>, w: &[f64]) -> (f64, f64, f64) {
    let n = rows.len() as f64;
    let mut mae = 0.0;
    let mut mse = 0.0;
    let mean_y = rows.iter().map(|r| r.dca).sum::<f64>() / n;
    let mut tss = 0.0;
    for r in rows {
        let x = f(r);
        let pred: f64 = x.iter().zip(w).map(|(a, b)| a * b).sum();
        let pred = pred.min(r.hr);
        let e = r.dca - pred;
        mae += e.abs();
        mse += e * e;
        tss += (r.dca - mean_y).powi(2);
    }
    (mae / n, (mse / n).sqrt(), 1.0 - mse / tss)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("Usage: forecast_fit <sim0.db> <sim1.db>");
        std::process::exit(1);
    }
    let c0 = Connection::open_with_flags(&args[0], OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let c1 = Connection::open_with_flags(&args[1], OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let d0: String = c0.query_row("SELECT COALESCE(game_date,'2026-07-20') FROM scan ORDER BY scan_id DESC LIMIT 1", [], |r| r.get(0))?;
    let d1: String = c1.query_row("SELECT COALESCE(game_date,'2028-07-20') FROM scan ORDER BY scan_id DESC LIMIT 1", [], |r| r.get(0))?;
    let ref_yr = parse_yr(&d0).unwrap_or(2026.55);

    let det0 = load_attr(&c0, "determination");
    let inj0 = load_attr(&c0, "injury_proneness");

    let mut p1: HashMap<i64, (String, f64)> = HashMap::new();
    {
        let mut st = c1.prepare("SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability FROM player pl JOIN person p ON p.person_uid = pl.person_uid")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?)))? {
            let (u, dob, ca) = r?;
            p1.insert(u, (dob, ca));
        }
    }

    let mut recs = Vec::new();
    {
        let mut st = c0.prepare(
            "SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability, pl.potential_ability,
                    COALESCE(pl.best_position,''), COALESCE(p.professionalism,10), COALESCE(p.ambition,10),
                    c.training_facilities, c.youth_facilities,
                    (SELECT MAX(t.reputation) FROM team t WHERE t.club_uid = c.club_uid AND t.team_type = 0),
                    CASE WHEN ct.club_uid IS NULL THEN 1 ELSE 0 END
             FROM player pl
             JOIN person p ON p.person_uid = pl.person_uid
             LEFT JOIN contract ct ON ct.person_uid = pl.person_uid
             LEFT JOIN club c ON c.club_uid = ct.club_uid",
        )?;
        for r in st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, f64>(2)?,
                r.get::<_, f64>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, f64>(5)?,
                r.get::<_, f64>(6)?,
                r.get::<_, Option<f64>>(7)?,
                r.get::<_, Option<f64>>(8)?,
                r.get::<_, Option<f64>>(9)?,
                r.get::<_, i64>(10)?,
            ))
        })? {
            let (uid, dob, ca0, pa0, pos, prof, amb, tf, yf, rep, free) = r?;
            let Some((dob1, ca1)) = p1.get(&uid) else { continue };
            if dob != *dob1 || dob.is_empty() { continue; }
            let Some(byr) = parse_yr(&dob) else { continue };
            let age = ref_yr - byr;
            let hr = pa0 - ca0;
            if age >= 15.0 && age < 24.0 && hr >= 10.0 {
                recs.push(Rec {
                    uid,
                    age,
                    ca0,
                    hr,
                    dca: ca1 - ca0,
                    is_gk: if pos == "GK" { 1.0 } else { 0.0 },
                    prof,
                    amb,
                    det: *det0.get(&uid).unwrap_or(&10.0),
                    inj: *inj0.get(&uid).unwrap_or(&10.0),
                    tf: tf.unwrap_or(8.0),
                    yf: yf.unwrap_or(8.0),
                    rep: rep.unwrap_or(2000.0),
                    free: free as f64,
                });
            }
        }
    }

    let tr: Vec<&Rec> = recs.iter().filter(|r| r.uid.rem_euclid(5) != 0).collect();
    let te: Vec<&Rec> = recs.iter().filter(|r| r.uid.rem_euclid(5) == 0).collect();

    let xb: Vec<Vec<f64>> = tr.iter().map(|r| feat_base(r)).collect();
    let xf: Vec<Vec<f64>> = tr.iter().map(|r| feat_full(r)).collect();
    let ys: Vec<f64> = tr.iter().map(|r| r.dca).collect();

    let wb = fit_ridge(&xb, &ys, 1e-2);
    let wf = fit_ridge(&xf, &ys, 1e-2);

    let (b_mae, b_rmse, b_r2) = eval(&te, feat_base, &wb);
    let (f_mae, f_rmse, f_r2) = eval(&te, feat_full, &wf);

    println!("FORECAST TEST: {} -> {} (young players age 15-23, headroom >= 10; train={} test={})\n", d0, d1, tr.len(), te.len());
    println!("  Baseline (age + headroom + CA + GK):   MAE = {:.2} CA | RMSE = {:.2} CA | R2 = {:.3}", b_mae, b_rmse, b_r2);
    println!("  Full (+ personality + facilities/rep): MAE = {:.2} CA | RMSE = {:.2} CA | R2 = {:.3}", f_mae, f_rmse, f_r2);

    Ok(())
}
