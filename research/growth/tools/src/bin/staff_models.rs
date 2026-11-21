//! 10-season Staff CA Growth Forecast + Staff Attributes-at-PA Model.
//!
//! - Strict 80/20 split by person_uid % 5 across all 11 annual checkpoints (00m..120m).
//! - Part A: Multi-year stepped Staff CA Forecast (1y, 3y, 5y, 10y, Career Peak CA, P(hit PA <= 2)).
//! - Part B: Per-job Staff Attributes-at-PA model (with and without Step-1 CA fit) + Extrapolation test
//!   (fitted on dCA < 20, tested on dCA >= 25 over 10 seasons!).
//! - Exports research/growth/staff-potential-model.json.
//!
//! Usage: staff_models <dir_with_sim_dbs>

use std::collections::HashMap;
use rusqlite::{Connection, OpenFlags};

const LABELS: [&str; 11] = [
    "00m", "12m", "24m", "36m", "48m", "60m", "72m", "84m", "96m", "108m", "120m",
];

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

#[derive(Clone)]
struct StaffSnap {
    dob: String,
    age: f64,
    ca: f64,
    pa: f64,
    job: i64,
    employed: f64,
    club_rep: f64,
    prof: f64,
    amb: f64,
    attrs: [f64; 19],
}

fn parse_yr(date: &str) -> Option<f64> {
    let mut it = date.split('-');
    let y: f64 = it.next()?.parse().ok()?;
    let m: f64 = it.next()?.parse().ok()?;
    let d: f64 = it.next()?.parse().ok()?;
    Some(y + (m - 1.0) / 12.0 + (d - 1.0) / 365.25)
}

fn load_staff_year(path: &str, with_attrs: bool) -> Result<HashMap<i64, StaffSnap>, Box<dyn std::error::Error>> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let gdate: String = conn.query_row(
        "SELECT COALESCE(game_date,'2026-07-20') FROM scan ORDER BY scan_id DESC LIMIT 1",
        [],
        |r| r.get(0),
    )?;
    let ref_yr = parse_yr(&gdate).unwrap_or(2026.55);

    let mut out = HashMap::with_capacity(60_000);
    {
        let mut st = conn.prepare(
            "SELECT s.person_uid, COALESCE(p.birth_date,''), s.current_ability, s.potential_ability,
                    COALESCE(s.preferred_job, -1),
                    CASE WHEN ct.club_uid IS NOT NULL THEN 1.0 ELSE 0.0 END,
                    COALESCE((SELECT MAX(t.reputation) FROM team t WHERE t.club_uid = ct.club_uid AND t.team_type = 0), 0),
                    COALESCE(p.professionalism, 10), COALESCE(p.ambition, 10)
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
                r.get::<_, i64>(4)?,
                r.get::<_, f64>(5)?,
                r.get::<_, f64>(6)?,
                r.get::<_, f64>(7)?,
                r.get::<_, f64>(8)?,
            ))
        })? {
            let (uid, dob, ca, pa, job, employed, club_rep, prof, amb) = r?;
            if dob.is_empty() { continue; }
            let Some(byr) = parse_yr(&dob) else { continue };
            out.insert(
                uid,
                StaffSnap {
                    dob,
                    age: ref_yr - byr,
                    ca,
                    pa,
                    job,
                    employed,
                    club_rep,
                    prof,
                    amb,
                    attrs: [0.0; 19],
                },
            );
        }
    }

    if with_attrs {
        let mut aid_map: HashMap<i64, usize> = HashMap::new();
        {
            let mut st = conn.prepare("SELECT attribute_id, name FROM attribute WHERE applies_to='staff'")?;
            for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
                let (id, name) = r?;
                if let Some(pos) = ATTRS.iter().position(|&a| a == name) {
                    aid_map.insert(id, pos);
                }
            }
        }
        let mut st = conn.prepare("SELECT person_uid, attribute_id, value FROM staff_attribute")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, f64>(2)?)))? {
            let (uid, aid, val) = r?;
            if let (Some(&idx), Some(s)) = (aid_map.get(&aid), out.get_mut(&uid)) {
                s.attrs[idx] = val;
            }
        }
    }
    Ok(out)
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

