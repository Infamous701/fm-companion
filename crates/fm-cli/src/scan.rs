//! `fm-cli scan`: read the whole save from the running game and write it to the database
//! (build step 9). Reads the game only; writes only the database, in one transaction.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{bail, Context, Result};
use fm_layout::Layout;
use fm_scan::{classify, collect, collect_candidates, read_clock, Collected, ContractInfo, StaffRecord};
use fm_store::{
    Club, Competition, Contract, Nation, Person, PersonKind, PlayerPart, ScanData, StaffPart, Store, Team,
};

use crate::session::Session;

const CHUNK_BYTES: usize = 1 << 20;
/// The schema's personality columns, in order.
const PERSONALITY: [&str; 8] = [
    "adaptability",
    "ambition",
    "loyalty",
    "pressure",
    "professionalism",
    "sportsmanship",
    "temperament",
    "controversy",
];

#[derive(clap::Args)]
pub struct Args {
    /// Name of the game's process.
    #[arg(long, default_value = "fm.exe")]
    process: String,

    /// Name of the game module.
    #[arg(long, default_value = "game_plugin.dll")]
    module: String,

    /// Directory holding the layout files.
    #[arg(long, default_value = "layouts")]
    layouts: PathBuf,

    /// Database file to write (created if missing).
    #[arg(long, default_value = "fm-companion.db")]
    db: PathBuf,

    /// Name of your manager, which identifies the save. Needed when the game holds more than
    /// one human manager with a job.
    #[arg(long)]
    save: Option<String>,

    /// Abort, writing nothing, if more than this percentage of people cannot be read.
    #[arg(long, default_value_t = 1.0)]
    max_failed_percent: f64,
}

fn secs(t: Instant) -> String {
    format!("{:.1}s", t.elapsed().as_secs_f64())
}

pub fn run(args: &Args) -> Result<()> {
    let total = Instant::now();
    let s = Session::open(&args.process, &args.module, &args.layouts)?;
    let selection = s.selection()?;
    let layout = selection.layout();
    println!(
        "attached     {} (pid {}), {} {}, layout {}{}",
        args.process,
        s.pid,
        s.module.name,
        s.version,
        layout.id,
        if selection.is_exact() { "" } else { " NEAREST, UNVERIFIED" }
    );

    let t = Instant::now();
    let regions = s.data_regions()?;
    let range = s.module.base..s.module.base + s.module.size;
    let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
    let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
    println!("find         {} objects in {} classes  [{}]", cands.total(), classes.len(), secs(t));

    let clock = read_clock(s.mem.as_ref(), layout, &cands, &classes)?;
    match clock.current_iso() {
        Some(d) => println!("date         {d} in game{}", clock.start.and_then(|s| s.iso()).map(|s| format!(" (save started {s})")).unwrap_or_default()),
        None => println!("date         unknown (not stored)"),
    }
    for p in &clock.problems {
        println!("WARNING      {p}");
    }

    let t = Instant::now();
    let c = collect(s.mem.as_ref(), layout, range, &cands, &classes)?;
    let r = &c.report;
    println!(
        "read         {} players, {} staff, {} clubs, {} teams, {} competitions, {} nations  [{}]",
        c.players.len(),
        c.staff.len(),
        c.clubs.len(),
        c.teams.len(),
        c.competitions.len(),
        c.nations.len(),
        secs(t)
    );
    println!("dropped      {} unreadable people, {} staff already listed as players, {} contracts unreadable",
        r.decode_failed, r.duplicate_people, r.contract_failed);
    println!("             clubs: {} of {} club objects kept ({} not club-shaped, {} without id, {} duplicate ids)",
        r.clubs_kept, r.club_objects, r.clubs_not_shaped, r.clubs_without_uid, r.duplicate_club_uids);
    println!("             teams: {} from clubs, {} added from contracts, {} unreadable; {} contracts not placed at a club",
        r.teams_from_clubs, r.teams_from_contracts, r.teams_unreadable, r.contracts_unlinked);
    println!("             {} competitions and {} nations without a name",
        r.competitions_without_name, r.nations_without_name);

    let found = r.players_found + r.staff_found;
    let failed_percent = 100.0 * r.decode_failed as f64 / found.max(1) as f64;
    if failed_percent > args.max_failed_percent {
        bail!(
            "{:.2}% of people could not be read (limit {}%); nothing was written. Try again, perhaps with the game paused.",
            failed_percent,
            args.max_failed_percent
        );
    }

    let (manager, my_club) = choose_save(&c.staff, args.save.as_deref())?;
    println!(
        "save         {manager}{}",
        my_club
            .and_then(|u| c.clubs.iter().find(|k| k.uid == u))
            .map(|k| format!(" ({})", k.name))
            .unwrap_or_default()
    );

    let mut data = to_scan_data(&c, layout, &s.version, selection.is_exact(), &manager, my_club)?;
    data.game_date = clock.current_iso();
    data.duration_ms = Some(total.elapsed().as_millis() as i64);

    let t = Instant::now();
    let mut store = Store::open(&args.db).with_context(|| format!("opening {}", args.db.display()))?;
    let sum = store.write_scan(&data).with_context(|| format!("writing to {}", args.db.display()))?;
    println!(
        "write        scan {} of save {}: {} people ({} players, {} staff), {} clubs, {} teams; {} history rows{}  [{}]",
        sum.scan_id,
        sum.save_id,
        sum.people,
        sum.players,
        sum.staff,
        sum.clubs,
        sum.teams,
        sum.snapshots_written,
        if sum.snapshots_rewound > 0 { format!(", {} later rows removed (rewound save)", sum.snapshots_rewound) } else { String::new() },
        secs(t)
    );
    drop(store);
    println!("database     {} ({:.0} MB)", args.db.display(), db_mb(&args.db));
    println!("total        {}", secs(total));
    println!("             (the game was only read)");
    Ok(())
}

