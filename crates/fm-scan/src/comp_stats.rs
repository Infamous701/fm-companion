//! Per-competition season statistics in memory (layout sections `comp_stats` and `comp_stats_record`).
//!
//! The statistics file (`season_stats.rs`) lags the season in progress. The game holds the current season's
//! competitive records for every player in memory inside `.?AVGAME_COMP_STATS@@` objects, one per competition and
//! season. Archived objects (`archived == archived_value`, `0xFFFFFFFF`) normally hold a finished season, but in the
//! first season of a new save the season in progress is flagged the same way (it has no earlier season); they are
//! returned apart (`MemoryCompStats::archived_comps`) for `fm-sync` to decide. Every object holds a vector of pointers
//! to 172-byte player records. See `docs/season-stats.md`.

use std::collections::{HashMap, HashSet};

use fm_layout::Layout;
use fm_memory::ProcessMemory;

use crate::candidates::Candidates;
use crate::decode::FmDate;
use crate::recognise::ClassCount;
use crate::season_stats::SeasonRecord;
use crate::stat_detail::{Detail, DetailFields};

/// More players than any single competition has: a longer vector is a misread.
const MAX_PLAYERS_PER_COMP: u64 = 65_536;
/// Maximum span (in bytes) coalesced into a single `read_vec` call when reading pooled records.
const COALESCE_SPAN: u64 = 64 * 1024;

/// One player's decoded record from a `GAME_COMP_STATS` object (layout section `comp_stats_record`).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct CompPlayerRecord {
    /// Player short id (`object.short_id`, person part + 0x8).
    pub player: u32,
    /// Team short id (`object.short_id` of a `TEAM`).
    pub team: u32,
    /// Sum of match ratings x 10.
    pub rating_sum: u16,
    /// Total appearances (starts + subs).
    pub apps: u8,
    /// Appearances as a substitute (`starts = apps.saturating_sub(subs)`).
    pub subs: u8,
    /// Appearances with a rating (average = `rating_sum / (rated_apps * 10)`).
    pub rated_apps: u8,
    pub goals: u8,
    pub assists: u8,
    pub player_of_match: u8,
    pub yellows: u8,
    pub reds: u8,
    pub minutes: u32,
    pub xg: f32,
    pub xa: f32,
    pub fouls: u16,
    pub fouls_against: u16,
    /// The detailed statistics; `None` when the layout does not map them all.
    pub detail: Option<Detail>,
}

impl CompPlayerRecord {
    /// Appearances in the starting XI (`apps - subs`, clamped at 0).
    pub fn starts(self) -> u8 {
        self.apps.saturating_sub(self.subs)
    }

    /// Converts into the `SeasonRecord` shape the file path produces, given `season` and `kind` (1 league, 2 cup).
    pub fn to_season_record(self, season: u16, kind: u8) -> SeasonRecord {
        SeasonRecord {
            team: self.team,
            season,
            kind,
            starts: self.starts(),
            subs: self.subs,
            goals: self.goals,
            assists: self.assists,
            player_of_match: self.player_of_match,
            yellows: self.yellows,
            reds: self.reds,
            rated_apps: self.rated_apps,
            rating_sum: self.rating_sum,
            fouls: self.fouls,
            fouls_against: self.fouls_against,
            detail: self.detail,
        }
    }
}

/// One non-archived `GAME_COMP_STATS` object: one competition's season in progress.
#[derive(Debug, Clone, PartialEq)]
pub struct CompStats {
    /// Competition unique id (`COMP + comp_stats.comp_id`, matching `competition.competition_uid`).
    pub comp_uid: u32,
    /// Every player record with at least one appearance.
    pub records: Vec<CompPlayerRecord>,
}

/// When a competition's season runs, as month and day (layout `comp_stats.season_start` / `season_end` on the COMP
/// object, whose year is a stale template's): Brasileirão (1, 22) to (12, 2), Premier League (8, 21) to (5, 30).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompSeason {
    pub start: (u8, u8),
    pub end: (u8, u8),
}

