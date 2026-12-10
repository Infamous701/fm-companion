//! The scan: read the whole save from the running game and write it to the database (build
//! step 9, shared with the app in step 7). Reads the game only; writes only the database, in one
//! transaction.

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Instant;

use anyhow::{bail, Context, Result};
use fm_layout::Layout;
use fm_scan::{
    classify, collect, collect_candidates, read_clock, read_memory_tactics, read_save_name, Collected, ContractInfo, StaffRecord,
};
use fm_store::{
    Club, Competition, Contract, Injury, Nation, NationalStaff, NationalTeam, Person, PersonKind, PlayerPart, ScanData, ScanSummary, StaffPart,
    Store, TacticOutcome, Team,
};

use crate::session::Session;
use crate::warnings::{self, ScanWarning};

pub const DEFAULT_PROCESS: &str = "fm.exe";
pub const DEFAULT_MODULE: &str = "game_plugin.dll";
pub const DEFAULT_MAX_FAILED_PERCENT: f64 = 1.0;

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

/// What to scan and where to write it.
#[derive(Debug, Clone)]
pub struct ScanOptions {
    /// Name of the game's process.
    pub process: String,
    /// Name of the game module.
    pub module: String,
    /// Directory holding the layout files; `None` uses the layouts built into the binary.
    pub layouts: Option<PathBuf>,
    /// Database file to write (created if missing).
    pub db: PathBuf,
    /// Name of your manager, for every save (`fm-cli scan --save`). Needed when the game holds more than one human
    /// manager with a job, or none.
    pub save: Option<String>,
    /// The manager picked for each save, by [`save_key`] (the app remembers the pick from its banner); `save` wins.
    pub managers: BTreeMap<String, String>,
    /// Abort, writing nothing, if more than this percentage of people cannot be read.
    pub max_failed_percent: f64,
    /// When true (startup auto-scan), skip the full memory read & DB write if the Local `.fm`
    /// save file's mtime + size and the in-game date match the last scan in the database.
    pub skip_if_save_unchanged: bool,
}

impl ScanOptions {
    pub fn new(layouts: Option<PathBuf>, db: impl Into<PathBuf>) -> ScanOptions {
        ScanOptions {
            process: DEFAULT_PROCESS.into(),
            module: DEFAULT_MODULE.into(),
            layouts,
            db: db.into(),
            save: None,
            managers: BTreeMap::new(),
            max_failed_percent: DEFAULT_MAX_FAILED_PERCENT,
            skip_if_save_unchanged: false,
        }
    }
}

/// The phases of a scan, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Attaching,
    Finding,
    Reading,
    Writing,
}

impl Stage {
    /// A short phrase for a progress display.
    pub fn label(self) -> &'static str {
        match self {
            Stage::Attaching => "Connecting to the game",
            Stage::Finding => "Finding game objects",
            Stage::Reading => "Reading players, staff and clubs",
            Stage::Writing => "Saving to the database",
        }
    }
}

/// What a running scan reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    /// A new phase has started.
    Stage(Stage),
    /// A line of detail (already labelled, for the command line and for logs).
    Line(String),
    /// Something that did not stop the scan but needs attention: a plain sentence and the technical reason.
    Warning(ScanWarning),
}

/// What a completed scan did.
#[derive(Debug, Clone)]
pub struct ScanOutcome {
    pub summary: ScanSummary,
    pub manager: String,
    /// The game's save name, if it could be read.
    pub save_name: Option<String>,
    pub club: Option<String>,
    /// The in-game date, if it could be read.
    pub game_date: Option<String>,
    pub game_version: String,
    pub layout_id: String,
    /// The layout matched the game version exactly (otherwise it is the nearest, unverified).
    pub layout_exact: bool,
    /// True when the scan was skipped because the save identity and in-game date matched the last scan.
    pub skipped: bool,
    pub duration_ms: i64,
}

const LAST_SCAN_SAVE_KEY: &str = "last_scan_save_key";

/// Whether the last scan (`(game version, layout id)`) was read the way this one would be. An unchanged save is
/// skipped only then: after a game update, or an app update that brings the exact layout for this game version,
/// the stored data came from another reader and the save is read again.
fn same_reader(last: (&str, &str), game_version: &str, layout_id: &str) -> bool {
    last == (game_version, layout_id)
}

