//! The scan's last step: look for the user's tactic in the loaded save's file (read-only), so the Squad screen can use
//! its shape. Nothing here can fail the scan: what could not be read becomes a note.

use std::collections::HashMap;
use std::path::Path;
use std::time::UNIX_EPOCH;

use fm_layout::Layout;
use fm_save::{games_dirs, read_tactic, save_path, TacticFormat};
use fm_store::TacticOutcome;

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
        return unavailable("Cloud saves are not read yet.".into());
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

    use super::{find_save_tactic, iso_utc};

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
        let TacticOutcome::Read { name, positions, roles, picked_players: _, mentality: _, instructions: _, saved_at } = o else { panic!("not read: {o:?}") };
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

    #[test]
    fn times_are_utc_iso() {
        assert_eq!(iso_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_utc(365 * 86_400), "1971-01-01T00:00:00Z");
        assert_eq!(iso_utc(1_700_000_000), "2023-11-14T22:13:20Z");
        assert_eq!(iso_utc(1_709_164_800), "2024-02-29T00:00:00Z"); // a leap day
    }
}