impl CompSeason {
    /// From the two game dates; `None` when either is not a date.
    pub fn from_dates(start: FmDate, end: FmDate) -> Option<CompSeason> {
        let md = |d: FmDate| -> Option<(u8, u8)> {
            let iso = d.iso()?;
            Some((iso.get(5..7)?.parse().ok()?, iso.get(8..10)?.parse().ok()?))
        };
        Some(CompSeason { start: md(start)?, end: md(end)? })
    }

    /// The latest month a calendar-year league starts in (Sweden and Norway in April).
    pub const CALENDAR_START_BY: u8 = 4;

    /// `true` for a calendar-year league (named "2030"): its season starts by April and ends the same year. A
    /// season that ends earlier in the year than it starts spans two (named "2030/31"), and so does one that starts
    /// later in the year and ends in it: those are stages or youth competitions of European-style seasons (the U18
    /// leagues of English clubs, August to December).
    pub fn calendar(&self) -> bool {
        self.start <= self.end && self.start.0 <= Self::CALENDAR_START_BY
    }

    /// `true` when `(month, day)` falls between the start and the end, both included (a season that ends earlier in
    /// the year than it starts wraps over the new year).
    pub fn contains(&self, md: (u8, u8)) -> bool {
        if self.start <= self.end {
            self.start <= md && md <= self.end
        } else {
            md >= self.start || md <= self.end
        }
    }
}

/// Everything read from `GAME_COMP_STATS` objects in memory.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MemoryCompStats {
    pub comps: Vec<CompStats>,
    /// When each competition's season runs, by competition uid, for every object (archived ones too) whose COMP has
    /// both dates; empty when the layout has no `season_start` / `season_end`.
    pub seasons: HashMap<u32, CompSeason>,
    /// Total `GAME_COMP_STATS` objects found in memory.
    pub objects: usize,
    /// Objects whose `archived` flag matched `archived_value`.
    pub archived: usize,
    /// The records of archived objects, one per competition (the copy with the most records: a competition can have
    /// two identical objects). In the first season of a new save every object is flagged archived, the one in
    /// progress too (it has no earlier season); `fm-sync` decides which of these are the season in progress.
    pub archived_comps: Vec<CompStats>,
    /// Competitions that have a non-archived object (with or without records).
    pub live: HashSet<u32>,
    /// Non-fatal problems encountered while reading individual objects or records.
    pub problems: Vec<String>,
}

/// Checked offsets from the layout's `comp_stats` and `comp_stats_record` sections.
#[derive(Debug, Clone)]
pub struct CompStatsFields {
    class: String,
    comp: u64,
    comp_id: u64,
    archived: u64,
    archived_value: u32,
    /// `season_start`, `season_end` on the COMP object, when the layout has both.
    season_dates: Option<(u64, u64)>,
    players: u64,
    record_size: usize,
    rec: [usize; 16],
    detail: Option<DetailFields>,
}

const REC_FIELDS: [(&str, usize); 16] = [
    ("player", 4),
    ("team", 4),
    ("rating_sum", 2),
    ("apps", 1),
    ("rated_apps", 1),
    ("goals", 1),
    ("xg", 4),
    ("xa", 4),
    ("minutes", 4),
    ("fouls", 2),
    ("fouls_against", 2),
    ("subs", 1),
    ("assists", 1),
    ("yellows", 1),
    ("reds", 1),
    ("player_of_match", 1),
];

