//! The detailed season statistics (minutes, xG, passing, defending, goalkeeping), read the same way from a
//! `GAME_COMP_STATS` record in memory (`comp_stats_record`) and from a statistics file record (`season_stats_record`).
//! Which offsets and types apply comes from the layout section; see `docs/season-stats.md`.

use fm_layout::{FieldType, Layout};

/// The detailed statistics, in order: the layout keys in both record sections, and the column names in
/// `player_season_stats` (schema version 34). xG values (`xg`, `xa`, `xg_faced`, `xgot_faced`) are in hundredths;
/// `distance` is in units of 10 m.
pub const DETAIL_STATS: [&str; DETAIL_LEN] = [
    "minutes",
    "xg",
    "xa",
    "passes_attempted",
    "passes_completed",
    "key_passes",
    "chances_created",
    "progressive_passes",
    "dribbles",
    "shots",
    "shots_on_target",
    "crosses_attempted",
    "crosses_completed",
    "offsides",
    "tackles_attempted",
    "tackles_won",
    "key_tackles",
    "interceptions",
    "headers_attempted",
    "headers_won",
    "key_headers",
    "shots_blocked",
    "clearances",
    "possession_won",
    "possession_lost",
    "sprints",
    "distance",
    "goals_conceded",
    "clean_sheets",
    "saves_held",
    "saves_parried",
    "saves_tipped",
    "xg_faced",
    "xgot_faced",
];

/// How many detailed statistics there are.
pub const DETAIL_LEN: usize = 34;

/// One record's detailed statistics, in `DETAIL_STATS` order.
pub type Detail = [u32; DETAIL_LEN];

/// The statistics only a goalkeeper's record has: any of them above 0 makes the record a goalkeeper's (in memory this
/// marks every goalkeeper record and 17 of 98,349 others, 2026-12-08).
const GOALKEEPER_MARKS: [&str; 3] = ["goals_conceded", "clean_sheets", "xg_faced"];

/// Which kind of record a field belongs to, where a record reuses one slot for two meanings (the statistics file).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Only {
    Any,
    Goalkeeper,
    Outfield,
}

/// Where each detailed statistic sits in one kind of record.
#[derive(Debug, Clone)]
pub struct DetailFields {
    at: Vec<(usize, FieldType, Only)>,
    marks: [usize; 3],
}

impl DetailFields {
    /// Resolves every statistic from `section` for records of `record_size` bytes. `Ok(None)` when the section lacks
    /// any of them (an older layout: the scan then stores no detail); `Err` for a field outside the record, a type that
    /// is not a number, or an unknown `only`.
    pub fn from_layout(layout: &Layout, section: &str, record_size: usize) -> Result<Option<DetailFields>, String> {
        let Some(sec) = layout.section(section) else { return Ok(None) };
        let mut at = Vec::with_capacity(DETAIL_LEN);
        for name in DETAIL_STATS {
            let Some(f) = sec.get(name) else { return Ok(None) };
            let width = match f.ty {
                FieldType::U8 => 1,
                FieldType::U16 => 2,
                FieldType::U32 | FieldType::F32 => 4,
                other => return Err(format!("{section}.{name} is {}, not a number", other.as_str())),
            };
            let o = f.offset.get() as usize;
            if o + width > record_size {
                return Err(format!("{section}.{name} lies outside a {record_size}-byte record"));
            }
            let only = match f.extra.get("only").map(|v| v.as_str()) {
                None => Only::Any,
                Some(Some("goalkeeper")) => Only::Goalkeeper,
                Some(Some("outfield")) => Only::Outfield,
                Some(v) => return Err(format!("{section}.{name} has an unknown only: {v:?}")),
            };
            at.push((o, f.ty, only));
        }
        let index = |n: &str| DETAIL_STATS.iter().position(|s| *s == n).expect("a goalkeeper mark is a statistic");
        let marks = GOALKEEPER_MARKS.map(index);
        Ok(Some(DetailFields { at, marks }))
    }

    /// Decodes one record (`rec` at least as long as the record size given to `from_layout`). A float becomes
    /// hundredths, rounded; one that is not finite or below 0 reads as 0.
    pub fn decode(&self, rec: &[u8]) -> Detail {
        let mut d = [0u32; DETAIL_LEN];
        for (i, &(o, ty, _)) in self.at.iter().enumerate() {
            let u32_at = || u32::from_le_bytes([rec[o], rec[o + 1], rec[o + 2], rec[o + 3]]);
            d[i] = match ty {
                FieldType::U8 => u32::from(rec[o]),
                FieldType::U16 => u32::from(u16::from_le_bytes([rec[o], rec[o + 1]])),
                FieldType::F32 => {
                    let v = f32::from_bits(u32_at());
                    if v.is_finite() && v > 0.0 { (v * 100.0).round() as u32 } else { 0 }
                }
                _ => u32_at(),
            };
        }
        let goalkeeper = self.marks.iter().any(|&i| d[i] > 0);
        for (i, &(_, _, only)) in self.at.iter().enumerate() {
            let keep = match only {
                Only::Any => true,
                Only::Goalkeeper => goalkeeper,
                Only::Outfield => !goalkeeper,
            };
            if !keep {
                d[i] = 0;
            }
        }
        d
    }
}

