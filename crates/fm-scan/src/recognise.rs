use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

use fm_layout::{Layout, LayoutError};
use fm_memory::ProcessMemory;

use crate::candidates::Candidates;
use crate::rtti::{class_of, ClassInfo, RttiAbi};
use crate::strings;

const NAME_MAX: usize = 256;
/// Layout kind -> layout section holding that kind's CA/PA.
const PEOPLE: [(&str, &str); 4] = [
    ("player", "player"),
    ("player_staff", "player"),
    ("staff", "staff"),
    ("human_manager", "staff"),
];
const ABILITY: std::ops::RangeInclusive<u16> = 1..=200;
/// Without class names: instances of each class tested for club shape before the whole class.
const CLUB_SAMPLE: usize = 20;
const MIN_CLUBS_PER_CLASS: usize = 3;
const TEAMS_PER_CLUB: std::ops::RangeInclusive<u64> = 1..=64;

#[derive(Debug, Clone)]
pub struct ClassCount {
    pub info: ClassInfo,
    pub slots: usize,
}

/// How a kind's classes were picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    /// RTTI type name from the layout, with its class offset choosing the part of the object.
    Name,
    /// The layout has no type name for this kind: every class with the class offset.
    OffsetOnly,
    /// No type name and no class offset (clubs only): every class whose instances look like clubs.
    Shape,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sample {
    pub uid: u32,
    pub name: Option<String>,
    pub ca: u16,
    pub pa: u16,
}

#[derive(Debug, Clone)]
pub struct PeopleReport {
    /// Layout kind: player, player_staff, staff, human_manager.
    pub kind: String,
    pub method: Method,
    pub class_offset: Option<u64>,
    /// RTTI type names of the classes used.
    pub type_names: Vec<String>,
    /// With [`Method::Name`]: class offsets at which the named class has a vtable.
    pub offsets_found: Vec<u32>,
    /// Why nothing (or something unexpected) was recognised.
    pub problem: Option<String>,
    pub slots: usize,
    /// Slots with a plausible UID and CA/PA in 1..=200.
    pub valid: usize,
    pub distinct_uids: usize,
    pub samples: Vec<Sample>,
}

#[derive(Debug, Clone)]
pub struct ClubReport {
    pub method: Method,
    pub problem: Option<String>,
    /// RTTI type names of the classes used.
    pub club_types: Vec<String>,
    /// Instances of those classes.
    pub club_objects: usize,
    /// Instances that pass the shape check (team vector and name).
    pub clubs: usize,
    pub samples: Vec<String>,
    /// With a team type name: instances of the named team class, and any problem finding it.
    pub team_objects: Option<usize>,
    pub team_problem: Option<String>,
    /// Distinct team objects reached through club team vectors.
    pub teams: usize,
    pub team_types: Vec<(String, usize)>,
    /// Teams whose `team.club` pointer leads back to the club slot they were found from.
    pub team_backlinks: usize,
    /// Instances of the club classes that fail the shape check: `name | team count or why not` (all of them, for diagnosis).
    pub rejected: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct Report {
    /// Every candidate target that is a real vtable, most instances first.
    pub classes: Vec<ClassCount>,
    /// Candidate targets that are not vtables (strings, code pointers, data).
    pub rejected_targets: usize,
    pub rejected_slots: u64,
    pub people: Vec<PeopleReport>,
    pub clubs: ClubReport,
}

/// Candidate targets split into real classes (valid RTTI) and everything else.
#[derive(Debug, Clone)]
pub struct Classified {
    /// Most instances first.
    pub classes: Vec<ClassCount>,
    pub rejected_targets: usize,
    pub rejected_slots: u64,
}

/// Checks every candidate target for valid RTTI. Reads only.
pub fn classify(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    module: &Range<u64>,
    cands: &Candidates,
) -> Result<Classified, LayoutError> {
    let abi = RttiAbi::from_layout(layout)?;
    let mut classes = Vec::new();
    let mut rejected_targets = 0;
    let mut rejected_slots = 0u64;
    for (&vt, slots) in &cands.by_target {
        match class_of(mem, module, &abi, vt) {
            Some(info) => classes.push(ClassCount {
                info,
                slots: slots.len(),
            }),
            None => {
                rejected_targets += 1;
                rejected_slots += slots.len() as u64;
            }
        }
    }
    classes.sort_by(|a, b| b.slots.cmp(&a.slots).then(a.info.vtable.cmp(&b.info.vtable)));
    Ok(Classified {
        classes,
        rejected_targets,
        rejected_slots,
    })
}

/// Classifies the candidates and recognises people, clubs and teams. Reads only.
pub fn recognise(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    module: Range<u64>,
    cands: &Candidates,
    samples: usize,
) -> Result<Report, LayoutError> {
    let abi = RttiAbi::from_layout(layout)?;
    let text = layout.abi("string_text")?.get();

    let Classified {
        classes,
        rejected_targets,
        rejected_slots,
    } = classify(mem, layout, &module, cands)?;

    let people = recognise_people(mem, layout, cands, &classes, text, samples)?;
    let clubs = recognise_clubs(mem, layout, &module, &abi, cands, &classes, samples)?;

    Ok(Report {
        classes,
        rejected_targets,
        rejected_slots,
        people,
        clubs,
    })
}

/// The classes chosen for one kind.
pub(crate) struct Selection<'a> {
    pub(crate) method: Method,
    pub(crate) class_offset: Option<u64>,
    pub(crate) classes: Vec<&'a ClassCount>,
    pub(crate) offsets_found: Vec<u32>,
    pub(crate) problem: Option<String>,
}

