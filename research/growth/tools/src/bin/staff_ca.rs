//! Fit a linear CA formula for FM27 staff (global and per preferred job) on a scan database.
//! Usage: cargo run --release -p fm-store --example staff_ca -- [path/to/db]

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
    "working_with_youngsters",
    "authority",
];

fn job_name(job: Option<i64>) -> &'static str {
    match job {
        Some(0) => "Head Coach",
        Some(1) => "Assistant Manager",
        Some(2) => "Coach",
        Some(3) => "Physio",
        Some(4) => "Scout",
        Some(5) => "Goalkeeper Coach",
        Some(6) => "Fitness Coach",
        Some(7) => "Set Piece Coach",
        Some(8) => "Chairperson",
        Some(9) => "General Manager",
        Some(10) => "Head of Youth Dev",
        Some(11) => "Loan Manager",
        Some(12) => "Performance Analyst",
        Some(13) => "Sports Scientist",
        Some(14) => "Technical Director",
        _ => "Unknown/None",
    }
}

struct Row {
    uid: i64,
    job: Option<i64>,
    ca: f64,
    x: Vec<f64>, // [1.0, attr0, attr1, ...]
}

/// Solve (X^T X + lambda I) w = X^T y via Gaussian elimination with partial pivoting.
fn fit_ridge(rows: &[&Row], lambda: f64) -> Vec<f64> {
    let p = rows[0].x.len();
    let mut a = vec![vec![0.0_f64; p + 1]; p];
    for r in rows {
        for i in 0..p {
            let xi = r.x[i];
            for j in i..p {
                a[i][j] += xi * r.x[j];
            }
            a[i][p] += xi * r.ca;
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
    // Gaussian elimination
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

fn eval(rows: &[&Row], w: &[f64]) -> (f64, f64, f64, f64) {
    let n = rows.len() as f64;
    let mut sum_abs = 0.0;
    let mut sum_sq = 0.0;
    let mut w2 = 0usize;
    let mut w5 = 0usize;
    for r in rows {
        let pred: f64 = r.x.iter().zip(w).map(|(a, b)| a * b).sum();
        let err = (r.ca - pred).abs();
        sum_abs += err;
        sum_sq += err * err;
        if err <= 2.0 {
            w2 += 1;
        }
        if err <= 5.0 {
            w5 += 1;
        }
    }
    (
        sum_abs / n,
        (sum_sq / n).sqrt(),
        100.0 * (w2 as f64) / n,
        100.0 * (w5 as f64) / n,
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let db_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "fm-companion.db".to_string());
    let conn = Connection::open_with_flags(&db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;

    // Map attribute_id -> index in ATTRS
    let mut attr_idx: HashMap<i64, usize> = HashMap::new();
    {
        let mut st = conn.prepare(
            "SELECT attribute_id, name FROM attribute WHERE applies_to = 'staff'",
        )?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
        for r in rows {
            let (id, name) = r?;
            if let Some(pos) = ATTRS.iter().position(|&a| a == name) {
                attr_idx.insert(id, pos);
            }
        }
    }

    // Load staff
    let mut staff_map: HashMap<i64, Row> = HashMap::new();
    {
        let mut st = conn.prepare(
            "SELECT person_uid, preferred_job, current_ability FROM staff",
        )?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, Option<i64>>(1)?,
                r.get::<_, f64>(2)?,
            ))
        })?;
        for r in rows {
            let (uid, job, ca) = r?;
            let mut x = vec![0.0_f64; ATTRS.len() + 1];
            x[0] = 1.0;
            staff_map.insert(uid, Row { uid, job, ca, x });
        }
    }

    // Load staff attributes
    {
        let mut st = conn.prepare("SELECT person_uid, attribute_id, value FROM staff_attribute")?;
        let rows = st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, i64>(1)?,
                r.get::<_, f64>(2)?,
            ))
        })?;
        for r in rows {
            let (uid, aid, val) = r?;
            if let (Some(&idx), Some(row)) = (attr_idx.get(&aid), staff_map.get_mut(&uid)) {
                row.x[idx + 1] = val;
            }
        }
    }

    let all: Vec<Row> = staff_map.into_values().collect();
    let train_all: Vec<&Row> = all.iter().filter(|r| r.uid.rem_euclid(5) != 0).collect();
    let test_all: Vec<&Row> = all.iter().filter(|r| r.uid.rem_euclid(5) == 0).collect();

    let w_global = fit_ridge(&train_all, 1e-4);
    let (mae, rmse, w2, w5) = eval(&test_all, &w_global);
    println!("Database: {} ({} staff; test n={})", db_path, all.len(), test_all.len());
    println!(
        "\nGLOBAL model:  MAE = {:.2} CA | RMSE = {:.2} CA | <=2 CA: {:.1}% | <=5 CA: {:.1}%",
        mae, rmse, w2, w5
    );

    println!(
        "\n{:<22} {:>6} {:>6} {:>6} {:>7} {:>7}  Top weights",
        "Preferred Job", "n_test", "MAE", "RMSE", "<=2CA", "<=5CA"
    );
    println!("{}", "-".repeat(105));

    let mut jobs: Vec<Option<i64>> = (0..=14).map(Some).collect();
    jobs.push(None);

    let mut combined_abs = 0.0;
    let mut combined_sq = 0.0;
    let mut combined_w2 = 0usize;
    let mut combined_w5 = 0usize;
    let mut combined_n = 0usize;

    for job in jobs {
        let tr: Vec<&Row> = train_all.iter().copied().filter(|r| r.job == job).collect();
        let te: Vec<&Row> = test_all.iter().copied().filter(|r| r.job == job).collect();
        if tr.len() < 30 || te.is_empty() {
            continue;
        }
        let w = fit_ridge(&tr, 1e-2);
        let (jmae, jrmse, jw2, jw5) = eval(&te, &w);
        for r in &te {
            let pred: f64 = r.x.iter().zip(&w).map(|(a, b)| a * b).sum();
            let err = (r.ca - pred).abs();
            combined_abs += err;
            combined_sq += err * err;
            if err <= 2.0 {
                combined_w2 += 1;
            }
            if err <= 5.0 {
                combined_w5 += 1;
            }
            combined_n += 1;
        }
        let mut pairs: Vec<(&str, f64)> = ATTRS
            .iter()
            .enumerate()
            .map(|(i, &name)| (name, w[i + 1]))
            .collect();
        pairs.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
        let top: Vec<String> = pairs
            .iter()
            .take(4)
            .map(|(n, v)| format!("{}({:.2})", n, v))
            .collect();
        println!(
            "{:<22} {:>6} {:>6.2} {:>6.2} {:>6.1}% {:>6.1}%  {}",
            job_name(job),
            te.len(),
            jmae,
            jrmse,
            jw2,
            jw5,
            top.join(", ")
        );
    }

    let cn = combined_n as f64;
    println!("{}", "-".repeat(105));
    println!(
        "{:<22} {:>6} {:>6.2} {:>6.2} {:>6.1}% {:>6.1}%",
        "PER-JOB COMBINED",
        combined_n,
        combined_abs / cn,
        (combined_sq / cn).sqrt(),
        100.0 * (combined_w2 as f64) / cn,
        100.0 * (combined_w5 as f64) / cn,
    );

    Ok(())
}
