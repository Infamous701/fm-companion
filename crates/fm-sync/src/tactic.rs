//! The scan's last step: find the user's tactic, so the Squad screen can use its shape. First in the game's memory
//! (live, so a Cloud save and unsaved changes are read), then in the loaded save's file (read-only). Nothing here can
//! fail the scan: what could not be read becomes a note.

use std::collections::HashMap;
use std::path::Path;
use std::time::UNIX_EPOCH;

use fm_layout::Layout;
use fm_save::{games_dirs, read_tactic, save_path, TacticFormat};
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
    let mine: Vec<&MemoryTactic> = tactics.iter().filter(|t| is_users(&t.picked)).collect();
    // copies holding the live XI, when there are any, are the current version
    let mine: Vec<&MemoryTactic> = match live {
        Some(Some(xi)) if mine.iter().any(|t| &t.picked == xi) => mine.into_iter().filter(|t| &t.picked == xi).collect(),
        _ => mine,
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
        a.0 == b.0 && a.1 == b.1 && a.2.picked == b.2.picked && a.2.instructions == b.2.instructions && a.2.name == b.2.name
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
        mentality: None, // not found in memory yet; the save file has it
        instructions: format.instruction_names(&t.instructions),
        saved_at: None,
    })
}

/// What the save file says about the tactic. `home` is the user's home folder (the saves are under Documents there),
/// `chosen` a saves folder given by the user (`FM_GAMES`), which is then the only one looked in.
pub fn find_save_tactic(layout: &Layout, save_name: Option<&str>, cloud: Option<bool>, home: Option<&Path>, chosen: Option<&str>) -> TacticOutcome {
    find_save_tactic_with_ids(layout, save_name, cloud, home, chosen, &HashMap::new())
}

/// Same as `find_save_tactic`, resolving any save-file `short_id`s to `person_uid`s via `short_ids`.
pub fn find_save_tactic_with_ids(
    layout: &Layout,
    save_name: Option<&str>,
    cloud: Option<bool>,
    home: Option<&Path>,
    chosen: Option<&str>,
    short_ids: &HashMap<u32, u32>,
) -> TacticOutcome {
    let unavailable = |note: String| TacticOutcome::Unavailable { note };
    let Some(format) = TacticFormat::from_layout(layout) else {
        return unavailable("Reading the tactic is not supported for this game version yet.".into());
    };
    if cloud == Some(true) {
        return unavailable("Your tactic was not found in the game, and Cloud save files cannot be read: pick your starting XI in FM's Tactics screen, then press Update.".into());
    }
    let Some(name) = save_name else {
        return unavailable("The game did not say which save is loaded, so its tactic was not read.".into());
    };
    let dirs = games_dirs(home.unwrap_or(Path::new("")), &layout.game, chosen).into_iter().filter(|_| home.is_some() || chosen.is_some());
    let Some(path) = dirs.filter_map(|d| save_path(&d, name)).find(|p| p.is_file()) else {
        return unavailable(format!("The save file \"{name}.fm\" was not found in the game's saves folder."));
    };
    match read_tactic(&path, &format) {
        Ok(Some(t)) => {
            let picked_players = t
                .picked_short_ids
                .into_iter()
                .map(|sid| sid.and_then(|id| short_ids.get(&id).copied()))
                .collect();
            TacticOutcome::Read {
                from_game: false,
                name: t.name,
                positions: t.positions,
                roles: t.roles,
                picked_players,
                mentality: t.mentality,
                instructions: t.instructions,
                saved_at: std::fs::metadata(&path)
                    .and_then(|m| m.modified())
                    .ok()
                    .and_then(|m| m.duration_since(UNIX_EPOCH).ok())
                    .map(|d| iso_utc(d.as_secs())),
            }
        }
        Ok(None) => unavailable("The save holds no tactic.".into()),
        Err(e) => unavailable(format!("The save could not be read: {e}.")),
    }
}