/// Picks the classes for `kind`. `None` when the layout has neither a name nor an offset for it.
///
/// By name: the classes with the layout's type name, restricted to the part at the layout's class
/// offset. If the named class has no part at that offset, nothing is picked and the offsets that
/// do exist are reported, rather than guessing.
pub(crate) fn select<'a>(
    layout: &Layout,
    classes: &'a [ClassCount],
    kind: &str,
) -> Option<Selection<'a>> {
    let off = layout.class_offsets.get(kind).map(|o| o.get());
    let Some(name) = layout.class_names.get(kind) else {
        let off = off?;
        return Some(Selection {
            method: Method::OffsetOnly,
            class_offset: Some(off),
            classes: classes
                .iter()
                .filter(|c| u64::from(c.info.class_offset) == off)
                .collect(),
            offsets_found: Vec::new(),
            problem: None,
        });
    };

    let named: Vec<&ClassCount> = classes.iter().filter(|c| &c.info.type_name == name).collect();
    let mut offsets_found: Vec<u32> = named.iter().map(|c| c.info.class_offset).collect();
    offsets_found.sort_unstable();
    offsets_found.dedup();
    let list = || {
        offsets_found
            .iter()
            .map(|o| format!("0x{o:X}"))
            .collect::<Vec<_>>()
            .join(", ")
    };

    let (chosen, problem) = if named.is_empty() {
        (Vec::new(), Some(format!("class {name} not found in memory")))
    } else {
        match off {
            None => (
                Vec::new(),
                Some(format!(
                    "layout has no class offset for {kind}; {name} has parts at {}",
                    list()
                )),
            ),
            Some(o) => {
                let chosen: Vec<&ClassCount> = named
                    .iter()
                    .copied()
                    .filter(|c| u64::from(c.info.class_offset) == o)
                    .collect();
                let problem = chosen.is_empty().then(|| {
                    format!(
                        "layout class offset 0x{o:X} does not match {name}, which has parts at {}",
                        list()
                    )
                });
                (chosen, problem)
            }
        }
    };
    Some(Selection {
        method: Method::Name,
        class_offset: off,
        classes: chosen,
        offsets_found,
        problem,
    })
}