fn db_mb(path: &Path) -> f64 {
    ["", "-wal"]
        .iter()
        .filter_map(|s| std::fs::metadata(format!("{}{s}", path.display())).ok())
        .map(|m| m.len() as f64 / 1_048_576.0)
        .sum()
}

/// The save's manager name and their club. With `wanted`, that name; otherwise the single human
/// manager who has a job.
fn choose_save(
    staff: &[(StaffRecord, Option<ContractInfo>)],
    wanted: Option<&str>,
) -> Result<(String, Option<u32>)> {
    let managers: Vec<&(StaffRecord, Option<ContractInfo>)> =
        staff.iter().filter(|(s, _)| s.kind == "human_manager").collect();
    let club = |m: &(StaffRecord, Option<ContractInfo>)| m.1.as_ref().and_then(|c| c.club_uid);
    let names = || managers.iter().map(|(s, _)| format!("\"{}\"", s.name)).collect::<Vec<_>>().join(", ");

    if let Some(name) = wanted {
        let found = managers.iter().find(|(s, _)| s.name == name);
        if found.is_none() {
            println!("WARNING      no human manager is called \"{name}\" (found {}); the scan is saved under that name without a club", names());
        }
        return Ok((name.to_string(), found.and_then(|m| club(m))));
    }
    let employed: Vec<&&(StaffRecord, Option<ContractInfo>)> =
        managers.iter().filter(|m| club(m).is_some()).collect();
    match employed.as_slice() {
        [one] => Ok((one.0.name.clone(), club(one))),
        _ => bail!(
            "cannot tell which save this is: the human managers are {} and {} of them have a club. Run again with --save \"<your manager's name>\"",
            if managers.is_empty() { "none".to_string() } else { names() },
            employed.len()
        ),
    }
}

/// The highest position rating; the first in the layout's order on a tie. `None` if all are zero.
fn best_position(positions: &[(String, u8)]) -> Option<String> {
    let best = positions.iter().map(|(_, v)| *v).max().filter(|&v| v > 0)?;
    positions.iter().find(|(_, v)| *v == best).map(|(k, _)| k.clone())
}

