//! Players' season statistics (layout sections `season_stats` and `season_stats_record`).
//!
//! The game keeps them in a file in its Temporary folder and holds in memory only an index: one list of file offsets
//! per player row (`player.stats_row`). This module reads that index from memory and decodes records; opening the
//! file is left to the caller (`fm-sync`). See docs/season-stats.md.

use fm_layout::{Field, Layout};
use fm_memory::ProcessMemory;

use crate::candidates::Candidates;
use crate::recognise::ClassCount;
use crate::singleton::{single_object, SingletonError};
use crate::stat_detail::{Detail, DetailFields};

/// More rows than any game has: a longer vector is a misread.
const MAX_ROWS: u64 = 4_000_000;
/// More records than any player has (one per season, team and kind of competition).
const MAX_RECORDS_PER_ROW: u64 = 4_096;

/// Where the statistics file is and how its records are laid out, from the layout's `season_stats.rows`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatsFile {
    /// The folder under `%LOCALAPPDATA%`, e.g. `Sports Interactive/Football Manager 27/Temporary`.
    pub folder: String,
    /// The file's name, e.g. `player_stats_hist_dt.cmt`.
    pub file: String,
    /// Bytes before the first record.
    pub header: u64,
    pub record_size: usize,
}

/// The index read from memory: for each player row, the begin and end of its list of u32 file offsets.
#[derive(Debug, Clone)]
pub struct StatsIndex {
    pub file: StatsFile,
    rows: Vec<(u64, u64)>,
}

impl StatsIndex {
    /// Rows in the index.
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    /// The file offsets of `row`'s records; empty when the row is outside the index, has no records or its list cannot
    /// be read.
    pub fn offsets(&self, mem: &dyn ProcessMemory, row: u32) -> Vec<u64> {
        let Some(&(begin, end)) = self.rows.get(row as usize) else { return Vec::new() };
        let n = end.saturating_sub(begin);
        if begin == 0 || n == 0 || n % 4 != 0 || n / 4 > MAX_RECORDS_PER_ROW {
            return Vec::new();
        }
        match mem.read_vec(begin, n as usize) {
            Ok(b) => b.chunks_exact(4).map(|w| u64::from(u32::from_le_bytes([w[0], w[1], w[2], w[3]]))).collect(),
            Err(_) => Vec::new(),
        }
    }
}

/// Reads the index: the one stats manager (`season_stats.manager`'s class) -> its block -> the table -> the rows
/// vector. `Ok(None)` when the layout has no `season_stats` section; `Err` says why a layout that has one could not be
/// followed (the scan carries on without statistics).
pub fn read_stats_index(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    cands: &Candidates,
    classes: &[ClassCount],
) -> Result<Option<StatsIndex>, String> {
    let Some(section) = layout.section("season_stats") else { return Ok(None) };
    let field = |name: &str| section.get(name).ok_or_else(|| format!("the layout has no season_stats.{name}"));
    let (manager, table, rows) = (field("manager")?, field("table")?, field("rows")?);
    let class = manager.extra.get("class").and_then(|v| v.as_str()).ok_or("season_stats.manager names no class")?;
    let file = stats_file(rows)?;
    let object = match single_object(cands, classes, class) {
        Ok(o) => o,
        Err(SingletonError::Impossible) => return Err(format!("{class} is at an impossible address")),
        Err(SingletonError::Count(n)) => return Err(format!("{class} has {n} objects in memory, expected exactly one")),
    };
    let pointer = |at: u64, what: &str| -> Result<u64, String> {
        match mem.read_u64(at) {
            Ok(0) => Err(format!("{what} is a null pointer")),
            Ok(p) => Ok(p),
            Err(e) => Err(format!("cannot read {what}: {e}")),
        }
    };
    let block = pointer(object + manager.offset.get(), "the stats manager's block")?;
    let table = pointer(block + table.offset.get(), "the stats table")?;
    let vector = table + rows.offset.get();
    let begin = pointer(vector, "the rows vector")?;
    let end = pointer(vector + 8, "the end of the rows vector")?;
    let bytes = end.checked_sub(begin).ok_or("the rows vector ends before it begins")?;
    if bytes % 24 != 0 || bytes / 24 > MAX_ROWS {
        return Err(format!("the rows vector is {bytes} bytes, not a whole number of lists (or far too many)"));
    }
    let raw = mem.read_vec(begin, bytes as usize).map_err(|e| format!("cannot read the rows vector: {e}"))?;
    let rows = raw
        .chunks_exact(24)
        .map(|e| (u64::from_le_bytes(e[0..8].try_into().unwrap()), u64::from_le_bytes(e[8..16].try_into().unwrap())))
        .collect();
    Ok(Some(StatsIndex { file, rows }))
}

fn stats_file(rows: &Field) -> Result<StatsFile, String> {
    let text = |k: &str| rows.extra.get(k).and_then(|v| v.as_str()).map(str::to_string).ok_or(format!("season_stats.rows has no {k}"));
    let number = |k: &str| rows.extra.get(k).and_then(|v| v.as_u64()).ok_or(format!("season_stats.rows has no {k}"));
    let record_size = number("record_size")? as usize;
    if record_size == 0 {
        return Err("season_stats.rows.record_size is 0".into());
    }
    Ok(StatsFile { folder: text("folder")?, file: text("file")?, header: number("header")?, record_size })
}

