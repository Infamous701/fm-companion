//! Analyze completed permanent transfers (00m -> 12m) to see how club reputation,
//! competition reputation, player reputation, contract status, and wages govern
//! where players actually sign.
//!
//! Usage: transfer_rep <sim0.db> <sim1.db>

use std::collections::HashMap;
use rusqlite::{Connection, OpenFlags};

struct ClubInfo {
    rep: i64,
    comp_rep: i64,
    name: String,
}

struct PlayerState {
    dob: String,
    ca: i64,
    cur_rep: i64,
    club_uid: Option<i64>,
    loan_from: Option<i64>,
    wage: i64,
    listed: bool,
    expires: Option<String>,
}

fn load_clubs(conn: &Connection) -> Result<HashMap<i64, ClubInfo>, Box<dyn std::error::Error>> {
    let mut out = HashMap::new();
    let mut st = conn.prepare(
        "SELECT c.club_uid, c.name,
                COALESCE(MAX(t.reputation), 0),
                COALESCE(MAX(cp.reputation), 0)
         FROM club c
         LEFT JOIN team t ON t.club_uid = c.club_uid AND t.team_type = 0
         LEFT JOIN competition cp ON cp.competition_uid = t.competition_uid
         GROUP BY c.club_uid",
    )?;
    for r in st.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            ClubInfo {
                name: r.get(1)?,
                rep: r.get(2)?,
                comp_rep: r.get(3)?,
            },
        ))
    })? {
        let (id, info) = r?;
        out.insert(id, info);
    }
    Ok(out)
}

fn load_players(conn: &Connection) -> Result<HashMap<i64, PlayerState>, Box<dyn std::error::Error>> {
    let mut out = HashMap::new();
    let mut st = conn.prepare(
        "SELECT pl.person_uid, COALESCE(p.birth_date,''), pl.current_ability,
                COALESCE(pl.current_reputation, 0),
                ct.club_uid, ct.loan_from_club_uid, COALESCE(ct.weekly_wage, 0),
                COALESCE(ct.transfer_listed, 0), ct.expires_on
         FROM player pl
         JOIN person p ON p.person_uid = pl.person_uid
         LEFT JOIN contract ct ON ct.person_uid = pl.person_uid",
    )?;
    for r in st.query_map([], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            PlayerState {
                dob: r.get(1)?,
                ca: r.get(2)?,
                cur_rep: r.get(3)?,
                club_uid: r.get(4)?,
                loan_from: r.get(5)?,
                wage: r.get(6)?,
                listed: r.get::<_, i64>(7)? != 0,
                expires: r.get(8)?,
            },
        ))
    })? {
        let (u, st) = r?;
        out.insert(u, st);
    }
    Ok(out)
}