/// The eight personality values in the schema's order, if all are present.
fn personality(list: &[(String, u8)]) -> Option<[u8; 8]> {
    let mut out = [0u8; 8];
    for (slot, name) in out.iter_mut().zip(PERSONALITY) {
        *slot = list.iter().find(|(k, _)| k == name)?.1;
    }
    Some(out)
}

/// The names of a list, checked to be the same (and in the same order) for everyone.
fn keys<'a, I>(what: &str, lists: I) -> Result<Vec<String>>
where
    I: IntoIterator<Item = Vec<&'a str>>,
{
    let mut first: Option<Vec<&str>> = None;
    for names in lists {
        match &first {
            None => first = Some(names),
            Some(f) if *f == names => {}
            Some(_) => bail!("{what} differ between people; the layout or the decoder is inconsistent"),
        }
    }
    Ok(first.unwrap_or_default().into_iter().map(String::from).collect())
}

fn contract(c: &ContractInfo) -> Contract {
    let flag = |name: &str| c.flags.iter().any(|f| f == name);
    Contract {
        team_key: c.team,
        club_uid: c.club_uid,
        job_type: Some(c.job_type),
        weekly_wage: Some(c.weekly_wage),
        expires_on: c.expires.and_then(|d| d.iso()),
        squad_number: c.squad_number,
        transfer_listed: flag("transfer_listed"),
        listed_by_request: flag("listed_by_request"),
        not_for_sale: flag("not_for_sale"),
        release_clause_set: flag("release_clause_set"),
    }
}