/// A time as ISO 8601 in UTC ("2026-11-19T09:23:44Z"), from seconds since 1970. The window shows it in local time.
pub fn iso_utc(secs: u64) -> String {
    let (days, rest) = (secs / 86_400, secs % 86_400);
    // days since 1970-01-01 to a civil date (Howard Hinnant's algorithm)
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + (month <= 2) as i64;
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z", rest / 3_600, rest % 3_600 / 60, rest % 60)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use fm_layout::LayoutSet;
    use fm_save::fixtures::{save_with_tactic, save_with_tactic_roles, save_without_tactic};
    use fm_save::TacticFormat;
    use fm_store::TacticOutcome;

    use super::{choose_memory_tactic, find_save_tactic, iso_utc};
    use fm_scan::MemoryTactic;
    use std::collections::HashMap;

    fn layouts() -> LayoutSet {
        LayoutSet::load_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../layouts")).unwrap()
    }

    /// A folder standing for the game's saves folder, with a file in it.
    fn games_with(name: &str, bytes: Option<&[u8]>) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("fm-sync-tactic-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        if let Some(b) = bytes {
            std::fs::write(dir.join("Test G - PSG.fm"), b).unwrap();
        }
        dir
    }

    const SHAPE: [&str; 11] = ["GK", "WBR", "DC", "DC", "WBL", "DM", "DC", "DM", "AMR", "ST", "AML"];

    fn note(o: &TacticOutcome) -> &str {
        match o {
            TacticOutcome::Unavailable { note } => note,
            other => panic!("expected a note, got {other:?}"),
        }
    }

    #[test]
    fn reads_the_tactic_of_the_loaded_save_from_the_games_folder() {
        let set = layouts();
        let layout = set.get("fm27-27.1").unwrap();
        let fmt = TacticFormat::from_layout(layout).unwrap();
        let role_list = [
            Some("Ball-Playing Goalkeeper"),
            Some("Wing-Back"),
            Some("Centre-Back"),
            Some("Ball-Playing Centre-Back"),
            Some("Inside Wing-Back"),
            Some("Defensive Midfielder"),
            Some("Wide Centre-Back"),
            Some("Deep-Lying Playmaker"),
            Some("Wide Forward"),
            Some("Centre Forward"),
            Some("Winger"),
        ];
        let dir = games_with("ok", Some(&save_with_tactic_roles(&fmt, "Positive 5-2-3 DM Wide", &SHAPE, &role_list)));
        let o = find_save_tactic(layout, Some("Test G - PSG"), Some(false), None, dir.to_str());
        let TacticOutcome::Read { from_game: _, name, positions, roles, picked_players: _, mentality: _, instructions: _, saved_at } = o else { panic!("not read: {o:?}") };
        assert_eq!(name, "Positive 5-2-3 DM Wide");
        assert_eq!(positions, SHAPE.map(String::from).to_vec());
        assert_eq!(roles, role_list.map(|r| r.map(String::from)).to_vec());
        let when = saved_at.expect("the file's time");
        assert!(when.ends_with('Z') && when.len() == 20, "{when}");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn says_why_it_could_not_read_the_tactic() {
        let set = layouts();
        let layout = set.get("fm27-27.1").unwrap();
        let fmt = TacticFormat::from_layout(layout).unwrap();
        let dir = games_with("why", Some(&save_with_tactic(&fmt, "X", &SHAPE)));
        let dir_str = dir.to_str();
        // a Cloud save
        assert!(note(&find_save_tactic(layout, Some("Test G - PSG"), Some(true), None, dir_str)).contains("Cloud"));
        // no save name
        assert!(note(&find_save_tactic(layout, None, Some(false), None, dir_str)).contains("which save"));
        // a save that is not in the folder, and a name that tries to leave it
        assert!(note(&find_save_tactic(layout, Some("Other career"), Some(false), None, dir_str)).contains("not found"));
        assert!(note(&find_save_tactic(layout, Some("..\\Test G - PSG"), Some(false), None, dir_str)).contains("not found"));
        // no folder to look in
        assert!(note(&find_save_tactic(layout, Some("Test G - PSG"), Some(false), None, None)).contains("not found"));
        // a layout that does not describe saves (FM26 was not checked)
        let fm26 = set.get("fm26-26.3").unwrap();
        assert!(note(&find_save_tactic(fm26, Some("Test G - PSG"), Some(false), None, dir_str)).contains("not supported"));
        std::fs::remove_dir_all(dir).ok();

        let empty = games_with("none", Some(&save_without_tactic()));
        assert!(note(&find_save_tactic(layout, Some("Test G - PSG"), Some(false), None, empty.to_str())).contains("no tactic"));
        std::fs::remove_dir_all(empty).ok();

        let broken = games_with("broken", Some(b"not a save"));
        assert!(note(&find_save_tactic(layout, Some("Test G - PSG"), Some(false), None, broken.to_str())).contains("could not be read"));
        std::fs::remove_dir_all(broken).ok();
    }

    /// A tactic in memory of shape SHAPE, every slot playing `role`, picked IDs 1..=11 (`theirs`: 101..=111).
    fn in_memory(fmt: &TacticFormat, role: &str, theirs: bool, name: &str) -> MemoryTactic {
        let bit = |p: &str| 1u64 << fmt.position_names().iter().position(|n| n == p).unwrap();
        let role_word = (1u64 << fmt.role_bit(role).unwrap()) | (1 << 21); // with a duty bit
        let first = if theirs { 101 } else { 1 };
        MemoryTactic {
            holder: 0,
            object: 0,
            picked: (first..first + 11).map(Some).collect(),
            slots: SHAPE.iter().map(|p| (bit(p), role_word)).collect(),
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
        let o = choose_memory_tactic(layout, &all, &[], mine, &ids).unwrap();
        let TacticOutcome::Read { from_game, name, positions, roles, picked_players, mentality, instructions, saved_at } = o else { panic!() };
        assert!(from_game);
        assert_eq!(name, "Mine");
        assert_eq!(positions, SHAPE.map(String::from).to_vec());
        assert!(roles.iter().all(|r| r.as_deref() == Some("Poacher")), "{roles:?}");
        assert_eq!(picked_players[0], Some(1001));
        assert_eq!(picked_players[10], Some(1011));
        assert_eq!((mentality, saved_at), (None, None));
        assert!(!instructions.is_empty(), "the instruction bits are named");

        // a tie between two versions is no answer
        let tie = [stale, now.clone()];
        assert!(choose_memory_tactic(layout, &tie, &[], mine, &ids).unwrap_err().contains("versions"));
        // nobody's tactic at the user's club
        let theirs = in_memory(&fmt, "Winger", true, "Theirs");
        assert!(choose_memory_tactic(layout, &[theirs], &[], mine, &ids).unwrap_err().contains("your team"));
        assert!(choose_memory_tactic(layout, &[], &[], mine, &ids).unwrap_err().contains("no tactic"));
        // a copy that does not decode (two goalkeepers) is not taken
        let mut broken = now;
        broken.slots[1].0 = broken.slots[0].0;
        assert!(choose_memory_tactic(layout, &[broken], &[], mine, &ids).unwrap_err().contains("none of them readable"));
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
        let o = choose_memory_tactic(layout, &copies, &[none.clone(), none.clone()], mine, &ids).unwrap();
        assert!(picked(o).iter().all(Option::is_none), "no XI picked");

        // XI picked: 4 copies with it, 8 empty, the freed one; the selections hold it, and the opponent's
        let mut copies = vec![copy(old.clone()), theirs.clone()];
        copies.extend((0..4).map(|_| copy(new.clone())));
        copies.extend((0..8).map(|_| copy(none.clone())));
        let sel = [xi(Some(101)), new.clone(), new.clone()];
        assert_eq!(picked(choose_memory_tactic(layout, &copies, &sel, mine, &ids).unwrap()), uids(21));

        // a few days on: the freed copy is gone, one selection empty, one the user's, one the opponent's
        let copies = vec![copy(new.clone()), copy(new.clone()), copy(none.clone()), theirs];
        let sel = [xi(Some(101)), new.clone(), none.clone()];
        assert_eq!(picked(choose_memory_tactic(layout, &copies, &sel, mine, &ids).unwrap()), uids(21));

        // the live XI beats a freed copy even when the copies tie, and wins when no copy holds it yet
        let tie = [copy(old.clone()), copy(new.clone())];
        assert_eq!(picked(choose_memory_tactic(layout, &tie, &[new.clone()], mine, &ids).unwrap()), uids(21));
        assert_eq!(picked(choose_memory_tactic(layout, &[copy(old.clone())], &[new.clone()], mine, &ids).unwrap()), uids(21));
        // selections that disagree evenly say nothing: the copies decide
        let even = [old.clone(), new.clone()];
        let copies = [copy(old.clone()), copy(old), copy(new)];
        assert_eq!(picked(choose_memory_tactic(layout, &copies, &even, mine, &ids).unwrap()), uids(1));
    }

    #[test]
    fn times_are_utc_iso() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(365 * 86_400), "1971-01-01T00:00:00Z");
        assert_eq!(iso_utc(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(iso_utc(1_709_164_800), "2024-02-29T00:00:00Z"); // a leap day
    }
}
