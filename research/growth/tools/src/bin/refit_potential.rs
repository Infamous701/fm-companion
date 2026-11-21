//! Benchmark current models/fm27-potential.json vs a 10-season same-save refit (00m..120m).
//! Uses the exact same JSON schema and two-step projection algorithm as fm-store::potential.
//!
//! Usage: refit_potential <models/fm27-potential.json> <research/growth>

use std::collections::{HashMap, HashSet};
use rusqlite::{Connection, OpenFlags};

const MIN_V: f64 = 1.0;
const MAX_V: f64 = 20.0;
const CA_TOL: f64 = 0.05;
const CA_ROUNDS: usize = 30;
const CA_MIN_W: f64 = 0.05;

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

struct ModelData {
    groups: HashMap<String, String>,
    fixed: HashSet<String>,
    max_change: f64,
    age_min: f64,
    age_max: f64,
    proj_w: HashMap<String, HashMap<String, Vec<f64>>>,
    ca_attrs: HashMap<String, Vec<String>>,
    ca_w: HashMap<String, Vec<f64>>,
}

fn load_model(path: &str) -> Result<ModelData, Box<dyn std::error::Error>> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let groups: HashMap<String, String> = serde_json::from_value(v["groups"].clone())?;
    let fixed_v: Vec<String> = serde_json::from_value(v["fixed"].clone())?;
    let fixed: HashSet<String> = fixed_v.into_iter().collect();
    let max_change = v["projection"]["limits"]["max_change"].as_f64().unwrap_or(40.0);
    let age_min = v["projection"]["limits"]["age_min"].as_f64().unwrap_or(15.0);
    let age_max = v["projection"]["limits"]["age_max"].as_f64().unwrap_or(24.0);
    let proj_w: HashMap<String, HashMap<String, Vec<f64>>> = serde_json::from_value(v["projection"]["weights"].clone())?;
    let ca_attrs: HashMap<String, Vec<String>> = serde_json::from_value(v["ca"]["attributes"].clone())?;
    let ca_w: HashMap<String, Vec<f64>> = serde_json::from_value(v["ca"]["weights"].clone())?;
    Ok(ModelData { groups, fixed, max_change, age_min, age_max, proj_w, ca_attrs, ca_w })
}

fn ca_of(names: &[String], w: &[f64], vals: &HashMap<String, f64>) -> f64 {
    let mut s = w[0];
    for (n, &wi) in names.iter().zip(&w[1..]) {
        s += wi * vals.get(n).copied().unwrap_or(0.0);
    }
    s
}

fn shift_to_ca(
    vals: &mut HashMap<String, f64>,
    target: f64,
    offset: f64,
    names: &[String],
    w: &[f64],
    fixed: &HashSet<String>,
) {
    let movable: Vec<(&str, f64)> = names
        .iter()
        .zip(&w[1..])
        .filter(|(n, wi)| **wi > CA_MIN_W && !fixed.contains(n.as_str()))
        .map(|(n, wi)| (n.as_str(), *wi))
        .collect();
    for _ in 0..CA_ROUNDS {
        let gap = target - (ca_of(names, w, vals) + offset);
        if gap.abs() < CA_TOL { break; }
        let denom: f64 = movable
            .iter()
            .filter(|(n, _)| {
                let v = vals[*n];
                if gap > 0.0 { v < MAX_V } else { v > MIN_V }
            })
            .map(|(_, wi)| wi * wi)
            .sum();
        if denom == 0.0 { break; }
        let step = gap / denom;
        for &(n, wi) in &movable {
            let v = vals.get_mut(n).unwrap();
            *v = (*v + step * wi).clamp(MIN_V, MAX_V);
        }
    }
}