/// Memory-only identity key for startup auto-scan skip (Option A): matches when the same save
/// (name + Cloud/Local flag) is open on the same in-game date.
fn memory_save_key(save_name: Option<&str>, cloud: Option<bool>, game_date: Option<&str>) -> Option<String> {
    let name = save_name?.trim();
    let date = game_date?.trim();
    if name.is_empty() || date.is_empty() {
        return None;
    }
    let storage = match cloud {
        Some(true) => "cloud",
        Some(false) => "local",
        None => "unknown",
    };
    Some(format!("{}|{}|{}", name.to_lowercase(), storage, date))
}

/// The scan's error when the game is running but its save is not in memory (start menu, or still loading).
/// [`crate::unavailable`] reads it as "no save loaded", which the app shows as information, not a failure.
#[derive(Debug)]
pub struct SaveNotInMemory;

impl std::fmt::Display for SaveNotInMemory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the game has no clubs in memory: is a save loaded, or still loading?")
    }
}

impl std::error::Error for SaveNotInMemory {}

/// The scan's error when the layout cannot read this game version (usually a game update the app has not
/// caught up with). `detail` is the technical reason, for a bug report.
#[derive(Debug)]
pub struct UnreadableVersion {
    /// The game's version, e.g. "27.2.0.0".
    pub game_version: String,
    pub detail: String,
}

impl std::fmt::Display for UnreadableVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "this app cannot read game version {}: {}", self.game_version, self.detail)
    }
}

impl std::error::Error for UnreadableVersion {}

/// The scan's error when it cannot tell whose save this is: no single human manager has a club (an unemployed
/// manager, or several human managers), and no manager was chosen. `managers` are the human managers' names, so the
/// app can ask which one is the user; `employed` is how many of them have a club. Nothing is written.
#[derive(Debug)]
pub struct ManagerUnknown {
    pub managers: Vec<String>,
    pub employed: usize,
    /// The save's [`save_key`], under which the app remembers the manager picked.
    pub save_key: String,
}

/// What a manager picked for a save is remembered under: the game's save name with Cloud or Local (two saves of
/// the same name in Cloud and Local are two careers), or "" when the name could not be read.
pub fn save_key(name: Option<&str>, cloud: Option<bool>) -> String {
    let Some(name) = name.map(str::trim).filter(|n| !n.is_empty()) else { return String::new() };
    match cloud {
        Some(true) => format!("{name} (Cloud)"),
        Some(false) => format!("{name} (Local)"),
        None => name.to_string(),
    }
}

impl std::fmt::Display for ManagerUnknown {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names = self.managers.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(", ");
        write!(
            f,
            "cannot tell which save this is: the human managers are {} and {} of them have a club. Choose your manager (--save \"<name>\" on the command line)",
            if names.is_empty() { "none".to_string() } else { names },
            self.employed
        )
    }
}

impl std::error::Error for ManagerUnknown {}

/// The short IDs (`person + 0x8`) of the players under contract at the user's club.
fn my_players(data: &fm_store::ScanData, my_club: Option<u32>) -> HashSet<u32> {
    let Some(club) = my_club else {
        return HashSet::new();
    };
    let team_club: std::collections::HashMap<u64, u32> = data.teams.iter().map(|t| (t.key, t.club_uid)).collect();
    data.people
        .iter()
        .filter(|p| p.player.is_some())
        .filter(|p| {
            p.contract.as_ref().is_some_and(|c| c.club_uid.or_else(|| c.team_key.and_then(|k| team_club.get(&k).copied())) == Some(club))
        })
        .filter_map(|p| p.short_id)
        .collect()
}

/// True when the layout names a class and no object of that class is in memory.
fn class_missing(name: Option<&str>, classes: &[fm_scan::ClassCount]) -> bool {
    name.is_some_and(|name| !classes.iter().any(|c| c.info.type_name == name))
}

fn secs(t: Instant) -> String {
    format!("{:.1}s", t.elapsed().as_secs_f64())
}

