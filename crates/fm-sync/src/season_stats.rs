//! Players' season statistics: earlier seasons from the game's statistics file in its Temporary folder (through its
//! index in memory, `fm_scan::read_stats_index`), and the season in progress from memory (`fm_scan::read_comp_stats`,
//! `GAME_COMP_STATS`). Only competitive records of the last and the current season are kept. Read-only: the file is
//! opened for reading and never written. See `docs/season-stats.md`.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use fm_layout::Layout;
use fm_memory::ProcessMemory;
use fm_scan::{
    add_detail, read_comp_stats, read_stats_index, Candidates, ClassCount, Collected, CompStats, RecordFields,
    SeasonRecord, StatsFile,
};
use fm_store::SeasonStats;

/// Bytes read from the file at a time.
const CHUNK: usize = 4 << 20;

/// Reads every player's recent competitive statistics for a scan: earlier seasons from the statistics file (`FM_TEMP`
/// overrides its folder), and the season in progress from `GAME_COMP_STATS` in memory. `Ok(None)` when the layout has
/// neither section; `Err` says why they could not be read (the scan carries on without them). The text is a line for
/// the scan log.
pub fn read_season_stats(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    cands: &Candidates,
    classes: &[ClassCount],
    c: &Collected,
    game_date: Option<&str>,
) -> Result<Option<(HashMap<u32, Vec<SeasonStats>>, String)>, String> {
    let has_file = layout.section("season_stats").is_some();
    let has_mem = layout.section("comp_stats").is_some();
    if !has_file && !has_mem {
        return Ok(None);
    }
    let now = current_season(game_date).ok_or("the in-game date is unknown")?;
    let first = now - 1;
    let short_id = layout.field("object", "short_id").map_err(|e| e.to_string())?.offset.get();
    let team_clubs: HashMap<u32, u32> =
        c.teams.iter().filter_map(|t| mem.read_u32(t.address + short_id).ok().map(|id| (id, t.club_uid))).collect();

    let mut by_uid: HashMap<u32, Vec<SeasonStats>> = HashMap::new();
    let mut parts: Vec<String> = Vec::new();
    let mut file_err: Option<String> = None;

    if has_file {
        match read_file_stats(mem, layout, cands, classes, c, first, &team_clubs) {
            Ok(Some(got)) => {
                let kept: usize = got.by_uid.values().map(Vec::len).sum();
                parts.push(format!(
                    "file: {kept} lines for {} players from {first}/{:02} ({} indexed, {} misplaced)",
                    got.by_uid.len(),
                    (first + 1) % 100,
                    got.pointed,
                    got.misplaced
                ));
                by_uid = got.by_uid;
            }
            Ok(None) => {}
            Err(e) => file_err = Some(e),
        }
    }

    let mut mem_err: Option<String> = None;
    let mut mem_read = false;
    if has_mem {
        match read_comp_stats(mem, layout, cands, classes) {
            Ok(Some(got)) => {
                mem_read = true;
                let player_uids: HashMap<u32, u32> =
                    c.players.iter().filter_map(|(p, _)| p.short_id.map(|sid| (sid, p.uid))).collect();
                let league_comps: HashSet<u32> = c.teams.iter().filter_map(|t| t.competition_uid).collect();
                let (mem_players, mem_lines) =
                    merge_comp_stats(&mut by_uid, &got.comps, now, &player_uids, &team_clubs, &league_comps);
                let mut m = format!(
                    "memory {now}/{:02}: {mem_lines} lines for {mem_players} players from {} comps ({} objects, {} archived)",
                    (now + 1) % 100,
                    got.comps.len(),
                    got.objects,
                    got.archived
                );
                if !got.problems.is_empty() {
                    m.push_str(&format!(", {} issues", got.problems.len()));
                }
                parts.push(m);
            }
            Ok(None) => {}
            Err(e) => mem_err = Some(e),
        }
    }

    if let Some(e) = file_err {
        if !mem_read {
            return Err(e);
        }
        parts.push(format!("file not read: {e}"));
    }
    if let Some(e) = mem_err {
        if parts.is_empty() {
            return Err(e);
        }
        parts.push(format!("memory not read: {e}"));
    }

    let kept: usize = by_uid.values().map(Vec::len).sum();
    let line = format!("{kept} competitive season lines for {} players ({})", by_uid.len(), parts.join("; "));
    Ok(Some((by_uid, line)))
}

