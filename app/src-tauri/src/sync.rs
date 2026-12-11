//! Scanning the game from inside the app: one scan at a time, on a background thread, with its
//! status kept in app state and pushed to the window as the `scan-status` event. The work itself
//! is `fm_sync::run_scan`, the same code as `fm-cli scan`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use fm_sync::{manager_unknown, run_scan, unavailable, unreadable_version, Progress, ScanOptions, ScanOutcome, Stage, Unavailable};
use serde::Serialize;
use ts_rs::TS;

/// The event the window listens to.
pub const STATUS_EVENT: &str = "scan-status";
/// The setting that remembers, per save, which human manager is the user: a JSON object from the save's
/// [`fm_sync::scan::save_key`] to the manager's name, filled from the "Which manager are you?" banner. A save not in it
/// is read as the only manager with a job, so a pick for one career never touches another.
pub const MANAGERS_SETTING: &str = "scan.managers";
/// Number of phases a scan reports, for a progress bar.
const STEPS: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum FinishKind {
    /// The database now holds the game's current data.
    Done,
    /// FM is not running: the database was left as it was.
    GameNotRunning,
    /// FM is running but no save is loaded.
    NoSaveLoaded,
    /// This app cannot read the running game's version (usually a game update); nothing was written.
    UnreadableVersion,
    /// The scan cannot tell whose save this is (no single human manager has a club): the window asks which of
    /// `managers` is the user. Nothing was written.
    ChooseManager,
    /// The scan failed half way; nothing was written.
    Failed,
}

/// How the latest scan ended.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
pub struct ScanFinished {
    pub kind: FinishKind,
    /// A sentence for the user.
    pub message: String,
    pub game_date: Option<String>,
    pub people: Option<u32>,
    pub seconds: Option<f64>,
    /// The save's manager name and club, as read from the game.
    pub save: Option<String>,
    /// What the scan could not do, as plain sentences for the user (the technical reasons are in app.log).
    pub warnings: Vec<String>,
    /// The game's version (`game_plugin.dll`), e.g. "27.1.0.0". `None` unless the scan was done.
    pub game_version: Option<String>,
    /// The layout the scan read the game with. `None` unless the scan was done.
    pub layout_id: Option<String>,
    /// `Some(false)`: no layout matched the game version exactly, so the nearest one was used and the
    /// data may be wrong. `None` unless the scan was done.
    pub layout_exact: Option<bool>,
    /// The technical reason behind a plain message, for a bug report (an unreadable game version).
    pub detail: Option<String>,
    /// The save's human managers, for the window to ask which one is the user (`ChooseManager`); empty otherwise.
    pub managers: Vec<String>,
    /// The save the window is asked about (`ChooseManager`), the key its pick is remembered under; not sent.
    #[serde(skip)]
    #[ts(skip)]
    pub save_key: Option<String>,
}

/// What the window shows about scanning.
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
pub struct ScanStatus {
    pub running: bool,
    /// What the running scan is doing, e.g. "Reading players, staff and clubs".
    pub stage: Option<String>,
    /// Which phase (1-based) of `steps`.
    pub step: u32,
    pub steps: u32,
    /// How the latest scan of this session ended; `None` before the first one finishes.
    pub last: Option<ScanFinished>,
}

/// The scan status shared between the app's threads.
#[derive(Default)]
pub struct ScanState(pub Mutex<ScanStatus>);