/// Scans the running game into the database. `progress` is called as the scan advances. Nothing is
/// written unless the whole scan succeeds. The warnings are stored with the scan (the Database screen lists them).
pub fn run_scan(opts: &ScanOptions, progress: &mut dyn FnMut(Progress)) -> Result<ScanOutcome> {
    let warned = RefCell::new(Vec::new());
    let mut tracked = |p: Progress| {
        if let Progress::Warning(w) = &p {
            warned.borrow_mut().push(w.text.clone());
        }
        progress(p)
    };
    scan(opts, &mut tracked, &warned)
}

fn scan(opts: &ScanOptions, progress: &mut dyn FnMut(Progress), warned: &RefCell<Vec<String>>) -> Result<ScanOutcome> {
    let total = Instant::now();
    progress(Progress::Stage(Stage::Attaching));
    let s = Session::open(&opts.process, &opts.module, opts.layouts.as_deref())?;
    let selection = s.selection()?;
    let layout = selection.layout();
    progress(Progress::Line(format!(
        "attached     {} (pid {}), {} {}, layout {}{}",
        opts.process,
        s.pid,
        s.module.name,
        s.version,
        layout.id,
        if selection.is_exact() { "" } else { " NEAREST, UNVERIFIED" }
    )));

    progress(Progress::Stage(Stage::Finding));
    let t = Instant::now();
    let regions = s.data_regions()?;
    let range = s.module.base..s.module.base + s.module.size;
    let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
    let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
    progress(Progress::Line(format!("find         {} objects in {} classes  [{}]", cands.total(), classes.len(), secs(t))));

    let clock = read_clock(s.mem.as_ref(), layout, &cands, &classes)?;
    progress(Progress::Line(match clock.current_iso() {
        Some(d) => format!(
            "date         {d} in game{}",
            clock.start.and_then(|s| s.iso()).map(|s| format!(" (save started {s})")).unwrap_or_default()
        ),
        None => "date         unknown (not stored)".to_string(),
    }));
    match warnings::game_date(clock.current.is_some(), &clock.problems) {
        Some(w) => progress(Progress::Warning(w)),
        None if !clock.problems.is_empty() => {
            progress(Progress::Line(format!("clock        {}", clock.problems.join("; "))))
        }
        None => {}
    }

    // The save's name identifies the career in the database. Unreadable is not fatal: the scan then finds its
    // save by manager name.
    let save = read_save_name(s.mem.as_ref(), layout, &cands, &classes)?;
    progress(Progress::Line(match &save.name {
        Some(n) => format!(
            "save name    {n}{}",
            match save.cloud {
                Some(true) => " (Cloud)",
                Some(false) => " (Local)",
                None => "",
            }
        ),
        None => "save name    unknown (not stored)".to_string(),
    }));
    if !save.problems.is_empty() {
        progress(Progress::Warning(warnings::save_name(&save.problems)));
    }

    let current_key = memory_save_key(save.name.as_deref(), save.cloud, clock.current_iso().as_deref());
    if opts.skip_if_save_unchanged && opts.db.is_file() {
        if let Some(key) = &current_key {
            if let Ok(store) = Store::open(&opts.db) {
                let saved_key = store.setting_get(LAST_SCAN_SAVE_KEY).ok().flatten();
                let db_sum = store.summary().ok();
                if saved_key.as_deref() == Some(key.as_str()) {
                    if let Some(ds) = db_sum {
                        if let Some(ls) = ds.latest_scan {
                            if ds.players > 0
                                && same_reader((&ls.game_version, &ls.layout_id), &s.version, &layout.id)
                            {
                                progress(Progress::Line(format!(
                                    "skipped      same save and in-game date as last scan ({}, {}); press Update for a live scan  [{}]",
                                    save.name.as_deref().unwrap_or(""),
                                    clock.current_iso().as_deref().unwrap_or(""),
                                    secs(total)
                                )));
                                return Ok(ScanOutcome {
                                    summary: ScanSummary {
                                        people: (ds.players + ds.staff) as usize,
                                        players: ds.players as usize,
                                        staff: ds.staff as usize,
                                        clubs: ds.clubs as usize,
                                        ..Default::default()
                                    },
                                    manager: ls.manager_name,
                                    save_name: save.name,
                                    club: ls.my_club,
                                    game_date: ls.game_date,
                                    game_version: s.version.clone(),
                                    layout_id: layout.id.clone(),
                                    layout_exact: selection.is_exact(),
                                    skipped: true,
                                    duration_ms: total.elapsed().as_millis() as i64,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // What memory says, whatever the version: no clubs and no players = the save is not in memory yet (start
    // menu, or still loading); players but no clubs = the layout does not fit this game version.
    let class = |kind: &str| layout.class_names.get(kind).map(String::as_str);
    let clubs_missing = class_missing(class("club"), &classes);
    if clubs_missing && class_missing(class("player"), &classes) {
        return Err(SaveNotInMemory.into());
    }

    progress(Progress::Stage(Stage::Reading));
    let t = Instant::now();
    let c = match collect(s.mem.as_ref(), layout, range, &cands, &classes) {
        Ok(c) => c,
        // a layout made for another version, or one whose clubs are gone while the players are there: the app
        // cannot read this game version, which the window says in plain words
        Err(e) if clubs_missing || !selection.is_exact() => {
            let e = e.to_string();
            // layout errors name the layout already; others get it, so a bug report says which one was used
            let detail = if e.contains(&layout.id) { e } else { format!("layout {}: {e}", layout.id) };
            return Err(UnreadableVersion { game_version: s.version.to_string(), detail }.into());
        }
        Err(e) => return Err(e.into()),
    };
    // the tactics in memory, read now so they belong to the same moment as the people (decided after the write)
    let memory_tactics = read_memory_tactics(s.mem.as_ref(), layout, &cands, &classes);
    let r = &c.report;
    progress(Progress::Line(format!(
        "read         {} players, {} staff, {} clubs, {} teams, {} competitions, {} nations  [{}]",
        c.players.len(),
        c.staff.len(),
        c.clubs.len(),
        c.teams.len(),
        c.competitions.len(),
        c.nations.len(),
        secs(t)
    )));
    progress(Progress::Line(format!(
        "dropped      {} unreadable people, {} staff already listed as players, {} contracts unreadable",
        r.decode_failed, r.duplicate_people, r.contract_failed
    )));
    progress(Progress::Line(format!(
        "             clubs: {} of {} club objects kept ({} not club-shaped, {} without id, {} duplicate ids)",
        r.clubs_kept, r.club_objects, r.clubs_not_shaped, r.clubs_without_uid, r.duplicate_club_uids
    )));
    progress(Progress::Line(format!(
        "             teams: {} from clubs, {} added from contracts, {} unreadable; {} contracts not placed at a club",
        r.teams_from_clubs, r.teams_from_contracts, r.teams_unreadable, r.contracts_unlinked
    )));
    progress(Progress::Line(format!(
        "             squads: {} people placed in the team whose squad lists them (their contract names another)",
        r.placed_by_squad
    )));
    progress(Progress::Line(format!(
        "             loans: {} loan contracts, {} players placed at the borrowing club, {} not placed",
        r.loans_read, r.loans_placed, r.loans_unplaced
    )));
    progress(Progress::Line(match &r.national_problem {
        Some(p) => format!("             national teams: not read ({p})"),
        None => format!(
            "             national teams: {} from {} containers ({} without a nation), {} unreadable; {} squad entries not a player read",
            r.national_teams, r.national_containers, r.national_containers_without_nation, r.national_teams_unreadable, r.national_squad_unknown
        ) + &format!("; {} staff jobs ({} not a person read)", r.national_staff, r.national_staff_unknown
        ),
    }));
    progress(Progress::Line(format!(
        "             {} competitions and {} nations without a name",
        r.competitions_without_name, r.nations_without_name
    )));

    let found = r.players_found + r.staff_found;
    let failed_percent = 100.0 * r.decode_failed as f64 / found.max(1) as f64;
    if failed_percent > opts.max_failed_percent {
        bail!(
            "{:.2}% of people could not be read (limit {}%); nothing was written. Try again, perhaps with the game paused.",
            failed_percent,
            opts.max_failed_percent
        );
    }

    let key = save_key(save.name.as_deref(), save.cloud);
    let wanted = opts.save.as_deref().or_else(|| opts.managers.get(&key).map(String::as_str));
    let (manager, my_club, warning) = choose_save(&c.staff, wanted, &key)?;
    if let Some(w) = warning {
        progress(Progress::Warning(w));
    }
    let club_name = my_club.and_then(|u| c.clubs.iter().find(|k| k.uid == u)).map(|k| k.name.clone());
    progress(Progress::Line(format!(
        "save         {manager}{}",
        club_name.as_ref().map(|n| format!(" ({n})")).unwrap_or_default()
    )));

    let mut data = to_scan_data(&c, layout, &s.version, selection.is_exact(), &manager, my_club)?;
    data.save_name = save.name.clone();
    data.save_cloud = save.cloud;
    data.game_date = clock.current_iso();

    // the players' season statistics (never fail the scan: what cannot be read is a warning)
    let t = Instant::now();
    match crate::season_stats::read_season_stats(s.mem.as_ref(), layout, &cands, &classes, &c, data.game_date.as_deref()) {
        Ok(Some((mut by_uid, line))) => {
            for p in &mut data.people {
                if let (Some(pl), Some(stats)) = (p.player.as_mut(), by_uid.remove(&p.uid)) {
                    pl.season_stats = stats;
                }
            }
            progress(Progress::Line(format!("seasons      {line}  [{}]", secs(t))));
        }
        Ok(None) => {}
        Err(e) => progress(Progress::Warning(warnings::season_stats(&e))),
    }
    data.duration_ms = Some(total.elapsed().as_millis() as i64);

    progress(Progress::Stage(Stage::Writing));
    let t = Instant::now();
    let mut store = Store::open(&opts.db).with_context(|| format!("opening {}", opts.db.display()))?;
    let sum = store.write_scan(&data).with_context(|| format!("writing to {}", opts.db.display()))?;
    if let (true, Some(name)) = (sum.adopted_save, &data.save_name) {
        progress(Progress::Warning(warnings::save_adopted(&manager, name)));
    }
    progress(Progress::Line(format!(
        "write        scan {} of save {}: {} people ({} players, {} staff), {} clubs, {} teams; {} history rows{}  [{}]",
        sum.scan_id,
        sum.save_id,
        sum.people,
        sum.players,
        sum.staff,
        sum.clubs,
        sum.teams,
        sum.snapshots_written,
        if sum.snapshots_rewound > 0 {
            format!(", {} later rows removed (rewound save)", sum.snapshots_rewound)
        } else {
            String::new()
        },
        secs(t)
    )));
    // the user's tactic: from memory, else from the save file (never fails the scan: what cannot be read is a note
    // on the Squad screen)
    let t = Instant::now();
    let short_ids: std::collections::HashMap<u32, u32> = data
        .people
        .iter()
        .filter_map(|p| p.short_id.map(|sid| (sid, p.uid)))
        .collect();
    let from_memory = match &memory_tactics {
        Ok(found) => {
            // a copy that cannot be read is skipped: the others give the tactic, so it is a log line, not a warning
            for p in &found.problems {
                progress(Progress::Line(format!("tactic       skipped a copy: {p}")));
            }
            let mine = my_players(&data, my_club);
            let my_team_short_id = my_club.and_then(|club| {
                c.teams.iter().find(|t| t.club_uid == club && t.team_type == 0).and_then(|t| t.short_id)
            });
            crate::tactic::choose_memory_tactic(
                layout,
                &found.tactics,
                &found.selections,
                |sid| mine.contains(&sid),
                my_team_short_id,
                &short_ids,
            )
        }
        Err(e) => Err(e.to_string()),
    };
    let outcome = match from_memory {
        Ok(o) => o,
        Err(why) => {
            progress(Progress::Line(format!("tactic       not in memory ({why})")));
            TacticOutcome::Unavailable {
                note: crate::tactic::unavailable_note(layout, &why),
            }
        }
    };
    progress(Progress::Line(match &outcome {
        TacticOutcome::Read { name, positions, picked_players, .. } => format!(
            "tactic       {name}: {} ({})  [{}]",
            positions.join(" "),
            if picked_players.iter().any(|p| p.is_some()) { "from the game" } else { "from the game, no XI picked" },
            secs(t)
        ),
        TacticOutcome::Unavailable { note } => format!("tactic       not read: {note}"),
    }));
    if let Err(e) = store.set_squad_tactic(sum.save_id, &outcome) {
        progress(Progress::Warning(warnings::tactic_not_stored(&e.to_string())));
    }
    if let Some(key) = &current_key {
        let _ = store.setting_set(LAST_SCAN_SAVE_KEY, key);
    }
    if let Err(e) = store.set_scan_warnings(sum.scan_id, &warned.borrow()) {
        progress(Progress::Line(format!("warnings     not stored with the scan: {e}")));
    }
    drop(store);
    progress(Progress::Line(format!(
        "             write phases: {}",
        sum.phases_ms.iter().map(|(name, ms)| format!("{name} {:.1}s", *ms as f64 / 1000.0)).collect::<Vec<_>>().join(", ")
    )));
    progress(Progress::Line(format!("database     {} ({:.0} MB)", opts.db.display(), db_mb(&opts.db))));
    progress(Progress::Line(format!("total        {}", secs(total))));

    Ok(ScanOutcome {
        summary: sum,
        manager,
        save_name: save.name,
        club: club_name,
        game_date: data.game_date.clone(),
        game_version: s.version.clone(),
        layout_id: layout.id.clone(),
        layout_exact: selection.is_exact(),
        skipped: false,
        duration_ms: total.elapsed().as_millis() as i64,
    })
}

/// Size of the database file and its write-ahead log, in MB.
pub fn db_mb(path: &Path) -> f64 {
    ["", "-wal"]
        .iter()
        .filter_map(|s| std::fs::metadata(format!("{}{s}", path.display())).ok())
        .map(|m| m.len() as f64 / 1_048_576.0)
        .sum()
}

/// The save's manager name and their club, and a warning if `wanted` is not among the managers.
fn choose_save(
    staff: &[(StaffRecord, Option<ContractInfo>)],
    wanted: Option<&str>,
    save_key: &str,
) -> Result<(String, Option<u32>, Option<ScanWarning>)> {
    let managers: Vec<(String, Option<u32>)> = staff
        .iter()
        .filter(|(s, _)| s.kind == "human_manager")
        .map(|(s, c)| (s.name.clone(), c.as_ref().and_then(|c| c.club_uid)))
        .collect();
    pick_manager(&managers, wanted, save_key)
}

/// The human manager whose save this is, from (name, club) pairs: `wanted` when it is one of them; otherwise the
/// single one with a club (a remembered name from another career must not hide the right one), with a warning that
/// `wanted` was not found. With neither, [`ManagerUnknown`], so the app can ask.
fn pick_manager(
    managers: &[(String, Option<u32>)],
    wanted: Option<&str>,
    save_key: &str,
) -> Result<(String, Option<u32>, Option<ScanWarning>)> {
    if let Some((name, club)) = wanted.and_then(|w| managers.iter().find(|(n, _)| n == w)) {
        return Ok((name.clone(), *club, None));
    }
    let employed: Vec<&(String, Option<u32>)> = managers.iter().filter(|(_, c)| c.is_some()).collect();
    match employed.as_slice() {
        [(name, club)] => {
            let warning = wanted.map(|w| warnings::manager_not_found(w, name));
            Ok((name.clone(), *club, warning))
        }
        _ => Err(ManagerUnknown {
            managers: managers.iter().map(|(n, _)| n.clone()).collect(),
            employed: employed.len(),
            save_key: save_key.to_string(),
        }
        .into()),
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
        listed_for_loan: flag("listed_for_loan"),
        loan_from_club_uid: c.loan_from_club_uid,
        loan_until: c.loan_until.and_then(|d| d.iso()),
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
            short_id: p.short_id,
            kind: if p.kind == "player_staff" { PersonKind::PlayerStaff } else { PersonKind::Player },
            first_name: p.names.first.clone(),
            last_name: p.names.last.clone(),
            common_name: p.names.common.clone(),
            display_name: p.name.clone(),
            birth_date: p.birth.and_then(|b| b.iso()),
            is_female: p.is_female,
            nation_uid: p.nation_uid,
            personality: personality(&p.personality),
            intl_caps: p.intl_caps,
            intl_goals: p.intl_goals,
            youth_caps: p.youth_caps,
            youth_goals: p.youth_goals,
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
                condition: p.condition,
                match_sharpness: p.match_sharpness,
                value: p.guide_value,
                value_is_estimate: false,
                best_position: best_position(&p.positions),
                positions: p.positions.iter().map(|(_, v)| *v).collect(),
                attributes: p.attributes.iter().map(|a| a.value).collect(),
                traits: p.traits.clone(),
                injuries: p
                    .injuries
                    .iter()
                    .map(|i| Injury {
                        name: i.name.clone(),
                        start_date: i.start.and_then(|d| d.iso()),
                        days_to_return: i.days_to_return,
                        days_out: i.days_out,
                        treatment: i.treatment,
                    })
                    .collect(),
                // filled in by the scan from the season statistics file (crate::season_stats)
                season_stats: Vec::new(),
            }),
            staff: None,
        });
    }
    for (s, con) in &c.staff {
        people.push(Person {
            uid: s.uid,
            short_id: s.short_id,
            kind: PersonKind::Staff,
            first_name: s.names.first.clone(),
            last_name: s.names.last.clone(),
            common_name: s.names.common.clone(),
            display_name: s.name.clone(),
            birth_date: s.birth.and_then(|b| b.iso()),
            is_female: s.is_female,
            nation_uid: s.nation_uid,
            personality: personality(&s.personality),
            intl_caps: s.intl_caps,
            intl_goals: s.intl_goals,
            youth_caps: s.youth_caps,
            youth_goals: s.youth_goals,
            contract: con.as_ref().map(contract),
            player: None,
            staff: Some(StaffPart {
                current_ability: s.ca,
                potential_ability: s.pa,
                home_reputation: Some(s.home_reputation),
                current_reputation: Some(s.current_reputation),
                world_reputation: Some(s.world_reputation),
                preferred_job: s.preferred_job,
                job_preferences: s.job_preferences.clone(),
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
        save_name: None, // set by run_scan once the game's save name has been read
        save_cloud: None,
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
            .map(|k| Competition { uid: k.uid, name: k.name.clone(), short_name: k.short_name.clone(), nation_uid: None, reputation: k.reputation })
            .collect(),
        clubs: c
            .clubs
            .iter()
            .map(|k| Club {
                uid: k.uid,
                name: k.name.clone(),
                short_name: k.short_name.clone(),
                nation_uid: k.nation.as_ref().map(|n| n.uid),
                is_women: k.is_women,
                league_nation_uid: k.league_nation.as_ref().map(|n| n.uid),
                professional_status: k.professional_status,
                training_facilities: k.training_facilities,
                youth_facilities: k.youth_facilities,
                academy_coaching: k.academy_coaching,
                youth_recruitment: k.youth_recruitment,
                balance: k.balance,
                transfer_budget: k.transfer_budget,
                wage_budget: k.wage_budget,
                wage_payroll: k.wage_payroll,
                transfer_available: k.transfer_available,
                transfer_spent: k.transfer_spent,
            })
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
                captain_uid: t.captain_uid,
                vice_captain_uid: t.vice_captain_uid,
            })
            .collect(),
        national_teams: c
            .national_teams
            .iter()
            .map(|t| NationalTeam {
                nation_uid: t.nation_uid,
                is_women: t.is_women,
                team_type: t.team_type,
                reputation: t.reputation,
                competition_uid: t.competition_uid,
                captain_uid: t.captain_uid,
                vice_captain_uid: t.vice_captain_uid,
                squad: t.squad.clone(),
                staff: t.staff.iter().map(|&(person_uid, job_type)| NationalStaff { person_uid, job_type }).collect(),
            })
            .collect(),
        people,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn managers() -> Vec<(String, Option<u32>)> {
        vec![("(Infamous5667)".into(), None), ("G Infamous".into(), None)]
    }

    #[test]
    fn with_no_manager_at_a_club_the_scan_asks_which_one_is_the_user() {
        let e = pick_manager(&managers(), None, "S (Local)").unwrap_err();
        let u = crate::manager_unknown(&e).expect("a ManagerUnknown");
        assert_eq!(u.managers, ["(Infamous5667)", "G Infamous"]);
        assert_eq!(u.employed, 0);
        assert_eq!(u.save_key, "S (Local)", "the app remembers the pick for this save");
        // a remembered name from another career does not answer it
        assert!(crate::manager_unknown(&pick_manager(&managers(), Some("Someone Else"), "S (Local)").unwrap_err()).is_some());
    }

    #[test]
    fn a_save_is_known_by_its_name_and_where_it_is_kept() {
        assert_eq!(save_key(Some(" G Infamous - Unemployed "), Some(false)), "G Infamous - Unemployed (Local)");
        assert_eq!(save_key(Some("G"), Some(true)), "G (Cloud)");
        assert_eq!(save_key(Some("G"), None), "G");
        assert_eq!(save_key(Some("  "), Some(true)), "");
        assert_eq!(save_key(None, None), "");
    }

    #[test]
    fn a_chosen_manager_is_used_even_without_a_club() {
        let (name, club, warning) = pick_manager(&managers(), Some("G Infamous"), "S (Local)").unwrap();
        assert_eq!((name.as_str(), club, warning.is_none()), ("G Infamous", None, true));
    }

    #[test]
    fn a_chosen_name_not_in_this_save_falls_back_to_the_manager_with_a_club() {
        let m = vec![("Jo".to_string(), Some(676)), ("Ann".to_string(), None)];
        let (name, club, warning) = pick_manager(&m, Some("G Infamous"), "S (Local)").unwrap();
        assert_eq!((name.as_str(), club), ("Jo", Some(676)));
        assert!(warning.unwrap().text.contains("G Infamous"));
        assert_eq!(pick_manager(&m, None, "S (Local)").unwrap().0, "Jo");
    }

    #[test]
    fn the_adoption_warning_names_both_careers_and_what_moved() {
        let w = warnings::save_adopted("Test G", "Test G - Liverpool").text;
        assert!(w.contains("Test G - Liverpool") && w.contains("Test G"), "{w}");
        assert!(w.contains("shortlists") && w.contains("notes") && w.contains("history"), "{w}");
        assert!(w.contains("different career"), "it must say what to do if this is another career: {w}");
    }

    #[test]
    fn an_unchanged_save_is_read_again_after_a_new_game_version_or_layout() {
        // The last scan: FM 27.2 read with the 27.1 layout (nearest), before an app update added fm27-27.2.
        let last = ("27.2.0.0", "fm27-27.1");
        assert!(same_reader(last, "27.2.0.0", "fm27-27.1"), "nothing changed: the scan may be skipped");
        assert!(!same_reader(last, "27.2.0.0", "fm27-27.2"), "the app now has the exact layout");
        assert!(!same_reader(last, "27.3.0.0", "fm27-27.1"), "the game was updated");
    }

    fn list(pairs: &[(&str, u8)]) -> Vec<(String, u8)> {
        pairs.iter().map(|(k, v)| (k.to_string(), *v)).collect()
    }

    #[test]
    fn a_class_is_missing_only_when_named_and_absent() {
        let class = |name: &str| fm_scan::ClassCount {
            info: fm_scan::ClassInfo { vtable: 0x1000, class_offset: 0, type_name: name.into() },
            slots: 1,
        };
        let club = ".?AVCLUB@db@@";
        assert!(class_missing(Some(club), &[]));
        assert!(class_missing(Some(club), &[class(".?AVCITY@db@@")]));
        assert!(!class_missing(Some(club), &[class(".?AVCITY@db@@"), class(club)]));
        // a layout that finds a kind by offset only cannot tell
        assert!(!class_missing(None, &[]));
    }

    #[test]
    fn an_unreadable_version_names_the_version_and_the_reason() {
        let e = UnreadableVersion { game_version: "27.2.0.0".into(), detail: "layout fm27-27.1: class .?AVCLUB@db@@ not found".into() };
        let s = e.to_string();
        assert!(s.contains("27.2.0.0") && s.contains("CLUB"), "{s}");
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