fn read_file_stats(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    cands: &Candidates,
    classes: &[ClassCount],
    c: &Collected,
    first: u16,
    team_clubs: &HashMap<u32, u32>,
) -> Result<Option<ReadStats>, String> {
    let Some(index) = read_stats_index(mem, layout, cands, classes)? else { return Ok(None) };
    let fields = RecordFields::from_layout(layout, index.file.record_size)?;
    let dir = std::env::var_os("FM_TEMP").map(PathBuf::from);
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let path = stats_path(&index.file, dir.as_deref(), local.as_deref()).ok_or("LOCALAPPDATA is not set")?;
    let mut wanted = Vec::new();
    for (p, _) in &c.players {
        if let Some(row) = p.stats_row {
            wanted.extend(index.offsets(mem, row).into_iter().map(|o| (o, p.uid)));
        }
    }
    let got = read_records(&path, &index.file, &fields, wanted, first, team_clubs)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if got.pointed > 0 && got.misplaced * 10 > got.pointed {
        return Err(format!(
            "{} of {} records lie outside {} or off a record boundary: the file does not belong to the running game",
            got.misplaced,
            got.pointed,
            path.display()
        ));
    }
    Ok(Some(got))
}

/// The start year of the season `game_date` (`YYYY-MM-DD`) falls in. A season starts in July: at 2030-07-03 it is
/// 2030 (2030/31); before July it started the previous year (2030-02-01 is 2029/30). `None` without a valid date.
pub fn current_season(game_date: Option<&str>) -> Option<u16> {
    let d = game_date?;
    let year: u16 = d.get(0..4)?.parse().ok()?;
    let month: u8 = d.get(5..7)?.parse().ok()?;
    Some(if month >= 7 { year } else { year - 1 })
}

/// The first season to keep for a game date (`YYYY-MM-DD`): the last and the current season. From July the current
/// season starts this year (2030-07-03: 2029/30 and 2030/31); before July it started last year, and calendar-year
/// leagues are a year ahead, so one more season is kept (2030-02-01: 2028/29 to 2030). `None` without a date.
pub fn first_season(game_date: Option<&str>) -> Option<u16> {
    current_season(game_date).map(|s| s - 1)
}

/// Merges in-memory current-season competition records (`GAME_COMP_STATS`) into `by_uid`.
///
/// Each competition is classified as league (`kind = 1`) when its uid appears in `league_comps` (any team's league
/// competition), else cup (`kind = 2`). Multiple competitions of the same `kind` and `team` merge into one line.
/// For any player with active memory records, any existing `season` lines from the statistics file are replaced so
/// calendar-year leagues are never double-counted, while earlier seasons remain untouched.
/// Returns `(players_updated, lines_added)`.
pub fn merge_comp_stats(
    by_uid: &mut HashMap<u32, Vec<SeasonStats>>,
    comps: &[CompStats],
    season: u16,
    player_uids: &HashMap<u32, u32>,
    team_clubs: &HashMap<u32, u32>,
    league_comps: &HashSet<u32>,
) -> (usize, usize) {
    let mut mem_by_uid: HashMap<u32, Vec<SeasonStats>> = HashMap::new();
    for comp in comps {
        let kind: u8 = if league_comps.contains(&comp.comp_uid) { 1 } else { 2 };
        for rec in &comp.records {
            let Some(&uid) = player_uids.get(&rec.player) else { continue };
            let sr = rec.to_season_record(season, kind);
            add_record(mem_by_uid.entry(uid).or_default(), sr, team_clubs);
        }
    }
    let players = mem_by_uid.len();
    let mut lines = 0usize;
    for (uid, mem_lines) in mem_by_uid {
        lines += mem_lines.len();
        let entry = by_uid.entry(uid).or_default();
        entry.retain(|s| s.season != season);
        entry.extend(mem_lines);
    }
    (players, lines)
}

