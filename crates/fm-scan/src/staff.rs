//! Decodes staff records (build step 7), the same two stages as players: [`find_staff`] makes a
//! cheap pass, [`decode_staff`] reads the full record.
//!
//! Staff are the `staff` class (ACTUAL_NON_PLAYER) and the `human_manager` class. Players who
//! are also staff (`player_staff`) are decoded as players. Staff-block fields (ability,
//! reputation, attributes) are at `(p - class_offset) + offset`, like player-block fields.

use std::collections::HashSet;

use fm_layout::{Layout, LayoutError};
use fm_memory::{MemError, ProcessMemory};

use crate::candidates::Candidates;
use crate::decode::{mem_err, read_attributes, read_person, Attribute, BirthDate, DecodeError, Names, PersonRef};
use crate::recognise::{check_person, select, ClassCount};

/// Kinds that carry a staff block, in the order they are searched.
const STAFF_KINDS: [&str; 2] = ["staff", "human_manager"];

/// A staff member found by [`find_staff`].
pub type StaffRef = PersonRef;

/// Finds every recognised staff object with a plausible UID and CA/PA, one per UID, by UID.
pub fn find_staff(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    cands: &Candidates,
    classes: &[ClassCount],
) -> Result<Vec<StaffRef>, LayoutError> {
    let uid_off = layout.field("object", "unique_id")?.offset.get();
    let ca_off = layout.field("staff", "current_ability")?.offset.get();
    let pa_off = layout.field("staff", "potential_ability")?.offset.get();

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for kind in STAFF_KINDS {
        let Some(sel) = select(layout, classes, kind) else {
            continue;
        };
        for class in sel.classes {
            let class_offset = u64::from(class.info.class_offset);
            for &p in &cands.by_target[&class.info.vtable] {
                if let Some((uid, ca, pa)) = check_person(mem, p, class_offset, uid_off, ca_off, pa_off) {
                    if seen.insert(uid) {
                        out.push(StaffRef { kind, p, class_offset, uid, ca, pa });
                    }
                }
            }
        }
    }
    out.sort_by_key(|r| r.uid);
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaffRecord {
    pub uid: u32,
    pub short_id: Option<u32>,
    pub kind: &'static str,
    pub address: u64,
    pub names: Names,
    pub name: String,
    pub is_female: bool,
    pub nation: Option<String>,
    pub nation_code: Option<String>,
    pub nation_uid: Option<u32>,
    pub birth: Option<BirthDate>,
    pub ca: u16,
    pub pa: u16,
    pub home_reputation: u16,
    pub current_reputation: u16,
    pub world_reputation: u16,
    /// Hidden personality as stored (1-20), in the layout's order.
    pub personality: Vec<(String, u8)>,
    /// Full internationals played and goals in them, from the staff member's playing days.
    pub intl_caps: Option<u16>,
    pub intl_goals: Option<u16>,
    pub youth_caps: Option<u8>,
    pub youth_goals: Option<u8>,
    /// Index of the highest entry of the job-preference table (the first one on a tie), `None`
    /// when the table is missing or all zero. What each index means is not mapped here.
    pub preferred_job: Option<u8>,
    /// The job-preference table as stored.
    pub job_preferences: Vec<u8>,
    /// Attributes in memory order: scaled ones (shown = stored / 5) and plain ones (shown =
    /// stored) interleaved by offset.
    pub attributes: Vec<Attribute>,
}

/// Index of the highest entry (the first on a tie); `None` if the table is empty or all zero.
pub fn preferred_job(table: &[u8]) -> Option<u8> {
    let best = table.iter().copied().max().filter(|&m| m > 0)?;
    table.iter().position(|&v| v == best).map(|i| i as u8)
}

/// Reads the full record of one member of staff.
pub fn decode_staff(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    r: &StaffRef,
) -> Result<StaffRecord, DecodeError> {
    let off = |section: &str, name: &str| -> Result<u64, LayoutError> {
        Ok(layout.field(section, name)?.offset.get())
    };
    let block = r.p.checked_sub(r.class_offset).ok_or(DecodeError::Mem {
        what: "staff block",
        addr: r.p,
        source: MemError::ReadFailed { addr: r.p, len: 0 },
    })?;

    let person = read_person(mem, layout, r.p, r.uid)?;

    let u16_at = |what: &'static str, field: &str| -> Result<u16, DecodeError> {
        let at = block + off("staff", field)?;
        mem.read_u16(at).map_err(mem_err(what, at))
    };
    let ca = u16_at("current ability", "current_ability")?;
    let pa = u16_at("potential ability", "potential_ability")?;
    let home_reputation = u16_at("home reputation", "home_reputation")?;
    let current_reputation = u16_at("current reputation", "current_reputation")?;
    let world_reputation = u16_at("world reputation", "world_reputation")?;

    // Job preferences: a pointer (person.job_preferences) to a table of `length` bytes.
    let prefs = layout.field("person", "job_preferences")?;
    let length = prefs.length.unwrap_or(0) as usize;
    let job_preferences = mem
        .read_u64(r.p + prefs.offset.get())
        .ok()
        .filter(|&t| t != 0 && length > 0)
        .and_then(|t| mem.read_vec(t, length).ok())
        .unwrap_or_default();

    // Both attribute maps share one base, so merge them in memory order.
    let mut attributes = read_attributes(mem, layout, block, "staff", "attributes")?;
    attributes.extend(read_attributes(mem, layout, block, "staff", "attributes_plain")?);
    attributes.sort_by_key(|(offset, _)| *offset);

    Ok(StaffRecord {
        uid: r.uid,
        short_id: person.short_id,
        kind: r.kind,
        address: r.p,
        names: person.names,
        name: person.name,
        is_female: person.is_female,
        nation: person.nation,
        nation_code: person.nation_code,
        nation_uid: person.nation_uid,
        birth: person.birth,
        ca,
        pa,
        home_reputation,
        current_reputation,
        world_reputation,
        personality: person.personality,
        intl_caps: person.intl_caps,
        intl_goals: person.intl_goals,
        youth_caps: person.youth_caps,
        youth_goals: person.youth_goals,
        preferred_job: preferred_job(&job_preferences),
        job_preferences,
        attributes: attributes.into_iter().map(|(_, a)| a).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidates::collect_candidates;
    use crate::fixture::Fixture;
    use crate::recognise::classify;
    use fm_layout::Keys;
    use fm_memory::Region;

    fn o(f: &Fixture, s: &str, n: &str) -> u64 {
        f.layout.field(s, n).unwrap().offset.get()
    }

    fn key(f: &Fixture, field: &str, name: &str) -> u64 {
        match &f.layout.field("staff", field).unwrap().keys {
            Some(Keys::Map(m)) => m[name].get(),
            other => panic!("{other:?}"),
        }
    }

    /// One staff member with attributes, reputations and a job-preference table.
    fn one_staff() -> (Fixture, StaffRef) {
        let mut f = Fixture::new();
        let off = f.layout.class_offset("staff").unwrap().get();
        let vt = f.add_class(&f.layout.class_names["staff"].clone(), off as u32);
        let p = f.add_person("staff", vt, 777, 140, 150, "Jose", "Coach");
        let block = p - off;

        for (name, v) in [("home_reputation", 11), ("current_reputation", 22), ("world_reputation", 33)] {
            let at = block + o(&f, "staff", name);
            f.w16(at, v);
        }
        let base = block + o(&f, "staff", "attributes");
        let at = base + key(&f, "attributes", "coaching_attacking");
        f.w8(at, 93); // scaled: shows 19
        let at = base + key(&f, "attributes", "determination");
        f.w8(at, 74); // scaled: shows 15
        let at = base + key(&f, "attributes_plain", "authority");
        f.w8(at, 15); // plain: shows 15
        let at = base + key(&f, "attributes_plain", "tactical_attacking");
        f.w8(at, 3);

        // person.job_preferences -> table of 15 bytes
        let table = f.alloc(15);
        for (i, v) in [(0usize, 5u8), (2, 18), (3, 18), (9, 12)] {
            f.w8(table + i as u64, v);
        }
        let at = p + o(&f, "person", "job_preferences");
        f.w64(at, table);

        let r = StaffRef { kind: "staff", p, class_offset: off, uid: 777, ca: 140, pa: 150 };
        (f, r)
    }

    #[test]
    fn job_preference_picks_the_first_highest() {
        assert_eq!(preferred_job(&[5, 0, 18, 18, 12]), Some(2));
        assert_eq!(preferred_job(&[0, 0, 0]), None);
        assert_eq!(preferred_job(&[]), None);
        assert_eq!(preferred_job(&[0, 1]), Some(1));
    }

    #[test]
    fn decodes_a_full_record() {
        let (f, r) = one_staff();
        let (mem, _) = f.build();
        let s = decode_staff(&mem, &f.layout, &r).unwrap();

        assert_eq!((s.uid, s.kind, s.name.as_str()), (777, "staff", "Jose Coach"));
        assert!(!s.is_female);
        assert_eq!((s.ca, s.pa), (140, 150));
        assert_eq!((s.home_reputation, s.current_reputation, s.world_reputation), (11, 22, 33));

        assert_eq!(s.job_preferences.len(), 15);
        assert_eq!(s.preferred_job, Some(2));

        // 24 scaled + 25 plain attributes, merged in memory order
        assert_eq!(s.attributes.len(), 49);
        let get = |n: &str| s.attributes.iter().find(|a| a.name == n).unwrap().clone();
        assert_eq!(get("coaching_attacking"), Attribute { name: "coaching_attacking".into(), raw: 93, value: 19 });
        assert_eq!(get("determination"), Attribute { name: "determination".into(), raw: 74, value: 15 });
        assert_eq!(get("authority"), Attribute { name: "authority".into(), raw: 15, value: 15 });
        assert_eq!(get("tactical_attacking").value, 3);
        // plain tactical_attacking sits first (0x0), coaching_set_pieces (0x33) last
        assert_eq!(s.attributes[0].name, "tactical_attacking");
        assert_eq!(s.attributes[48].name, "coaching_set_pieces");
    }

    #[test]
    fn missing_job_table_is_none_not_an_error() {
        let (mut f, r) = one_staff();
        let at = r.p + o(&f, "person", "job_preferences");
        f.w64(at, 0);
        let (mem, _) = f.build();
        let s = decode_staff(&mem, &f.layout, &r).unwrap();
        assert_eq!((s.preferred_job, s.job_preferences.len()), (None, 0));

        // unreadable pointer behaves the same
        let (mut f, r) = one_staff();
        let at = r.p + o(&f, "person", "job_preferences");
        f.w64(at, 0x1234_5678);
        let (mem, _) = f.build();
        assert_eq!(decode_staff(&mem, &f.layout, &r).unwrap().preferred_job, None);
    }

    #[test]
    fn unreadable_staff_is_an_error() {
        let (f, mut r) = one_staff();
        let (mem, _) = f.build();
        r.p = 0x1234_5678;
        assert!(matches!(decode_staff(&mem, &f.layout, &r), Err(DecodeError::Mem { .. })));
    }

    #[test]
    fn find_staff_covers_staff_and_managers_once_per_uid() {
        let mut f = Fixture::new();
        let off = |f: &Fixture, k: &str| f.layout.class_offset(k).unwrap().get() as u32;
        let name = |f: &Fixture, k: &str| f.layout.class_names[k].clone();
        let staff = f.add_class(&name(&f, "staff"), off(&f, "staff"));
        let hm = f.add_class(&name(&f, "human_manager"), off(&f, "human_manager"));
        let player = f.add_class(&name(&f, "player"), off(&f, "player"));

        f.add_person("staff", staff, 30, 100, 120, "C", "Three");
        f.add_person("staff", staff, 10, 80, 90, "A", "One");
        f.add_person("staff", staff, 10, 80, 90, "A", "One-Again"); // duplicate uid
        f.add_person("staff", staff, 11, 0, 90, "B", "BadCa");
        f.add_person("human_manager", hm, 20, 70, 100, "Me", "Manager");
        f.add_person("player", player, 99, 90, 90, "P", "Layer"); // players are not staff

        let (mem, module) = f.build();
        let regions: Vec<Region> = mem.regions().unwrap().into_iter().filter(|r| r.is_game_data()).collect();
        let cands = collect_candidates(&mem, &regions, module.clone(), 1 << 16);
        let classes = classify(&mem, &f.layout, &module, &cands).unwrap().classes;
        let found = find_staff(&mem, &f.layout, &cands, &classes).unwrap();

        let summary: Vec<(u32, &str)> = found.iter().map(|r| (r.uid, r.kind)).collect();
        assert_eq!(summary, vec![(10, "staff"), (20, "human_manager"), (30, "staff")]);
        assert_eq!(decode_staff(&mem, &f.layout, &found[1]).unwrap().name, "Me Manager");
    }
}