impl ScanState {
    pub fn snapshot(&self) -> ScanStatus {
        self.0.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Marks a scan as running. `false` if one already is (the caller must not start another).
    pub fn begin(&self) -> bool {
        let Ok(mut s) = self.0.lock() else { return false };
        if s.running {
            return false;
        }
        s.running = true;
        s.stage = Some(Stage::Attaching.label().to_string());
        s.step = 1;
        s.steps = STEPS;
        true
    }

    pub fn set_stage(&self, stage: Stage) {
        if let Ok(mut s) = self.0.lock() {
            s.stage = Some(stage.label().to_string());
            s.step = match stage {
                Stage::Attaching => 1,
                Stage::Finding => 2,
                Stage::Reading => 3,
                Stage::Writing => 4,
            };
        }
    }

    pub fn end(&self, last: ScanFinished) {
        if let Ok(mut s) = self.0.lock() {
            *s = ScanStatus { running: false, stage: None, step: 0, steps: STEPS, last: Some(last) };
        }
    }
}

/// Turns the result of a scan into what the window shows. `warnings` are the scan's own.
pub fn finished(result: Result<ScanOutcome, anyhow::Error>, warnings: Vec<String>) -> ScanFinished {
    match result {
        Ok(o) => ScanFinished {
            kind: FinishKind::Done,
            message: if o.skipped {
                "Save unchanged since last scan. Click Update to read live memory.".to_string()
            } else {
                format!(
                    "Read {} people and {} clubs from the game.",
                    o.summary.people, o.summary.clubs
                )
            },
            game_date: o.game_date,
            people: Some(o.summary.people as u32),
            seconds: Some(o.duration_ms as f64 / 1000.0),
            save: Some(match o.club {
                Some(c) => format!("{} ({c})", o.manager),
                None => o.manager,
            }),
            warnings,
            game_version: Some(o.game_version),
            layout_id: Some(o.layout_id),
            layout_exact: Some(o.layout_exact),
            detail: None,
            managers: Vec::new(),
            save_key: None,
        },
        Err(e) => {
            if let Some(m) = manager_unknown(&e) {
                return ScanFinished {
                    kind: FinishKind::ChooseManager,
                    message: choose_manager_message(m.managers.len(), m.employed),
                    game_date: None,
                    people: None,
                    seconds: None,
                    save: None,
                    warnings,
                    game_version: None,
                    layout_id: None,
                    layout_exact: None,
                    detail: None,
                    managers: m.managers.clone(),
                    save_key: Some(m.save_key.clone()),
                };
            }
            if let Some(u) = unreadable_version(&e) {
                return ScanFinished {
                    kind: FinishKind::UnreadableVersion,
                    message: format!(
                        "This version of the app can't read Football Manager {} yet. Your data from the last scan is kept; an app update will fix this.",
                        short_version(&u.game_version)
                    ),
                    game_date: None,
                    people: None,
                    seconds: None,
                    save: None,
                    warnings,
                    game_version: Some(u.game_version.clone()),
                    layout_id: None,
                    layout_exact: None,
                    detail: Some(format!("{e:#}")),
                    managers: Vec::new(),
                    save_key: None,
                };
            }
            let (kind, message) = match unavailable(&e) {
                Some(Unavailable::GameNotRunning) => (
                    FinishKind::GameNotRunning,
                    "Football Manager is not running.".to_string(),
                ),
                Some(Unavailable::NoSaveLoaded) => (
                    FinishKind::NoSaveLoaded,
                    "Football Manager is running but no save is loaded yet. Once your save is open, press Update from the game.".to_string(),
                ),
                None => (FinishKind::Failed, format!("The scan failed and nothing was changed: {e:#}")),
            };
            ScanFinished {
                kind,
                message,
                game_date: None,
                people: None,
                seconds: None,
                save: None,
                warnings,
                game_version: None,
                layout_id: None,
                layout_exact: None,
                detail: None,
                managers: Vec::new(),
            save_key: None,
            }
        }
    }
}

/// Why the scan has to ask which manager is the user. No names: they are in `ScanFinished.managers`, and this
/// sentence goes to app.log.
fn choose_manager_message(managers: usize, employed: usize) -> String {
    match (managers, employed) {
        (0, _) => "No human manager was found in this save, so the app can't tell whose save it is.".to_string(),
        (1, 0) => "Your manager has no club in this save, so the app needs you to confirm it's you before reading it.".to_string(),
        (_, 0) => "None of the human managers in this save has a club, so the app can't tell which one is you.".to_string(),
        _ => "More than one human manager in this save has a club, so the app can't tell which one is you.".to_string(),
    }
}

/// "27.2.0.0" -> "27.2": trailing zero parts dropped, at least two parts kept (as the window's `shortVersion`).
fn short_version(v: &str) -> String {
    let mut parts: Vec<&str> = v.split('.').collect();
    while parts.len() > 2 && parts.last() == Some(&"0") {
        parts.pop();
    }
    parts.join(".")
}

/// The options for a scan from the app.
/// The options for a scan from the app; `managers` is the [`MANAGERS_SETTING`] value (unreadable means none).
pub fn options(layouts: Option<PathBuf>, db: PathBuf, managers: Option<&str>) -> ScanOptions {
    let mut o = ScanOptions::new(layouts, db);
    o.managers = picked_managers(managers);
    o
}

fn picked_managers(setting: Option<&str>) -> BTreeMap<String, String> {
    setting.and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default()
}

/// The [`MANAGERS_SETTING`] value with `manager` remembered for the save `save_key`.
pub fn remember_manager(setting: Option<&str>, save_key: &str, manager: &str) -> String {
    let mut m = picked_managers(setting);
    m.insert(save_key.to_string(), manager.to_string());
    serde_json::to_string(&m).unwrap_or_default()
}

/// Runs one scan on the calling thread, keeping `state` up to date and calling `changed` after each
/// change (the app emits the event there) and `log` for each detail line.
pub fn run(
    state: &ScanState,
    opts: &ScanOptions,
    changed: &dyn Fn(&ScanStatus),
    log: &dyn Fn(&str),
) -> ScanFinished {
    changed(&state.snapshot());
    let mut warnings = Vec::new();
    let result = run_scan(opts, &mut |p| match p {
        Progress::Stage(s) => {
            state.set_stage(s);
            changed(&state.snapshot());
        }
        Progress::Line(l) => log(&format!("scan: {l}")),
        Progress::Warning(w) => {
            log(&format!("scan WARNING: {}", w.log_line()));
            warnings.push(w.text);
        }
    });
    let done = finished(result, warnings);
    log(&format!("scan finished: {:?}: {}", done.kind, done.message));
    state.end(done.clone());
    changed(&state.snapshot());
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use fm_memory::MemError;

    #[test]
    fn only_one_scan_runs_at_a_time() {
        let s = ScanState::default();
        assert!(s.begin());
        assert!(!s.begin(), "a second scan must not start while one runs");
        let st = s.snapshot();
        assert!(st.running && st.step == 1 && st.steps == 4);
        s.set_stage(Stage::Reading);
        assert_eq!(s.snapshot().step, 3);
        assert_eq!(s.snapshot().stage.as_deref(), Some("Reading players, staff and clubs"));

        s.end(finished(Err(anyhow::anyhow!("boom")), vec![]));
        let st = s.snapshot();
        assert!(!st.running && st.stage.is_none());
        assert!(s.begin(), "after one ends, another can start");
    }

    #[test]
    fn a_game_that_is_not_running_is_not_an_error() {
        let f = finished(Err(anyhow::Error::new(MemError::ProcessNotFound("fm.exe".into()))), vec![]);
        assert_eq!(f.kind, FinishKind::GameNotRunning);
        // The message says only what happened; the window adds "Showing the last scan." when there is one.
        assert_eq!(f.message, "Football Manager is not running.");
    }

    #[test]
    fn a_failed_scan_says_that_nothing_changed() {
        let f = finished(Err(anyhow::anyhow!("3.20% of people could not be read")), vec!["w".into()]);
        assert_eq!(f.kind, FinishKind::Failed);
        assert!(f.message.contains("nothing was changed") && f.message.contains("3.20%"));
        assert_eq!(f.warnings, vec!["w".to_string()]);
    }

    #[test]
    fn a_save_without_a_manager_at_a_club_asks_which_one_is_the_user() {
        let e = anyhow::Error::new(fm_sync::scan::ManagerUnknown {
            managers: vec!["(Infamous5667)".into(), "G Infamous".into()],
            employed: 0,
            save_key: "G Infamous - Unemployed (Local)".into(),
        });
        let f = finished(Err(e), Vec::new());
        assert_eq!(f.kind, FinishKind::ChooseManager);
        assert_eq!(f.managers, ["(Infamous5667)", "G Infamous"]);
        assert_eq!(f.save_key.as_deref(), Some("G Infamous - Unemployed (Local)"));
        assert!(f.message.contains("can't tell which one is you"), "{}", f.message);
        assert!(!f.message.contains("G Infamous"), "the names stay out of the sentence (and app.log)");
        assert!(choose_manager_message(1, 0).contains("no club"));
    }

    #[test]
    fn an_unreadable_version_is_plain_words_with_the_reason_kept_apart() {
        let e = anyhow::Error::new(fm_sync::scan::UnreadableVersion {
            game_version: "27.2.0.0".into(),
            detail: "layout fm27-27.1: class_names.club: class .?AVCLUB@db@@ not found in memory".into(),
        });
        let f = finished(Err(e), vec![]);
        assert_eq!(f.kind, FinishKind::UnreadableVersion);
        assert!(f.message.contains("Football Manager 27.2 ") && f.message.contains("kept"), "{}", f.message);
        assert!(!f.message.contains("AVCLUB"), "no jargon in the message: {}", f.message);
        assert!(f.detail.as_deref().unwrap().contains("AVCLUB"));
        assert_eq!(f.game_version.as_deref(), Some("27.2.0.0"));
        assert_eq!(short_version("27.1.1.0"), "27.1.1");
        assert_eq!(short_version("27.0.0.0"), "27.0");
    }

    fn outcome(exact: bool) -> ScanOutcome {
        ScanOutcome {
            summary: fm_store::ScanSummary { people: 10, clubs: 2, ..Default::default() },
            manager: "G Infamous".into(),
            save_name: Some("Test G".into()),
            club: Some("Liverpool".into()),
            game_date: Some("2026-07-18".into()),
            game_version: "27.2.0.0".into(),
            layout_id: "fm27-27.1".into(),
            layout_exact: exact,
            skipped: false,
            duration_ms: 1000,
        }
    }

    #[test]
    fn a_finished_scan_says_which_layout_read_the_game_and_whether_it_matched() {
        let f = finished(Ok(outcome(false)), vec![]);
        assert_eq!(f.kind, FinishKind::Done);
        assert_eq!(
            (f.game_version.as_deref(), f.layout_id.as_deref(), f.layout_exact),
            (Some("27.2.0.0"), Some("fm27-27.1"), Some(false))
        );
        assert_eq!(finished(Ok(outcome(true)), vec![]).layout_exact, Some(true));
        let failed = finished(Err(anyhow::anyhow!("boom")), vec![]);
        assert_eq!((failed.layout_id, failed.layout_exact), (None, None));
    }

    #[test]
    fn a_picked_manager_is_remembered_for_that_save_only() {
        let s = remember_manager(None, "G Infamous - Unemployed (Local)", "G Infamous");
        let s = remember_manager(Some(&s), "Test G - Liverpool (Cloud)", "Test G");
        let s = remember_manager(Some(&s), "G Infamous - Unemployed (Local)", "(Infamous5667)");
        let o = options(Some(PathBuf::from("layouts")), PathBuf::from("x.db"), Some(&s));
        assert_eq!(o.save, None, "no name applies to every save");
        assert_eq!(o.managers.len(), 2);
        assert_eq!(o.managers["G Infamous - Unemployed (Local)"], "(Infamous5667)", "a new pick replaces the old");
        assert_eq!(o.managers["Test G - Liverpool (Cloud)"], "Test G");
        assert_eq!((o.process.as_str(), o.module.as_str()), ("fm.exe", "game_plugin.dll"));
        // an unreadable setting is no picks, never a failed scan
        assert!(options(None, PathBuf::from("x.db"), Some("G Infamous")).managers.is_empty());
        assert_eq!(remember_manager(Some("not json"), "k", "m"), r#"{"k":"m"}"#);
    }

    #[test]
    fn running_against_no_game_reports_it_and_leaves_the_state_idle() {
        let state = ScanState::default();
        assert!(state.begin());
        let mut o = options(Some(PathBuf::from("no-such-layouts")), PathBuf::from("no-such.db"), None);
        // a process name that cannot exist, so the result does not depend on whether FM is open
        o.process = "no-such-process-for-fm-companion-tests.exe".into();
        let lines = Mutex::new(Vec::new());
        let events = Mutex::new(0usize);
        let done = run(&state, &o, &|_| *events.lock().unwrap() += 1, &|l| lines.lock().unwrap().push(l.to_string()));
        // the layouts folder is read first, so a missing folder is a failure and not "not running"
        assert!(matches!(done.kind, FinishKind::Failed | FinishKind::GameNotRunning));
        assert!(!state.snapshot().running);
        assert!(*events.lock().unwrap() >= 2);
        assert!(lines.lock().unwrap().iter().any(|l| l.starts_with("scan finished")));
        assert!(!std::path::Path::new("no-such.db").exists(), "a scan that could not start must not create the database");
    }
}