/// One record: a player's statistics for one season, team and kind of competition.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeasonRecord {
    /// The team's short id (`object.short_id` of a team).
    pub team: u32,
    /// The year the season starts (2029 is 2029/30).
    pub season: u16,
    /// 0 non-competitive, 1 league, 2 cup; other values as the game stores them.
    pub kind: u8,
    pub starts: u8,
    pub subs: u8,
    pub goals: u8,
    pub assists: u8,
    pub player_of_match: u8,
    pub yellows: u8,
    pub reds: u8,
    /// Appearances with a rating; the average rating is `rating_sum / (rated_apps * 10)`.
    pub rated_apps: u8,
    /// Sum of the match ratings, times 10.
    pub rating_sum: u16,
    pub fouls: u16,
    pub fouls_against: u16,
    /// The detailed statistics; `None` when the layout does not map them all.
    pub detail: Option<Detail>,
}

/// The record's fields, from the layout's `season_stats_record` section.
#[derive(Debug, Clone)]
pub struct RecordFields {
    at: [usize; 14],
    detail: Option<DetailFields>,
}

const RECORD_FIELDS: [&str; 14] = [
    "team",
    "season",
    "kind",
    "starts",
    "subs",
    "goals",
    "assists",
    "player_of_match",
    "yellows",
    "reds",
    "rated_apps",
    "rating_sum",
    "fouls",
    "fouls_against",
];

impl RecordFields {
    /// Every field the decoder needs, each inside a record of `record_size` bytes.
    pub fn from_layout(layout: &Layout, record_size: usize) -> Result<RecordFields, String> {
        let mut at = [0usize; 14];
        for (i, name) in RECORD_FIELDS.iter().enumerate() {
            let f = layout.field("season_stats_record", name).map_err(|e| e.to_string())?;
            let width = match name {
                &"team" => 4,
                &"season" | &"rating_sum" | &"fouls" | &"fouls_against" => 2,
                _ => 1,
            };
            let o = f.offset.get() as usize;
            if o + width > record_size {
                return Err(format!("season_stats_record.{name} lies outside a {record_size}-byte record"));
            }
            at[i] = o;
        }
        let detail = DetailFields::from_layout(layout, "season_stats_record", record_size)?;
        Ok(RecordFields { at, detail })
    }