fn project_player(
    m: &ModelData,
    group: &str,
    age_years: f64,
    ca0: f64,
    target: f64,
    cur: &HashMap<String, f64>,
) -> Option<HashMap<String, f64>> {
    let p_attrs = m.proj_w.get(group)?;
    let ca_names = m.ca_attrs.get(group)?;
    let ca_w = m.ca_w.get(group)?;

    let mut m_sum = 0.0;
    let mut m_cnt = 0usize;
    for k in p_attrs.keys() {
        if k != "left_foot" && k != "right_foot" {
            if let Some(&v) = cur.get(k) {
                m_sum += v;
                m_cnt += 1;
            }
        }
    }
    let mean = if m_cnt > 0 { m_sum / m_cnt as f64 } else { 10.0 };

    let d = target - ca0;
    let step_d = d.clamp(-m.max_change, m.max_change);
    let dp = step_d.max(0.0);
    let dn = step_d.min(0.0);
    let eff_age = if d > 0.0 { age_years.clamp(m.age_min, m.age_max) } else { age_years };
    let a_c = eff_age - 20.0;

    let mut out = HashMap::with_capacity(p_attrs.len());
    for (name, w) in p_attrs {
        let a0 = cur.get(name).copied().unwrap_or(mean);
        if m.fixed.contains(name) {
            out.insert(name.clone(), a0);
        } else {
            let x = [
                1.0, a0, mean, a_c, dp, dn,
                dp * a0, dn * a0, dp * mean, dn * mean, dp * a_c, dn * a_c, a0 * a_c,
            ];
            let pred: f64 = x.iter().zip(w).map(|(a, b)| a * b).sum();
            out.insert(name.clone(), pred.clamp(MIN_V, MAX_V));
        }
    }

    let offset = ca0 - ca_of(ca_names, ca_w, cur);
    shift_to_ca(&mut out, ca0 + step_d, offset, ca_names, ca_w, &m.fixed);
    if (step_d - d).abs() > 1e-6 {
        shift_to_ca(&mut out, target, offset, ca_names, ca_w, &m.fixed);
    }
    Some(out)
}

struct PlSnap {
    dob: String,
    age: f64,
    ca: f64,
    pa: f64,
    group: String,
    attrs: HashMap<String, f64>,
}

