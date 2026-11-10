//! The Tauri shell: one read/write [`Store`] in app state, and commands that are thin wrappers
//! over `fm-store`. All the logic (queries, filters, ages) lives in `fm-store` and is tested
//! there; this crate only moves data between it and the UI.

mod applog;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use fm_store::{DbSummary, Store};
use serde::Serialize;
use tauri::Manager;
use ts_rs::TS;

pub use applog::AppLog;

pub const DB_FILE: &str = "fm-companion.db";
/// How many folders above the working directory are searched for an existing database.
const SEARCH_UP: usize = 6;

/// What the app holds for the lifetime of the window.
pub struct AppState {
    pub db_path: PathBuf,
    pub log: AppLog,
    /// The open database, or why it could not be opened (shown to the user, never a crash).
    pub store: Mutex<Result<Store, String>>,
}

/// Where the database is: `FM_DB` if set; else an existing `fm-companion.db` in the working
/// directory or one of its parents (so a development run finds the one the CLI scans into);
/// else `fallback` (the app's data folder).
pub fn find_db(env: Option<&str>, start: &Path, fallback: &Path) -> PathBuf {
    if let Some(p) = env.filter(|p| !p.trim().is_empty()) {
        return PathBuf::from(p);
    }
    let mut dir = Some(start);
    for _ in 0..=SEARCH_UP {
        let Some(d) = dir else { break };
        let candidate = d.join(DB_FILE);
        if candidate.is_file() {
            return candidate;
        }
        dir = d.parent();
    }
    fallback.join(DB_FILE)
}

#[derive(Debug, Clone, Serialize, TS)]
pub struct AppSummary {
    pub db_path: String,
    /// Where the app writes its own log (start, close, exit, panics).
    pub log_path: String,
    /// The database file's size on disk, in MB.
    pub db_size_mb: f64,
    pub summary: DbSummary,
}

/// The summary of an open store; `path` is only for display and the file size.
pub fn app_summary(store: &Store, path: &Path, log: &Path) -> Result<AppSummary, String> {
    let summary = store.summary().map_err(|e| e.to_string())?;
    let bytes = ["", "-wal"]
        .iter()
        .filter_map(|s| std::fs::metadata(format!("{}{s}", path.display())).ok())
        .map(|m| m.len())
        .sum::<u64>();
    Ok(AppSummary {
        db_path: path.display().to_string(),
        log_path: log.display().to_string(),
        db_size_mb: bytes as f64 / (1024.0 * 1024.0),
        summary,
    })
}

/// Runs `f` on the open store, or returns why it is not open.
fn with_store<T>(state: &tauri::State<AppState>, f: impl FnOnce(&Store) -> Result<T, String>) -> Result<T, String> {
    let guard = state.store.lock().map_err(|_| "the database lock was poisoned".to_string())?;
    match &*guard {
        Ok(store) => f(store),
        Err(why) => Err(why.clone()),
    }
}

#[tauri::command]
fn summary(state: tauri::State<AppState>) -> Result<AppSummary, String> {
    with_store(&state, |store| app_summary(store, &state.db_path, state.log.path()))
}

pub fn run() {
    let app = tauri::Builder::default()
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let log = AppLog::open(&data_dir);
            log.log_panics();
            let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
            let db_path = find_db(std::env::var("FM_DB").ok().as_deref(), &cwd, &data_dir);
            if let Some(parent) = db_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let store = Store::open(&db_path).map_err(|e| format!("cannot open {}: {e}", db_path.display()));
            log.line(&format!(
                "start: version {}, pid {}, database {} ({})",
                env!("CARGO_PKG_VERSION"),
                std::process::id(),
                db_path.display(),
                match &store {
                    Ok(_) => "opened".to_string(),
                    Err(e) => format!("NOT opened: {e}"),
                }
            ));
            app.manage(AppState { db_path, log, store: Mutex::new(store) });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![summary])
        .build(tauri::generate_context!())
        .expect("error while building the FM Companion app");

    app.run(|handle, event| {
        let Some(state) = handle.try_state::<AppState>() else { return };
        match event {
            tauri::RunEvent::WindowEvent { label, event: tauri::WindowEvent::CloseRequested { .. }, .. } => {
                state.log.line(&format!("window '{label}': close requested (by the user or the system)"));
            }
            tauri::RunEvent::WindowEvent { label, event: tauri::WindowEvent::Destroyed, .. } => {
                state.log.line(&format!("window '{label}': destroyed"));
            }
            tauri::RunEvent::ExitRequested { code, .. } => {
                state.log.line(&format!("exit requested (code {code:?})"));
            }
            tauri::RunEvent::Exit => state.log.line("exit"),
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fm-app-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn the_environment_variable_wins() {
        let d = temp_dir("env");
        std::fs::write(d.join(DB_FILE), b"x").unwrap();
        assert_eq!(find_db(Some("C:\\somewhere\\x.db"), &d, &d), PathBuf::from("C:\\somewhere\\x.db"));
        // an empty value is ignored
        assert_eq!(find_db(Some("  "), &d, &d), d.join(DB_FILE));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn an_existing_database_is_found_in_a_parent_folder() {
        let root = temp_dir("walk");
        std::fs::write(root.join(DB_FILE), b"x").unwrap();
        let deep = root.join("a").join("b");
        std::fs::create_dir_all(&deep).unwrap();
        let fallback = root.join("data");
        assert_eq!(find_db(None, &deep, &fallback), root.join(DB_FILE));
        // the nearest one wins
        std::fs::write(root.join("a").join(DB_FILE), b"y").unwrap();
        assert_eq!(find_db(None, &deep, &fallback), root.join("a").join(DB_FILE));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn without_a_database_the_app_data_folder_is_used() {
        let root = temp_dir("none");
        let fallback = root.join("data");
        assert_eq!(find_db(None, &root, &fallback), fallback.join(DB_FILE));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_summary_of_an_empty_database() {
        let d = temp_dir("summary");
        let path = d.join(DB_FILE);
        let store = Store::open(&path).unwrap();
        let s = app_summary(&store, &path, &d.join("app.log")).unwrap();
        assert!(s.db_path.ends_with(DB_FILE) && s.log_path.ends_with("app.log"));
        assert!(s.db_size_mb > 0.0, "an opened database has a file");
        assert_eq!((s.summary.latest_scan.is_none(), s.summary.players, s.summary.schema_version), (true, 0, fm_store::SCHEMA_VERSION));
        drop(store);
        let _ = std::fs::remove_dir_all(&d);
    }
}