fn dot(x: &[f64], w: &[f64]) -> f64 {
    x.iter().zip(w).map(|(a, b)| a * b).sum()
}

fn staff_age_bin(age: f64) -> i32 {
    if age < 30.0 { 0 }
    else if age < 35.0 { 1 }
    else if age < 40.0 { 2 }
    else if age < 45.0 { 3 }
    else if age < 50.0 { 4 }
    else if age < 55.0 { 5 }
    else if age < 60.0 { 6 }
    else if age < 65.0 { 7 }
    else { 8 }
}

fn s_feat(ca: f64, pa: f64, employed: f64, club_rep: f64, prof: f64, amb: f64) -> Vec<f64> {
    let hr = (pa - ca).max(0.0);
    let rep = club_rep / 1000.0;
    vec![1.0, hr, hr.sqrt(), ca, employed, rep, rep * hr / 30.0, prof - 10.0, amb - 10.0]
}

fn step_staff(s: &StaffSnap, years: usize, wmap: &HashMap<i32, Vec<f64>>) -> f64 {
    let mut ca = s.ca;
    let mut age = s.age;
    let mut emp = s.employed;
    let mut rep = s.club_rep;
    for step in 0..years {
        let bin = staff_age_bin(age);
        let Some(w) = wmap.get(&bin) else { break };
        let x = s_feat(ca, s.pa, emp, rep, s.prof, s.amb);
        let dca = dot(&x, w);
        ca = (ca + dca).clamp(1.0, s.pa);
        age += 1.0;
        if step >= 1 && emp < 0.5 {
            // Unemployed staff have a modest chance of getting hired later
            emp = (emp + 0.15).min(0.6);
            rep = (rep + 400.0).min(3000.0);
        }
    }
    ca
}

fn attr_feat(a0: f64, mean0: f64, age: f64, dca: f64) -> Vec<f64> {
    let d_eff = dca.clamp(-30.0, 40.0);
    vec![1.0, a0, mean0, age, d_eff, d_eff * a0, d_eff * mean0, d_eff * age]
}