fn load_snap(path: &str, groups: &HashMap<String, String>) -> Result<HashMap<i64, PlSnap>, Box<dyn std::error::Error>> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let gdate: String = conn.query_row("SELECT COALESCE(game_date,'2026-07-20') FROM scan ORDER BY scan_id DESC LIMIT 1", [], |r| r.get(0))?;
    let ref_yr = parse_yr(&gdate).unwrap_or(2026.55);

    let mut aid_name: HashMap<i64, String> = HashMap::new();
    {
        let mut st = conn.prepare("SELECT attribute_id, name FROM attribute WHERE applies_to='player'")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))? {
            let (id, name) = r?;
            aid_name.insert(id, name);
        }
    }

    let mut out = HashMap::with_capacity(85_000);
    {
        let mut st = conn.prepare(
            "SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability, pl.potential_ability, COALESCE(pl.best_position,'')
             FROM player pl JOIN person p ON p.person_uid = pl.person_uid",
        )?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?, r.get::<_, f64>(3)?, r.get::<_, String>(4)?)))? {
            let (u, dob, ca, pa, pos) = r?;
            let Some(grp) = groups.get(&pos) else { continue };
            let Some(byr) = parse_yr(&dob) else { continue };
            out.insert(u, PlSnap { dob, age: ref_yr - byr, ca, pa, group: grp.clone(), attrs: HashMap::with_capacity(48) });
        }
    }
    {
        let mut st = conn.prepare("SELECT person_uid, attribute_id, value FROM player_attribute")?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, f64>(2)?)))? {
            let (u, aid, val) = r?;
            if let (Some(name), Some(p)) = (aid_name.get(&aid), out.get_mut(&u)) {
                p.attrs.insert(name.clone(), val);
            }
        }
    }
    Ok(out)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("Usage: refit_potential <models/fm27-potential.json> <research/growth>");
        std::process::exit(1);
    }
    let old_m = load_model(&args[0])?;
    let dir = &args[1];

    println!("Loading 5 checkpoints (00m, 24m, 48m, 84m, 120m) ...");
    let labels = ["00m", "24m", "48m", "84m", "120m"];
    let mut snaps = Vec::new();
    for l in labels {
        let m = load_snap(&format!("{dir}/sim-{l}.db"), &old_m.groups)?;
        println!("  sim-{l} -> {} players", m.len());
        snaps.push(m);
    }

    // Build new model with same groups & attribute sets, adding aggression to fixed
    let mut new_fixed = old_m.fixed.clone();
    new_fixed.insert("aggression".to_string());

    // 1. Fit CA formula per group on sim-00m (uid % 5 != 0)
    let mut new_ca_w: HashMap<String, Vec<f64>> = HashMap::new();
    for (grp, names) in &old_m.ca_attrs {
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        for (&u, p) in &snaps[0] {
            if u.rem_euclid(5) == 0 || p.group != *grp { continue; }
            let mut x = Vec::with_capacity(names.len() + 1);
            x.push(1.0);
            for n in names { x.push(p.attrs.get(n).copied().unwrap_or(10.0)); }
            xs.push(x);
            ys.push(p.ca);
        }
        new_ca_w.insert(grp.clone(), fit_ridge(&xs, &ys, 1.0));
    }

    // 2. Fit per-group, per-attribute projection on multi-horizon pairs (0->1, 0->2, 0->3, 0->4, 2->4)
    let mut new_proj_w: HashMap<String, HashMap<String, Vec<f64>>> = HashMap::new();
    let horizons = [(0usize, 1usize), (0, 2), (0, 3), (0, 4), (2, 4)];

    for (grp, attr_map) in &old_m.proj_w {
        let attr_list: Vec<String> = attr_map.keys().cloned().collect();
        let mut xs_by_attr: HashMap<String, Vec<Vec<f64>>> = HashMap::new();
        let mut ys_by_attr: HashMap<String, Vec<f64>> = HashMap::new();
        for a in &attr_list {
            xs_by_attr.insert(a.clone(), Vec::new());
            ys_by_attr.insert(a.clone(), Vec::new());
        }

        for &(i0, i1) in &horizons {
            for (&u, p0) in &snaps[i0] {
                if u.rem_euclid(5) == 0 || p0.group != *grp { continue; }
                let Some(p1) = snaps[i1].get(&u) else { continue };
                if p0.dob != p1.dob { continue; }
                let d = p1.ca - p0.ca;
                if d.abs() > 75.0 { continue; }
                let dp = d.max(0.0);
                let dn = d.min(0.0);
                let a_c = p0.age - 20.0;

                let mut m_sum = 0.0;
                let mut m_cnt = 0usize;
                for k in &attr_list {
                    if k != "left_foot" && k != "right_foot" {
                        if let Some(&v) = p0.attrs.get(k) { m_sum += v; m_cnt += 1; }
                    }
                }
                let mean = if m_cnt > 0 { m_sum / m_cnt as f64 } else { 10.0 };

                for k in &attr_list {
                    if new_fixed.contains(k) { continue; }
                    let (Some(&a0), Some(&a1)) = (p0.attrs.get(k), p1.attrs.get(k)) else { continue };
                    xs_by_attr.get_mut(k).unwrap().push(vec![
                        1.0, a0, mean, a_c, dp, dn,
                        dp * a0, dn * a0, dp * mean, dn * mean, dp * a_c, dn * a_c, a0 * a_c,
                    ]);
                    ys_by_attr.get_mut(k).unwrap().push(a1);
                }
            }
        }

        let mut grp_w = HashMap::new();
        for k in &attr_list {
            if new_fixed.contains(k) {
                grp_w.insert(k.clone(), vec![0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]);
            } else {
                let xs = &xs_by_attr[k];
                let ys = &ys_by_attr[k];
                grp_w.insert(k.clone(), fit_ridge(xs, ys, 1.0));
            }
        }
        new_proj_w.insert(grp.clone(), grp_w);
    }

    let new_m = ModelData {
        groups: old_m.groups.clone(),
        fixed: new_fixed.clone(),
        max_change: 65.0,
        age_min: 15.0,
        age_max: 24.0,
        proj_w: new_proj_w,
        ca_attrs: old_m.ca_attrs.clone(),
        ca_w: new_ca_w,
    };

    // Evaluate Old vs New on held-out 20% (uid % 5 == 0) across 00m -> 48m AND 00m -> 120m!
    let eval_cohort = |label: &str, i1: usize, filter: &dyn Fn(&PlSnap, &PlSnap) -> bool| {
        let (mut old_ae, mut new_ae, mut old_w1, mut new_w1, mut cnt, mut players) = (0.0, 0.0, 0usize, 0usize, 0usize, 0usize);
        for (&u, p0) in &snaps[0] {
            if u.rem_euclid(5) != 0 { continue; }
            let Some(p1) = snaps[i1].get(&u) else { continue };
            if p0.dob != p1.dob || !filter(p0, p1) { continue; }
            let (Some(po), Some(pn)) = (
                project_player(&old_m, &p0.group, p0.age, p0.ca, p1.ca, &p0.attrs),
                project_player(&new_m, &p0.group, p0.age, p0.ca, p1.ca, &p0.attrs),
            ) else { continue };
            players += 1;
            for (k, &v_old) in &po {
                let Some(&v_new) = pn.get(k) else { continue };
                let Some(&actual) = p1.attrs.get(k) else { continue };
                let eo = (actual - v_old.round()).abs();
                let en = (actual - v_new.round()).abs();
                old_ae += eo;
                new_ae += en;
                if eo <= 1.0 { old_w1 += 1; }
                if en <= 1.0 { new_w1 += 1; }
                cnt += 1;
            }
        }
        let c = cnt.max(1) as f64;
        println!(
            "  {:<42} n={:<5} | OLD MAE={:.3} (<=1: {:>5.1}%) | NEW MAE={:.3} (<=1: {:>5.1}%) | delta={:+.3}",
            label, players, old_ae / c, 100.0 * old_w1 as f64 / c, new_ae / c, 100.0 * new_w1 as f64 / c, (new_ae - old_ae) / c
        );
    };

    println!("\n=== BENCHMARK: CURRENT fm27-potential.json vs 10-SEASON REFIT (held-out 20% players) ===");
    eval_cohort("4-yr All held-out (00m -> 48m)", 2, &|_, _| true);
    eval_cohort("4-yr Young growers (<=21, +15..39 CA)", 2, &|p0, p1| p0.age <= 21.0 && p1.ca - p0.ca >= 15.0 && p1.ca - p0.ca < 40.0);
    eval_cohort("4-yr Big climbs (<=20, +40+ CA)", 2, &|p0, p1| p0.age <= 20.0 && p1.ca - p0.ca >= 40.0);
    eval_cohort("10-yr Young growers (<=20, +20..39 CA)", 4, &|p0, p1| p0.age <= 20.0 && p1.ca - p0.ca >= 20.0 && p1.ca - p0.ca < 40.0);
    eval_cohort("10-yr Big climbs (<=19, +40+ CA)", 4, &|p0, p1| p0.age <= 19.0 && p1.ca - p0.ca >= 40.0);
    eval_cohort("10-yr Huge climbs (<=18, +55+ CA)", 4, &|p0, p1| p0.age <= 18.0 && p1.ca - p0.ca >= 55.0);
    eval_cohort("10-yr Reached PA (<=2 of PA, +15+ CA)", 4, &|p0, p1| p1.pa - p1.ca <= 2.0 && p1.ca - p0.ca >= 15.0);

    // Export candidate model JSON to research/growth/fm27-potential-10yr.json
    let round4 = |v: &Vec<f64>| -> Vec<f64> { v.iter().map(|x| (x * 10000.0).round() / 10000.0).collect() };
    let mut pw_json = serde_json::Map::new();
    for (g, amap) in &new_m.proj_w {
        let mut gm = serde_json::Map::new();
        for (a, w) in amap {
            gm.insert(a.clone(), serde_json::json!(round4(w)));
        }
        pw_json.insert(g.clone(), serde_json::Value::Object(gm));
    }
    let mut cw_json = serde_json::Map::new();
    for (g, w) in &new_m.ca_w {
        cw_json.insert(g.clone(), serde_json::json!(round4(w)));
    }
    let out_json = serde_json::json!({
        "_note": "Projects a player's attributes to a target CA (normally his PA). Refitted 2026-11-21 on 10 seasons (2026-2036, same-save 00m/24m/48m/84m/120m) of FM27 27.1, using 4/5 of players (uid % 5 != 0) and tested on the held-out 1/5. Locks aggression alongside feet (0.00% change over 10 seasons) and extends regression max_change to 65 CA.",
        "game": "fm27",
        "groups": new_m.groups,
        "fixed": ["left_foot", "right_foot", "aggression"],
        "uncertain": ["determination", "leadership", "jumping_reach"],
        "projection": {
            "features": ["1", "a0", "m", "age", "dp", "dn", "dp*a0", "dn*a0", "dp*m", "dn*m", "dp*age", "dn*age", "a0*age"],
            "weights": pw_json,
            "limits": {
                "max_change": 65.0,
                "age_min": 15.0,
                "age_max": 24.0
            }
        },
        "ca": {
            "attributes": new_m.ca_attrs,
            "weights": cw_json
        }
    });
    let out_path = format!("{dir}/fm27-potential-10yr.json");
    std::fs::write(&out_path, serde_json::to_string_pretty(&out_json)?)?;
    println!("\nWrote candidate model to {}", out_path);

    Ok(())
}
