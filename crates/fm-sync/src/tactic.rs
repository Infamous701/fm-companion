//! The scan's last step: find the user's tactic in the game's memory (live, so Cloud saves and unsaved changes are
//! read). Nothing here can fail the scan: what could not be read becomes a note.

use std::collections::HashMap;

use fm_layout::{Layout, TacticFormat};
use fm_scan::MemoryTactic;
use fm_store::TacticOutcome;

/// A copy of a tactic in memory with its positions and roles named.
type Decoded<'a> = (Vec<String>, Vec<Option<String>>, &'a MemoryTactic);

/// The user's tactic among those memory holds, or why none is taken. `is_mine` says whether a short person ID
/// (`person + 0x8`) is a player at the user's club; `short_ids` turns short IDs into person UIDs.
///
/// Memory holds every team's tactic, and some copies are freed snapshots of an older version of the user's. So:
/// only tactics whose picked XI is mostly the user's players count, each must decode (11 known positions, one
/// goalkeeper), and the version most of them agree on is taken. A tie is no answer, never a guess.
///
/// The XI comes from `selections`, the holders that list no tactic, which follow the live selection (a freed
/// snapshot can still hold an XI the user has since changed or cleared):
/// - one holding mostly the user's players gives the XI (several that disagree: the one most hold), and copies
///   holding that XI are preferred when choosing the version;
/// - when there are selections but none is the user's, the user has picked no XI: none is stored, and the Squad
///   screen falls back to its own best XI in the tactic's shape;
/// - with no selections at all, the chosen copy's own XI is taken.
pub fn choose_memory_tactic(
    layout: &Layout,
    tactics: &[MemoryTactic],
    selections: &[Vec<Option<u32>>],
    is_mine: impl Fn(u32) -> bool,
    my_team_short_id: Option<u32>,
    short_ids: &HashMap<u32, u32>,
) -> Result<TacticOutcome, String> {
    let Some(format) = TacticFormat::from_layout(layout) else {
        return Err("this game version's tactic format is not known".into());
    };
    let is_users = |picked: &[Option<u32>]| {
        let picked: Vec<u32> = picked.iter().flatten().copied().collect();
        !picked.is_empty() && picked.iter().filter(|&&id| is_mine(id)).count() * 2 > picked.len()
    };
    // the live XI: the selection most of the user's selection holders agree on
    let live: Option<Option<&Vec<Option<u32>>>> = if selections.is_empty() {
        None // nothing to go by: the chosen copy's XI
    } else {
        let mut counts: Vec<(&Vec<Option<u32>>, usize)> = Vec::new();
        for s in selections.iter().filter(|s| is_users(s)) {
            match counts.iter_mut().find(|(k, _)| *k == s) {
                Some(c) => c.1 += 1,
                None => counts.push((s, 1)),
            }
        }
        counts.sort_by_key(|c| std::cmp::Reverse(c.1));
        match counts.as_slice() {
            [] => Some(None), // selections, none of them the user's: no XI picked
            [a, b, ..] if a.1 == b.1 => None, // they disagree evenly: no better than the copies
            [a, ..] => Some(Some(a.0)),
        }
    };
    let by_team = |t: &MemoryTactic| my_team_short_id.is_some() && t.team_short_id == my_team_short_id;
    let by_xi: Vec<&MemoryTactic> = tactics.iter().filter(|t| is_users(&t.picked)).collect();
    // When the user has cleared their XI (live == Some(None)), prefer the live team-map copy over any freed
    // snapshot holding an old XI; otherwise prefer copies matching the live XI, falling back to team_short_id
    // when no copy holds the user's players yet (e.g. a brand-new career before picking an XI).
    let mine: Vec<&MemoryTactic> = match live {
        Some(None) if tactics.iter().any(by_team) => tactics.iter().filter(|t| by_team(t)).collect(),
        Some(Some(xi)) if by_xi.iter().any(|t| &t.picked == xi) => {
            by_xi.into_iter().filter(|t| &t.picked == xi).collect()
        }
        _ if !by_xi.is_empty() => by_xi,
        _ => tactics.iter().filter(|t| by_team(t)).collect(),
    };
    if mine.is_empty() {
        return Err(if tactics.is_empty() { "no tactic in memory".into() } else { "none of the tactics in memory is your team's".into() });
    }
    // decode each: positions, roles, instructions; a copy that does not decode is not a version
    let decoded: Vec<Decoded> = mine
        .iter()
        .filter_map(|t| {
            let positions: Vec<String> =
                t.slots.iter().map(|&(p, _)| format.position_name(p).map(String::from)).collect::<Option<_>>()?;
            let gk = positions.iter().filter(|p| *p == "GK").count();
            (positions.len() == format.slots() && gk == 1).then(|| {
                let roles = t.slots.iter().map(|&(_, r)| format.role_name(r).map(String::from)).collect();
                (positions, roles, *t)
            })
        })
        .collect();
    if decoded.is_empty() {
        return Err(format!("{} copies of your tactic in memory, none of them readable", mine.len()));
    }
    // the version most copies agree on
    let same = |a: &Decoded, b: &Decoded| {
        a.0 == b.0
            && a.1 == b.1
            && a.2.picked == b.2.picked
            && a.2.mentality == b.2.mentality
            && a.2.instructions == b.2.instructions
            && a.2.name == b.2.name
    };
    let mut votes: Vec<(usize, usize)> = Vec::new(); // (index of the first copy, copies)
    for (i, d) in decoded.iter().enumerate() {
        match votes.iter_mut().find(|(k, _)| same(&decoded[*k], d)) {
            Some(v) => v.1 += 1,
            None => votes.push((i, 1)),
        }
    }
    votes.sort_by_key(|v| std::cmp::Reverse(v.1));
    if votes.len() > 1 && votes[0].1 == votes[1].1 {
        return Err(format!("{} versions of your tactic in memory, {} copies each", votes.len(), votes[0].1));
    }
    let (positions, roles, t) = decoded[votes[0].0].clone();
    let picked: Vec<Option<u32>> = match live {
        Some(Some(xi)) => xi.clone(),
        Some(None) => vec![None; t.picked.len()],
        None => t.picked.clone(),
    };
    Ok(TacticOutcome::Read {
        from_game: true,
        name: t.name.clone().unwrap_or_default(),
        positions,
        roles,
        picked_players: picked.iter().map(|sid| sid.and_then(|id| short_ids.get(&id).copied())).collect(),
        mentality: t.mentality.and_then(|code| format.mentality_name(code).map(String::from)),
        instructions: format.instruction_names(&t.instructions),
        saved_at: None,
    })
}