/// Adds `b` into `a`, field by field: the lines of one season, kind and team read from several records.
pub fn add_detail(a: &mut Option<Detail>, b: Option<Detail>) {
    match (a.as_mut(), b) {
        (Some(x), Some(y)) => x.iter_mut().zip(y).for_each(|(x, y)| *x = x.saturating_add(y)),
        (None, Some(y)) => *a = Some(y),
        (_, None) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout() -> Layout {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../layouts");
        fm_layout::LayoutSet::load_dir(dir).unwrap().get("fm27-27.1").unwrap().clone()
    }

    fn at(n: &str) -> usize {
        DETAIL_STATS.iter().position(|s| *s == n).unwrap()
    }

    fn put(l: &Layout, sec: &str, rec: &mut [u8], name: &str, bytes: &[u8]) {
        let o = l.field(sec, name).unwrap().offset.get() as usize;
        rec[o..o + bytes.len()].copy_from_slice(bytes);
    }

    #[test]
    fn the_list_has_no_repeats() {
        let mut v = DETAIL_STATS.to_vec();
        v.sort_unstable();
        v.dedup();
        assert_eq!(v.len(), DETAIL_LEN);
    }

    /// Pharrell Johnson's League Two record at 2030-09-01 (the Performance screen, docs/season-stats.md).
    #[test]
    fn decodes_a_memory_record() {
        let l = layout();
        let f = DetailFields::from_layout(&l, "comp_stats_record", 172).unwrap().unwrap();
        let mut r = vec![0u8; 172];
        let sec = "comp_stats_record";
        put(&l, sec, &mut r, "minutes", &265u32.to_le_bytes());
        put(&l, sec, &mut r, "xa", &0.004f32.to_le_bytes());
        put(&l, sec, &mut r, "passes_attempted", &150u16.to_le_bytes());
        put(&l, sec, &mut r, "passes_completed", &127u16.to_le_bytes());
        put(&l, sec, &mut r, "key_headers", &7u16.to_le_bytes());
        put(&l, sec, &mut r, "headers_attempted", &12u16.to_le_bytes());
        put(&l, sec, &mut r, "headers_won", &12u16.to_le_bytes());
        put(&l, sec, &mut r, "distance", &266u16.to_le_bytes());
        let d = f.decode(&r);
        assert_eq!((d[at("minutes")], d[at("xa")], d[at("passes_attempted")], d[at("passes_completed")]), (265, 0, 150, 127));
        assert_eq!((d[at("key_headers")], d[at("headers_won")], d[at("distance")]), (7, 12, 266));
    }

    #[test]
    fn floats_become_hundredths() {
        let l = layout();
        let f = DetailFields::from_layout(&l, "comp_stats_record", 172).unwrap().unwrap();
        let mut r = vec![0u8; 172];
        put(&l, "comp_stats_record", &mut r, "xg", &2.186f32.to_le_bytes());
        put(&l, "comp_stats_record", &mut r, "xgot_faced", &f32::NAN.to_le_bytes());
        put(&l, "comp_stats_record", &mut r, "xg_faced", &(-1.0f32).to_le_bytes());
        let d = f.decode(&r);
        assert_eq!((d[at("xg")], d[at("xgot_faced")], d[at("xg_faced")]), (219, 0, 0));
    }

    /// The file keeps a goalkeeper's saves in the headers' slots.
    #[test]
    fn file_slots_follow_the_kind_of_record() {
        let l = layout();
        let sec = "season_stats_record";
        let f = DetailFields::from_layout(&l, sec, 168).unwrap().unwrap();
        let mut r = vec![0u8; 168];
        put(&l, sec, &mut r, "headers_attempted", &13u16.to_le_bytes());
        put(&l, sec, &mut r, "headers_won", &4u16.to_le_bytes());
        put(&l, sec, &mut r, "tackles_attempted", &2u16.to_le_bytes());
        put(&l, sec, &mut r, "xg", &588u16.to_le_bytes());
        let outfield = f.decode(&r);
        assert_eq!((outfield[at("headers_attempted")], outfield[at("saves_held")], outfield[at("tackles_attempted")]), (13, 0, 2));
        assert_eq!(outfield[at("xg")], 588, "the file keeps hundredths");

        put(&l, sec, &mut r, "goals_conceded", &[3]);
        let keeper = f.decode(&r);
        assert_eq!((keeper[at("saves_held")], keeper[at("saves_parried")], keeper[at("headers_attempted")]), (13, 4, 0));
        assert_eq!((keeper[at("tackles_attempted")], keeper[at("goals_conceded")]), (0, 3));
    }

    #[test]
    fn a_layout_without_the_fields_reads_no_detail() {
        let mut l = layout();
        l.sections.get_mut("comp_stats_record").unwrap().remove("sprints");
        assert!(DetailFields::from_layout(&l, "comp_stats_record", 172).unwrap().is_none());
        assert!(DetailFields::from_layout(&l, "no_such_section", 172).unwrap().is_none());
        assert!(DetailFields::from_layout(&layout(), "comp_stats_record", 100).is_err());
    }

    #[test]
    fn adds_lines() {
        let mut a = None;
        add_detail(&mut a, None);
        assert_eq!(a, None);
        let mut one = [0u32; DETAIL_LEN];
        one[0] = 90;
        add_detail(&mut a, Some(one));
        add_detail(&mut a, Some(one));
        assert_eq!(a.unwrap()[0], 180);
    }
}
