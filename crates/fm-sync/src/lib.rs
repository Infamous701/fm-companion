//! The scan pipeline: attach to the game (read-only), find and decode the save, and write it to
//! the database in one transaction. Used by `fm-cli scan` and by the desktop app, so both run the
//! same code. A failed or partial scan leaves the database unchanged.

pub mod scan;
pub mod session;
pub mod tactic;

pub use scan::{run_scan, Progress, ScanOptions, ScanOutcome, Stage};
pub use session::Session;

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
        } else if cause.downcast_ref::<session::ModuleNotLoaded>().is_some() {
            Some(Unavailable::NoSaveLoaded)
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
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
