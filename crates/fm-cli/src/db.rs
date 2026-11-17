//! `fm-cli db`: read the database back (no game needed). Prints the latest scan and, for each
//! person asked for, what was stored, through the same views the UI will use. Read-only.

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use fm_store::Store;
use rusqlite::{params, OptionalExtension};

#[derive(clap::Args)]
pub struct Args {
    /// Database file to read.
    #[arg(long, default_value = "fm-companion.db")]
    db: PathBuf,

    /// Show the person with this unique ID. Can be repeated.
    #[arg(long)]
    uid: Vec<u32>,

    /// Show people whose display name contains this text (case-insensitive, at most 10).
    #[arg(long)]
    name: Option<String>,

    /// Run a query and print up to 50 rows. The file is opened read-only, so it cannot change.
    #[arg(long)]
    sql: Option<String>,
}

fn run_sql(path: &std::path::Path, sql: &str) -> Result<()> {
    let c = rusqlite::Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut st = c.prepare(sql)?;
    let n = st.column_count();
    let header: Vec<String> = (0..n).map(|i| st.column_name(i).map(String::from)).collect::<rusqlite::Result<_>>()?;
    println!("{}", header.join("\t"));
    let mut rows = st.query([])?;
    let mut shown = 0;
    while let Some(r) = rows.next()? {
        if shown == 50 {
            println!("(more rows not shown)");
            break;
        }
        let cells: Vec<String> = (0..n)
            .map(|i| {
                Ok(match r.get::<_, rusqlite::types::Value>(i)? {
                    rusqlite::types::Value::Null => "NULL".into(),
                    rusqlite::types::Value::Integer(v) => v.to_string(),
                    rusqlite::types::Value::Real(v) => v.to_string(),
                    rusqlite::types::Value::Text(v) => v,
                    rusqlite::types::Value::Blob(v) => format!("<{} bytes>", v.len()),
                })
            })
            .collect::<rusqlite::Result<_>>()?;
        println!("{}", cells.join("\t"));
        shown += 1;
    }
    Ok(())
}

pub fn run(args: &Args) -> Result<()> {
    if !args.db.exists() {
        bail!("{} does not exist; run `fm-cli scan` first", args.db.display());
    }
    if let Some(sql) = &args.sql {
        return run_sql(&args.db, sql);
    }
    let store = Store::open(&args.db).with_context(|| format!("opening {}", args.db.display()))?;
    let c = store.connection();

    let latest = c
        .query_row(
            "SELECT s.scan_id, COALESCE(NULLIF(trim(v.save_name), ''), v.manager_name)
                    || CASE v.cloud WHEN 1 THEN ' (Cloud)' WHEN 0 THEN ' (Local)' ELSE '' END, s.game, s.game_version,
                    s.layout_id, s.layout_verified,
                    s.scanned_at, s.duration_ms, s.player_count, s.staff_count, s.club_count,
                    (SELECT name FROM club WHERE club_uid = s.my_club_uid)
             FROM scan s JOIN save v ON v.save_id = s.save_id ORDER BY s.scan_id DESC LIMIT 1",
            [],
            |r| {
                Ok(format!(
                    "scan {} of \"{}\" ({}), {} {} layout {}{}, at {} UTC, took {:.1}s: {} players, {} staff, {} clubs",
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(11)?.unwrap_or_else(|| "no club".into()),
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    if r.get::<_, bool>(5)? { "" } else { " (UNVERIFIED)" },
                    r.get::<_, String>(6)?,
                    r.get::<_, Option<i64>>(7)?.unwrap_or(0) as f64 / 1000.0,
                    r.get::<_, i64>(8)?,
                    r.get::<_, i64>(9)?,
                    r.get::<_, i64>(10)?,
                ))
            },
        )
        .optional()?;
    println!("latest       {}", latest.as_deref().unwrap_or("no scans yet"));
    let scans: i64 = c.query_row("SELECT COUNT(*) FROM scan", [], |r| r.get(0))?;
    let history: i64 = c.query_row("SELECT COUNT(*) FROM person_snapshot", [], |r| r.get(0))?;
    println!("history      {scans} scans, {history} history rows");

    let mut uids: Vec<u32> = args.uid.clone();
    if let Some(text) = &args.name {
        let mut st = c.prepare(
            "SELECT person_uid FROM person WHERE display_name LIKE '%' || ?1 || '%'
             ORDER BY person_uid LIMIT 10",
        )?;
        let found = st.query_map(params![text], |r| r.get::<_, u32>(0))?;
        for u in found {
            uids.push(u?);
        }
        if uids.is_empty() {
            bail!("nobody's name contains '{text}'");
        }
    }
    for uid in uids {
        show(c, uid)?;
    }
    println!("             (read from the database only; the game is not touched)");
    Ok(())
}