fn to_scan_data(
    c: &Collected,
    layout: &Layout,
    version: &str,
    layout_verified: bool,
    manager: &str,
    my_club: Option<u32>,
) -> Result<ScanData> {
    let player_attribute_keys = keys(
        "player attribute names",
        c.players.iter().map(|(p, _)| p.attributes.iter().map(|a| a.name.as_str()).collect()),
    )?;
    let position_keys = keys(
        "position names",
        c.players.iter().map(|(p, _)| p.positions.iter().map(|(k, _)| k.as_str()).collect()),
    )?;
    let staff_attribute_keys = keys(
        "staff attribute names",
        c.staff.iter().map(|(s, _)| s.attributes.iter().map(|a| a.name.as_str()).collect()),
    )?;

    let mut people = Vec::with_capacity(c.players.len() + c.staff.len());
    for (p, con) in &c.players {
        let attr = |name: &str| p.attributes.iter().find(|a| a.name == name).map(|a| a.value);
        people.push(Person {
            uid: p.uid,
            kind: if p.kind == "player_staff" { PersonKind::PlayerStaff } else { PersonKind::Player },
            first_name: p.names.first.clone(),
            last_name: p.names.last.clone(),
            common_name: p.names.common.clone(),
            display_name: p.name.clone(),
            birth_date: p.birth.and_then(|b| b.iso()),
            is_female: p.is_female,
            nation_uid: p.nation_uid,
            personality: personality(&p.personality),
            contract: con.as_ref().map(|c| {
                let mut c = contract(c);
                // FM27 marks "Not For Sale" in the value, not in the contract's flag bit.
                c.not_for_sale |= p.not_for_sale;
                c
            }),
            player: Some(PlayerPart {
                current_ability: p.ca,
                potential_ability: p.pa,
                home_reputation: Some(p.home_reputation),
                current_reputation: Some(p.current_reputation),
                world_reputation: Some(p.world_reputation),
                height_cm: p.height_cm,
                left_foot: attr("left_foot"),
                right_foot: attr("right_foot"),
                morale: p.morale,
                value: p.guide_value,
                value_is_estimate: false,
                best_position: best_position(&p.positions),
                positions: p.positions.iter().map(|(_, v)| *v).collect(),
                attributes: p.attributes.iter().map(|a| a.value).collect(),
            }),
            staff: None,
        });
    }
    for (s, con) in &c.staff {
        people.push(Person {
            uid: s.uid,
            kind: PersonKind::Staff,
            first_name: s.names.first.clone(),
            last_name: s.names.last.clone(),
            common_name: s.names.common.clone(),
            display_name: s.name.clone(),
            birth_date: s.birth.and_then(|b| b.iso()),
            is_female: s.is_female,
            nation_uid: s.nation_uid,
            personality: personality(&s.personality),
            contract: con.as_ref().map(contract),
            player: None,
            staff: Some(StaffPart {
                current_ability: s.ca,
                potential_ability: s.pa,
                home_reputation: Some(s.home_reputation),
                current_reputation: Some(s.current_reputation),
                world_reputation: Some(s.world_reputation),
                preferred_job: s.preferred_job,
                attributes: s.attributes.iter().map(|a| a.value).collect(),
            }),
        });
    }

    // Sanity: every person's id is unique (collect guarantees it; the database would refuse).
    let mut seen = HashSet::new();
    if let Some(p) = people.iter().find(|p| !seen.insert(p.uid)) {
        bail!("person {} appears twice", p.uid);
    }

    Ok(ScanData {
        manager_name: manager.to_string(),
        game: layout.game.clone(),
        game_version: version.to_string(),
        layout_id: layout.id.clone(),
        layout_verified,
        game_date: None,
        duration_ms: None,
        my_club_uid: my_club,
        player_attribute_keys,
        position_keys,
        staff_attribute_keys,
        nations: c
            .nations
            .iter()
            .map(|n| Nation { uid: n.uid, name: n.name.clone(), short_name: n.code.clone(), is_eu: None })
            .collect(),
        competitions: c
            .competitions
            .iter()
            .map(|k| Competition { uid: k.uid, name: k.name.clone(), short_name: k.short_name.clone(), nation_uid: None })
            .collect(),
        clubs: c
            .clubs
            .iter()
            .map(|k| Club { uid: k.uid, name: k.name.clone(), short_name: k.short_name.clone(), nation_uid: None })
            .collect(),
        teams: c
            .teams
            .iter()
            .map(|t| Team {
                key: t.address,
                club_uid: t.club_uid,
                team_type: t.team_type,
                reputation: t.reputation,
                competition_uid: t.competition_uid,
            })
            .collect(),
        people,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(pairs: &[(&str, u8)]) -> Vec<(String, u8)> {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[test]
    fn best_position_is_the_highest_first_on_ties() {
        assert_eq!(best_position(&list(&[("GK", 1), ("DC", 20), ("ST", 20)])).as_deref(), Some("DC"));
        assert_eq!(best_position(&list(&[("GK", 1), ("ST", 15)])).as_deref(), Some("ST"));
        assert_eq!(best_position(&list(&[("GK", 0), ("ST", 0)])), None);
        assert_eq!(best_position(&[]), None);
    }

    #[test]
    fn personality_follows_the_schema_order_by_name() {
        let mut l = list(&[
            ("controversy", 6), ("adaptability", 16), ("ambition", 11), ("loyalty", 10),
            ("pressure", 12), ("professionalism", 12), ("sportsmanship", 11), ("temperament", 18),
        ]);
        assert_eq!(personality(&l), Some([16, 11, 10, 12, 12, 11, 18, 6]));
        l.retain(|(k, _)| k != "loyalty");
        assert_eq!(personality(&l), None);
    }

    #[test]
    fn keys_must_match_for_everyone() {
        let same = keys("x", vec![vec!["a", "b"], vec!["a", "b"]]).unwrap();
        assert_eq!(same, vec!["a", "b"]);
        assert!(keys("x", vec![vec!["a", "b"], vec!["b", "a"]]).is_err());
        assert!(keys("x", Vec::<Vec<&str>>::new()).unwrap().is_empty());
    }
}