/// User-facing note when the tactic could not be read from game memory.
pub fn unavailable_note(layout: &Layout, why: &str) -> String {
    if TacticFormat::from_layout(layout).is_none() {
        return "Reading the tactic is not supported for this game version yet.".into();
    }
    if why.contains("your team") || why.contains("no tactic in memory") {
        return "Your tactic was not found in the game: pick your starting XI in FM's Tactics screen, then press Update.".into();
    }
    format!("Your tactic could not be read from the game ({why}). Open FM's Tactics screen and press Update.")
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use fm_layout::{LayoutSet, TacticFormat};
    use fm_scan::MemoryTactic;
    use fm_store::TacticOutcome;

    use super::{choose_memory_tactic, unavailable_note};

    fn layouts() -> LayoutSet {
        LayoutSet::load_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../layouts")).unwrap()
    }

    const SHAPE: [&str; 11] = ["GK", "WBR", "DC", "DC", "WBL", "DM", "DC", "DM", "AMR", "ST", "AML"];

    /// A tactic in memory of shape SHAPE, every slot playing `role`, picked IDs 1..=11 (`theirs`: 101..=111).
    fn in_memory(fmt: &TacticFormat, role: &str, theirs: bool, name: &str) -> MemoryTactic {
        let bit = |p: &str| 1u64 << fmt.position_names().iter().position(|n| n == p).unwrap();
        let role_word = (1u64 << fmt.role_bit(role).unwrap()) | (1 << 21); // with a duty bit
        let first = if theirs { 101 } else { 1 };
        MemoryTactic {
            holder: 0,
            object: 0,
            team_short_id: None,
            picked: (first..first + 11).map(Some).collect(),
            slots: SHAPE.iter().map(|p| (bit(p), role_word)).collect(),
            mentality: Some(5),
            instructions: vec![0x88, 0, 0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            name: Some(name.into()),
        }
    }

    #[test]
    fn takes_the_version_most_copies_of_the_users_tactic_agree_on() {
        let set = layouts();
        let layout = set.get("fm27-27.1").unwrap();
        let fmt = TacticFormat::from_layout(layout).unwrap();
        let ids: HashMap<u32, u32> = (1..=11).map(|s| (s, 1000 + s)).collect();
        let mine = |id: u32| id <= 11;
        let now = in_memory(&fmt, "Poacher", false, "Mine");
        let stale = in_memory(&fmt, "Centre Forward", false, "Mine");
        let other_team = in_memory(&fmt, "Winger", true, "Theirs");
        let all = [stale.clone(), now.clone(), other_team.clone(), now.clone(), other_team.clone(), other_team];
        let o = choose_memory_tactic(layout, &all, &[], mine, None, &ids).unwrap();
        let TacticOutcome::Read { from_game, name, positions, roles, picked_players, mentality, instructions, saved_at } = o else { panic!() };
        assert!(from_game);
        assert_eq!(name, "Mine");
        assert_eq!(positions, SHAPE.map(String::from).to_vec());
        assert!(roles.iter().all(|r| r.as_deref() == Some("Poacher")), "{roles:?}");
        assert_eq!(picked_players[0], Some(1001));
        assert_eq!(picked_players[10], Some(1011));
        assert_eq!((mentality.as_deref(), saved_at), (Some("Positive"), None));
        assert!(!instructions.is_empty(), "the instruction bits are named");

        // a tie between two versions is no answer
        let tie = [stale, now.clone()];
        assert!(choose_memory_tactic(layout, &tie, &[], mine, None, &ids).unwrap_err().contains("versions"));
        // nobody's tactic at the user's club
        let theirs = in_memory(&fmt, "Winger", true, "Theirs");
        assert!(choose_memory_tactic(layout, &[theirs], &[], mine, None, &ids).unwrap_err().contains("your team"));
        assert!(choose_memory_tactic(layout, &[], &[], mine, None, &ids).unwrap_err().contains("no tactic"));
        // a copy that does not decode (two goalkeepers) is not taken
        let mut broken = now;
        broken.slots[1].0 = broken.slots[0].0;
        assert!(choose_memory_tactic(layout, &[broken], &[], mine, None, &ids).unwrap_err().contains("none of them readable"));
    }

    #[test]
    fn unavailable_note_explains_missing_tactic_without_mentioning_save_files() {
        let set = layouts();
        let fm27 = set.get("fm27-27.1").unwrap();
        let fm26 = set.get("fm26-26.3").unwrap();
        assert!(unavailable_note(fm26, "this game version's tactic format is not known").contains("not supported"));
        let msg = unavailable_note(fm27, "none of the tactics in memory is your team's");
        assert!(msg.contains("starting XI") && !msg.contains("save file"));
    }

    /// The XI a tactic copy or a selection holds: short IDs `first..first + 11`, or nobody.
    fn xi(first: Option<u32>) -> Vec<Option<u32>> {
        (0..11).map(|i| first.map(|f| f + i)).collect()
    }

    /// The three states seen in the Liverpool save on 2026-12-04 (`docs/tactics.md`): the selection holders, not
    /// the tactic copies, say which XI is live; a freed copy keeps the old one.
    #[test]
    fn the_xi_comes_from_the_live_selection() {
        let set = layouts();
        let layout = set.get("fm27-27.1").unwrap();
        let fmt = TacticFormat::from_layout(layout).unwrap();
        let ids: HashMap<u32, u32> = (1..=40).map(|s| (s, 1000 + s)).collect();
        let mine = |id: u32| id <= 40;
        let copy = |picked: Vec<Option<u32>>| MemoryTactic { picked, ..in_memory(&fmt, "Poacher", false, "Mine") };
        let theirs = in_memory(&fmt, "Winger", true, "Theirs");
        let (old, new, none) = (xi(Some(1)), xi(Some(21)), xi(None));
        let picked = |o: TacticOutcome| match o {
            TacticOutcome::Read { picked_players, name, .. } => {
                assert_eq!(name, "Mine");
                picked_players
            }
            other => panic!("not read: {other:?}"),
        };
        let uids = |first: u32| (0..11).map(|i| Some(1000 + first + i)).collect::<Vec<_>>();

        // XI cleared: one freed copy with the old XI, many copies with none, both selections empty
        let mut copies = vec![copy(old.clone()), theirs.clone()];
        copies.extend((0..11).map(|_| copy(none.clone())));
        let o = choose_memory_tactic(layout, &copies, &[none.clone(), none.clone()], mine, None, &ids).unwrap();
        assert!(picked(o).iter().all(Option::is_none), "no XI picked");

        // XI picked: 4 copies with it, 8 empty, the freed one; the selections hold it, and the opponent's
        let mut copies = vec![copy(old.clone()), theirs.clone()];
        copies.extend((0..4).map(|_| copy(new.clone())));
        copies.extend((0..8).map(|_| copy(none.clone())));
        let sel = [xi(Some(101)), new.clone(), new.clone()];
        assert_eq!(picked(choose_memory_tactic(layout, &copies, &sel, mine, None, &ids).unwrap()), uids(21));

        // a few days on: the freed copy is gone, one selection empty, one the user's, one the opponent's
        let copies = vec![copy(new.clone()), copy(new.clone()), copy(none.clone()), theirs];
        let sel = [xi(Some(101)), new.clone(), none.clone()];
        assert_eq!(picked(choose_memory_tactic(layout, &copies, &sel, mine, None, &ids).unwrap()), uids(21));

        // the live XI beats a freed copy even when the copies tie, and wins when no copy holds it yet
        let tie = [copy(old.clone()), copy(new.clone())];
        assert_eq!(picked(choose_memory_tactic(layout, &tie, &[new.clone()], mine, None, &ids).unwrap()), uids(21));
        assert_eq!(picked(choose_memory_tactic(layout, &[copy(old.clone())], &[new.clone()], mine, None, &ids).unwrap()), uids(21));
        // selections that disagree evenly say nothing: the copies decide
        let even = [old.clone(), new.clone()];
        let copies = [copy(old.clone()), copy(old), copy(new)];
        assert_eq!(picked(choose_memory_tactic(layout, &copies, &even, mine, None, &ids).unwrap()), uids(1));
    }

    #[test]
    fn recognises_users_tactic_by_team_short_id_when_no_xi_is_picked() {
        let set = layouts();
        let layout = set.get("fm27-27.1").unwrap();
        let fmt = TacticFormat::from_layout(layout).unwrap();
        let ids: HashMap<u32, u32> = (1..=40).map(|s| (s, 1000 + s)).collect();
        let mine = |id: u32| id <= 40;
        let none = xi(None);
        let first_team = MemoryTactic {
            team_short_id: Some(0x22B),
            picked: none.clone(),
            ..in_memory(&fmt, "Poacher", false, "FirstTeam")
        };
        let u21 = MemoryTactic {
            team_short_id: Some(0x9908),
            picked: none.clone(),
            ..in_memory(&fmt, "Winger", false, "U21")
        };
        let opponent = in_memory(&fmt, "Winger", true, "Opponent");

        // Brand-new career / no XI picked anywhere: team_short_id finds the user's first team
        let o = choose_memory_tactic(layout, &[opponent.clone(), u21.clone(), first_team.clone()], &[], mine, Some(0x22B), &ids).unwrap();
        let TacticOutcome::Read { name, picked_players, .. } = o else { panic!() };
        assert_eq!(name, "FirstTeam");
        assert!(picked_players.iter().all(Option::is_none));

        // Another team's short id is not taken
        assert!(choose_memory_tactic(layout, &[opponent.clone(), u21.clone()], &[], mine, Some(0x22B), &ids).is_err());

        // Cleared XI (live == Some(None)): live team-map copy beats a stale freed snapshot holding an old XI
        let stale_snapshot = MemoryTactic {
            team_short_id: None,
            picked: xi(Some(1)),
            ..in_memory(&fmt, "Centre Forward", false, "OldSnapshot")
        };
        let o = choose_memory_tactic(
            layout,
            &[stale_snapshot, opponent, u21, first_team],
            &[none.clone()],
            mine,
            Some(0x22B),
            &ids,
        )
        .unwrap();
        let TacticOutcome::Read { name, picked_players, .. } = o else { panic!() };
        assert_eq!(name, "FirstTeam");
        assert!(picked_players.iter().all(Option::is_none));
    }
}
