//! 10-season Pooled Permanent Transfer Analysis (Players & Staff, ~100k+ moves).
//! Pools all 10 annual windows (00m->12m, 12m->24m, ..., 108m->120m) to establish exact
//! club-reputation and league-reputation willingness floors by contract status, CA tier, and age.
//!
//! Usage: transfers_10yr <dir_with_sim_dbs>

use std::collections::HashMap;
use rusqlite::{Connection, OpenFlags};

const LABELS: [&str; 11] = [
    "00m", "12m", "24m", "36m", "48m", "60m", "72m", "84m", "96m", "108m", "120m",
];

struct ClubSnap {
    rep: i64,
    comp_rep: i64,
}

struct PlSnap {
    dob: String,
    age: f64,
    ca: i64,
    prep: i64,
    cid: Option<i64>,
    loan: bool,
    wage: i64,
    listed: bool,
    expiring: bool,
}

struct StSnap {
    dob: String,
    ca: i64,
    srep: i64,
    cid: Option<i64>,
}

fn parse_yr(date: &str) -> Option<f64> {
    let mut it = date.split('-');
    let y: f64 = it.next()?.parse().ok()?;
    let m: f64 = it.next()?.parse().ok()?;
    let d: f64 = it.next()?.parse().ok()?;
    Some(y + (m - 1.0) / 12.0 + (d - 1.0) / 365.25)
}

fn load_snap(path: &str) -> Result<(HashMap<i64, ClubSnap>, HashMap<i64, PlSnap>, HashMap<i64, StSnap>), Box<dyn std::error::Error>> {
    let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let gdate: String = conn.query_row("SELECT COALESCE(game_date,'2026-07-20') FROM scan ORDER BY scan_id DESC LIMIT 1", [], |r| r.get(0))?;
    let ref_yr = parse_yr(&gdate).unwrap_or(2026.55);

    let mut clubs = HashMap::new();
    {
        let mut st = conn.prepare(
            "SELECT c.club_uid,
                    COALESCE(MAX(t.reputation), 0),
                    COALESCE(MAX(cp.reputation), 0)
             FROM club c
             LEFT JOIN team t ON t.club_uid = c.club_uid AND t.team_type = 0
             LEFT JOIN competition cp ON cp.competition_uid = t.competition_uid
             GROUP BY c.club_uid",
        )?;
        for r in st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)))? {
            let (id, rep, comp_rep) = r?;
            clubs.insert(id, ClubSnap { rep, comp_rep });
        }
    }

    let mut players = HashMap::with_capacity(90_000);
    {
        let mut st = conn.prepare(
            "SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability,
                    COALESCE(pl.current_reputation, 0),
                    ct.club_uid, CASE WHEN ct.loan_from_club_uid IS NOT NULL THEN 1 ELSE 0 END,
                    COALESCE(ct.weekly_wage, 0), COALESCE(ct.transfer_listed, 0), ct.expires_on
             FROM player pl
             JOIN person p ON p.person_uid = pl.person_uid
             LEFT JOIN contract ct ON ct.person_uid = pl.person_uid",
        )?;
        for r in st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, Option<i64>>(4)?,
                r.get::<_, i64>(5)? != 0,
                r.get::<_, i64>(6)?,
                r.get::<_, i64>(7)? != 0,
                r.get::<_, Option<String>>(8)?,
            ))
        })? {
            let (u, dob, ca, prep, cid, loan, wage, listed, exp) = r?;
            let age = parse_yr(&dob).map(|b| ref_yr - b).unwrap_or(-1.0);
            let expiring = exp.as_deref().and_then(parse_yr).map(|e| e - ref_yr <= 1.05).unwrap_or(false);
            players.insert(u, PlSnap { dob, age, ca, prep, cid, loan, wage, listed, expiring });
        }
    }

    let mut staff = HashMap::with_capacity(55_000);
    {
        let mut st = conn.prepare(
            "SELECT s.person_uid, COALESCE(p.birth_date,''), s.current_ability,
                    COALESCE(s.current_reputation, 0), ct.club_uid
             FROM staff s
             JOIN person p ON p.person_uid = s.person_uid
             LEFT JOIN contract ct ON ct.person_uid = s.person_uid",
        )?;
        for r in st.query_map([], |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
                r.get::<_, Option<i64>>(4)?,
            ))
        })? {
            let (u, dob, ca, srep, cid) = r?;
            staff.insert(u, StSnap { dob, ca, srep, cid });
        }
    }
    Ok((clubs, players, staff))
}

