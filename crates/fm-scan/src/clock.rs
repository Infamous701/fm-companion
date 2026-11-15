//! The game's own date. It is not in a person or club: the layout's `clock` section names the
//! single-instance objects that hold it (by RTTI class) and the offset inside each.
//!
//! The primary source is `current_date`; `current_date_copy` is a second place that holds the
//! same date, read as a cross-check. A class that does not have exactly one instance, a value
//! that is not a date, or two dates that differ are reported in `problems`, never guessed.

use fm_layout::{Layout, LayoutError};
use fm_memory::ProcessMemory;

use crate::candidates::Candidates;
use crate::decode::FmDate;
use crate::recognise::ClassCount;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GameClock {
    /// The game's current date, from `current_date`.
    pub current: Option<FmDate>,
    /// The same date from `current_date_copy`.
    pub copy: Option<FmDate>,
    /// The date next to the current one, read as the date the save started.
    pub start: Option<FmDate>,
    /// Why a field could not be read, or why two dates disagree.
    pub problems: Vec<String>,
}

impl GameClock {
    /// The current date as `yyyy-mm-dd`.
    pub fn current_iso(&self) -> Option<String> {
        self.current.and_then(|d| d.iso())
    }
}

/// Reads the clock fields of the layout. A layout without a `clock` section gives an empty clock
/// with no problems (the date is simply unknown for that game version).
pub fn read_clock(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    cands: &Candidates,
    classes: &[ClassCount],
) -> Result<GameClock, LayoutError> {
    let mut clock = GameClock::default();
    let Some(section) = layout.section("clock") else {
        return Ok(clock);
    };

    for (name, field) in section {
        let Some(class) = field.extra.get("class").and_then(|v| v.as_str()) else {
            clock.problems.push(format!("clock.{name}: the layout names no class"));
            continue;
        };
        // Every object of the class: a singleton is exactly one. A class with several base
        // parts has a vtable (and a slot) per part, so objects are counted by their start
        // (slot minus class offset), not by slot.
        let mut objects = std::collections::BTreeSet::new();
        for c in classes.iter().filter(|c| c.info.type_name == class) {
            for &slot in &cands.by_target[&c.info.vtable] {
                match slot.checked_sub(u64::from(c.info.class_offset)) {
                    Some(start) => {
                        objects.insert(start);
                    }
                    None => clock.problems.push(format!("clock.{name}: {class} is at an impossible address")),
                }
            }
        }
        let Some(&object) = objects.iter().next().filter(|_| objects.len() == 1) else {
            clock.problems.push(format!(
                "clock.{name}: {class} has {} objects in memory, expected exactly one",
                objects.len()
            ));
            continue;
        };
        let at = object + field.offset.get();
        let raw = match mem.read_u32(at) {
            Ok(v) => v,
            Err(e) => {
                clock.problems.push(format!("clock.{name}: cannot read {class} + {}: {e}", field.offset));
                continue;
            }
        };
        let Some(date) = FmDate::decode(raw) else {
            clock.problems.push(format!(
                "clock.{name}: {class} + {} holds {raw:#010X}, which is not a date",
                field.offset
            ));
            continue;
        };
        match name.as_str() {
            "current_date" => clock.current = Some(date),
            "current_date_copy" => clock.copy = Some(date),
            "start_date" => clock.start = Some(date),
            other => clock.problems.push(format!("clock.{other}: unknown clock field")),
        }
    }

    if let (Some(a), Some(b)) = (clock.current, clock.copy) {
        if a != b {
            clock.problems.push(format!(
                "the two copies of the date differ: {} and {}",
                a.iso().unwrap_or_else(|| format!("{a:?}")),
                b.iso().unwrap_or_else(|| format!("{b:?}"))
            ));
        }
    }
    Ok(clock)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidates::collect_candidates;
    use crate::fixture::Fixture;
    use crate::recognise::classify;
    use fm_memory::Region;

    const GRGM: &str = ".?AVGAME_RULE_GROUP_MANAGER@@";
    const TM: &str = ".?AVTRANSFER_MANAGER@@";

    fn date(y: u32, d: u32) -> u32 {
        (y << 16) | d
    }

    fn at(f: &Fixture, name: &str) -> u64 {
        f.layout.field("clock", name).unwrap().offset.get()
    }

    /// The class the layout reads a clock field from.
    fn class_of(f: &Fixture, name: &str) -> String {
        f.layout.field("clock", name).unwrap().extra["class"].as_str().unwrap().to_string()
    }

    /// Writes a clock field into whichever of the two objects has the field's class.
    fn put(f: &mut Fixture, (g, t): (u64, u64), name: &str, value: u32) {
        let object = if class_of(f, name) == GRGM { g } else { t };
        let offset = at(f, name);
        f.w32(object + offset, value);
    }

    /// One object of each singleton class; returns (rule manager, transfer manager).
    fn singletons(f: &mut Fixture) -> (u64, u64) {
        let grgm = f.add_class(GRGM, 0);
        let tm = f.add_class(TM, 0);
        (f.add_big_object(grgm, 0x900), f.add_big_object(tm, 0x900))
    }

    /// Both singletons, holding `date(2030, 171)` (2030-06-20), start date with extra high bits.
    fn world() -> Fixture {
        let mut f = Fixture::new();
        let o = singletons(&mut f);
        put(&mut f, o, "current_date", date(2030, 171) | 0x1A00);
        put(&mut f, o, "start_date", date(2026, 194) | 0x1A00);
        put(&mut f, o, "current_date_copy", date(2030, 171));
        f
    }

    #[test]
    fn the_fm27_date_comes_from_the_transfer_manager() {
        // Checked against the game on 2026-11-15: the rule-manager date lags a day at times.
        let f = Fixture::new();
        assert_eq!(class_of(&f, "current_date"), TM);
        assert_eq!(class_of(&f, "current_date_copy"), GRGM);
    }

    fn run(f: &Fixture, layout: &Layout) -> GameClock {
        let (mem, module) = f.build();
        let regions: Vec<Region> = mem.regions().unwrap().into_iter().filter(|r| r.is_game_data()).collect();
        let cands = collect_candidates(&mem, &regions, module.clone(), 1 << 16);
        let classes = classify(&mem, layout, &module, &cands).unwrap().classes;
        read_clock(&mem, layout, &cands, &classes).unwrap()
    }

    #[test]
    fn reads_the_date_and_ignores_the_extra_bits() {
        let f = world();
        let c = run(&f, &f.layout);
        assert_eq!(c.problems, Vec::<String>::new());
        assert_eq!(c.current_iso().as_deref(), Some("2030-06-20"));
        assert_eq!(c.copy.unwrap().iso().as_deref(), Some("2030-06-20"));
        assert_eq!(c.start.unwrap().iso().as_deref(), Some("2026-07-13"));
    }

    #[test]
    fn two_dates_that_differ_are_reported_and_the_primary_wins() {
        // The copy has moved on a day.
        let mut f = Fixture::new();
        let o = singletons(&mut f);
        put(&mut f, o, "current_date", date(2030, 171));
        put(&mut f, o, "current_date_copy", date(2030, 172));
        let c = run(&f, &f.layout);
        assert_eq!(c.current_iso().as_deref(), Some("2030-06-20"));
        assert!(c.problems.iter().any(|p| p.contains("differ")), "{:?}", c.problems);
    }

    #[test]
    fn a_class_that_is_not_a_singleton_is_a_problem_not_a_guess() {
        // Two objects of the primary date's class, one of the copy's.
        let mut f = Fixture::new();
        let (primary, other) = (class_of(&f, "current_date"), class_of(&f, "current_date_copy"));
        let p = f.add_class(&primary, 0);
        let q = f.add_class(&other, 0);
        for _ in 0..2 {
            let a = f.add_big_object(p, 0x900);
            let off = at(&f, "current_date");
            f.w32(a + off, date(2030, 171));
        }
        let b = f.add_big_object(q, 0x900);
        let off = at(&f, "current_date_copy");
        f.w32(b + off, date(2030, 171));
        let c = run(&f, &f.layout);
        assert_eq!(c.current, None);
        assert!(c.problems.iter().any(|p| p.contains("2 objects")), "{:?}", c.problems);
        // The other source still works.
        assert_eq!(c.copy.unwrap().iso().as_deref(), Some("2030-06-20"));
    }

    #[test]
    fn a_singleton_with_several_vtable_parts_is_still_one_object() {
        // Like the real game: the class has a vtable (and so a slot) per base part, all in one object.
        let mut f = Fixture::new();
        let part_a = f.add_class(GRGM, 0);
        let part_b = f.add_class(GRGM, 0x20);
        let part_c = f.add_class(GRGM, 0x40);
        let tm = f.add_class(TM, 0);
        let g = f.add_big_object(part_a, 0x900);
        f.w64(g + 0x20, part_b);
        f.w64(g + 0x40, part_c);
        let t = f.add_big_object(tm, 0x900);
        put(&mut f, (g, t), "current_date", date(2030, 171));
        put(&mut f, (g, t), "start_date", date(2026, 194));
        put(&mut f, (g, t), "current_date_copy", date(2030, 171));
        let c = run(&f, &f.layout);
        assert_eq!(c.problems, Vec::<String>::new());
        assert_eq!(c.current_iso().as_deref(), Some("2030-06-20"));
    }

    #[test]
    fn a_missing_class_and_a_non_date_are_problems() {
        // Only the primary date's class exists, and it holds a non-date.
        let mut f = Fixture::new();
        let (primary, other) = (class_of(&f, "current_date"), class_of(&f, "current_date_copy"));
        let p = f.add_class(&primary, 0);
        let a = f.add_big_object(p, 0x900);
        let off = at(&f, "current_date");
        f.w32(a + off, 0x1234); // year 0
        let c = run(&f, &f.layout);
        assert_eq!(c.current, None);
        assert!(c.problems.iter().any(|p| p.contains("not a date")), "{:?}", c.problems);
        assert!(c.problems.iter().any(|p| p.contains(&other) && p.contains("0 objects")), "{:?}", c.problems);
    }

    #[test]
    fn a_layout_without_a_clock_is_unknown_not_an_error() {
        let f = world();
        let mut layout = f.layout.clone();
        layout.sections.remove("clock");
        let c = run(&f, &layout);
        assert_eq!(c, GameClock::default());
    }
}