    /// Decodes one record. `None` for a record of the wrong size, or one with no appearance at all (the game's
    /// placeholders).
    pub fn decode(&self, rec: &[u8], record_size: usize) -> Option<SeasonRecord> {
        if rec.len() != record_size {
            return None;
        }
        let b = |i: usize| rec[self.at[i]];
        let w = |i: usize| u16::from_le_bytes([rec[self.at[i]], rec[self.at[i] + 1]]);
        let t = self.at[0];
        let r = SeasonRecord {
            team: u32::from_le_bytes([rec[t], rec[t + 1], rec[t + 2], rec[t + 3]]),
            season: w(1),
            kind: b(2),
            starts: b(3),
            subs: b(4),
            goals: b(5),
            assists: b(6),
            player_of_match: b(7),
            yellows: b(8),
            reds: b(9),
            rated_apps: b(10),
            rating_sum: w(11),
            fouls: w(12),
            fouls_against: w(13),
            detail: None,
        };
        if r.starts == 0 && r.subs == 0 {
            return None;
        }
        let r = SeasonRecord { detail: self.detail.as_ref().map(|d| d.decode(rec)), ..r };
        Some(r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidates::collect_candidates;
    use crate::fixture::Fixture;
    use crate::recognise::classify;
    use fm_memory::{ProcessMemory, Region};

    fn layout() -> Layout {
        Fixture::new().layout
    }

    /// Stuttle's 2029/30 league record, as the file holds it (docs/season-stats.md).
    fn stuttle_2029_league(l: &Layout) -> Vec<u8> {
        let mut r = vec![0u8; 168];
        let put = |r: &mut Vec<u8>, name: &str, bytes: &[u8]| {
            let o = l.field("season_stats_record", name).unwrap().offset.get() as usize;
            r[o..o + bytes.len()].copy_from_slice(bytes);
        };
        put(&mut r, "team", &7842u32.to_le_bytes());
        put(&mut r, "season", &2029u16.to_le_bytes());
        put(&mut r, "kind", &[1]);
        put(&mut r, "starts", &[26]);
        put(&mut r, "subs", &[21]);
        put(&mut r, "goals", &[17]);
        put(&mut r, "assists", &[4]);
        put(&mut r, "player_of_match", &[4]);
        put(&mut r, "yellows", &[3]);
        put(&mut r, "rated_apps", &[38]);
        put(&mut r, "rating_sum", &2658u16.to_le_bytes());
        put(&mut r, "fouls", &45u16.to_le_bytes());
        put(&mut r, "fouls_against", &42u16.to_le_bytes());
        put(&mut r, "minutes", &2950u16.to_le_bytes());
        put(&mut r, "xg", &1310u16.to_le_bytes());
        put(&mut r, "headers_attempted", &61u16.to_le_bytes());
        r
    }

    #[test]
    fn decodes_a_record() {
        let l = layout();
        let f = RecordFields::from_layout(&l, 168).unwrap();
        let r = f.decode(&stuttle_2029_league(&l), 168).unwrap();
        assert_eq!(
            r,
            SeasonRecord {
                team: 7842,
                season: 2029,
                kind: 1,
                starts: 26,
                subs: 21,
                goals: 17,
                assists: 4,
                player_of_match: 4,
                yellows: 3,
                reds: 0,
                rated_apps: 38,
                rating_sum: 2658,
                fouls: 45,
                fouls_against: 42,
                detail: r.detail,
            }
        );
        let d = r.detail.unwrap();
        let at = |n: &str| crate::stat_detail::DETAIL_STATS.iter().position(|s| *s == n).unwrap();
        assert_eq!((d[at("minutes")], d[at("xg")], d[at("headers_attempted")], d[at("saves_held")]), (2950, 1310, 61, 0));
    }

    #[test]
    fn placeholders_and_short_records_are_skipped() {
        let l = layout();
        let f = RecordFields::from_layout(&l, 168).unwrap();
        let mut empty = vec![0u8; 168];
        empty[l.field("season_stats_record", "kind").unwrap().offset.get() as usize] = 1;
        assert_eq!(f.decode(&empty, 168), None);
        assert_eq!(f.decode(&stuttle_2029_league(&l)[..100], 168), None);
        assert!(RecordFields::from_layout(&l, 40).is_err(), "a field past the end of the record");
    }

    /// A game with one stats manager whose index has `lists` (one per row; `None` a null list).
    fn game(lists: &[Option<Vec<u32>>]) -> (Fixture, Vec<u64>) {
        let mut f = Fixture::new();
        let class = f.layout.field("season_stats", "manager").unwrap().extra["class"].as_str().unwrap().to_string();
        let off = |f: &Fixture, n: &str| f.layout.field("season_stats", n).unwrap().offset.get();
        let vt = f.add_class(&class, 0);
        let manager = f.add_big_object(vt, 0x100);
        let block = f.alloc(0x40);
        let table = f.alloc(0x100);
        let rows = f.alloc(24 * lists.len().max(1));
        let mut list_addrs = Vec::new();
        for (i, l) in lists.iter().enumerate() {
            let (b, e) = match l {
                Some(offs) => {
                    let a = f.alloc(4 * offs.len().max(1));
                    for (k, o) in offs.iter().enumerate() {
                        f.w32(a + 4 * k as u64, *o);
                    }
                    (a, a + 4 * offs.len() as u64)
                }
                None => (0, 0),
            };
            list_addrs.push(b);
            f.w64(rows + 24 * i as u64, b);
            f.w64(rows + 24 * i as u64 + 8, e);
            f.w64(rows + 24 * i as u64 + 16, e);
        }
        let at = manager + off(&f, "manager");
        f.w64(at, block);
        let at = block + off(&f, "table");
        f.w64(at, table);
        let at = table + off(&f, "rows");
        f.w64(at, rows);
        f.w64(at + 8, rows + 24 * lists.len() as u64);
        (f, list_addrs)
    }

    fn index(f: &Fixture) -> (impl ProcessMemory, Result<Option<StatsIndex>, String>) {
        let (mem, module) = f.build();
        let regions: Vec<Region> = mem.regions().unwrap().into_iter().filter(|r| r.is_game_data()).collect();
        let cands = collect_candidates(&mem, &regions, module.clone(), 1 << 16);
        let classes = classify(&mem, &f.layout, &module, &cands).unwrap().classes;
        let idx = read_stats_index(&mem, &f.layout, &cands, &classes);
        (mem, idx)
    }

    #[test]
    fn reads_each_rows_offsets() {
        let (f, _) = game(&[Some(vec![0x2085CD8, 0x2085D80]), None, Some(vec![0x100B1638])]);
        let (mem, idx) = index(&f);
        let idx = idx.unwrap().unwrap();
        assert_eq!(idx.len(), 3);
        assert_eq!(idx.offsets(&mem, 0), vec![0x2085CD8, 0x2085D80]);
        assert!(idx.offsets(&mem, 1).is_empty(), "a null list");
        assert_eq!(idx.offsets(&mem, 2), vec![0x100B1638]);
        assert!(idx.offsets(&mem, 3).is_empty(), "a row past the end");
        assert_eq!(idx.file.file, "player_stats_hist_dt.cmt");
        assert_eq!((idx.file.header, idx.file.record_size), (0, 168));
    }

    #[test]
    fn no_manager_or_no_section_reads_no_index() {
        let f = Fixture::new();
        let (_, idx) = index(&f);
        assert!(idx.unwrap_err().contains("expected exactly one"));
        let mut f = Fixture::new();
        f.layout.sections.remove("season_stats");
        let (_, idx) = index(&f);
        assert!(idx.unwrap().is_none());
    }
}
