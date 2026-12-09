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
    add_detail, read_comp_stats, read_stats_index, Candidates, ClassCount, Collected, CompSeason, CompStats, MemoryCompStats,
    RecordFields, SeasonRecord, StatsFile,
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
    let today = game_date.and_then(parse_date).ok_or("the in-game date is unknown")?;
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
    // Each team's season dates (from memory): those of its country's top league (men's or women's), so a line is dated
    // by its country's football calendar. Lower and youth leagues' own dates are not used: the Regionalliga, the
    // Primera Federación, the Primavera and English U21 leagues have January starts in the game's data.
    let mut team_leagues: HashMap<u32, CompSeason> = HashMap::new();
    let mut dated = false;
    if has_mem {
        match read_comp_stats(mem, layout, cands, classes) {
            Ok(Some(got)) => {
                mem_read = true;
                let player_uids: HashMap<u32, u32> =
                    c.players.iter().filter_map(|(p, _)| p.short_id.map(|sid| (sid, p.uid))).collect();
                let league_comps: HashSet<u32> = c.teams.iter().filter_map(|t| t.competition_uid).collect();
                team_leagues = country_calendars(c, &got.seasons);
                let clock = SeasonClock { today, team_leagues: &team_leagues };
                clock.date_lines(&mut by_uid);
                dated = true;
                let first = first_season_comps(&got, (today.1, today.2));
                let mut comps = got.comps.clone();
                comps.extend(first.iter().map(|&c| c.clone()));
                let (mem_players, mem_lines) =
                    merge_comp_stats(&mut by_uid, &comps, &clock, &player_uids, &team_clubs, &league_comps);
                let mut m = format!(
                    "memory: {mem_lines} lines for {mem_players} players from {} comps ({} objects, {} archived, {} first-season, {} with season dates)",
                    comps.len(),
                    got.objects,
                    got.archived,
                    first.len(),
                    got.seasons.len()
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

    if !dated {
        SeasonClock { today, team_leagues: &team_leagues }.date_lines(&mut by_uid);
    }
    let kept: usize = by_uid.values().map(Vec::len).sum();
    let line = format!("{kept} competitive season lines for {} players ({})", by_uid.len(), parts.join("; "));
    Ok(Some((by_uid, line)))
}

/// Each team's season dates, by team short id: the dates of the top league (by reputation, among its clubs' first
/// teams' leagues) of its club's league nation, men's and women's apart. A country whose top league has no dates (not
/// running in the save) has none: a lower league's dates are not reliable.
fn country_calendars(c: &Collected, seasons: &HashMap<u32, CompSeason>) -> HashMap<u32, CompSeason> {
    let reputation: HashMap<u32, u16> = c.competitions.iter().map(|x| (x.uid, x.reputation.unwrap_or(0))).collect();
    let country: HashMap<u32, (u32, bool)> = c
        .clubs
        .iter()
        .filter_map(|cl| {
            let nation = cl.league_nation.as_ref().or(cl.nation.as_ref())?;
            Some((cl.uid, (nation.uid, cl.is_women.unwrap_or(false))))
        })
        .collect();
    let mut top: HashMap<(u32, bool), (u16, u32)> = HashMap::new();
    for t in c.teams.iter().filter(|t| t.team_type == 0) {
        let (Some(comp), Some(&key)) = (t.competition_uid, country.get(&t.club_uid)) else { continue };
        let r = reputation.get(&comp).copied().unwrap_or(0);
        let best = top.entry(key).or_insert((r, comp));
        if (r, comp) > *best {
            *best = (r, comp);
        }
    }
    c.teams
        .iter()
        .filter_map(|t| {
            let (_, comp) = top.get(country.get(&t.club_uid)?)?;
            Some((t.short_id?, *seasons.get(comp)?))
        })
        .collect()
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

/// A game date as (year, month, day) from `YYYY-MM-DD`.
pub fn parse_date(d: &str) -> Option<(i32, u8, u8)> {
    let y: i32 = d.get(0..4)?.parse().ok()?;
    let m: u8 = d.get(5..7)?.parse().ok()?;
    let day: u8 = d.get(8..10)?.parse().ok()?;
    ((1..=12).contains(&m) && (1..=31).contains(&day)).then_some((y, m, day))
}

/// Days since 1970-01-01 (proleptic Gregorian), for comparing dates.
fn day_number(y: i32, m: u8, d: u8) -> i64 {
    let (y, m) = (i64::from(if m <= 2 { y - 1 } else { y }), i64::from(m));
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(d) - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// The most days before its first day that a season is taken to have begun: the game sets up a competition's new
/// season before it kicks off, and a fixture list can start earlier than the competition's template date.
const SEASON_LEAD_DAYS: i64 = 28;

/// The season (its start year) a competition with `season` dates is in on `date`. A calendar-year league
/// (`CompSeason::calendar`) is in the year of its latest start (its month and day) on or before `date`, counting a
/// season as begun up to half its break (at most four weeks) early. Every other competition, and one without dates,
/// starts its season in July (`current_season`): their template dates are not reliable enough to go by (Ligue 3's
/// says 17 October; its 2030/31 was under way in August).
pub fn season_at(season: Option<CompSeason>, (y, m, d): (i32, u8, u8)) -> u16 {
    let Some(s) = season.filter(CompSeason::calendar) else {
        return if m >= 7 { y as u16 } else { (y - 1) as u16 };
    };
    // a 29 February start is taken as the 28th, so every year has it
    let start = |year: i32| day_number(year, s.start.0, s.start.1.min(if s.start.0 == 2 { 28 } else { 31 }));
    let gap = (start(2001) - day_number(2001, s.end.0, s.end.1)).rem_euclid(365);
    let lead = (gap / 2).min(SEASON_LEAD_DAYS);
    let today = day_number(y, m, d);
    for year in [y + 1, y, y - 1] {
        if today >= start(year) - lead {
            return year as u16;
        }
    }
    (y - 2) as u16
}

/// Dates season lines by each team's country's football calendar (`country_calendars`): the season a record is in, how
/// many seasons ago that is and whether the country plays a calendar year. Cups, lower leagues and youth teams follow
/// it (their own dates are not used); a team without known dates starts its season in July.
pub struct SeasonClock<'a> {
    pub today: (i32, u8, u8),
    /// Season dates of each team's country's top league, by team short id.
    pub team_leagues: &'a HashMap<u32, CompSeason>,
}

impl SeasonClock<'_> {
    fn rule(&self, team: u32) -> Option<CompSeason> {
        self.team_leagues.get(&team).copied()
    }

    /// Sets every file line's `ago` and `calendar` from its team's league and drops lines from before last season.
    /// Lines from memory are dated as they are merged (`merge_comp_stats`).
    pub fn date_lines(&self, by_uid: &mut HashMap<u32, Vec<SeasonStats>>) {
        for lines in by_uid.values_mut() {
            lines.retain_mut(|s| {
                let rule = self.rule(s.team_short_id);
                let ago = i32::from(season_at(rule, self.today)) - i32::from(s.season);
                s.calendar = rule.is_some_and(|r| r.calendar());
                s.ago = ago.clamp(0, 255) as u8;
                (0..=1).contains(&ago)
            });
        }
        by_uid.retain(|_, l| !l.is_empty());
    }
}

/// The archived competitions that are really the season in progress: in the first season of a new save every
/// `GAME_COMP_STATS` object is flagged archived, since the season has no earlier one (seen 2026-12-09 on 27.1.1.0:
/// 223 objects, none live, the Premier League's holding four rounds). One is taken when its competition has no live
/// object and `today` (month, day) falls inside the competition's own season dates. Last season's object of a
/// competition that has rolled over sits beside a live one; a finished tournament's is outside its dates; a competition
/// without dates (youth, reserve and international ones) is left out, as its season cannot be told.
pub fn first_season_comps(got: &MemoryCompStats, today: (u8, u8)) -> Vec<&CompStats> {
    got.archived_comps
        .iter()
        .filter(|c| !got.live.contains(&c.comp_uid))
        .filter(|c| got.seasons.get(&c.comp_uid).is_some_and(|s| s.contains(today)))
        .collect()
}

/// Merges in-memory current-season competition records (`GAME_COMP_STATS`) into `by_uid`.
///
/// Each competition is classified as league (`kind = 1`) when its uid appears in `league_comps` (any team's league
/// competition), else cup (`kind = 2`). Multiple competitions of the same `kind` and `team` merge into one line. A
/// record's season is its team's league's season today (`SeasonClock`), so a calendar-year league's season is its
/// year. File lines for the same season and team are replaced (the file may hold part of the season in progress), so
/// nothing is counted twice, while other seasons and teams remain untouched. Lines from memory are the season in
/// progress (`ago` 0); `by_uid` should be dated (`SeasonClock::date_lines`) first.
/// Returns `(players_updated, lines_added)`.
pub fn merge_comp_stats(
    by_uid: &mut HashMap<u32, Vec<SeasonStats>>,
    comps: &[CompStats],
    clock: &SeasonClock,
    player_uids: &HashMap<u32, u32>,
    team_clubs: &HashMap<u32, u32>,
    league_comps: &HashSet<u32>,
) -> (usize, usize) {
    let mut mem_by_uid: HashMap<u32, Vec<SeasonStats>> = HashMap::new();
    // whether each line's season is a calendar year, from the dates that dated it
    let mut calendar: HashMap<(u16, u32), bool> = HashMap::new();
    for comp in comps {
        let kind: u8 = if league_comps.contains(&comp.comp_uid) { 1 } else { 2 };
        for rec in &comp.records {
            let Some(&uid) = player_uids.get(&rec.player) else { continue };
            let rule = clock.rule(rec.team);
            let season = season_at(rule, clock.today);
            calendar.entry((season, rec.team)).or_insert(rule.is_some_and(|r| r.calendar()));
            add_record(mem_by_uid.entry(uid).or_default(), rec.to_season_record(season, kind), team_clubs);
        }
    }
    for s in mem_by_uid.values_mut().flatten() {
        s.calendar = calendar.get(&(s.season, s.team_short_id)).copied().unwrap_or(false);
    }
    let players = mem_by_uid.len();
    let mut lines = 0usize;
    for (uid, mem_lines) in mem_by_uid {
        lines += mem_lines.len();
        let entry = by_uid.entry(uid).or_default();
        let held: HashSet<(u16, u32)> = mem_lines.iter().map(|s| (s.season, s.team_short_id)).collect();
        entry.retain(|s| !held.contains(&(s.season, s.team_short_id)));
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

    const LEAGUE_TWO: CompSeason = CompSeason { start: (8, 2), end: (5, 25) };
    const BRASILEIRAO: CompSeason = CompSeason { start: (1, 22), end: (12, 2) };

    #[test]
    fn days_count_from_1970() {
        assert_eq!(day_number(1970, 1, 1), 0);
        assert_eq!(day_number(2000, 3, 1) - day_number(2000, 2, 28), 2);
        assert_eq!(day_number(2031, 1, 1) - day_number(2030, 1, 1), 365);
    }

    #[test]
    fn each_league_is_in_its_own_season() {
        // August to May: named by the year it starts, from July
        assert_eq!(season_at(Some(LEAGUE_TWO), (2030, 9, 1)), 2030);
        assert_eq!(season_at(Some(LEAGUE_TWO), (2031, 3, 1)), 2030);
        assert_eq!(season_at(Some(LEAGUE_TWO), (2031, 6, 30)), 2030);
        assert_eq!(season_at(Some(LEAGUE_TWO), (2031, 7, 1)), 2031);
        // an August to December youth league is the same, and not a calendar year
        let u18 = CompSeason { start: (8, 20), end: (12, 10) };
        assert!(!u18.calendar());
        assert_eq!(season_at(Some(u18), (2031, 3, 1)), 2030);
        // a calendar year, with a 51-day break: under way from 28 December
        assert_eq!(season_at(Some(BRASILEIRAO), (2030, 9, 1)), 2030);
        assert_eq!(season_at(Some(BRASILEIRAO), (2030, 12, 27)), 2030);
        assert_eq!(season_at(Some(BRASILEIRAO), (2030, 12, 28)), 2031);
        assert_eq!(season_at(Some(BRASILEIRAO), (2031, 3, 1)), 2031);
        // no dates: a season starts in July
        assert_eq!(season_at(None, (2031, 3, 1)), 2030);
        assert_eq!(season_at(None, (2031, 7, 1)), 2031);
        assert!(BRASILEIRAO.calendar() && !LEAGUE_TWO.calendar());
    }

    #[test]
    fn in_march_a_calendar_year_league_is_a_season_ahead() {
        use fm_scan::CompPlayerRecord;
        // 2031-03-01: League Two is in 2030/31, the Brasileirão in 2031. The file has Aveley's 2029/30 and 2030/31
        // (part) and the Brazilian club's 2029 and 2030.
        let line = |season, team| SeasonStats { season, kind: 1, team_short_id: team, starts: 1, ..Default::default() };
        let mut by_uid = HashMap::from([
            (1, vec![line(2029, 7842), line(2030, 7842)]),
            (2, vec![line(2029, 900), line(2030, 900)]),
        ]);
        let team_leagues = HashMap::from([(7842, LEAGUE_TWO), (900, BRASILEIRAO)]);
        let clock = SeasonClock { today: (2031, 3, 1), team_leagues: &team_leagues };
        clock.date_lines(&mut by_uid);
        let dated = |uid: u32| {
            let mut v: Vec<(u16, u8, bool)> = by_uid[&uid].iter().map(|s| (s.season, s.ago, s.calendar)).collect();
            v.sort();
            v
        };
        assert_eq!(dated(1), vec![(2029, 1, false), (2030, 0, false)]);
        // 2029 is two seasons ago there, so dropped
        assert_eq!(dated(2), vec![(2030, 1, true)]);

        let comps = vec![
            CompStats { comp_uid: 14, records: vec![CompPlayerRecord { player: 10, team: 7842, apps: 20, ..Default::default() }] },
            CompStats { comp_uid: 500, records: vec![CompPlayerRecord { player: 20, team: 900, apps: 3, ..Default::default() }] },
        ];
        let player_uids = HashMap::from([(10, 1), (20, 2)]);
        merge_comp_stats(&mut by_uid, &comps, &clock, &player_uids, &HashMap::new(), &HashSet::from([14, 500]));
        let mut br: Vec<(u16, u8, u16)> = by_uid[&2].iter().map(|s| (s.season, s.ago, s.starts + s.subs)).collect();
        br.sort();
        // the finished 2030 season is kept as last season; the new one is this season
        assert_eq!(br, vec![(2030, 1, 1), (2031, 0, 3)]);
        let mut en: Vec<(u16, u8, u16)> = by_uid[&1].iter().map(|s| (s.season, s.ago, s.starts + s.subs)).collect();
        en.sort();
        // League Two's partial 2030/31 file line is replaced by memory's
        assert_eq!(en, vec![(2029, 1, 1), (2030, 0, 20)]);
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
    fn first_season_comps_takes_archived_competitions_in_their_season_without_a_live_object() {
        use fm_scan::CompPlayerRecord;
        let comp = |comp_uid: u32| CompStats { comp_uid, records: vec![CompPlayerRecord { player: 1, team: 2, apps: 1, ..Default::default() }] };
        let english = CompSeason { start: (8, 21), end: (5, 30) };
        let euro = CompSeason { start: (6, 11), end: (7, 12) };
        let got = MemoryCompStats {
            // 11 Premier League (first season), 14 League Two (rolled over: has a live object), 900 a finished
            // tournament, 95041307 a youth league without dates
            archived_comps: vec![comp(11), comp(14), comp(900), comp(95041307)],
            live: HashSet::from([14]),
            seasons: HashMap::from([(11, english), (14, english), (900, euro)]),
            ..Default::default()
        };
        let uids = |v: Vec<&CompStats>| v.iter().map(|c| c.comp_uid).collect::<Vec<_>>();
        assert_eq!(uids(first_season_comps(&got, (9, 13))), vec![11]);
        assert_eq!(uids(first_season_comps(&got, (1, 2))), vec![11]);
        assert_eq!(uids(first_season_comps(&got, (6, 20))), vec![900]);
        assert!(first_season_comps(&got, (8, 1)).is_empty());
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

        let team_leagues = HashMap::from([(7842, LEAGUE_TWO), (900, BRASILEIRAO)]);
        let clock = SeasonClock { today: (2030, 9, 1), team_leagues: &team_leagues };
        let (players, lines) = merge_comp_stats(&mut by_uid, &comps, &clock, &player_uids, &team_clubs, &league_comps);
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
        assert_eq!((cal30.starts, cal30.subs, cal30.goals, cal30.ago, cal30.calendar), (10, 2, 4, 0, true));
        assert!(stuttle.iter().all(|s| !s.calendar));

        // File-only player untouched.
        assert_eq!(by_uid[&99][0].starts, 10);
    }
}