fn show(c: &rusqlite::Connection, uid: u32) -> Result<()> {
    let person = c
        .query_row(
            "SELECT p.display_name, p.kind, p.birth_date, p.is_female, n.name, n.short_name, p.name_is_unique,
                    p.adaptability, p.ambition, p.loyalty, p.pressure, p.professionalism, p.sportsmanship,
                    p.temperament, p.controversy
             FROM person p LEFT JOIN nation n ON n.nation_uid = p.nation_uid WHERE p.person_uid = ?1",
            params![uid],
            |r| {
                let pers: Vec<String> = (7..15)
                    .map(|i| r.get::<_, Option<i64>>(i).map(|v| v.map(|v| v.to_string()).unwrap_or("-".into())))
                    .collect::<rusqlite::Result<_>>()?;
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, bool>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, bool>(6)?,
                    pers,
                ))
            },
        )
        .optional()?;
    let Some((name, kind, born, female, nation, code, unique, pers)) = person else {
        println!("\nuid {uid}: not in the database");
        return Ok(());
    };
    println!("\n{name}   uid {uid}   [{kind}]{}", if unique { "" } else { "   (name shared with someone else)" });
    println!(
        "     {}   born {}   nation {}{}",
        if female { "female" } else { "male" },
        born.as_deref().unwrap_or("unknown"),
        nation.as_deref().unwrap_or("unknown"),
        code.map(|c| format!(" ({c})")).unwrap_or_default()
    );
    println!("     personality (adaptability ambition loyalty pressure professionalism sportsmanship temperament controversy): {}", pers.join(" "));

    let contract = c
        .query_row(
            "SELECT cl.name, co.weekly_wage, co.expires_on, co.squad_number, co.job_type, t.team_type, comp.name,
                    co.transfer_listed, co.not_for_sale, co.release_clause_set
             FROM contract co LEFT JOIN club cl ON cl.club_uid = co.club_uid
             LEFT JOIN team t ON t.team_id = co.team_id LEFT JOIN competition comp ON comp.competition_uid = t.competition_uid
             WHERE co.person_uid = ?1",
            params![uid],
            |r| {
                Ok(format!(
                    "{} (team type {})   division {}   wage {}/week (pounds)   expires {}   squad no {}   job type {}{}{}{}",
                    r.get::<_, Option<String>>(0)?.unwrap_or_else(|| "(no club)".into()),
                    r.get::<_, Option<i64>>(5)?.map(|v| v.to_string()).unwrap_or("-".into()),
                    r.get::<_, Option<String>>(6)?.unwrap_or_else(|| "-".into()),
                    r.get::<_, Option<i64>>(1)?.map(|v| v.to_string()).unwrap_or("-".into()),
                    r.get::<_, Option<String>>(2)?.unwrap_or_else(|| "-".into()),
                    r.get::<_, Option<i64>>(3)?.map(|v| v.to_string()).unwrap_or("-".into()),
                    r.get::<_, Option<i64>>(4)?.map(|v| v.to_string()).unwrap_or("-".into()),
                    if r.get::<_, bool>(7)? { "   transfer listed" } else { "" },
                    if r.get::<_, bool>(8)? { "   not for sale" } else { "" },
                    if r.get::<_, bool>(9)? { "   release clause" } else { "" },
                ))
            },
        )
        .optional()?;
    println!("     contract   {}", contract.as_deref().unwrap_or("none"));

    if kind == "staff" {
        let row = c.query_row(
            "SELECT current_ability, potential_ability, home_reputation, current_reputation, world_reputation, preferred_job
             FROM staff WHERE person_uid = ?1",
            params![uid],
            |r| {
                Ok(format!(
                    "CA {}   PA {}   reputation {} / {} / {}   preferred job index {}",
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Option<i64>>(2)?.unwrap_or(0),
                    r.get::<_, Option<i64>>(3)?.unwrap_or(0),
                    r.get::<_, Option<i64>>(4)?.unwrap_or(0),
                    r.get::<_, Option<i64>>(5)?.map(|v| v.to_string()).unwrap_or("-".into()),
                ))
            },
        )?;
        println!("     {row}");
        print_attributes(c, "SELECT attribute, value FROM v_staff_attribute WHERE person_uid = ?1 ORDER BY attribute", uid)?;
    } else {
        let row = c.query_row(
            "SELECT current_ability, potential_ability, height_cm, best_position, value, morale, left_foot, right_foot
             FROM player WHERE person_uid = ?1",
            params![uid],
            |r| {
                Ok(format!(
                    "CA {}   PA {}   height {}   best position {}   left/right foot {}/{}   value {} (unverified)   morale {} (unverified)",
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Option<i64>>(2)?.map(|v| format!("{v} cm")).unwrap_or("-".into()),
                    r.get::<_, Option<String>>(3)?.unwrap_or("-".into()),
                    r.get::<_, Option<i64>>(6)?.map(|v| v.to_string()).unwrap_or("-".into()),
                    r.get::<_, Option<i64>>(7)?.map(|v| v.to_string()).unwrap_or("-".into()),
                    r.get::<_, Option<i64>>(4)?.map(|v| v.to_string()).unwrap_or("-".into()),
                    r.get::<_, Option<i64>>(5)?.map(|v| v.to_string()).unwrap_or("-".into()),
                ))
            },
        )?;
        println!("     {row}");
        let mut st = c.prepare(
            "SELECT position || ' ' || rating FROM player_position WHERE person_uid = ?1 AND rating >= 10 ORDER BY rating DESC, position",
        )?;
        let pos: Vec<String> = st.query_map(params![uid], |r| r.get(0))?.collect::<rusqlite::Result<_>>()?;
        println!("     positions (10+) {}", pos.join(", "));
        print_attributes(c, "SELECT attribute, value FROM v_player_attribute WHERE person_uid = ?1 ORDER BY attribute", uid)?;
    }
    Ok(())
}

fn print_attributes(c: &rusqlite::Connection, sql: &str, uid: u32) -> Result<()> {
    let mut st = c.prepare(sql)?;
    let attrs: Vec<String> = st
        .query_map(params![uid], |r| Ok(format!("{} {}", r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    println!("     attributes ({}, alphabetical):", attrs.len());
    for line in attrs.chunks(8) {
        println!("       {}", line.join(", "));
    }
    Ok(())
}
