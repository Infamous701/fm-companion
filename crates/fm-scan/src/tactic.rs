//! The user's tactic and picked XI, read live from memory (layout section `tactic_memory`), so a Cloud save and a
//! tactic changed since the last save are read too. Every instance of the holder class lists tactic objects and
//! names the team's picked players; this module returns the raw words of each, and the caller (which knows the
//! user's club and the save file's bit maps) decides which one is the user's and names the positions and roles.

use fm_layout::{Field, Layout, LayoutError, Offset};
use fm_memory::ProcessMemory;

use crate::candidates::Candidates;
use crate::recognise::ClassCount;
use crate::strings::indirect;

/// The longest tactic name read, in bytes.
const MAX_NAME: usize = 256;
/// The most tactic objects read from one holder's list (the game keeps one or two).
const MAX_PER_HOLDER: u64 = 16;

/// One tactic object, as the words memory holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryTactic {
    /// The holder object it was listed by, and the tactic object itself (for diagnosis).
    pub holder: u64,
    pub object: u64,
    /// The owning team's short ID (`object.short_id` of a `TEAM`), read before a map-node holder
    /// when `tactic_memory.team_short_id_back` is in the layout.
    pub team_short_id: Option<u32>,
    /// The holder's picked short person IDs (`person + 0x8`), one per slot; `None` = nobody picked.
    pub picked: Vec<Option<u32>>,
    /// Each in-possession slot's position bits (the side bits removed) and 64-bit role word.
    pub slots: Vec<(u64, u64)>,
    /// Team mentality code (1 = Very Defensive .. 7 = Very Attacking), when present in the layout.
    pub mentality: Option<u8>,
    /// The team instruction bitfield.
    pub instructions: Vec<u8>,
    /// The tactic's name, when it can be read.
    pub name: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryTactics {
    pub tactics: Vec<MemoryTactic>,
    /// The picked short person IDs of each holder that lists no tactic. These follow a team's live selection: the
    /// user's is empty while no XI is picked and changes as soon as one is, where the holders that list tactics
    /// include freed snapshots of an older XI (checked 2026-12-04, `docs/tactics.md`).
    pub selections: Vec<Vec<Option<u32>>>,
    /// Why holders or tactic objects could not be read.
    pub problems: Vec<String>,
}

/// The section's fields, checked once.
struct Fields {
    class: String,
    tactics: u64,
    picked: u64,
    picked_count: usize,
    slots: u64,
    slot_count: usize,
    stride: u64,
    position_mask: u64,
    slot_role: u64,
    instructions: u64,
    instructions_len: usize,
    mentality: Option<u64>,
    name: Option<u64>,
    team_short_id_back: Option<u64>,
}

fn invalid(layout: &Layout, at: &str, msg: &str) -> LayoutError {
    LayoutError::Invalid { id: layout.id.clone(), at: format!("tactic_memory.{at}"), msg: msg.into() }
}

fn count(layout: &Layout, name: &str, f: &Field) -> Result<usize, LayoutError> {
    f.extra
        .get("count")
        .and_then(|v| v.as_u64())
        .filter(|&n| (1..=64).contains(&n))
        .map(|n| n as usize)
        .ok_or_else(|| invalid(layout, name, "needs a count from 1 to 64"))
}