fn recognise_people(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    cands: &Candidates,
    classes: &[ClassCount],
    text: u64,
    samples: usize,
) -> Result<Vec<PeopleReport>, LayoutError> {
    let uid_off = layout.field("object", "unique_id")?.offset.get();
    let first = layout.field("person", "first_name")?.offset.get();
    let last = layout.field("person", "last_name")?.offset.get();
    let common = layout.field("person", "common_name")?.offset.get();

    let mut out = Vec::new();
    for (kind, section) in PEOPLE {
        let Some(sel) = select(layout, classes, kind) else {
            continue;
        };
        let ca_off = layout.field(section, "current_ability")?.offset.get();
        let pa_off = layout.field(section, "potential_ability")?.offset.get();

        let mut report = PeopleReport {
            kind: kind.to_string(),
            method: sel.method,
            class_offset: sel.class_offset,
            type_names: sel.classes.iter().map(|c| c.info.type_name.clone()).collect(),
            offsets_found: sel.offsets_found,
            problem: sel.problem,
            slots: 0,
            valid: 0,
            distinct_uids: 0,
            samples: Vec::new(),
        };
        let mut uids = HashSet::new();
        for class in sel.classes {
            let off = u64::from(class.info.class_offset);
            for &p in &cands.by_target[&class.info.vtable] {
                report.slots += 1;
                let Some((uid, ca, pa)) = check_person(mem, p, off, uid_off, ca_off, pa_off) else {
                    continue;
                };
                report.valid += 1;
                if uids.insert(uid) && report.samples.len() < samples {
                    report.samples.push(Sample {
                        uid,
                        name: person_name(mem, p, first, last, common, text),
                        ca,
                        pa,
                    });
                }
            }
        }
        report.distinct_uids = uids.len();
        out.push(report);
    }
    Ok(out)
}

/// UID at `p + uid_off`; CA/PA in the block at `p - class_offset`.
pub(crate) fn check_person(
    mem: &dyn ProcessMemory,
    p: u64,
    class_offset: u64,
    uid_off: u64,
    ca_off: u64,
    pa_off: u64,
) -> Option<(u32, u16, u16)> {
    let uid = mem.read_u32(p.checked_add(uid_off)?).ok()?;
    if uid == 0 || uid == u32::MAX {
        return None;
    }
    let block = p.checked_sub(class_offset)?;
    let ca = mem.read_u16(block.checked_add(ca_off)?).ok()?;
    let pa = mem.read_u16(block.checked_add(pa_off)?).ok()?;
    (ABILITY.contains(&ca) && ABILITY.contains(&pa)).then_some((uid, ca, pa))
}

fn person_name(
    mem: &dyn ProcessMemory,
    p: u64,
    first: u64,
    last: u64,
    common: u64,
    text: u64,
) -> Option<String> {
    if let Some(c) = strings::nested(mem, p + common, text, NAME_MAX) {
        return Some(c);
    }
    let parts: Vec<String> = [first, last]
        .iter()
        .filter_map(|&o| strings::nested(mem, p + o, text, NAME_MAX))
        .collect();
    (!parts.is_empty()).then(|| parts.join(" "))
}

pub(crate) struct ClubShape {
    teams_begin: u64,
    teams_end: u64,
    name: u64,
    text: u64,
}

impl ClubShape {
    pub(crate) fn from_layout(layout: &Layout) -> Result<ClubShape, LayoutError> {
        Ok(ClubShape {
            teams_begin: layout.field("club", "teams_begin")?.offset.get(),
            teams_end: layout.field("club", "teams_end")?.offset.get(),
            name: layout.field("club", "name")?.offset.get(),
            text: layout.abi("string_text")?.get(),
        })
    }

    /// `(name, first team pointer address, team count)` when `p` looks like a club.
    pub(crate) fn check(&self, mem: &dyn ProcessMemory, p: u64) -> Option<(String, u64, u64)> {
        let tb = mem.read_u64(p + self.teams_begin).ok()?;
        let te = mem.read_u64(p + self.teams_end).ok()?;
        if tb == 0 || tb % 8 != 0 || te <= tb || (te - tb) % 8 != 0 {
            return None;
        }
        let n = (te - tb) / 8;
        if !TEAMS_PER_CLUB.contains(&n) {
            return None;
        }
        let name = strings::indirect(mem, p + self.name, self.text, NAME_MAX)?;
        plausible_club_name(&name).then_some((name, tb, n))
    }

