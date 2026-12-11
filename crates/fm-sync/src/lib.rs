//! The scan pipeline: attach to the game (read-only), find and decode the save, and write it to
//! the database in one transaction. Used by `fm-cli scan` and by the desktop app, so both run the
//! same code. A failed or partial scan leaves the database unchanged.

pub mod scan;
pub mod season_stats;
pub mod session;
pub mod tactic;
pub mod warnings;

pub use scan::{run_scan, Progress, ScanOptions, ScanOutcome, Stage};
pub use session::Session;
pub use warnings::ScanWarning;

/// Why a scan could not even start, as opposed to failing half way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unavailable {
    /// The game's process is not running.
    GameNotRunning,
    /// The game is running but no save is loaded.
    NoSaveLoaded,
}

/// `Some` if `err` (from [`run_scan`]) means the game is not running or has no save loaded.
pub fn unavailable(err: &anyhow::Error) -> Option<Unavailable> {
    use fm_memory::MemError;
    err.chain().find_map(|cause| {
        if matches!(cause.downcast_ref::<MemError>(), Some(MemError::ProcessNotFound(_))) {
            Some(Unavailable::GameNotRunning)
        } else if cause.downcast_ref::<session::ModuleNotLoaded>().is_some() || cause.downcast_ref::<scan::SaveNotInMemory>().is_some() {
            Some(Unavailable::NoSaveLoaded)
        } else {
            None
        }
    })
}

/// Whether a process named `process` (the game, [`scan::DEFAULT_PROCESS`]) is running, from the list of running
/// programs only: nothing is opened or read. Always `false` off Windows.
pub fn game_running(process: &str) -> bool {
    #[cfg(windows)]
    {
        use fm_memory::MemError;
        matches!(fm_memory::find_pid(process), Ok(_) | Err(MemError::MultipleProcesses { .. }))
    }
    #[cfg(not(windows))]
    {
        let _ = process;
        false
    }
}

/// `Some` if `err` (from [`run_scan`]) means this app cannot read the running game's version.
pub fn unreadable_version(err: &anyhow::Error) -> Option<&scan::UnreadableVersion> {
    err.chain().find_map(|cause| cause.downcast_ref::<scan::UnreadableVersion>())
}

/// The human managers to choose from, when the scan could not tell whose save this is.
pub fn manager_unknown(err: &anyhow::Error) -> Option<&scan::ManagerUnknown> {
    err.chain().find_map(|cause| cause.downcast_ref::<scan::ManagerUnknown>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_is_not_running_is_not_found() {
        assert!(!game_running("fm-companion-no-such-program.exe"));
    }
    use anyhow::Context;
    use fm_memory::MemError;

    #[test]
    fn a_missing_game_or_save_is_told_apart_from_a_failed_scan() {
        let not_running = anyhow::Error::new(MemError::ProcessNotFound("fm.exe".into())).context("attaching");
        assert_eq!(unavailable(&not_running), Some(Unavailable::GameNotRunning));

        let no_save = anyhow::Error::new(session::ModuleNotLoaded {
            process: "fm.exe".into(),
            module: "game_plugin.dll".into(),
            loaded: 90,
        });
        assert_eq!(unavailable(&no_save), Some(Unavailable::NoSaveLoaded));
        assert!(no_save.to_string().contains("is a save loaded?"));
        // the game is running with its module loaded, but the save is not in memory yet (still loading)
        let loading = anyhow::Error::new(scan::SaveNotInMemory).context("reading");
        assert_eq!(unavailable(&loading), Some(Unavailable::NoSaveLoaded));
        assert!(unreadable_version(&loading).is_none());

        // a game version the layout cannot read is neither, and is found through any context
        let version = anyhow::Error::new(scan::UnreadableVersion { game_version: "27.2.0.0".into(), detail: "x".into() }).context("scan");
        assert_eq!(unavailable(&version), None);
        assert_eq!(unreadable_version(&version).map(|u| u.game_version.as_str()), Some("27.2.0.0"));

        // anything else is a real failure, including a denied access
        assert_eq!(unavailable(&anyhow::Error::new(MemError::AccessDenied)), None);
        let other: anyhow::Result<()> = Err(anyhow::anyhow!("12% of people could not be read")).context("scan");
        assert_eq!(unavailable(&other.unwrap_err()), None);
    }

    #[test]
    fn every_stage_has_a_label() {
        for s in [Stage::Attaching, Stage::Finding, Stage::Reading, Stage::Writing] {
            assert!(!s.label().is_empty());
        }
    }
}