impl CompStatsFields {
    /// Resolves and bounds-checks every field needed from `layout`.
    /// `Ok(None)` when the layout has no `comp_stats` section.
    pub fn from_layout(layout: &Layout) -> Result<Option<CompStatsFields>, String> {
        let Some(section) = layout.section("comp_stats") else { return Ok(None) };
        let class = layout
            .class_name("comp_stats")
            .ok_or("the layout has comp_stats but no class_names.comp_stats")?
            .to_string();
        let get = |name: &str| section.get(name).ok_or_else(|| format!("the layout has no comp_stats.{name}"));
        let (comp, comp_id, archived, players) = (get("comp")?, get("comp_id")?, get("archived")?, get("players")?);
        let archived_value = archived
            .extra
            .get("archived_value")
            .and_then(|v| v.as_u64())
            .and_then(|v| u32::try_from(v).ok())
            .ok_or("comp_stats.archived has no u32 archived_value")?;
        let record_size = players
            .extra
            .get("record_size")
            .and_then(|v| v.as_u64())
            .filter(|&n| n > 0)
            .map(|n| n as usize)
            .ok_or("comp_stats.players has no positive record_size")?;
        let mut rec = [0usize; 16];
        for (i, &(name, width)) in REC_FIELDS.iter().enumerate() {
            let f = layout.field("comp_stats_record", name).map_err(|e| e.to_string())?;
            let o = f.offset.get() as usize;
            if o + width > record_size {
                return Err(format!("comp_stats_record.{name} lies outside a {record_size}-byte record"));
            }
            rec[i] = o;
        }
        let detail = DetailFields::from_layout(layout, "comp_stats_record", record_size)?;
        let season_dates = match (section.get("season_start"), section.get("season_end")) {
            (Some(s), Some(e)) => Some((s.offset.get(), e.offset.get())),
            _ => None,
        };
        Ok(Some(CompStatsFields {
            class,
            comp: comp.offset.get(),
            comp_id: comp_id.offset.get(),
            archived: archived.offset.get(),
            archived_value,
            season_dates,
            players: players.offset.get(),
            record_size,
            rec,
            detail,
        }))
    }

    /// Decodes one player record. `None` for the wrong size or zero appearances.
    pub fn decode(&self, buf: &[u8]) -> Option<CompPlayerRecord> {
        if buf.len() != self.record_size {
            return None;
        }
        let u8_at = |i: usize| buf[self.rec[i]];
        let u16_at = |i: usize| u16::from_le_bytes([buf[self.rec[i]], buf[self.rec[i] + 1]]);
        let u32_at = |i: usize| {
            let o = self.rec[i];
            u32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], buf[o + 3]])
        };
        let f32_at = |i: usize| {
            let v = f32::from_bits(u32_at(i));
            if v.is_finite() { v } else { 0.0 }
        };
        let apps = u8_at(3);
        if apps == 0 {
            return None;
        }
        Some(CompPlayerRecord {
            player: u32_at(0),
            team: u32_at(1),
            rating_sum: u16_at(2),
            apps,
            rated_apps: u8_at(4),
            goals: u8_at(5),
            xg: f32_at(6),
            xa: f32_at(7),
            minutes: u32_at(8),
            fouls: u16_at(9),
            fouls_against: u16_at(10),
            subs: u8_at(11),
            assists: u8_at(12),
            yellows: u8_at(13),
            reds: u8_at(14),
            player_of_match: u8_at(15),
            detail: self.detail.as_ref().map(|d| d.decode(buf)),
        })
    }
}