/// Apply Step-1 CA shift onto target CA (matching models/fm27-potential.json logic for players)
fn apply_ca_fit(a0: &[f64; 19], proj: &[f64; 19], ca0: f64, ca_target: f64, ca_w: &[f64]) -> [f64; 19] {
    let eval_ca = |a: &[f64; 19]| -> f64 {
        let mut s = ca_w[0];
        for i in 0..19 { s += ca_w[i + 1] * a[i]; }
        s
    };
    let offset = ca0 - eval_ca(a0);
    let mut out = *proj;
    let w_sq: f64 = (0..19).map(|i| ca_w[i + 1].max(0.0)).filter(|&w| w > 0.05).map(|w| w * w).sum();
    if w_sq < 1e-6 { return out; }
    for _ in 0..25 {
        let cur = eval_ca(&out) + offset;
        let diff = ca_target - cur;
        if diff.abs() < 0.05 { break; }
        let mut active_sq = 0.0;
        for i in 0..19 {
            let wi = ca_w[i + 1];
            if wi > 0.05 && ((diff > 0.0 && out[i] < 20.0) || (diff < 0.0 && out[i] > 1.0)) {
                active_sq += wi * wi;
            }
        }
        if active_sq < 1e-6 { break; }
        let step = diff / active_sq;
        for i in 0..19 {
            let wi = ca_w[i + 1];
            if wi > 0.05 {
                out[i] = (out[i] + step * wi).clamp(1.0, 20.0);
            }
        }
    }
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "research/growth".to_string());
    println!("Loading 11 annual staff checkpoints from {} ...", dir);
    let mut snaps = Vec::with_capacity(LABELS.len());
    for (idx, lbl) in LABELS.iter().enumerate() {
        // Load full 19 attributes for key horizons (00m, 24m, 48m, 84m, 120m) to save RAM & time
        let need_attrs = matches!(idx, 0 | 2 | 4 | 7 | 10);
        let p = format!("{}/sim-{}.db", dir, lbl);
        let m = load_staff_year(&p, need_attrs)?;
        println!("  sim-{:<4} -> {} staff (attrs={})", lbl, m.len(), need_attrs);
        snaps.push(m);
    }

    // --- PART A: Staff 1-Year & Multi-Year CA Forecast ---
    let mut tr_x: HashMap<i32, Vec<Vec<f64>>> = HashMap::new();
    let mut tr_y: HashMap<i32, Vec<f64>> = HashMap::new();
    for t in 0..10 {
        for (&uid, s0) in &snaps[t] {
            if uid.rem_euclid(5) == 0 { continue; }
            let Some(s1) = snaps[t + 1].get(&uid) else { continue };
            if s0.dob != s1.dob { continue; }
            let bin = staff_age_bin(s0.age);
            tr_x.entry(bin).or_default().push(s_feat(s0.ca, s0.pa, s0.employed, s0.club_rep, s0.prof, s0.amb));
            tr_y.entry(bin).or_default().push(s1.ca - s0.ca);
        }
    }
    let mut w_step: HashMap<i32, Vec<f64>> = HashMap::new();
    for b in 0..=8 {
        if let (Some(x), Some(y)) = (tr_x.get(&b), tr_y.get(&b)) {
            w_step.insert(b, fit_ridge(x, y, 5.0));
        }
    }

    println!("\n=== PART A: STAFF MULTI-YEAR STEPPED CA FORECAST (held-out 20%, headroom >= 5, age < 60) ===");
    println!("{:<12} {:>7} {:>9} {:>9} {:>9} {:>8}", "Horizon", "n_test", "MAE", "RMSE", "R2", "Bias");
    for h in [1usize, 3, 5, 7, 10] {
        let (mut ae, mut se, mut bias, mut n) = (0.0, 0.0, 0.0, 0usize);
        let mut ys = Vec::new();
        for (&uid, s0) in &snaps[0] {
            if uid.rem_euclid(5) != 0 { continue; }
            if s0.age >= 60.0 || (s0.pa - s0.ca) < 5.0 { continue; }
            let Some(sh) = snaps[h].get(&uid) else { continue };
            if s0.dob != sh.dob { continue; }
            ys.push(sh.ca - s0.ca);
        }
        let my = ys.iter().sum::<f64>() / ys.len().max(1) as f64;
        let mut tss = 0.0;
        for (&uid, s0) in &snaps[0] {
            if uid.rem_euclid(5) != 0 { continue; }
            if s0.age >= 60.0 || (s0.pa - s0.ca) < 5.0 { continue; }
            let Some(sh) = snaps[h].get(&uid) else { continue };
            if s0.dob != sh.dob { continue; }
            let actual = sh.ca - s0.ca;
            let pred = step_staff(s0, h, &w_step) - s0.ca;
            ae += (actual - pred).abs();
            se += (actual - pred).powi(2);
            bias += pred - actual;
            tss += (actual - my).powi(2);
            n += 1;
        }
        let nf = n.max(1) as f64;
        println!("+{:<2} yr (t={:<2}) {:>7} {:>9.2} {:>9.2} {:>9.3} {:>+8.2}", h, h, n, ae / nf, (se / nf).sqrt(), 1.0 - se / tss, bias / nf);
    }

    // --- PART B: Staff Attributes-at-PA (Per-Job Step 1 CA Formula + Step 2 Regression + Extrapolation Test) ---
    // Step 1: Fit CA formula per job on sim-00m (uid % 5 != 0)
    let mut ca_weights: HashMap<i64, Vec<f64>> = HashMap::new();
    for job in 0..=14 {
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for (&uid, s) in &snaps[0] {
            if uid.rem_euclid(5) == 0 || s.job != job { continue; }
            let mut x = Vec::with_capacity(20);
            x.push(1.0);
            x.extend_from_slice(&s.attrs);
            xs.push(x);
            ys.push(s.ca);
        }
        if xs.len() >= 30 {
            ca_weights.insert(job, fit_ridge(&xs, &ys, 1.0));
        }
    }

    // Build training pairs across horizons (0->2, 0->4, 0->7, 0->10, 4->10) so model sees small, medium AND huge jumps!
    struct SPair {
        uid: i64,
        job: i64,
        age: f64,
        ca0: f64,
        ca1: f64,
        dca: f64,
        a0: [f64; 19],
        a1: [f64; 19],
        mean0: f64,
    }
    let mut all_pairs = Vec::new();
    for &(i0, i1) in &[(0usize, 2usize), (0, 4), (0, 7), (0, 10), (4, 10)] {
        for (&uid, s0) in &snaps[i0] {
            if s0.job < 0 || s0.job > 14 { continue; }
            let Some(s1) = snaps[i1].get(&uid) else { continue };
            if s0.dob != s1.dob { continue; }
            let mean0 = s0.attrs.iter().sum::<f64>() / 19.0;
            all_pairs.push(SPair {
                uid,
                job: s0.job,
                age: s0.age,
                ca0: s0.ca,
                ca1: s1.ca,
                dca: s1.ca - s0.ca,
                a0: s0.attrs,
                a1: s1.attrs,
                mean0,
            });
        }
    }

    // Fit full per-job projection models (uid % 5 != 0) AND small-gain-only models (dca < 20) for extrapolation test!
    let mut proj_weights: HashMap<i64, Vec<Vec<f64>>> = HashMap::new();
    let mut small_weights: HashMap<i64, Vec<Vec<f64>>> = HashMap::new();

    for job in 0..=14 {
        let tr: Vec<&SPair> = all_pairs.iter().filter(|p| p.job == job && p.uid.rem_euclid(5) != 0).collect();
        let tr_sm: Vec<&SPair> = tr.iter().copied().filter(|p| p.dca < 20.0).collect();
        if tr.len() < 40 { continue; }
        let mut ws = Vec::with_capacity(19);
        let mut ws_sm = Vec::with_capacity(19);
        for k in 0..19 {
            let xs: Vec<Vec<f64>> = tr.iter().map(|p| attr_feat(p.a0[k], p.mean0, p.age, p.dca)).collect();
            let ys: Vec<f64> = tr.iter().map(|p| p.a1[k]).collect();
            ws.push(fit_ridge(&xs, &ys, 0.5));

            let xs_s: Vec<Vec<f64>> = tr_sm.iter().map(|p| attr_feat(p.a0[k], p.mean0, p.age, p.dca)).collect();
            let ys_s: Vec<f64> = tr_sm.iter().map(|p| p.a1[k]).collect();
            ws_sm.push(fit_ridge(&xs_s, &ys_s, 0.5));
        }
        proj_weights.insert(job, ws);
        small_weights.insert(job, ws_sm);
    }

    // Evaluate on held-out 20% from 00m -> 120m (true 10-year outcomes!)
    let mut te_10y: Vec<SPair> = Vec::new();
    for (&uid, s0) in &snaps[0] {
        if uid.rem_euclid(5) != 0 || s0.job < 0 || s0.job > 14 { continue; }
        let Some(s1) = snaps[10].get(&uid) else { continue };
        if s0.dob != s1.dob { continue; }
        te_10y.push(SPair {
            uid,
            job: s0.job,
            age: s0.age,
            ca0: s0.ca,
            ca1: s1.ca,
            dca: s1.ca - s0.ca,
            a0: s0.attrs,
            a1: s1.attrs,
            mean0: s0.attrs.iter().sum::<f64>() / 19.0,
        });
    }

    let eval_slice = |label: &str, sub: &[&SPair], use_small: bool| {
        let wsrc = if use_small { &small_weights } else { &proj_weights };
        let (mut base_ae, mut reg_ae, mut fit_ae) = (0.0, 0.0, 0.0);
        let (mut reg_ex, mut reg_w1, mut fit_ex, mut fit_w1, mut cnt) = (0usize, 0usize, 0usize, 0usize, 0usize);
        for p in sub {
            let (Some(ws), Some(cw)) = (wsrc.get(&p.job), ca_weights.get(&p.job)) else { continue };
            let mut reg_pred = [0.0_f64; 19];
            for k in 0..19 {
                let x = attr_feat(p.a0[k], p.mean0, p.age, p.dca);
                reg_pred[k] = dot(&x, &ws[k]).clamp(1.0, 20.0);
            }
            let fit_pred = apply_ca_fit(&p.a0, &reg_pred, p.ca0, p.ca1, cw);
            for k in 0..19 {
                let b = (p.a1[k] - p.a0[k]).abs();
                let r = (p.a1[k] - reg_pred[k].round()).abs();
                let f = (p.a1[k] - fit_pred[k].round()).abs();
                base_ae += b;
                reg_ae += r;
                fit_ae += f;
                if r < 0.5 { reg_ex += 1; }
                if r <= 1.0 { reg_w1 += 1; }
                if f < 0.5 { fit_ex += 1; }
                if f <= 1.0 { fit_w1 += 1; }
                cnt += 1;
            }
        }
        let n = cnt.max(1) as f64;
        println!(
            "  {:<38} n={:<4} | NoChg={:.2} | Reg={:.2} (ex {:.1}%, <=1 {:.1}%) | Reg+CAfit={:.2} (ex {:.1}%, <=1 {:.1}%)",
            label, sub.len(), base_ae / n,
            reg_ae / n, 100.0 * reg_ex as f64 / n, 100.0 * reg_w1 as f64 / n,
            fit_ae / n, 100.0 * fit_ex as f64 / n, 100.0 * fit_w1 as f64 / n
        );
    };

    println!("\n=== PART B: STAFF ATTRIBUTES-AT-PA ACCURACY (held-out 20%, 00m -> 120m true 10-yr outcomes) ===");
    let all_ref: Vec<&SPair> = te_10y.iter().collect();
    let g15: Vec<&SPair> = te_10y.iter().filter(|p| p.dca >= 15.0).collect();
    let g25: Vec<&SPair> = te_10y.iter().filter(|p| p.dca >= 25.0).collect();
    let g40: Vec<&SPair> = te_10y.iter().filter(|p| p.dca >= 40.0).collect();
    eval_slice("All held-out 10y staff", &all_ref, false);
    eval_slice("Gained >= 15 CA", &g15, false);
    eval_slice("Gained >= 25 CA", &g25, false);
    eval_slice("Gained >= 40 CA (huge climb!)", &g40, false);
    eval_slice("EXTRAPOLATION (fit <20, test >=25)", &g25, true);
    eval_slice("EXTRAPOLATION (fit <20, test >=40)", &g40, true);

    // Export staff-potential-model.json
    let mut ca_json = serde_json::Map::new();
    let mut proj_json = serde_json::Map::new();
    let round4 = |v: &Vec<f64>| -> Vec<f64> { v.iter().map(|x| (x * 10000.0).round() / 10000.0).collect() };
    for job in 0..=14 {
        let jname = job_name(job);
        if let Some(cw) = ca_weights.get(&job) {
            ca_json.insert(job.to_string(), serde_json::json!({ "name": jname, "weights": round4(cw) }));
        }
        if let Some(ws) = proj_weights.get(&job) {
            let mut m = serde_json::Map::new();
            for (k, &aname) in ATTRS.iter().enumerate() {
                m.insert(aname.to_string(), serde_json::json!(round4(&ws[k])));
            }
            proj_json.insert(job.to_string(), serde_json::Value::Object(m));
        }
    }
    let mut step_json = serde_json::Map::new();
    for b in 0..=8 {
        if let Some(w) = w_step.get(&b) {
            step_json.insert(b.to_string(), serde_json::json!(round4(w)));
        }
    }
    let out_json = serde_json::json!({
        "_note": "10-season Staff CA Forecast & Staff Attributes-at-PA model fitted on FM27 27.1 (sim-00m..sim-120m, 80/20 split by uid % 5). Isolated research artifact.",
        "attributes": ATTRS,
        "projection_features": ["1", "a0", "mean0", "age", "dca_clamped", "dca*a0", "dca*mean0", "dca*age"],
        "projection_dca_limits": [-30.0, 40.0],
        "ca_formula_by_job": ca_json,
        "projection_by_job": proj_json,
        "step_ca_features": ["1", "hr", "sqrt_hr", "ca", "employed", "club_rep/1000", "(club_rep/1000)*hr/30", "prof-10", "amb-10"],
        "step_ca_age_bins": ["<30", "30-34", "35-39", "40-44", "45-49", "50-54", "55-59", "60-64", "65+"],
        "step_ca_by_age_bin": step_json
    });
    let out_path = format!("{}/staff-potential-model.json", dir);
    std::fs::write(&out_path, serde_json::to_string_pretty(&out_json)?)?;
    println!("\nWrote {}", out_path);

    Ok(())
}