impl Fields {
    fn from_layout(layout: &Layout) -> Result<Option<Fields>, LayoutError> {
        let Some(section) = layout.section("tactic_memory") else {
            return Ok(None);
        };
        let get = |name: &str| section.get(name).ok_or_else(|| invalid(layout, name, "missing"));
        let tactics = get("tactics")?;
        let class = tactics
            .extra
            .get("class")
            .and_then(|v| v.as_str())
            .ok_or_else(|| invalid(layout, "tactics", "names no holder class"))?
            .to_string();
        let slots = get("slots")?;
        let stride = slots
            .extra
            .get("stride")
            .and_then(|v| v.as_str())
            .and_then(Offset::parse)
            .map(|o| o.get())
            .filter(|&s| s >= 8)
            .ok_or_else(|| invalid(layout, "slots", "needs a stride of at least 8, like \"0x48\""))?;
        let side_shift = slots
            .extra
            .get("side_shift")
            .and_then(|v| v.as_u64())
            .filter(|&s| (1..64).contains(&s))
            .ok_or_else(|| invalid(layout, "slots", "needs a side_shift from 1 to 63"))?;
        let instructions = get("instructions")?;
        Ok(Some(Fields {
            class,
            tactics: tactics.offset.get(),
            picked: get("picked")?.offset.get(),
            picked_count: count(layout, "picked", get("picked")?)?,
            slots: slots.offset.get(),
            slot_count: count(layout, "slots", slots)?,
            stride,
            position_mask: (1u64 << side_shift) - 1,
            slot_role: get("slot_role")?.offset.get(),
            instructions: instructions.offset.get(),
            instructions_len: count(layout, "instructions", instructions)?,
            mentality: section.get("mentality").map(|f| f.offset.get()),
            name: section.get("name").map(|f| f.offset.get()),
            team_short_id_back: section.get("team_short_id_back").map(|f| f.offset.get()),
        }))
    }
}

/// Every tactic object listed by every instance of the layout's holder class. A layout without the
/// `tactic_memory` section gives nothing and no problems.
pub fn read_memory_tactics(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    cands: &Candidates,
    classes: &[ClassCount],
) -> Result<MemoryTactics, LayoutError> {
    let mut out = MemoryTactics::default();
    let Some(f) = Fields::from_layout(layout)? else {
        return Ok(out);
    };
    let text = layout.abi("string_text")?.get();
    let mut holders: Vec<u64> = classes
        .iter()
        .filter(|c| c.info.type_name == f.class)
        .flat_map(|c| {
            let off = u64::from(c.info.class_offset);
            cands.by_target[&c.info.vtable].iter().filter_map(move |&slot| slot.checked_sub(off))
        })
        .collect();
    holders.sort_unstable();
    holders.dedup();
    for holder in holders {
        let picked = match mem.read_vec(holder + f.picked, f.picked_count * 4) {
            Ok(b) => b
                .chunks_exact(4)
                .map(|c| u32::from_le_bytes(c.try_into().unwrap()))
                .map(|v| (v != u32::MAX).then_some(v))
                .collect::<Vec<_>>(),
            Err(e) => {
                out.problems.push(format!("tactic holder {holder:#x}: cannot read the picked players: {e}"));
                continue;
            }
        };
        let (begin, end) = match (mem.read_u64(holder + f.tactics), mem.read_u64(holder + f.tactics + 8)) {
            (Ok(b), Ok(e)) => (b, e),
            _ => {
                out.problems.push(format!("tactic holder {holder:#x}: cannot read its tactic list"));
                continue;
            }
        };
        if begin == end {
            out.selections.push(picked); // an empty list: a selection without a tactic
            continue;
        }
        if end < begin || (end - begin) % 8 != 0 || (end - begin) / 8 > MAX_PER_HOLDER {
            out.problems.push(format!("tactic holder {holder:#x}: implausible tactic list {begin:#x}..{end:#x}"));
            continue;
        }
        let team_short_id = f.team_short_id_back.and_then(|back| {
            let addr = holder.checked_sub(back)?;
            mem.read_u32(addr).ok().filter(|&v| v != 0)
        });
        let mut at = begin;
        while at < end {
            let item = at;
            at += 8;
            let object = match mem.read_u64(item) {
                Ok(0) => continue,
                Ok(o) => o,
                Err(e) => {
                    out.problems.push(format!("tactic holder {holder:#x}: cannot read list entry {item:#x}: {e}"));
                    continue;
                }
            };
            match read_object(mem, &f, text, object) {
                Ok((slots, mentality, instructions, name)) => out.tactics.push(MemoryTactic {
                    holder,
                    object,
                    team_short_id,
                    slots,
                    mentality,
                    instructions,
                    name,
                    picked: picked.clone(),
                }),
                Err(e) => out.problems.push(format!("tactic object {object:#x}: {e}")),
            }
        }
    }
    Ok(out)
}

type Read = (Vec<(u64, u64)>, Option<u8>, Vec<u8>, Option<String>);