/// Reads every `GAME_COMP_STATS` object in memory: non-archived ones into `comps`, archived ones (one per
/// competition) into `archived_comps`.
///
/// `Ok(None)` when the layout has no `comp_stats` section. `Err` only for a broken layout; unreadable objects or
/// records are skipped and noted in `MemoryCompStats::problems`.
pub fn read_comp_stats(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    cands: &Candidates,
    classes: &[ClassCount],
) -> Result<Option<MemoryCompStats>, String> {
    let Some(f) = CompStatsFields::from_layout(layout)? else { return Ok(None) };
    let mut objects: Vec<u64> = classes
        .iter()
        .filter(|c| c.info.type_name == f.class)
        .flat_map(|c| {
            let off = u64::from(c.info.class_offset);
            cands.by_target[&c.info.vtable].iter().filter_map(move |&slot| slot.checked_sub(off))
        })
        .collect();
    objects.sort_unstable();
    objects.dedup();

    let mut out = MemoryCompStats { objects: objects.len(), ..Default::default() };
    for obj in objects {
        let archived = match mem.read_u32(obj + f.archived) {
            Ok(v) => v,
            Err(e) => {
                out.problems.push(format!("comp_stats {obj:#x}: cannot read archived flag: {e}"));
                continue;
            }
        };
        let is_archived = archived == f.archived_value;
        if is_archived {
            out.archived += 1;
        }
        let comp_ptr = match mem.read_u64(obj + f.comp) {
            Ok(0) => {
                out.problems.push(format!("comp_stats {obj:#x}: null COMP pointer"));
                continue;
            }
            Ok(p) => p,
            Err(e) => {
                out.problems.push(format!("comp_stats {obj:#x}: cannot read COMP pointer: {e}"));
                continue;
            }
        };
        let comp_uid = match mem.read_u32(comp_ptr + f.comp_id) {
            Ok(id) => id,
            Err(e) => {
                out.problems.push(format!("comp_stats {obj:#x}: cannot read COMP id at {comp_ptr:#x}: {e}"));
                continue;
            }
        };
        if let Some((start, end)) = f.season_dates {
            if let Some(season) = comp_season(mem, comp_ptr, start, end) {
                if is_archived {
                    out.seasons.entry(comp_uid).or_insert(season);
                } else {
                    out.seasons.insert(comp_uid, season);
                }
            }
        }
        if !is_archived {
            out.live.insert(comp_uid);
        }
        let (begin, end) = match (mem.read_u64(obj + f.players), mem.read_u64(obj + f.players + 8)) {
            (Ok(b), Ok(e)) => (b, e),
            _ => {
                out.problems.push(format!("comp_stats {obj:#x} (comp {comp_uid}): cannot read players vector"));
                continue;
            }
        };
        if begin == end {
            continue;
        }
        if begin == 0 || end < begin || (end - begin) % 8 != 0 || (end - begin) / 8 > MAX_PLAYERS_PER_COMP {
            out.problems.push(format!(
                "comp_stats {obj:#x} (comp {comp_uid}): implausible players vector {begin:#x}..{end:#x}"
            ));
            continue;
        }
        let raw_ptrs = match mem.read_vec(begin, (end - begin) as usize) {
            Ok(b) => b,
            Err(e) => {
                out.problems.push(format!("comp_stats {obj:#x} (comp {comp_uid}): cannot read players vector: {e}"));
                continue;
            }
        };
        let mut ptrs: Vec<u64> = raw_ptrs
            .chunks_exact(8)
            .map(|w| u64::from_le_bytes(w.try_into().unwrap()))
            .filter(|&p| p != 0)
            .collect();
        if ptrs.is_empty() {
            continue;
        }
        ptrs.sort_unstable();
        ptrs.dedup();

        let records = read_pooled_records(mem, &f, &ptrs, comp_uid, &mut out.problems);
        if records.is_empty() {
            continue;
        }
        if !is_archived {
            out.comps.push(CompStats { comp_uid, records });
        } else if let Some(have) = out.archived_comps.iter_mut().find(|c| c.comp_uid == comp_uid) {
            if records.len() > have.records.len() {
                have.records = records;
            }
        } else {
            out.archived_comps.push(CompStats { comp_uid, records });
        }
    }
    Ok(Some(out))
}

/// A COMP object's season dates (`None` when either cannot be read or is not a date).
fn comp_season(mem: &dyn ProcessMemory, comp: u64, start: u64, end: u64) -> Option<CompSeason> {
    let s = FmDate::decode(mem.read_u32(comp + start).ok()?)?;
    let e = FmDate::decode(mem.read_u32(comp + end).ok()?)?;
    CompSeason::from_dates(s, e)
}