    /// Why `p` is not a club, with whatever name and team count can be read. Read-only; for diagnosis.
    pub(crate) fn describe_rejected(&self, mem: &dyn ProcessMemory, p: u64) -> String {
        let name = strings::indirect(mem, p + self.name, self.text, NAME_MAX);
        let tb = mem.read_u64(p + self.teams_begin).ok();
        let te = mem.read_u64(p + self.teams_end).ok();
        let teams = match (tb, te) {
            (Some(b), Some(e)) if b != 0 && e >= b && (e - b) % 8 == 0 => format!("{} teams", (e - b) / 8),
            (Some(b), Some(e)) => format!("bad team vector {b:#x}..{e:#x}"),
            _ => "unreadable".to_string(),
        };
        format!("{} | {teams}", name.as_deref().unwrap_or("(no name)"))
    }
}

pub(crate) fn plausible_club_name(s: &str) -> bool {
    let n = s.chars().count();
    (2..=48).contains(&n)
        && s.chars().filter(|c| c.is_alphabetic()).count() >= 2
        && s.chars().all(|c| c.is_alphanumeric() || " .'-&()/".contains(c))
}

#[allow(clippy::too_many_arguments)]
fn recognise_clubs(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    module: &Range<u64>,
    abi: &RttiAbi,
    cands: &Candidates,
    classes: &[ClassCount],
    samples: usize,
) -> Result<ClubReport, LayoutError> {
    let shape = ClubShape::from_layout(layout)?;
    let team_club = layout.field("team", "club")?.offset.get();

    // Which classes are clubs: by name/offset from the layout, else by sampling every class.
    let (method, problem, club_classes): (Method, Option<String>, Vec<&ClassCount>) =
        match select(layout, classes, "club") {
            Some(sel) => (sel.method, sel.problem, sel.classes),
            None => {
                let picked = classes
                    .iter()
                    .filter(|c| c.slots >= MIN_CLUBS_PER_CLASS)
                    .filter(|c| {
                        let slots = &cands.by_target[&c.info.vtable];
                        let sample = &slots[..slots.len().min(CLUB_SAMPLE)];
                        let passed = sample.iter().filter(|&&p| shape.check(mem, p).is_some()).count();
                        passed >= MIN_CLUBS_PER_CLASS.min(sample.len()) && passed * 4 >= sample.len() * 3
                    })
                    .collect();
                (Method::Shape, None, picked)
            }
        };

    let mut clubs: Vec<(u64, String, u64, u64)> = Vec::new();
    let mut club_objects = 0;
    let mut rejected: Vec<String> = Vec::new();
    for class in &club_classes {
        let slots = &cands.by_target[&class.info.vtable];
        club_objects += slots.len();
        for &p in slots {
            if let Some((name, tb, n)) = shape.check(mem, p) {
                clubs.push((p, name, tb, n));
            } else {
                rejected.push(shape.describe_rejected(mem, p));
            }
        }
    }
    clubs.sort_by_key(|c| c.0);
    clubs.dedup_by_key(|c| c.0);

    let (team_objects, team_problem) = match select(layout, classes, "team") {
        Some(sel) if sel.method == Method::Name => (
            Some(sel.classes.iter().map(|c| c.slots).sum()),
            sel.problem,
        ),
        _ => (None, None),
    };

    // Teams through each club's team vector.
    let known: HashMap<u64, &str> = classes
        .iter()
        .map(|c| (c.info.vtable, c.info.type_name.as_str()))
        .collect();
    let mut teams = HashSet::new();
    let mut team_types: BTreeMap<String, usize> = BTreeMap::new();
    let mut team_backlinks = 0;
    for &(club, _, tb, n) in &clubs {
        let Ok(bytes) = mem.read_vec(tb, (n * 8) as usize) else {
            continue;
        };
        for t in bytes.chunks_exact(8).map(|b| u64::from_le_bytes(b.try_into().unwrap())) {
            if t == 0 || !teams.insert(t) {
                continue;
            }
            let ty = match mem.read_u64(t) {
                Ok(vt) => match known.get(&vt) {
                    Some(name) => name.to_string(),
                    None => class_of(mem, module, abi, vt)
                        .map(|c| c.type_name)
                        .unwrap_or_else(|| "(no RTTI)".into()),
                },
                Err(_) => "(unreadable)".into(),
            };
            *team_types.entry(ty).or_default() += 1;
            if mem.read_u64(t + team_club).ok() == Some(club) {
                team_backlinks += 1;
            }
        }
    }
    let mut team_types: Vec<(String, usize)> = team_types.into_iter().collect();
    team_types.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));

    Ok(ClubReport {
        method,
        problem,
        club_types: club_classes.iter().map(|c| c.info.type_name.clone()).collect(),
        club_objects,
        clubs: clubs.len(),
        samples: clubs.iter().take(samples).map(|c| c.1.clone()).collect(),
        team_objects,
        team_problem,
        teams: teams.len(),
        team_types,
        team_backlinks,
        rejected,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidates::collect_candidates;
    use crate::fixture::Fixture;
    use fm_layout::Offset;
    use fm_memory::Region;

    #[test]
    fn club_names() {
        for ok in ["Ajax", "1. FC Köln", "Schalke 04", "Brighton & Hove Albion", "St. Mirren"] {
            assert!(plausible_club_name(ok), "{ok}");
        }
        for bad in ["", "A", "12", "x\u{1}y", "@@@@", &"a".repeat(49)] {
            assert!(!plausible_club_name(bad), "{bad:?}");
        }
    }

    /// A fake game with the fm27 class names, plus a decoy class at the player offset.
    fn world() -> Fixture {
        let mut f = Fixture::new();
        let off = |f: &Fixture, k: &str| f.layout.class_offset(k).unwrap().get() as u32;
        let name = |f: &Fixture, k: &str| f.layout.class_names[k].clone();
        let (player_off, staff_off, hm_off) = (off(&f, "player"), off(&f, "staff"), off(&f, "human_manager"));
        let (club_off, team_off) = (off(&f, "club"), off(&f, "team"));

        let player = f.add_class(&name(&f, "player"), player_off);
        // A second vtable of the same class at another part, like ACTUAL_PLAYER at 0x2B0.
        let player_part2 = f.add_class(&name(&f, "player"), player_off + 0x28);
        let staff = f.add_class(&name(&f, "staff"), staff_off);
        let hm = f.add_class(&name(&f, "human_manager"), hm_off);
        let decoy = f.add_class(".?AVDECOY@db@@", player_off);
        let other = f.add_class(".?AVother@@", 0x30);
        let club = f.add_class(&name(&f, "club"), club_off);
        let team = f.add_class(&name(&f, "team"), team_off);
        let plain = f.add_plain_pointer_target();

        let people = [
            (1, 150, 170, "Ada", "Byron"),
            (2, 120, 140, "Alan", "Turing"),
            (1, 150, 170, "Ada", "Byron"), // same uid again
            (3, 0, 140, "Bad", "Ability"),
            (0, 100, 100, "No", "Uid"),
        ];
        for (uid, ca, pa, first, last) in people {
            let p = f.add_person("player", player, uid, ca, pa, first, last);
            f.w64(p + 0x28, player_part2);
        }
        f.add_person("player", decoy, 99, 100, 100, "Decoy", "Person");
        f.add_person("staff", staff, 10, 90, 110, "Grace", "Hopper");
        f.add_person("staff", staff, 11, 80, 100, "Edsger", "Dijkstra");
        f.add_person("human_manager", hm, 20, 100, 120, "Me", "Manager");
        f.add_object(other);
        f.add_object(other);
        f.add_word(plain);
        for n in ["Ajax", "PSV", "Feyenoord"] {
            f.add_club(club, team, n, 2);
        }
        f
    }

    fn run(f: &Fixture, layout: &Layout) -> Report {
        let (mem, module) = f.build();
        let regions: Vec<Region> = mem.regions().unwrap().into_iter().filter(|r| r.is_game_data()).collect();
        let cands = collect_candidates(&mem, &regions, module.clone(), 1 << 16);
        recognise(&mem, layout, module, &cands, 5).unwrap()
    }

    fn kind<'a>(r: &'a Report, k: &str) -> &'a PeopleReport {
        r.people.iter().find(|p| p.kind == k).unwrap()
    }

    #[test]
    fn recognises_by_name() {
        let f = world();
        let r = run(&f, &f.layout);
        assert_eq!((r.rejected_targets, r.rejected_slots), (1, 1));

        let player_off = f.layout.class_offset("player").unwrap().get() as u32;
        let p = kind(&r, "player");
        assert_eq!(p.method, Method::Name);
        assert_eq!(p.problem, None);
        assert_eq!(p.type_names, vec![f.layout.class_names["player"].clone()]);
        assert_eq!(p.offsets_found, vec![player_off, player_off + 0x28]);
        // The decoy at the same class offset is not counted.
        assert_eq!((p.slots, p.valid, p.distinct_uids), (5, 3, 2));
        assert_eq!(
            p.samples,
            vec![
                Sample { uid: 1, name: Some("Ada Byron".into()), ca: 150, pa: 170 },
                Sample { uid: 2, name: Some("Alan Turing".into()), ca: 120, pa: 140 },
            ]
        );
        assert_eq!((kind(&r, "staff").valid, kind(&r, "staff").distinct_uids), (2, 2));
        let me = kind(&r, "human_manager");
        assert_eq!(me.valid, 1);
        assert_eq!(me.samples[0].name.as_deref(), Some("Me Manager"));
        let ps = kind(&r, "player_staff");
        assert_eq!(ps.slots, 0);
        assert!(ps.problem.as_deref().unwrap().contains("not found"), "{:?}", ps.problem);

        let c = &r.clubs;
        assert_eq!(c.method, Method::Name);
        assert_eq!(c.problem, None);
        assert_eq!((c.club_objects, c.clubs), (3, 3));
        assert_eq!(c.samples, vec!["Ajax", "PSV", "Feyenoord"]);
        assert_eq!(c.team_objects, Some(6));
        assert_eq!(c.team_problem, None);
        assert_eq!(c.teams, 6);
        assert_eq!(c.team_types, vec![(f.layout.class_names["team"].clone(), 6)]);
        assert_eq!(c.team_backlinks, 6);
    }

    #[test]
    fn offset_mismatch_is_reported_not_guessed() {
        let f = world();
        let mut layout = f.layout.clone();
        let real = layout.class_offset("player").unwrap().get();
        layout.class_offsets.insert("player".into(), Offset(real + 0x8));
        let r = run(&f, &layout);
        let p = kind(&r, "player");
        assert_eq!(p.method, Method::Name);
        assert_eq!((p.slots, p.valid), (0, 0));
        let msg = p.problem.as_deref().unwrap();
        assert!(msg.contains("does not match"), "{msg}");
        assert!(msg.contains(&format!("0x{real:X}")), "{msg}");
    }

    #[test]
    fn falls_back_to_offset_only_without_names() {
        let f = world();
        let mut layout = f.layout.clone();
        layout.class_names.clear();
        layout.class_offsets.remove("club");
        let r = run(&f, &layout);
        let p = kind(&r, "player");
        assert_eq!(p.method, Method::OffsetOnly);
        // Offset-only also picks up the decoy class at the same offset.
        assert_eq!((p.slots, p.valid, p.distinct_uids), (6, 4, 3));
        assert_eq!(r.clubs.method, Method::Shape);
        assert_eq!(r.clubs.clubs, 3);
        assert_eq!(r.clubs.team_objects, None);
    }
}