fn read_object(mem: &dyn ProcessMemory, f: &Fields, text: u64, object: u64) -> Result<Read, fm_memory::MemError> {
    let block = mem.read_vec(object + f.slots, f.stride as usize * f.slot_count)?;
    let word = |at: u64| -> Option<u64> {
        let at = at as usize;
        Some(u64::from_le_bytes(block.get(at..at + 8)?.try_into().ok()?))
    };
    let slots = (0..f.slot_count as u64)
        .map(|i| {
            let base = i * f.stride;
            (word(base).unwrap_or(0) & f.position_mask, word(base + f.slot_role).unwrap_or(0))
        })
        .collect();
    let mentality = f.mentality.and_then(|off| mem.read_u8(object + off).ok());
    let instructions = mem.read_vec(object + f.instructions, f.instructions_len)?;
    let name = f
        .name
        .and_then(|off| indirect(mem, object + off, text, MAX_NAME))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    Ok((slots, mentality, instructions, name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidates::collect_candidates;
    use crate::fixture::Fixture;
    use crate::recognise::classify;
    use fm_memory::{ProcessMemory, Region};

    fn off(f: &Fixture, name: &str) -> u64 {
        f.layout.field("tactic_memory", name).unwrap().offset.get()
    }

    fn holder_class(f: &Fixture) -> String {
        f.layout.field("tactic_memory", "tactics").unwrap().extra["class"].as_str().unwrap().to_string()
    }

    fn stride(f: &Fixture) -> u64 {
        Offset::parse(f.layout.field("tactic_memory", "slots").unwrap().extra["stride"].as_str().unwrap()).unwrap().get()
    }

    /// A tactic object: slot `i` holds position `positions[i]` (with a side bit above the position bits) and role
    /// word `roles[i]`; the instructions are `ins`; named `name`.
    fn tactic(f: &mut Fixture, positions: &[u64], roles: &[u64], ins: &[u8], name: &str) -> u64 {
        let o = f.alloc(0x800);
        let (slots, role_at, st) = (off(f, "slots"), off(f, "slot_role"), stride(f));
        for (i, (&p, &r)) in positions.iter().zip(roles).enumerate() {
            let at = o + slots + i as u64 * st;
            f.w64(at, p | (2 << 20));
            f.w64(at + role_at, r);
        }
        for (i, &b) in ins.iter().enumerate() {
            f.w8(o + off(f, "instructions") + i as u64, b);
        }
        f.w8(o + off(f, "mentality"), 5);
        let name_at = o + off(f, "name");
        f.indirect_string(name_at, name);
        o
    }

    /// A holder listing `tactics`, with the picked IDs `picked` (0xFFFFFFFF for none).
    fn holder(f: &mut Fixture, vt: u64, tactics: &[u64], picked: &[u32]) -> u64 {
        let h = f.add_big_object(vt, 0x100);
        let list = f.alloc(8 * tactics.len().max(1));
        for (i, &t) in tactics.iter().enumerate() {
            f.w64(list + 8 * i as u64, t);
        }
        let at = h + off(f, "tactics");
        if !tactics.is_empty() {
            f.w64(at, list);
            f.w64(at + 8, list + 8 * tactics.len() as u64);
        }
        for (i, &p) in picked.iter().enumerate() {
            f.w32(h + off(f, "picked") + 4 * i as u64, p);
        }
        h
    }

    fn run(f: &Fixture) -> MemoryTactics {
        let (mem, module) = f.build();
        let regions: Vec<Region> = mem.regions().unwrap().into_iter().filter(|r| r.is_game_data()).collect();
        let cands = collect_candidates(&mem, &regions, module.clone(), 1 << 16);
        let classes = classify(&mem, &f.layout, &module, &cands).unwrap().classes;
        read_memory_tactics(&mem, &f.layout, &cands, &classes).unwrap()
    }

    #[test]
    fn reads_every_listed_tactic_with_its_holders_picked_players() {
        let mut f = Fixture::new();
        let vt = f.add_class(&holder_class(&f), 0);
        let positions: Vec<u64> = (0..11).map(|i| 1 << (i % 15)).collect();
        let roles: Vec<u64> = (0..11).map(|i| (1 << i) | (1 << 21)).collect();
        let t = tactic(&mut f, &positions, &roles, &[0x88, 0, 2], "Gegenpress");
        let mut picked = vec![u32::MAX; 11];
        picked[0] = 30229;
        picked[9] = 29531;
        let h = holder(&mut f, vt, &[t], &picked);
        let r = run(&f);
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        assert_eq!(r.tactics.len(), 1);
        let m = &r.tactics[0];
        assert_eq!((m.holder, m.object), (h, t));
        assert_eq!(m.picked[0], Some(30229));
        assert_eq!(m.picked[9], Some(29531));
        assert_eq!(m.picked[1], None);
        assert_eq!(m.slots.len(), 11);
        assert_eq!(m.slots.iter().map(|s| s.0).collect::<Vec<_>>(), positions, "the side bits are removed");
        assert_eq!(m.slots.iter().map(|s| s.1).collect::<Vec<_>>(), roles);
        assert_eq!(m.mentality, Some(5));
        assert_eq!(&m.instructions[..3], &[0x88, 0, 2]);
        assert_eq!(m.instructions.len(), 12);
        assert_eq!(m.name.as_deref(), Some("Gegenpress"));
    }

    #[test]
    fn several_holders_and_an_empty_one() {
        let mut f = Fixture::new();
        let vt = f.add_class(&holder_class(&f), 0);
        let a = tactic(&mut f, &[1], &[2], &[], "A");
        let b = tactic(&mut f, &[1], &[4], &[], "B");
        holder(&mut f, vt, &[a, b], &[7]);
        holder(&mut f, vt, &[], &[8, u32::MAX]);
        let r = run(&f);
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        let names: Vec<_> = r.tactics.iter().map(|t| t.name.clone().unwrap()).collect();
        assert_eq!(names, ["A", "B"]);
        assert_eq!(r.selections.len(), 1, "the holder that lists no tactic is a selection");
        assert_eq!(&r.selections[0][..2], &[Some(8), None]);
    }

    #[test]
    fn an_implausible_list_is_a_problem_not_a_guess() {
        let mut f = Fixture::new();
        let vt = f.add_class(&holder_class(&f), 0);
        let h = holder(&mut f, vt, &[], &[]);
        let at = h + off(&f, "tactics");
        f.w64(at, 0x10_0000_1000);
        f.w64(at + 8, 0x10_0000_0FF8); // end before begin
        let r = run(&f);
        assert!(r.tactics.is_empty());
        assert!(r.problems.iter().any(|p| p.contains("implausible")), "{:?}", r.problems);
    }

    #[test]
    fn a_layout_without_the_section_reads_nothing() {
        let mut f = Fixture::new();
        let vt = f.add_class(&holder_class(&f), 0);
        let t = tactic(&mut f, &[1], &[2], &[], "A");
        holder(&mut f, vt, &[t], &[1]);
        f.layout.sections.remove("tactic_memory");
        assert_eq!(run(&f), MemoryTactics::default());
    }

    #[test]
    fn reads_owning_team_short_id_before_map_node_holder() {
        let mut f = Fixture::new();
        let vt = f.add_class(&holder_class(&f), 0);
        let t = tactic(&mut f, &[1], &[2], &[], "NoXI");
        let back = off(&f, "team_short_id_back");
        let block = f.alloc(back as usize + 0x100);
        let h = block + back;
        f.w32(block, 0x22B);
        f.w64(h, vt);
        let list = f.alloc(8);
        f.w64(list, t);
        f.w64(h + off(&f, "tactics"), list);
        f.w64(h + off(&f, "tactics") + 8, list + 8);
        for i in 0..11 {
            f.w32(h + off(&f, "picked") + 4 * i, u32::MAX);
        }
        let r = run(&f);
        assert!(r.problems.is_empty(), "{:?}", r.problems);
        assert_eq!(r.tactics.len(), 1);
        assert_eq!(r.tactics[0].team_short_id, Some(0x22B));
        assert!(r.tactics[0].picked.iter().all(Option::is_none));
    }
}