fn add_record(list: &mut Vec<SeasonStats>, r: SeasonRecord, team_clubs: &HashMap<u32, u32>) {
    let s = match list.iter_mut().find(|s| s.season == r.season && s.kind == r.kind && s.team_short_id == r.team) {
        Some(s) => s,
        None => {
            list.push(SeasonStats {
                season: r.season,
                kind: r.kind,
                team_short_id: r.team,
                club_uid: team_clubs.get(&r.team).copied(),
                ..Default::default()
            });
            list.last_mut().unwrap()
        }
    };
    s.starts += u16::from(r.starts);
    s.subs += u16::from(r.subs);
    s.goals += u16::from(r.goals);
    s.assists += u16::from(r.assists);
    s.player_of_match += u16::from(r.player_of_match);
    s.yellows += u16::from(r.yellows);
    s.reds += u16::from(r.reds);
    s.rated_apps += u16::from(r.rated_apps);
    s.rating_sum += u32::from(r.rating_sum);
    s.fouls += u32::from(r.fouls);
    s.fouls_against += u32::from(r.fouls_against);
    add_detail(&mut s.detail, r.detail);
}

/// The statistics file: in `dir` when given (`FM_TEMP`), else under `local_app_data`.
pub fn stats_path(file: &StatsFile, dir: Option<&Path>, local_app_data: Option<&Path>) -> Option<PathBuf> {
    let dir = match dir {
        Some(d) => d.to_path_buf(),
        None => local_app_data?.join(&file.folder),
    };
    Some(dir.join(&file.file))
}

/// What was read.
#[derive(Debug, Default)]
pub struct ReadStats {
    /// Each player's statistics, by uid; players with none are absent.
    pub by_uid: HashMap<u32, Vec<SeasonStats>>,
    /// Records the index pointed at.
    pub pointed: usize,
    /// Offsets outside the file or not on a record boundary (a file that does not belong to the running game).
    pub misplaced: usize,
}