fn pct(sorted: &[i64], p: f64) -> i64 {
    if sorted.is_empty() { return 0; }
    let idx = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[idx]
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 2 {
        eprintln!("Usage: transfer_rep <sim0.db> <sim1.db>");
        std::process::exit(1);
    }
    let c0 = Connection::open_with_flags(&args[0], OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let c1 = Connection::open_with_flags(&args[1], OpenFlags::SQLITE_OPEN_READ_ONLY)?;

    let clubs0 = load_clubs(&c0)?;
    let clubs1 = load_clubs(&c1)?;
    let p0 = load_players(&c0)?;
    let p1 = load_players(&c1)?;

    // Track permanent transfers: club changed, not currently on loan at either end
    struct Move {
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

    let mut moves = Vec::new();
    for (uid, s0) in &p0 {
        let Some(s1) = p1.get(uid) else { continue };
        if s0.dob != s1.dob { continue; }
        // Exclude loans at either end so we look at true permanent signings
        if s0.loan_from.is_some() || s1.loan_from.is_some() { continue; }
        let Some(new_cid) = s1.club_uid else { continue };
        if s0.club_uid == Some(new_cid) { continue; }
        let Some(new_club) = clubs1.get(&new_cid) else { continue };
        if new_club.rep <= 0 { continue; }

        let (old_crep, old_lrep, was_free) = match s0.club_uid.and_then(|id| clubs0.get(&id)) {
            Some(c) if c.rep > 0 => (c.rep, c.comp_rep, false),
            _ => (0, 0, true),
        };
        let expiring = s0
            .expires
            .as_deref()
            .map(|e| e <= "2027-07-20")
            .unwrap_or(false);

        moves.push(Move {
            ca: s0.ca,
            prep: s0.cur_rep,
            old_crep,
            new_crep: new_club.rep,
            old_lrep,
            new_lrep: new_club.comp_rep,
            wage0: s0.wage,
            wage1: s1.wage,
            was_free,
            was_listed: s0.listed,
            expiring,
        });
    }

    let _ = clubs0.values().next().map(|c| &c.name);
    println!("Total permanent signings (00m -> 12m, non-loan): {}\n", moves.len());

    // 1. Dest club rep minus player current_reputation, by transfer category
    let show_group = |label: &str, filter: &dyn Fn(&Move) -> bool| {
        let sub: Vec<&Move> = moves.iter().filter(|m| filter(m)).collect();
        if sub.is_empty() { return; }
        let mut d_prep: Vec<i64> = sub.iter().map(|m| m.new_crep - m.prep).collect();
        d_prep.sort_unstable();
        let mut d_crep: Vec<i64> = sub.iter().filter(|m| !m.was_free).map(|m| m.new_crep - m.old_crep).collect();
        d_crep.sort_unstable();
        let mut d_lrep: Vec<i64> = sub.iter().filter(|m| !m.was_free && m.old_lrep > 0 && m.new_lrep > 0).map(|m| m.new_lrep - m.old_lrep).collect();
        d_lrep.sort_unstable();

        let pct_step_up_club = if !d_crep.is_empty() {
            100.0 * d_crep.iter().filter(|&&x| x >= 0).count() as f64 / d_crep.len() as f64
        } else { 0.0 };
        let pct_drop_gt1000 = 100.0 * d_prep.iter().filter(|&&x| x < -1000).count() as f64 / d_prep.len() as f64;

        println!("{}", label);
        println!(
            "  n={:<5} | (newClubRep - playerRep): p05={:+}  p10={:+}  p25={:+}  p50={:+}  p75={:+}  (drop>1000: {:.1}%)",
            sub.len(),
            pct(&d_prep, 0.05), pct(&d_prep, 0.10), pct(&d_prep, 0.25), pct(&d_prep, 0.50), pct(&d_prep, 0.75),
            pct_drop_gt1000
        );
        if !d_crep.is_empty() {
            println!(
                "          | (newClubRep - oldClubRep): p10={:+}  p25={:+}  p50={:+}  p75={:+}  (step-up/same: {:.1}%)",
                pct(&d_crep, 0.10), pct(&d_crep, 0.25), pct(&d_crep, 0.50), pct(&d_crep, 0.75),
                pct_step_up_club
            );
        }
        if !d_lrep.is_empty() {
            println!(
                "          | (newCompRep - oldCompRep): p10={:+}  p25={:+}  p50={:+}  p75={:+}",
                pct(&d_lrep, 0.10), pct(&d_lrep, 0.25), pct(&d_lrep, 0.50), pct(&d_lrep, 0.75)
            );
        }
    };

    show_group("ALL PERMANENT SIGNINGS (CA >= 120, top/2nd-tier players)", &|m| m.ca >= 120);
    show_group("  -> Under contract (>1 yr left, NOT listed, CA >= 120)", &|m| m.ca >= 120 && !m.was_free && !m.expiring && !m.was_listed);
    show_group("  -> Transfer listed (CA >= 120)", &|m| m.ca >= 120 && !m.was_free && m.was_listed);
    show_group("  -> Expiring contract (<=1 yr left, CA >= 120)", &|m| m.ca >= 120 && !m.was_free && m.expiring);
    show_group("  -> Free agents at start (CA >= 120)", &|m| m.ca >= 120 && m.was_free);

    // Check wage multiplier when players DO drop > 500 club rep vs step up
    let mut drop_w = Vec::new();
    let mut up_w = Vec::new();
    for m in &moves {
        if m.ca >= 120 && !m.was_free && m.wage0 > 0 && m.wage1 > 0 {
            let ratio = (m.wage1 as f64 / m.wage0 as f64 * 100.0).round() as i64; // percent of old wage
            if m.new_crep - m.old_crep < -500 {
                drop_w.push(ratio);
            } else if m.new_crep - m.old_crep > 500 {
                up_w.push(ratio);
            }
        }
    }
    drop_w.sort_unstable();
    up_w.sort_unstable();
    println!("\nWAGE RATIO (new_wage / old_wage %) FOR CA >= 120 TRANSFERS:");
    println!("  Dropped >500 club rep (n={}): p25={}%  p50={}%  p75={}%", drop_w.len(), pct(&drop_w, 0.25), pct(&drop_w, 0.50), pct(&drop_w, 0.75));
    println!("  Gained  >500 club rep (n={}): p25={}%  p50={}%  p75={}%", up_w.len(), pct(&up_w, 0.25), pct(&up_w, 0.50), pct(&up_w, 0.75));

    // Also check by Player CA tier: what club rep band do they sign for?
    println!("\nDESTINATION CLUB REPUTATION BY PLAYER CA TIER (contracted non-expiring signings):");
    for &(label, lo, hi) in &[
        ("CA 100-119", 100, 119),
        ("CA 120-134", 120, 134),
        ("CA 135-149", 135, 149),
        ("CA 150-164", 150, 164),
        ("CA 165+", 165, 200),
    ] {
        let mut creps: Vec<i64> = moves
            .iter()
            .filter(|m| !m.was_free && !m.expiring && m.ca >= lo && m.ca <= hi)
            .map(|m| m.new_crep)
            .collect();
        creps.sort_unstable();
        if creps.is_empty() { continue; }
        println!(
            "  {:<12} n={:<4} | dest club rep: p05={:<4} p10={:<4} p25={:<4} p50={:<4} p75={:<4}",
            label, creps.len(), pct(&creps, 0.05), pct(&creps, 0.10), pct(&creps, 0.25), pct(&creps, 0.50), pct(&creps, 0.75)
        );
    }

    Ok(())
}