/// Reads records at sorted `ptrs`, coalescing nearby addresses into 64 KB chunks to avoid tens of thousands of small
/// OS reads, and falling back to per-record reads if a chunk spans an unmapped gap.
fn read_pooled_records(
    mem: &dyn ProcessMemory,
    f: &CompStatsFields,
    ptrs: &[u64],
    comp_uid: u32,
    problems: &mut Vec<String>,
) -> Vec<CompPlayerRecord> {
    let size = f.record_size as u64;
    let mut records = Vec::with_capacity(ptrs.len());
    let mut i = 0;
    while i < ptrs.len() {
        let start = ptrs[i];
        let mut j = i + 1;
        while j < ptrs.len() && ptrs[j].saturating_sub(start).saturating_add(size) <= COALESCE_SPAN {
            j += 1;
        }
        let span_len = (ptrs[j - 1] - start + size) as usize;
        if let Ok(chunk) = mem.read_vec(start, span_len) {
            for &p in &ptrs[i..j] {
                let off = (p - start) as usize;
                if let Some(rec) = f.decode(&chunk[off..off + f.record_size]) {
                    records.push(rec);
                }
            }
        } else {
            for &p in &ptrs[i..j] {
                match mem.read_vec(p, f.record_size) {
                    Ok(buf) => {
                        if let Some(rec) = f.decode(&buf) {
                            records.push(rec);
                        }
                    }
                    Err(e) => {
                        problems.push(format!("comp {comp_uid}: cannot read player record at {p:#x}: {e}"));
                    }
                }
            }
        }
        i = j;
    }
    records
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidates::collect_candidates;
    use crate::fixture::Fixture;
    use crate::recognise::classify;
    use fm_memory::{ProcessMemory, Region};

    fn off(f: &Fixture, sec: &str, name: &str) -> u64 {
        f.layout.field(sec, name).unwrap().offset.get()
    }

    fn write_record(f: &mut Fixture, r: CompPlayerRecord) -> u64 {
        let size = f.layout.field("comp_stats", "players").unwrap().extra["record_size"].as_u64().unwrap() as usize;
        let addr = f.alloc(size);
        let types: Vec<fm_layout::FieldType> = crate::stat_detail::DETAIL_STATS
            .iter()
            .map(|n| f.layout.field("comp_stats_record", n).unwrap().ty)
            .collect();
        let mut put = |name: &str, bytes: &[u8]| {
            let o = off(f, "comp_stats_record", name);
            for (i, &b) in bytes.iter().enumerate() {
                f.w8(addr + o + i as u64, b);
            }
        };
        put("player", &r.player.to_le_bytes());
        put("team", &r.team.to_le_bytes());
        put("rating_sum", &r.rating_sum.to_le_bytes());
        put("apps", &[r.apps]);
        put("rated_apps", &[r.rated_apps]);
        put("goals", &[r.goals]);
        put("xg", &r.xg.to_le_bytes());
        put("xa", &r.xa.to_le_bytes());
        put("minutes", &r.minutes.to_le_bytes());
        put("fouls", &r.fouls.to_le_bytes());
        put("fouls_against", &r.fouls_against.to_le_bytes());
        put("subs", &[r.subs]);
        put("assists", &[r.assists]);
        put("yellows", &[r.yellows]);
        put("reds", &[r.reds]);
        put("player_of_match", &[r.player_of_match]);
        if let Some(d) = r.detail {
            for ((name, v), ty) in crate::stat_detail::DETAIL_STATS.iter().zip(d).zip(types) {
                match ty {
                    fm_layout::FieldType::U8 => put(name, &[v as u8]),
                    fm_layout::FieldType::U16 => put(name, &(v as u16).to_le_bytes()),
                    fm_layout::FieldType::F32 => put(name, &(v as f32 / 100.0).to_le_bytes()),
                    _ => put(name, &v.to_le_bytes()),
                }
            }
        }
        addr
    }

    fn add_comp_stats(f: &mut Fixture, vt: u64, comp_uid: u32, archived: u32, rec_ptrs: &[u64]) -> u64 {
        add_dated_comp_stats(f, vt, comp_uid, archived, rec_ptrs, None)
    }

    /// An `fm_date` word: year in the upper 16 bits, day of the year below.
    fn fm_date(year: u32, day: u32) -> u32 {
        (year << 16) | day
    }

    fn add_dated_comp_stats(
        f: &mut Fixture,
        vt: u64,
        comp_uid: u32,
        archived: u32,
        rec_ptrs: &[u64],
        dates: Option<(u32, u32)>,
    ) -> u64 {
        let obj = f.add_big_object(vt, 0x1320);
        let comp = f.alloc(0x200);
        if let Some((start, end)) = dates {
            let (s, e) = (off(f, "comp_stats", "season_start"), off(f, "comp_stats", "season_end"));
            f.w32(comp + s, start);
            f.w32(comp + e, end);
        }
        let comp_id_off = off(f, "comp_stats", "comp_id");
        f.w32(comp + comp_id_off, comp_uid);
        let comp_off = off(f, "comp_stats", "comp");
        f.w64(obj + comp_off, comp);
        let arch_off = off(f, "comp_stats", "archived");
        f.w32(obj + arch_off, archived);
        if !rec_ptrs.is_empty() {
            let vec_buf = f.alloc(8 * rec_ptrs.len());
            for (i, &p) in rec_ptrs.iter().enumerate() {
                f.w64(vec_buf + 8 * i as u64, p);
            }
            let players_off = off(f, "comp_stats", "players");
            f.w64(obj + players_off, vec_buf);
            f.w64(obj + players_off + 8, vec_buf + 8 * rec_ptrs.len() as u64);
        }
        obj
    }

    fn run(f: &Fixture) -> Result<Option<MemoryCompStats>, String> {
        let (mem, module) = f.build();
        let regions: Vec<Region> = mem.regions().unwrap().into_iter().filter(|r| r.is_game_data()).collect();
        let cands = collect_candidates(&mem, &regions, module.clone(), 1 << 16);
        let classes = classify(&mem, &f.layout, &module, &cands).unwrap().classes;
        read_comp_stats(&mem, &f.layout, &cands, &classes)
    }

    /// Jonny Stuttle's League Two 2030/31 record (docs/season-stats.md).
    fn stuttle_l2() -> CompPlayerRecord {
        CompPlayerRecord {
            player: 131547,
            team: 7842,
            rating_sum: 132,
            apps: 3,
            subs: 3,
            rated_apps: 2,
            goals: 0,
            assists: 0,
            player_of_match: 0,
            yellows: 0,
            reds: 0,
            minutes: 82,
            xg: 0.16,
            xa: 0.03,
            fouls: 2,
            fouls_against: 1,
            detail: Some(detail(&[("minutes", 82), ("xg", 16), ("xa", 3), ("passes_attempted", 27), ("passes_completed", 27)])),
        }
    }

    /// A detail with `set` and the rest 0.
    fn detail(set: &[(&str, u32)]) -> crate::stat_detail::Detail {
        let mut d = [0u32; crate::stat_detail::DETAIL_LEN];
        for (n, v) in set {
            d[crate::stat_detail::DETAIL_STATS.iter().position(|s| s == n).unwrap()] = *v;
        }
        d
    }

    /// Sean Smith's League Two 2030/31 record (docs/season-stats.md).
    fn smith_l2() -> CompPlayerRecord {
        CompPlayerRecord {
            player: 99999,
            team: 8000,
            rating_sum: 222,
            apps: 3,
            subs: 0,
            rated_apps: 3,
            goals: 2,
            assists: 2,
            player_of_match: 1,
            yellows: 0,
            reds: 0,
            minutes: 270,
            xg: 1.40,
            xa: 0.55,
            fouls: 3,
            fouls_against: 4,
            detail: Some(detail(&[("minutes", 270), ("xg", 140), ("xa", 55)])),
        }
    }

    #[test]
    fn reads_active_competitions_and_skips_archived() {
        let mut f = Fixture::new();
        let class = f.layout.class_name("comp_stats").unwrap().to_string();
        let vt = f.add_class(&class, 0);

        let stuttle = stuttle_l2();
        let smith = smith_l2();
        let empty = CompPlayerRecord { player: 12345, team: 7842, apps: 0, ..Default::default() };
        assert!(stuttle.detail.is_some());

        let p1 = write_record(&mut f, stuttle);
        let p2 = write_record(&mut f, smith);
        let p_empty = write_record(&mut f, empty);
        let p_archived = write_record(&mut f, stuttle);

        // Active League Two (comp 14), with one null pointer and one 0-apps placeholder.
        add_comp_stats(&mut f, vt, 14, 0, &[p1, 0, p_empty, p2]);
        // Archived 2029/30 League Two (comp 14): must be skipped.
        add_comp_stats(&mut f, vt, 14, u32::MAX, &[p_archived]);
        // Active EFL Cup (comp 1301427) with no records yet.
        add_comp_stats(&mut f, vt, 1301427, 1, &[]);

        let res = run(&f).unwrap().unwrap();
        assert!(res.problems.is_empty(), "{:?}", res.problems);
        assert_eq!(res.objects, 3);
        assert_eq!(res.archived, 1);
        assert_eq!(res.comps.len(), 1);
        assert_eq!(res.comps[0].comp_uid, 14);
        assert_eq!(res.comps[0].records, vec![stuttle, smith]);
        // the archived object is kept apart, and both competitions with a live object are known
        assert_eq!(res.archived_comps.len(), 1);
        assert_eq!(res.archived_comps[0].comp_uid, 14);
        assert_eq!(res.archived_comps[0].records, vec![stuttle]);
        assert_eq!(res.live, HashSet::from([14, 1301427]));

        // Check SeasonRecord conversion (starts = apps - subs).
        let sr = stuttle.to_season_record(2030, 1);
        assert_eq!((sr.starts, sr.subs, sr.rated_apps, sr.rating_sum, sr.team), (0, 3, 2, 132, 7842));
        let sr_smith = smith.to_season_record(2030, 1);
        assert_eq!((sr_smith.starts, sr_smith.subs, sr_smith.goals, sr_smith.assists, sr_smith.player_of_match), (3, 0, 2, 2, 1));
    }

    #[test]
    fn keeps_one_archived_object_per_competition() {
        // A new save's first season: every object is flagged archived, and a competition can have two identical
        // copies (seen 2026-12-09 on 27.1.1.0). One copy per competition is kept, the one with more records.
        let mut f = Fixture::new();
        let class = f.layout.class_name("comp_stats").unwrap().to_string();
        let vt = f.add_class(&class, 0);
        let (stuttle, smith) = (stuttle_l2(), smith_l2());
        let a = write_record(&mut f, stuttle);
        let b = write_record(&mut f, smith);
        let c = write_record(&mut f, stuttle);
        add_comp_stats(&mut f, vt, 11, u32::MAX, &[c]);
        add_comp_stats(&mut f, vt, 11, u32::MAX, &[a, b]);

        let res = run(&f).unwrap().unwrap();
        assert!(res.problems.is_empty(), "{:?}", res.problems);
        assert_eq!((res.objects, res.archived), (2, 2));
        assert!(res.comps.is_empty() && res.live.is_empty());
        assert_eq!(res.archived_comps.len(), 1);
        assert_eq!(res.archived_comps[0].records, vec![stuttle, smith]);
    }

    #[test]
    fn reads_each_competitions_season_dates_archived_ones_too() {
        let mut f = Fixture::new();
        let class = f.layout.class_name("comp_stats").unwrap().to_string();
        let vt = f.add_class(&class, 0);
        let p = write_record(&mut f, stuttle_l2());
        // League Two 2 Aug 2025 - 25 May 2026 (live), Brasileirão 22 Jan - 2 Dec 2026 (archived only), a youth league
        // with no dates
        add_dated_comp_stats(&mut f, vt, 14, 0, &[p], Some((fm_date(2025, 214), fm_date(2026, 145))));
        add_dated_comp_stats(&mut f, vt, 102423, u32::MAX, &[], Some((fm_date(2026, 22), fm_date(2026, 336))));
        add_dated_comp_stats(&mut f, vt, 19308455, 0, &[], Some((0, 0)));
        let res = run(&f).unwrap().unwrap();
        assert_eq!(res.seasons.len(), 2);
        let l2 = res.seasons[&14];
        assert_eq!(l2, CompSeason { start: (8, 2), end: (5, 25) });
        assert!(!l2.calendar());
        let br = res.seasons[&102423];
        assert_eq!(br, CompSeason { start: (1, 22), end: (12, 2) });
        assert!(br.calendar());
        // League Two runs 2 Aug - 25 May over the new year; the Brasileirão inside one year
        assert!(l2.contains((8, 2)) && l2.contains((12, 31)) && l2.contains((1, 1)) && l2.contains((5, 25)));
        assert!(!l2.contains((5, 26)) && !l2.contains((7, 15)) && !l2.contains((8, 1)));
        assert!(br.contains((1, 22)) && br.contains((7, 1)) && br.contains((12, 2)));
        assert!(!br.contains((1, 21)) && !br.contains((12, 3)));
    }

    #[test]
    fn handles_null_comp_implausible_vector_and_unreadable_record() {
        let mut f = Fixture::new();
        let class = f.layout.class_name("comp_stats").unwrap().to_string();
        let vt = f.add_class(&class, 0);

        // Null COMP pointer.
        let obj_null = f.add_big_object(vt, 0x1320);
        let arch_off = off(&f, "comp_stats", "archived");
        f.w32(obj_null + arch_off, 0);

        // Implausible players vector (end < begin).
        let obj_bad_vec = add_comp_stats(&mut f, vt, 14, 0, &[]);
        let players_off = off(&f, "comp_stats", "players");
        f.w64(obj_bad_vec + players_off, 0x10_0000_2000);
        f.w64(obj_bad_vec + players_off + 8, 0x10_0000_1000);

        // Mix of one readable record and one unmapped pointer (forces fallback from coalesced chunk).
        let stuttle = stuttle_l2();
        let good = write_record(&mut f, stuttle);
        let unmapped = 0x7FFF_0000_0000u64;
        add_comp_stats(&mut f, vt, 1301427, 0, &[good, unmapped]);

        let res = run(&f).unwrap().unwrap();
        assert_eq!(res.objects, 3);
        assert_eq!(res.comps.len(), 1);
        assert_eq!(res.comps[0].comp_uid, 1301427);
        assert_eq!(res.comps[0].records, vec![stuttle]);
        assert!(res.problems.iter().any(|p| p.contains("null COMP pointer")), "{:?}", res.problems);
        assert!(res.problems.iter().any(|p| p.contains("implausible players vector")), "{:?}", res.problems);
        assert!(res.problems.iter().any(|p| p.contains("cannot read player record")), "{:?}", res.problems);
    }

    #[test]
    fn non_finite_floats_and_missing_section() {
        let mut f = Fixture::new();
        let class = f.layout.class_name("comp_stats").unwrap().to_string();
        let vt = f.add_class(&class, 0);
        let mut r = stuttle_l2();
        r.detail = None;
        r.xg = f32::NAN;
        r.xa = f32::INFINITY;
        let p = write_record(&mut f, r);
        add_comp_stats(&mut f, vt, 14, 0, &[p]);

        let res = run(&f).unwrap().unwrap();
        assert_eq!(res.comps[0].records[0].xg, 0.0);
        assert_eq!(res.comps[0].records[0].xa, 0.0);

        f.layout.sections.remove("comp_stats");
        assert!(run(&f).unwrap().is_none());
    }
}