/// Reads the records at `wanted` (file offset, player uid) from `path` and keeps the competitive ones (kind not 0) of
/// `first_season` onwards with an appearance, merging records with the same season, kind and team. `team_clubs` maps a
/// team's short id to its club.
pub fn read_records(
    path: &Path,
    file: &StatsFile,
    fields: &RecordFields,
    mut wanted: Vec<(u64, u32)>,
    first_season: u16,
    team_clubs: &HashMap<u32, u32>,
) -> std::io::Result<ReadStats> {
    let mut f = File::open(path)?;
    let len = f.metadata()?.len();
    let size = file.record_size as u64;
    wanted.sort_unstable();
    let mut out = ReadStats { pointed: wanted.len(), ..Default::default() };
    let mut buf: Vec<u8> = Vec::new();
    let mut buf_at = 0u64;
    for (off, uid) in wanted {
        if off < file.header || (off - file.header) % size != 0 || off + size > len {
            out.misplaced += 1;
            continue;
        }
        if off < buf_at || off + size > buf_at + buf.len() as u64 {
            let n = (len - off).min(CHUNK as u64) as usize;
            buf.resize(n, 0);
            f.seek(SeekFrom::Start(off))?;
            f.read_exact(&mut buf)?;
            buf_at = off;
        }
        let at = (off - buf_at) as usize;
        let Some(r) = fields.decode(&buf[at..at + file.record_size], file.record_size) else { continue };
        if r.kind == 0 || r.season < first_season {
            continue;
        }
        add_record(out.by_uid.entry(uid).or_default(), r, team_clubs);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn layout() -> fm_layout::Layout {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../layouts");
        fm_layout::LayoutSet::load_dir(dir).unwrap().get("fm27-27.0").unwrap().clone()
    }

    fn file() -> StatsFile {
        StatsFile { folder: "F".into(), file: "stats.cmt".into(), header: 8, record_size: 168 }
    }

    /// A record: (team, season, kind, starts, subs, goals, rated apps, rating sum).
    fn record(l: &fm_layout::Layout, v: (u32, u16, u8, u8, u8, u8, u8, u16)) -> Vec<u8> {
        let mut r = vec![0u8; 168];
        let mut put = |name: &str, bytes: &[u8]| {
            let o = l.field("season_stats_record", name).unwrap().offset.get() as usize;
            r[o..o + bytes.len()].copy_from_slice(bytes);
        };
        put("team", &v.0.to_le_bytes());
        put("season", &v.1.to_le_bytes());
        put("kind", &[v.2]);
        put("starts", &[v.3]);
        put("subs", &[v.4]);
        put("goals", &[v.5]);
        put("rated_apps", &[v.6]);
        put("rating_sum", &v.7.to_le_bytes());
        r
    }

    fn write_file(name: &str, records: &[Vec<u8>]) -> PathBuf {
        let p = std::env::temp_dir().join(format!("fm-sync-test-{}-{name}.cmt", std::process::id()));
        let mut f = File::create(&p).unwrap();
        f.write_all(&[3, 1, b't', b'm', b'c', b'.', 7, 0]).unwrap();
        for r in records {
            f.write_all(r).unwrap();
        }
        p
    }

    #[test]
    fn the_detail_columns_are_the_layout_keys() {
        assert_eq!(fm_scan::DETAIL_STATS, fm_store::SEASON_DETAIL_COLUMNS);
    }

    #[test]
    fn the_last_and_the_current_season() {
        assert_eq!(first_season(Some("2030-07-03")), Some(2029));
        assert_eq!(first_season(Some("2030-12-31")), Some(2029));
        assert_eq!(first_season(Some("2030-02-01")), Some(2028));
        assert_eq!(first_season(None), None);
        assert_eq!(first_season(Some("bad")), None);
    }

    #[test]
    fn the_file_is_found_in_the_override_or_under_local_app_data() {
        let f = file();
        assert_eq!(stats_path(&f, Some(Path::new("T")), Some(Path::new("L"))), Some(PathBuf::from("T").join("stats.cmt")));
        assert_eq!(stats_path(&f, None, Some(Path::new("L"))), Some(PathBuf::from("L").join("F").join("stats.cmt")));
        assert_eq!(stats_path(&f, None, None), None);
    }

    #[test]
    fn keeps_recent_competitive_records_and_merges_the_same_team() {
        let l = layout();
        let fields = RecordFields::from_layout(&l, 168).unwrap();
        let recs = [
            record(&l, (7842, 2029, 1, 26, 21, 17, 38, 2658)), // league
            record(&l, (7842, 2029, 2, 7, 3, 8, 10, 726)),     // cup
            record(&l, (7842, 2029, 0, 5, 2, 9, 7, 530)),      // non-competitive: dropped
            record(&l, (7842, 2027, 1, 7, 11, 4, 10, 684)),    // too old: dropped
            record(&l, (7842, 2029, 1, 1, 0, 1, 1, 70)),       // the same league and team again: merged
            record(&l, (999, 2030, 1, 0, 0, 0, 0, 0)),         // a placeholder: dropped
        ];
        let tmp = write_file("merge", &recs);
        let at = |i: u64| 8 + 168 * i;
        let wanted = vec![(at(0), 1), (at(1), 1), (at(2), 1), (at(3), 1), (at(4), 1), (at(5), 2), (at(9), 2), (at(0) + 1, 2)];
        let clubs = HashMap::from([(7842, 600)]);
        let got = read_records(&tmp, &file(), &fields, wanted, 2029, &clubs).unwrap();
        assert_eq!((got.pointed, got.misplaced), (8, 2));
        let s = &got.by_uid[&1];
        assert_eq!(s.len(), 2);
        let league = s.iter().find(|s| s.kind == 1).unwrap();
        assert_eq!(
            (league.starts, league.subs, league.goals, league.rated_apps, league.rating_sum, league.club_uid),
            (27, 21, 18, 39, 2728, Some(600))
        );
        let cup = s.iter().find(|s| s.kind == 2).unwrap();
        assert_eq!((cup.starts, cup.subs, cup.goals), (7, 3, 8));
        assert!(!got.by_uid.contains_key(&2));
        let _ = std::fs::remove_file(&tmp);
    }

    #[test]
    fn a_missing_file_is_an_error() {
        let l = layout();
        let fields = RecordFields::from_layout(&l, 168).unwrap();
        assert!(read_records(Path::new("no/such/file.cmt"), &file(), &fields, vec![], 2029, &HashMap::new()).is_err());
    }

    #[test]
    fn merges_memory_comp_stats_and_replaces_current_season_file_lines() {
        use fm_scan::CompPlayerRecord;

        let mut by_uid: HashMap<u32, Vec<SeasonStats>> = HashMap::from([
            // Stuttle: 2029/30 from the file (must be preserved).
            (
                2000185023,
                vec![SeasonStats {
                    season: 2029,
                    kind: 1,
                    team_short_id: 7842,
                    club_uid: Some(600),
                    starts: 26,
                    subs: 21,
                    goals: 17,
                    ..Default::default()
                }],
            ),
            // Calendar-year player: already had a stale 2030 file line (must be replaced, not double-counted).
            (
                42,
                vec![
                    SeasonStats { season: 2029, kind: 1, team_short_id: 900, club_uid: Some(90), starts: 20, ..Default::default() },
                    SeasonStats { season: 2030, kind: 1, team_short_id: 900, club_uid: Some(90), starts: 5, goals: 1, ..Default::default() },
                ],
            ),
            // File-only player (no active memory record): 2030 file line must be kept.
            (
                99,
                vec![SeasonStats { season: 2030, kind: 1, team_short_id: 901, club_uid: Some(91), starts: 10, ..Default::default() }],
            ),
        ]);

        let comps = vec![
            // League Two (comp 14 -> league, kind 1)
            CompStats {
                comp_uid: 14,
                records: vec![
                    CompPlayerRecord { player: 131547, team: 7842, apps: 3, subs: 3, rated_apps: 2, rating_sum: 132, ..Default::default() },
                    // Unknown short id: ignored.
                    CompPlayerRecord { player: 999999, team: 7842, apps: 2, ..Default::default() },
                ],
            },
            // EFL Cup (comp 1301427 -> cup, kind 2)
            CompStats {
                comp_uid: 1301427,
                records: vec![CompPlayerRecord { player: 131547, team: 7842, apps: 1, subs: 1, rated_apps: 1, rating_sum: 65, ..Default::default() }],
            },
            // EFL Trophy (comp 1301429 -> cup, kind 2; merges with EFL Cup into one kind=2 line)
            CompStats {
                comp_uid: 1301429,
                records: vec![CompPlayerRecord { player: 131547, team: 7842, apps: 1, subs: 1, rated_apps: 1, rating_sum: 65, ..Default::default() }],
            },
            // Calendar-year league (comp 500 -> league, kind 1)
            CompStats {
                comp_uid: 500,
                records: vec![CompPlayerRecord { player: 4200, team: 900, apps: 12, subs: 2, goals: 4, rated_apps: 11, rating_sum: 780, ..Default::default() }],
            },
        ];

        let player_uids = HashMap::from([(131547, 2000185023), (4200, 42)]);
        let team_clubs = HashMap::from([(7842, 600), (900, 90)]);
        let league_comps = HashSet::from([14, 500]);

        let (players, lines) = merge_comp_stats(&mut by_uid, &comps, 2030, &player_uids, &team_clubs, &league_comps);
        assert_eq!((players, lines), (2, 3));

        // Stuttle: 2029 league from file + 2030 league (0 starts, 3 subs) + 2030 merged cups (0 starts, 2 subs, 130/2).
        let stuttle = &by_uid[&2000185023];
        assert_eq!(stuttle.len(), 3);
        let l29 = stuttle.iter().find(|s| s.season == 2029 && s.kind == 1).unwrap();
        assert_eq!((l29.starts, l29.subs, l29.goals), (26, 21, 17));
        let l30 = stuttle.iter().find(|s| s.season == 2030 && s.kind == 1).unwrap();
        assert_eq!((l30.starts, l30.subs, l30.rated_apps, l30.rating_sum, l30.club_uid), (0, 3, 2, 132, Some(600)));
        let c30 = stuttle.iter().find(|s| s.season == 2030 && s.kind == 2).unwrap();
        assert_eq!((c30.starts, c30.subs, c30.rated_apps, c30.rating_sum, c30.club_uid), (0, 2, 2, 130, Some(600)));

        // Calendar-year player: 2029 kept, 2030 replaced (10 starts, 2 subs, 4 goals — not 15 starts / 5 goals).
        let cal = &by_uid[&42];
        assert_eq!(cal.len(), 2);
        let cal30 = cal.iter().find(|s| s.season == 2030).unwrap();
        assert_eq!((cal30.starts, cal30.subs, cal30.goals), (10, 2, 4));

        // File-only player untouched.
        assert_eq!(by_uid[&99][0].starts, 10);
    }
}