fn pct(sorted: &[i64], q: f64) -> i64 {
    if sorted.is_empty() { return 0; }
    let idx = ((sorted.len() - 1) as f64 * q).round() as usize;
    sorted[idx]
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).unwrap_or_else(|| "research/growth".to_string());

    struct PMove {
        age: f64,
        ca: i64,
        prep: i64,
        old_crep: i64,
        new_crep: i64,
        old_lrep: i64,
        new_lrep: i64,
        wage0: i64,
        wage1: i64,
        was_free: bool,
        was_listed: bool,
        expiring: bool,
    }
    struct SMove {
        ca: i64,
        srep: i64,
        new_crep: i64,
        was_free: bool,
    }

    let mut pmoves = Vec::new();
    let mut smoves = Vec::new();

    let mut prev = load_snap(&format!("{}/sim-{}.db", dir, LABELS[0]))?;
    for t in 1..LABELS.len() {
        let cur = load_snap(&format!("{}/sim-{}.db", dir, LABELS[t]))?;
        for (uid, s0) in &prev.1 {
            let Some(s1) = cur.1.get(uid) else { continue };
            if s0.dob != s1.dob || s0.loan || s1.loan { continue; }
            let Some(new_cid) = s1.cid else { continue };
            if s0.cid == Some(new_cid) { continue; }
            let Some(nc) = cur.0.get(&new_cid) else { continue };
            if nc.rep <= 0 { continue; }
            let (old_crep, old_lrep, was_free) = match s0.cid.and_then(|id| prev.0.get(&id)) {
                Some(c) if c.rep > 0 => (c.rep, c.comp_rep, false),
                _ => (0, 0, true),
            };
            pmoves.push(PMove {
                age: s0.age,
                ca: s0.ca,
                prep: s0.prep,
                old_crep,
                new_crep: nc.rep,
                old_lrep,
                new_lrep: nc.comp_rep,
                wage0: s0.wage,
                wage1: s1.wage,
                was_free,
                was_listed: s0.listed,
                expiring: s0.expiring,
            });
        }
        for (uid, s0) in &prev.2 {
            let Some(s1) = cur.2.get(uid) else { continue };
            if s0.dob != s1.dob { continue; }
            let Some(new_cid) = s1.cid else { continue };
            if s0.cid == Some(new_cid) { continue; }
            let Some(nc) = cur.0.get(&new_cid) else { continue };
            if nc.rep <= 0 { continue; }
            smoves.push(SMove {
                ca: s0.ca,
                srep: s0.srep,
                new_crep: nc.rep,
                was_free: s0.cid.is_none(),
            });
        }
        prev = cur;
    }

    println!("=== 10-SEASON POOLED TRANSFERS (2026-2036) ===");
    println!("Total permanent player signings: {} | staff signings: {}\n", pmoves.len(), smoves.len());

    let show_p = |label: &str, f: &dyn Fn(&PMove) -> bool| {
        let sub: Vec<&PMove> = pmoves.iter().filter(|m| f(m)).collect();
        if sub.is_empty() { return; }
        let mut d: Vec<i64> = sub.iter().map(|m| m.new_crep - m.prep).collect();
        d.sort_unstable();
        let drop1k = 100.0 * d.iter().filter(|&&x| x < -1000).count() as f64 / d.len() as f64;
        let ge0 = 100.0 * d.iter().filter(|&&x| x >= 0).count() as f64 / d.len() as f64;
        println!(
            "{:<42} n={:<6} | p05={:+6} p10={:+6} p25={:+6} p50={:+6} p75={:+6} | >=0:{:>4.1}%  <-1k:{:>4.1}%",
            label, sub.len(), pct(&d, 0.05), pct(&d, 0.10), pct(&d, 0.25), pct(&d, 0.50), pct(&d, 0.75), ge0, drop1k
        );
    };

    println!("PLAYER (newClubRep - playerCurrentRep) BY CONTRACT STATUS (CA >= 120):");
    show_p("Under contract (>1yr, not listed)", &|m| m.ca >= 120 && !m.was_free && !m.expiring && !m.was_listed);
    show_p("Transfer listed", &|m| m.ca >= 120 && !m.was_free && m.was_listed);
    show_p("Expiring contract (<=1yr)", &|m| m.ca >= 120 && !m.was_free && m.expiring);
    show_p("Free agents", &|m| m.ca >= 120 && m.was_free);

    println!("\nPLAYER (newClubRep - playerCurrentRep) BY AGE (contracted, non-expiring, CA >= 120):");
    show_p("Young (<= 21)", &|m| m.ca >= 120 && !m.was_free && !m.expiring && m.age <= 21.0);
    show_p("Prime (22-28)", &|m| m.ca >= 120 && !m.was_free && !m.expiring && m.age > 21.0 && m.age <= 28.0);
    show_p("Veteran (29+)", &|m| m.ca >= 120 && !m.was_free && !m.expiring && m.age > 28.0);

    println!("\nPLAYER DESTINATION CLUB REP BY CA TIER (contracted, non-expiring):");
    for &(lbl, lo, hi) in &[
        ("CA 100-119", 100, 119),
        ("CA 120-134", 120, 134),
        ("CA 135-149", 135, 149),
        ("CA 150-164", 150, 164),
        ("CA 165+", 165, 200),
    ] {
        let mut r: Vec<i64> = pmoves.iter().filter(|m| !m.was_free && !m.expiring && m.ca >= lo && m.ca <= hi).map(|m| m.new_crep).collect();
        r.sort_unstable();
        println!(
            "  {:<12} n={:<5} | dest club rep: p05={:<4} p10={:<4} p25={:<4} p50={:<4} p75={:<4}",
            lbl, r.len(), pct(&r, 0.05), pct(&r, 0.10), pct(&r, 0.25), pct(&r, 0.50), pct(&r, 0.75)
        );
    }

    println!("\nSTAFF (newClubRep - staffCurrentRep) (CA >= 120):");
    for &(lbl, free) in &[("Contracted staff (poached)", false), ("Free-agent staff", true)] {
        let mut d: Vec<i64> = smoves.iter().filter(|m| m.ca >= 120 && m.was_free == free && m.srep > 0).map(|m| m.new_crep - m.srep).collect();
        d.sort_unstable();
        if d.is_empty() { continue; }
        let drop1k = 100.0 * d.iter().filter(|&&x| x < -1000).count() as f64 / d.len() as f64;
        println!(
            "  {:<28} n={:<5} | p05={:+6} p10={:+6} p25={:+6} p50={:+6} p75={:+6} | <-1k:{:>4.1}%",
            lbl, d.len(), pct(&d, 0.05), pct(&d, 0.10), pct(&d, 0.25), pct(&d, 0.50), pct(&d, 0.75), drop1k
        );
    }

    let _ = pmoves.first().map(|m| (m.old_crep, m.old_lrep, m.new_lrep, m.wage0, m.wage1));
    Ok(())
}
