//! The Tauri shell: one read/write [`Store`] in app state, and commands that are thin wrappers
//! over `fm-store`. All the logic (queries, filters, ages) lives in `fm-store` and is tested
//! there; this crate only moves data between it and the UI.

mod applog;
mod close_guard;
mod diagnostics;
mod photos;
mod sync;
mod updater;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use fm_layout::LayoutSet;
use fm_store::{
    AtPa, ClubProfile, ClubRow, DbSummary, DepthEntry, DevelopmentRange, FieldDef, Page, PersonHit, PersonLists, PlaceHit, PlayerProfile, PlayerRow, PlayerVsLeague, Preset, PresetDef, Query,
    Shortlist, ShortlistEntry, SimilarPlayer, SimilarPlayersQuery, SquadAnalysisOptions, SquadAnalysisView, SquadDevelopmentView, SquadMode, SquadOverview, SquadSelection, SquadView, StaffOptionRow, StaffOptionsQuery, StaffProfile, StaffRow, StaffSquadView,
    OptionsPage, OptionsQuery, Store, Subject, Suggested,
};
use serde::Serialize;
use tauri::{Emitter, Manager};
use ts_rs::TS;

pub use applog::AppLog;
pub use diagnostics::Diagnostics;
pub use photos::{PhotosSource, PhotosStatus, PictureKind};
pub use sync::{FinishKind, ScanFinished, ScanState, ScanStatus};
pub use updater::{UpdateInfo, UpdateProgress};

pub const DB_FILE: &str = "fm-companion.db";
pub const LAYOUTS_DIR: &str = "layouts";
/// How many folders above the working directory are searched for an existing database.
const SEARCH_UP: usize = 6;

/// What the app holds for the lifetime of the window.
pub struct AppState {
    pub db_path: PathBuf,
    pub log: AppLog,
    /// The folder of layout files, if one was found; `None` uses the layouts built into the app.
    pub layouts_dir: Option<PathBuf>,
    /// The open database, or why it could not be opened (shown to the user, never a crash).
    pub store: Mutex<Result<Store, String>>,
    /// The state of the scan that reads the game into the database.
    pub scan: ScanState,
    /// Player and staff photos, read from the game's own graphics folder.
    pub photos: Arc<photos::Photos>,
    /// Asks before the window closes (see `close_guard`).
    pub close: close_guard::CloseGuard,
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

/// Where the layout files are: `FM_LAYOUTS` if set; else a `layouts` folder holding `.json` files in
/// the working directory or one of its parents (a development run). `None` means the layouts built
/// into the app are used.
pub fn find_layouts(env: Option<&str>, start: &Path) -> Option<PathBuf> {
    if let Some(p) = env.filter(|p| !p.trim().is_empty()) {
        return Some(PathBuf::from(p));
    }
    let mut dir = Some(start);
    for _ in 0..=SEARCH_UP {
        let d = dir?;
        let candidate = d.join(LAYOUTS_DIR);
        let has_json = std::fs::read_dir(&candidate)
            .map(|rd| rd.flatten().any(|e| e.path().extension().is_some_and(|x| x == "json")))
            .unwrap_or(false);
        if has_json {
            return Some(candidate);
        }
        dir = d.parent();
    }
    None
}

/// Which fields of the layout the latest scan was read with are still unverified.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, TS)]
pub struct LayoutStatus {
    /// The layout the latest scan used; `None` if there is no scan.
    pub layout_id: Option<String>,
    /// The layouts folder in use; `None` when the layouts built into the app are used.
    pub layouts_dir: Option<String>,
    /// `section.field` or `section.field.key` of everything still unverified.
    pub unverified: Vec<String>,
    /// Why `unverified` could not be worked out (unknown layout id, a broken file).
    pub problem: Option<String>,
}

/// `layouts` is the layouts folder in use; `None` means the layouts built into the app.
pub fn layout_status(store: &Store, layouts: Option<&Path>) -> Result<LayoutStatus, String> {
    let summary = store.summary().map_err(|e| e.to_string())?;
    let Some(scan) = summary.latest_scan else { return Ok(LayoutStatus::default()) };
    let mut status = LayoutStatus {
        layout_id: Some(scan.layout_id.clone()),
        layouts_dir: layouts.map(|p| p.display().to_string()),
        ..LayoutStatus::default()
    };
    let place = layouts.map_or_else(|| "the built-in layouts".to_string(), |d| d.display().to_string());
    match LayoutSet::load(layouts) {
        Err(e) => status.problem = Some(format!("cannot read the layouts: {e}")),
        Ok(set) => match set.get(&scan.layout_id) {
            None => status.problem = Some(format!("layout '{}' is not in {place}", scan.layout_id)),
            Some(layout) => status.unverified = layout.unverified_fields(),
        },
    }
    Ok(status)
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

/// Runs `f` mutably on the open store (for transactional writes like merging saves).
fn with_store_mut<T>(
    state: &tauri::State<AppState>,
    f: impl FnOnce(&mut Store) -> Result<T, String>,
) -> Result<T, String> {
    let mut guard = state.store.lock().map_err(|_| "the database lock was poisoned".to_string())?;
    match &mut *guard {
        Ok(store) => f(store),
        Err(why) => Err(why.clone()),
    }
}

fn db<T>(r: fm_store::Result<T>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}

#[tauri::command]
fn summary(state: tauri::State<AppState>) -> Result<AppSummary, String> {
    with_store(&state, |store| app_summary(store, &state.db_path, state.log.path()))
}

/// The latest complete scan, for the top bar's club chip (cheap: one row, no counts).
#[tauri::command]
fn latest_scan(state: tauri::State<AppState>) -> Result<Option<fm_store::ScanInfo>, String> {
    with_store(&state, |store| db(store.latest_scan()))
}

/// Checks whether the latest scanned save matches an older save's PA world fingerprint (e.g. after a save rename).
#[tauri::command]
fn save_rename_match(state: tauri::State<AppState>) -> Result<Option<fm_store::SaveRenameMatch>, String> {
    with_store(&state, |store| db(store.save_rename_match()))
}

/// Lists all career saves stored in the database, newest scanned first.
#[tauri::command]
fn list_saves(state: tauri::State<AppState>) -> Result<Vec<fm_store::SaveOverview>, String> {
    with_store(&state, |store| db(store.list_saves()))
}

/// Dismisses a rename suggestion between two saves so the banner won't reappear for them.
#[tauri::command]
fn dismiss_save_match(state: tauri::State<AppState>, save_id: i64, other_save_id: i64) -> Result<(), String> {
    with_store(&state, |store| db(store.dismiss_save_match(save_id, other_save_id)))
}

/// Transactionally merges `from_save_id` into `into_save_id`, adopting `from_save_id`'s name/cloud identity.
#[tauri::command]
fn merge_saves(state: tauri::State<AppState>, from_save_id: i64, into_save_id: i64) -> Result<(), String> {
    with_store_mut(&state, |store| db(store.merge_saves(from_save_id, into_save_id)))
}

/// A report for a bug report: versions, the latest scan, the database and the last lines of `app.log`, with the
/// person's user name, home folder and save name left out (`diagnostics`).
#[tauri::command]
fn diagnostics_report(app: tauri::AppHandle, state: tauri::State<AppState>) -> Diagnostics {
    let log = std::fs::read_to_string(state.log.path()).unwrap_or_default();
    let private = diagnostics::Private::from_env();
    let guard = state.store.lock();
    let (summary, size) = match guard.as_deref() {
        Ok(Ok(store)) => match app_summary(store, &state.db_path, state.log.path()) {
            Ok(s) => (Ok(s.summary), Some(s.db_size_mb)),
            Err(e) => (Err(e), None),
        },
        Ok(Err(why)) => (Err(why.clone()), None),
        Err(_) => (Err("the database lock was poisoned".to_string()), None),
    };
    // The app's version as installed and compared by the updater (tauri.conf.json), not the crate's.
    let version = app.package_info().version.to_string();
    diagnostics::report(&version, summary.as_ref().map_err(String::as_str), size, &log, &private)
}

/// The newer version the website offers, or none when this is the newest (`updater`).
#[tauri::command]
async fn update_check(app: tauri::AppHandle) -> Result<Option<UpdateInfo>, String> {
    let result = updater::check(&app).await;
    if let Some(state) = app.try_state::<AppState>() {
        state.log.line(&match &result {
            Ok(Some(u)) => format!("update: {} available (this is {})", u.version, u.current_version),
            Ok(None) => "update: this is the newest version".to_string(),
            Err(e) => format!("update: check failed: {e}"),
        });
    }
    result
}

/// Downloads, checks and installs the newer version; the app then closes and the new one starts. `false` when there
/// was nothing newer after all.
#[tauri::command]
async fn update_install(app: tauri::AppHandle) -> Result<bool, String> {
    if let Some(state) = app.try_state::<AppState>() {
        state.log.line("update: installing");
    }
    let result = updater::install(&app).await;
    if let (Err(e), Some(state)) = (&result, app.try_state::<AppState>()) {
        state.log.line(&format!("update: install failed: {e}"));
    }
    result
}

/// The licences of the open-source software built into the app (`THIRD-PARTY-NOTICES.txt`, written by
/// `scripts/third-party-notices.mjs`), for Settings > Help & About.
/// Whether Football Manager is running, from the list of running programs only: the game is not opened or read.
/// The first-run welcome asks every few seconds, so it can say "load your save" once the game starts.
#[tauri::command]
fn game_running() -> bool {
    fm_sync::game_running(fm_sync::scan::DEFAULT_PROCESS)
}

#[tauri::command]
fn third_party_notices() -> &'static str {
    include_str!("../THIRD-PARTY-NOTICES.txt")
}

/// Opens the project's bug form (or another page of its issues) in the browser; any other address is refused.
#[tauri::command]
fn open_issues(url: String) -> Result<(), String> {
    if !diagnostics::may_open(&url) {
        return Err("only the project's issues page can be opened".into());
    }
    open_with_system(&url)
}

/// Opens the project's Ko-fi support page in the browser.
#[tauri::command]
fn open_support() -> Result<(), String> {
    open_with_system(diagnostics::SUPPORT_URL)
}

/// Opens the project's public changelog page in the browser.
#[tauri::command]
fn open_changelog() -> Result<(), String> {
    open_with_system(diagnostics::CHANGELOG_URL)
}

/// Opens the folder that holds `app.log` in the file manager.
#[tauri::command]
fn open_log_folder(state: tauri::State<AppState>) -> Result<(), String> {
    let dir = state.log.path().parent().ok_or("the log has no folder")?;
    open_with_system(&dir.display().to_string())
}

/// Hands an address or a folder to the system (Explorer on Windows, which opens a web address in the default browser).
/// On Windows this is the shell's own "open" (`ShellExecuteW`): a web address goes to the default browser and a folder
/// to Explorer. Handing a web address to `explorer.exe` is not reliable: with the bug form's address it opened the
/// Documents folder instead.
fn open_with_system(target: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let (verb, file) = (wide("open"), wide(target));
        // SAFETY: both strings are NUL-terminated UTF-16 that outlive the call; the other pointers may be null.
        let code = unsafe {
            ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL)
        } as isize;
        // ShellExecuteW returns a value above 32 on success, else an error code.
        if code > 32 {
            Ok(())
        } else {
            Err(format!("cannot open {target} (error {code})"))
        }
    }
    #[cfg(not(windows))]
    {
        #[cfg(target_os = "macos")]
        let program = "open";
        #[cfg(not(target_os = "macos"))]
        let program = "xdg-open";
        std::process::Command::new(program).arg(target).spawn().map(|_| ()).map_err(|e| format!("cannot open {target}: {e}"))
    }
}

#[tauri::command]
fn layout_status_cmd(state: tauri::State<AppState>) -> Result<LayoutStatus, String> {
    with_store(&state, |store| layout_status(store, state.layouts_dir.as_deref()))
}

#[tauri::command]
fn search_people(state: tauri::State<AppState>, text: String) -> Result<Vec<PersonHit>, String> {
    with_store(&state, |s| db(s.search_people(&text, fm_store::MAX_HITS)))
}

#[tauri::command]
fn search_players(state: tauri::State<AppState>, text: String) -> Result<Vec<PersonHit>, String> {
    with_store(&state, |s| db(s.search_players(&text, fm_store::MAX_HITS)))
}

#[tauri::command]
fn search_staff(state: tauri::State<AppState>, text: String) -> Result<Vec<PersonHit>, String> {
    with_store(&state, |s| db(s.search_staff(&text, fm_store::MAX_HITS)))
}

#[tauri::command]
fn search_places(state: tauri::State<AppState>, text: String) -> Result<Vec<PlaceHit>, String> {
    with_store(&state, |s| db(s.search_places(&text, fm_store::MAX_HITS, 3)))
}

#[tauri::command]
fn list_players(state: tauri::State<AppState>, query: Query) -> Result<Page<PlayerRow>, String> {
    with_store(&state, |s| db(s.list_players(&query)))
}

#[tauri::command]
fn list_staff(state: tauri::State<AppState>, query: Query) -> Result<Page<StaffRow>, String> {
    with_store(&state, |s| db(s.list_staff(&query)))
}

#[tauri::command]
fn list_clubs(state: tauri::State<AppState>, query: Query) -> Result<Page<ClubRow>, String> {
    with_store(&state, |s| db(s.list_clubs(&query)))
}

#[tauri::command]
fn field_catalogue(state: tauri::State<AppState>, subject: Subject) -> Result<Vec<FieldDef>, String> {
    with_store(&state, |s| db(s.field_catalogue(subject)))
}

#[tauri::command]
fn suggest(state: tauri::State<AppState>, subject: Subject, field: String, prefix: String) -> Result<Suggested, String> {
    with_store(&state, |s| db(s.suggest_page(subject, &field, &prefix, 30)))
}

/// The saved views (filters, sort and columns) for one kind of list, by name.
#[tauri::command]
fn presets(state: tauri::State<AppState>, subject: Subject) -> Result<Vec<Preset>, String> {
    with_store(&state, |s| db(s.presets(Some(subject))))
}

/// Saves a view under a name (replacing one with the same name); refused when it could not run.
#[tauri::command]
fn preset_save(state: tauri::State<AppState>, name: String, subject: Subject, def: PresetDef) -> Result<i64, String> {
    with_store(&state, |s| db(s.preset_save(&name, subject, &def)))
}

#[tauri::command]
fn preset_delete(state: tauri::State<AppState>, id: i64) -> Result<bool, String> {
    with_store(&state, |s| db(s.preset_delete(id)))
}

#[tauri::command]
fn player_profile(state: tauri::State<AppState>, uid: u32) -> Result<Option<PlayerProfile>, String> {
    with_store(&state, |s| db(s.player_profile(uid)))
}

#[tauri::command]
fn player_vs_league(
    state: tauri::State<AppState>,
    uid: u32,
    competition_uid: Option<u32>,
    my_squad: Option<bool>,
    role: Option<String>,
    position: Option<String>,
    mode: Option<String>,
) -> Result<Option<PlayerVsLeague>, String> {
    let req_role = role.as_deref().zip(position.as_deref());
    with_store(&state, |s| {
        db(s.player_vs_league(
            uid,
            competition_uid,
            my_squad.unwrap_or(false),
            req_role,
            mode.as_deref(),
        ))
    })
}

#[tauri::command]
fn similar_players(
    state: tauri::State<AppState>,
    uid: u32,
    query: Option<SimilarPlayersQuery>,
) -> Result<Vec<SimilarPlayer>, String> {
    let q = query.unwrap_or_default();
    with_store(&state, |s| db(s.similar_players(uid, &q)))
}

#[tauri::command]
fn player_at_pa_for_role(state: tauri::State<AppState>, uid: u32, position: String, role: String, target_ca: Option<i64>) -> Result<Option<AtPa>, String> {
    with_store(&state, |s| db(s.player_at_pa_for_role(uid, &position, &role, target_ca)))
}

#[tauri::command]
fn staff_profile(state: tauri::State<AppState>, uid: u32) -> Result<Option<StaffProfile>, String> {
    with_store(&state, |s| db(s.staff_profile(uid)))
}

/// A club, by its unique id: its teams, squad and staff.
#[tauri::command]
fn club_profile(state: tauri::State<AppState>, uid: u32) -> Result<Option<ClubProfile>, String> {
    with_store(&state, |s| db(s.club_profile(uid)))
}

/// The club's players at a position scored in one chosen role (the squad screen's role picker), the XI tagged.
#[tauri::command]
fn squad_role(
    state: tauri::State<AppState>,
    position: String,
    role: String,
    at_pa: Option<bool>,
    mode: Option<SquadMode>,
    selection: Option<SquadSelection>,
) -> Result<Vec<DepthEntry>, String> {
    let m = mode.unwrap_or(if at_pa.unwrap_or(false) { SquadMode::Pa } else { SquadMode::Now });
    with_store(&state, |s| db(s.squad_role_view(&position, &role, m, selection.unwrap_or_default())))
}

/// The roles offered at a position (the squad screen's role picker).
#[tauri::command]
fn roles_at(position: String) -> Vec<String> {
    fm_store::roles::roles_at(&position)
}

/// Better options for a slot of the squad: players at other clubs, or free agents, who beat the starter in his role.
#[tauri::command]
fn squad_options(state: tauri::State<AppState>, query: OptionsQuery) -> Result<OptionsPage, String> {
    with_store(&state, |s| db(s.squad_options_page(&query)))
}

/// The user's club as a squad: the best XI in the shape of the user's tactic (read from the save file by the scan),
/// with depth and cover, judged on today's scores or (`at_pa`) on every player's score at PA. Without a tactic there
/// is no XI and the view says why.
#[tauri::command]
fn squad(
    state: tauri::State<AppState>,
    at_pa: Option<bool>,
    mode: Option<SquadMode>,
    selection: Option<SquadSelection>,
) -> Result<Option<SquadView>, String> {
    let m = mode.unwrap_or(if at_pa.unwrap_or(false) { SquadMode::Pa } else { SquadMode::Now });
    with_store(&state, |s| db(s.squad_view(m, selection.unwrap_or_default())))
}

/// Best formations, squad areas of concern, and per-player concerns for the user's club.
#[tauri::command]
fn squad_analysis(
    state: tauri::State<AppState>,
    mode: Option<SquadMode>,
    options: Option<SquadAnalysisOptions>,
) -> Result<Option<SquadAnalysisView>, String> {
    let opts = options.unwrap_or(SquadAnalysisOptions {
        mode: mode.unwrap_or_default(),
        ..Default::default()
    });
    with_store(&state, |s| db(s.squad_analysis_with_options(&opts)))
}

/// Finances and contracts, injuries and best youth for the user's club (the Squad Overview tab).
#[tauri::command]
fn squad_overview(state: tauri::State<AppState>) -> Result<Option<SquadOverview>, String> {
    with_store(&state, |s| db(s.squad_overview()))
}

/// Historical CA, PA, value, and attribute development for the user's club across scans.
#[tauri::command]
fn squad_development(
    state: tauri::State<AppState>,
    range: Option<DevelopmentRange>,
) -> Result<Option<SquadDevelopmentView>, String> {
    with_store(&state, |s| db(s.squad_development(None, range.unwrap_or_default())))
}

/// Backroom staff coverage overview for the user's club.
#[tauri::command]
fn staff_squad(state: tauri::State<AppState>, at_pa: Option<bool>) -> Result<Option<StaffSquadView>, String> {
    with_store(&state, |s| db(s.staff_squad(at_pa.unwrap_or(false))))
}

/// Better staff targets elsewhere (or free agents) who beat `query.above` in `query.area_id`.
#[tauri::command]
fn staff_options(state: tauri::State<AppState>, query: StaffOptionsQuery) -> Result<Vec<StaffOptionRow>, String> {
    with_store(&state, |s| db(s.staff_options(&query)))
}

/// A nation's national teams, men's and women's, with their squads.
#[tauri::command]
fn national_profile(state: tauri::State<AppState>, uid: u32) -> Result<Option<fm_store::NationalProfile>, String> {
    with_store(&state, |s| db(s.national_profile(uid)))
}

/// The setting that holds the folder the user chose for pictures ("" or missing: find it automatically).
const GRAPHICS_SETTING: &str = "graphics_dir";

#[tauri::command]
fn photos_status(state: tauri::State<AppState>) -> PhotosStatus {
    state.photos.status()
}

/// Opens the system's folder chooser, starting at the folder in use. `None` if the user cancelled.
#[tauri::command]
async fn photos_pick_folder(app: tauri::AppHandle, state: tauri::State<'_, AppState>) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let start = state.photos.status().folder;
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app.dialog().file().set_title("Choose the folder where Football Manager keeps its pictures (graphics)");
        if let Some(dir) = start.filter(|d| Path::new(d).is_dir()) {
            dialog = dialog.set_directory(dir);
        }
        dialog.blocking_pick_folder().and_then(|p| p.into_path().ok()).map(|p| p.display().to_string())
    })
    .await
    .map_err(|e| e.to_string())
}

/// Uses this folder for pictures, remembers it, and starts reading it in the background. `None` goes back
/// to finding the folder automatically.
#[tauri::command]
fn photos_set_folder(state: tauri::State<AppState>, path: Option<String>) -> Result<PhotosStatus, String> {
    let path = path.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
    if let Some(p) = &path {
        if !Path::new(p).is_dir() {
            return Err(format!("\"{p}\" is not a folder."));
        }
    }
    with_store(&state, |s| db(s.setting_set(GRAPHICS_SETTING, path.as_deref().unwrap_or(""))))?;
    state.photos.set_chosen(path.clone());
    let photos = Arc::clone(&state.photos);
    std::thread::spawn(move || photos.warm());
    state.log.line(&format!("graphics (photos): {}", path.as_deref().map(|p| format!("chosen {p}")).unwrap_or_else(|| "automatic".into())));
    Ok(state.photos.status())
}

/// The photo the game uses for this person, as a `data:` URL; `None` when there is none. The first call
/// reads every picture config (a few seconds with big packs), so it runs off the UI thread.
#[tauri::command]
async fn person_photo(state: tauri::State<'_, AppState>, uid: u32) -> Result<Option<String>, String> {
    let photos = Arc::clone(&state.photos);
    tauri::async_runtime::spawn_blocking(move || photos.data_url(uid)).await.map_err(|e| e.to_string())
}

// ---- shortlists and notes (per save: the save of the latest complete scan)

#[tauri::command]
fn shortlists(state: tauri::State<AppState>) -> Result<Vec<Shortlist>, String> {
    with_store(&state, |s| db(s.shortlists()))
}

#[tauri::command]
fn shortlist_entries(state: tauri::State<AppState>) -> Result<Vec<ShortlistEntry>, String> {
    with_store(&state, |s| db(s.shortlist_entries()))
}

#[tauri::command]
fn shortlist_create(state: tauri::State<AppState>, name: String) -> Result<i64, String> {
    with_store(&state, |s| db(s.shortlist_create(&name)))
}

#[tauri::command]
fn shortlist_rename(state: tauri::State<AppState>, id: i64, name: String) -> Result<(), String> {
    with_store(&state, |s| db(s.shortlist_rename(id, &name)))
}

#[tauri::command]
fn shortlist_delete(state: tauri::State<AppState>, id: i64) -> Result<bool, String> {
    with_store(&state, |s| db(s.shortlist_delete(id)))
}

/// Makes another list the save's default (the one a star adds to).
#[tauri::command]
fn shortlist_set_default(state: tauri::State<AppState>, id: i64) -> Result<(), String> {
    with_store(&state, |s| db(s.shortlist_set_default(id)))
}

/// Puts a person on a list or takes them off; no list means the default one. Returns the list's id.
#[tauri::command]
fn shortlist_set(state: tauri::State<AppState>, uid: u32, list: Option<i64>, on: bool) -> Result<i64, String> {
    with_store(&state, |s| db(s.shortlist_set(uid, list, on)))
}

/// Puts several people on a list in one step. Returns how many were newly added.
#[tauri::command]
fn shortlist_add_many(state: tauri::State<AppState>, uids: Vec<u32>, list: i64) -> Result<usize, String> {
    with_store(&state, |s| db(s.shortlist_add_many(&uids, list)))
}

/// Takes several people off one list (or, with no list, off every list). Returns how many entries were removed.
#[tauri::command]
fn shortlist_remove_many(state: tauri::State<AppState>, uids: Vec<u32>, list: Option<i64>) -> Result<usize, String> {
    with_store(&state, |s| db(s.shortlist_remove_many(&uids, list)))
}

/// Restores previously removed shortlist entries with their original `added_at` timestamps (for Undo).
#[tauri::command]
fn shortlist_restore(state: tauri::State<AppState>, entries: Vec<fm_store::ShortlistEntry>) -> Result<usize, String> {
    with_store(&state, |s| db(s.shortlist_restore(&entries)))
}

/// Moves several people from one list to another in one step. Returns how many were moved.
#[tauri::command]
fn shortlist_move(state: tauri::State<AppState>, uids: Vec<u32>, from: i64, to: i64) -> Result<usize, String> {
    with_store(&state, |s| db(s.shortlist_move(&uids, from, to)))
}

/// Takes a person off every list. Returns how many they were on.
#[tauri::command]
fn shortlist_clear(state: tauri::State<AppState>, uid: u32) -> Result<usize, String> {
    with_store(&state, |s| db(s.shortlist_clear(uid)))
}

#[tauri::command]
fn person_lists(state: tauri::State<AppState>, uid: u32) -> Result<PersonLists, String> {
    with_store(&state, |s| db(s.person_lists(uid)))
}

/// Sets the note on a person; empty removes it.
#[tauri::command]
fn note_set(state: tauri::State<AppState>, uid: u32, note: String) -> Result<(), String> {
    with_store(&state, |s| db(s.note_set(uid, &note)))
}

#[tauri::command]
fn setting_get(state: tauri::State<AppState>, key: String) -> Result<Option<String>, String> {
    with_store(&state, |s| db(s.setting_get(&key)))
}

#[tauri::command]
fn setting_set(state: tauri::State<AppState>, key: String, value: String) -> Result<(), String> {
    with_store(&state, |s| db(s.setting_set(&key, &value)))
}

/// Starts a scan of the game on a background thread. `false` if one is already running.
pub fn start_scan(app: &tauri::AppHandle, is_startup: bool) -> bool {
    let state = app.state::<AppState>();
    if !state.scan.begin() {
        return false;
    }
    let emit = {
        let app = app.clone();
        move |s: &ScanStatus| {
            let _ = app.emit(sync::STATUS_EVENT, s);
        }
    };
    let layouts = state.layouts_dir.clone();
    let managers = state.store.lock().ok().and_then(|g| g.as_ref().ok().and_then(|s| s.setting_get(sync::MANAGERS_SETTING).ok().flatten()));
    let mut opts = sync::options(layouts, state.db_path.clone(), managers.as_deref());
    opts.skip_if_save_unchanged = is_startup;
    state.log.line(&format!("scan: starting (database {})", opts.db.display()));
    let handle = app.clone();
    std::thread::spawn(move || {
        let state = handle.state::<AppState>();
        let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            sync::run(&state.scan, &opts, &emit, &|l| state.log.line(l))
        }));
        if outcome.is_err() {
            // the panic hook has logged it; do not leave the window waiting for a scan that is gone
            state.scan.end(sync::finished(Err(anyhow::anyhow!("the scan stopped unexpectedly (see app.log)")), vec![]));
            emit(&state.scan.snapshot());
        }
    });
    true
}

#[tauri::command]
fn scan_status(state: tauri::State<AppState>) -> ScanStatus {
    state.scan.snapshot()
}

/// Gives the window its large icon, which the taskbar shows. The default setup sets only the small one (the title bar), so
/// the taskbar showed a blank page. The icon is the one `tauri-build` embeds in the exe (resource 32512).
#[cfg(windows)]
fn set_taskbar_icon(w: &tauri::WebviewWindow) {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, SM_CXICON, SM_CXSMICON,
        WM_SETICON,
    };
    let Ok(hwnd) = w.hwnd() else { return };
    // SAFETY: plain Win32 calls on this process's own window and its own icon resource; a null result is skipped.
    unsafe {
        let module = GetModuleHandleW(std::ptr::null());
        for (kind, metric) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
            let size = GetSystemMetrics(metric);
            let icon = LoadImageW(module, 32512usize as *const u16, IMAGE_ICON, size, size, LR_DEFAULTCOLOR);
            if !icon.is_null() {
                SendMessageW(hwnd.0 as _, WM_SETICON, kind as usize, icon as isize);
            }
        }
    }
}

/// Shows the main window. It starts hidden, so no blank white window is seen while the page loads; the UI calls
/// this once its first screen has been drawn (and a timer in `setup` does it anyway if the UI never does).
#[tauri::command]
fn show_window(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
    }
}

/// Suppresses or restores the Windows 11 DWM accent border color (`0xFFFFFFFE` = none, `0xFFFFFFFF` = OS default).
#[cfg(windows)]
fn set_window_border_color(w: &tauri::WebviewWindow, color: u32) {
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(hwnd: isize, attr: u32, val: *const u32, size: u32) -> i32;
    }
    const DWMWA_BORDER_COLOR: u32 = 34;
    let Ok(hwnd) = w.hwnd() else { return };
    // SAFETY: plain Win32 DWM call on this process's own window with a 4-byte COLORREF value; ignored on older Windows.
    unsafe {
        let _ = DwmSetWindowAttribute(hwnd.0 as isize, DWMWA_BORDER_COLOR, &color, std::mem::size_of::<u32>() as u32);
    }
}

/// Expands the compact borderless startup window into the full decorated, maximized main app window.
#[tauri::command]
fn enter_main_window(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        #[cfg(windows)]
        set_window_border_color(&w, 0xFFFF_FFFF);
        let _ = w.set_shadow(true);
        let _ = w.set_decorations(true);
        let _ = w.set_resizable(true);
        let _ = w.set_min_size(Some(tauri::LogicalSize::new(900.0, 600.0)));
        let _ = w.set_size(tauri::LogicalSize::new(1280.0, 800.0));
        let _ = w.center();
        let _ = w.maximize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Closes the window directly from the borderless startup / welcome window's close button.
#[tauri::command]
fn close_splash(app: tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.destroy();
    }
}

/// The window asks before closing from now on (`true`: it is listening and the setting is on), or no longer does.
#[tauri::command]
fn close_guard_set(state: tauri::State<'_, AppState>, on: bool) {
    state.close.set_armed(on);
}

/// The window is showing the "Close FM Companion?" question, so the close waits for the user.
#[tauri::command]
fn close_guard_answered(state: tauri::State<'_, AppState>) {
    state.close.answered();
}

/// The user said close.
#[tauri::command]
fn close_confirmed(app: tauri::AppHandle, state: tauri::State<'_, AppState>) {
    state.close.confirm();
    state.log.line("close confirmed by the user");
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.close();
    }
}

/// A close request on the main window: held and asked about while the guard is on; one the window does not answer in
/// time goes ahead.
fn on_close_requested(window: &tauri::Window, api: &tauri::CloseRequestApi) {
    let Some(state) = window.try_state::<AppState>() else { return };
    let close_guard::OnClose::Ask(n) = state.close.on_close_requested() else { return };
    api.prevent_close();
    let _ = window.emit(close_guard::CLOSE_EVENT, ());
    let window = window.clone();
    std::thread::spawn(move || {
        std::thread::sleep(close_guard::ANSWER_WITHIN);
        let Some(state) = window.try_state::<AppState>() else { return };
        if state.close.unanswered(n) {
            state.log.line("the window did not answer the close request: closing anyway");
            state.close.confirm();
            let _ = window.close();
        }
    });
}

/// Starts a scan; `false` if one is already running.
#[tauri::command]
fn scan_start(app: tauri::AppHandle) -> bool {
    start_scan(&app, false)
}

/// Remembers `name` as the user's manager in the save the last scan asked about (it could not tell whose save it
/// is) and scans again; `false` if a scan is already running.
#[tauri::command]
fn scan_as_manager(app: tauri::AppHandle, state: tauri::State<AppState>, name: String) -> Result<bool, String> {
    let key = state.scan.snapshot().last.and_then(|l| l.save_key).unwrap_or_default();
    with_store(&state, |s| {
        let setting = db(s.setting_get(sync::MANAGERS_SETTING))?;
        db(s.setting_set(sync::MANAGERS_SETTING, &sync::remember_manager(setting.as_deref(), &key, &name)))
    })?;
    Ok(start_scan(&app, false))
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                on_close_requested(window, api);
            }
        })
        // Photos, club badges, competition logos and nation flags as plain image addresses (pic://club/676, which the window
        // sees as http://pic.localhost/club%2F676 on Windows): a list page shows dozens, and the window then fetches them
        // side by side and caches them itself, instead of each crossing as a long data: text. Read from the user's
        // logo packs, never copied; a picture no pack has is a 404, and the page shows the name alone.
        .register_asynchronous_uri_scheme_protocol("pic", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            let path = request.uri().path().to_string();
            std::thread::spawn(move || {
                let found = photos::picture_for_path(&path).and_then(|(kind, uid)| {
                    let state = app.try_state::<AppState>()?;
                    // list rows: a miss does not rebuild the lookup (see picture_bytes)
                    state.photos.picture_bytes(kind, uid, false)
                });
                let response = match found {
                    Some((bytes, mime)) => tauri::http::Response::builder()
                        .status(200)
                        .header("Content-Type", mime)
                        .header("Cache-Control", "max-age=3600")
                        .body(bytes),
                    None => tauri::http::Response::builder().status(404).body(Vec::new()),
                };
                if let Ok(r) = response {
                    responder.respond(r);
                }
            });
        })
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
                app.package_info().version,
                std::process::id(),
                db_path.display(),
                match &store {
                    Ok(_) => "opened".to_string(),
                    Err(e) => format!("NOT opened: {e}"),
                }
            ));
            let layouts_dir = find_layouts(std::env::var("FM_LAYOUTS").ok().as_deref(), &cwd);
            log.line(&format!("layouts: {}", layouts_dir.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "built in".into())));
            let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
            let chosen = store.as_ref().ok().and_then(|s| s.setting_get(GRAPHICS_SETTING).ok().flatten());
            let photos = Arc::new(photos::Photos::new(chosen, std::env::var("FM_GRAPHICS").ok(), home));
            let ph = photos.status();
            log.line(&format!(
                "graphics (photos): {} ({:?})",
                ph.folder.as_deref().unwrap_or("NOT found"),
                ph.source
            ));
            {
                let photos = Arc::clone(&photos);
                std::thread::spawn(move || photos.warm());
            }
            app.manage(AppState { db_path, log, layouts_dir, store: Mutex::new(store), scan: ScanState::default(), photos, close: Default::default() });
            // The data should be the game's current data whenever the app opens: scan now if FM is running.
            start_scan(app.handle(), true);
            #[cfg(windows)]
            if let Some(w) = app.get_webview_window("main") {
                set_taskbar_icon(&w);
                // Hide the Windows 11 OS accent border on the borderless startup window (restored in enter_main_window).
                set_window_border_color(&w, 0xFFFF_FFFE);
            }
            // the window starts hidden until the UI has drawn its first screen; never leave it hidden for good
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_secs(6));
                show_window(handle);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            summary,
            latest_scan,
            save_rename_match,
            list_saves,
            dismiss_save_match,
            merge_saves,
            diagnostics_report,
            open_issues,
            open_support,
            open_changelog,
            open_log_folder,
            third_party_notices,
            game_running,
            update_check,
            update_install,
            layout_status_cmd,
            search_people,
            search_players,
            search_staff,
            search_places,
            list_players,
            list_staff,
            list_clubs,
            field_catalogue,
            suggest,
            presets,
            preset_save,
            preset_delete,
            player_profile,
            player_vs_league,
            similar_players,
            player_at_pa_for_role,
            staff_profile,
            club_profile,
            squad,
            squad_analysis,
            squad_development,
            squad_overview,
            squad_options,
            squad_role,
            staff_squad,
            staff_options,
            roles_at,
            national_profile,
            person_photo,
            photos_status,
            photos_pick_folder,
            photos_set_folder,
            shortlists,
            shortlist_entries,
            shortlist_create,
            shortlist_rename,
            shortlist_delete,
            shortlist_set_default,
            shortlist_set,
            shortlist_clear,
            shortlist_add_many,
            shortlist_remove_many,
            shortlist_restore,
            shortlist_move,
            person_lists,
            note_set,
            setting_get,
            setting_set,
            scan_status,
            scan_start,
            scan_as_manager,
            close_guard_set,
            close_guard_answered,
            close_confirmed,
            show_window,
            enter_main_window,
            close_splash
        ])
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

    /// The real layout files of this repository.
    fn repo_layouts() -> PathBuf {
        PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../layouts"))
    }

    #[test]
    fn the_layouts_folder_is_found_by_walking_up_and_needs_json_files() {
        let root = temp_dir("layouts");
        let deep = root.join("a").join("b");
        std::fs::create_dir_all(&deep).unwrap();
        // an empty `layouts` folder (or one without .json) does not count
        std::fs::create_dir_all(root.join("a").join(LAYOUTS_DIR)).unwrap();
        std::fs::write(root.join("a").join(LAYOUTS_DIR).join("notes.txt"), b"x").unwrap();
        assert_eq!(find_layouts(None, &deep), None);
        std::fs::create_dir_all(root.join(LAYOUTS_DIR)).unwrap();
        std::fs::write(root.join(LAYOUTS_DIR).join("a.json"), b"{}").unwrap();
        assert_eq!(find_layouts(None, &deep), Some(root.join(LAYOUTS_DIR)));
        assert_eq!(find_layouts(Some("X:\\mine"), &deep), Some(PathBuf::from("X:\\mine")));
        let _ = std::fs::remove_dir_all(&root);
        // and from this crate, the repository's own folder is found
        assert!(find_layouts(None, Path::new(env!("CARGO_MANIFEST_DIR"))).is_some());
    }

    fn store_with_scan(layout_id: &str) -> Store {
        let mut s = Store::open_in_memory().unwrap();
        s.write_scan(&fm_store::ScanData {
            manager_name: "G Infamous".into(),
            game: "FM27".into(),
            game_version: "27.0.0.0".into(),
            layout_id: layout_id.into(),
            layout_verified: true,
            ..fm_store::ScanData::default()
        })
        .unwrap();
        s
    }

    #[test]
    fn unverified_fields_come_from_the_layout_the_scan_used() {
        let layouts = repo_layouts();
        // no scan yet: nothing to say
        let empty = Store::open_in_memory().unwrap();
        assert_eq!(layout_status(&empty, Some(&layouts)).unwrap(), LayoutStatus::default());

        let s = store_with_scan("fm27-27.0");
        let st = layout_status(&s, Some(&layouts)).unwrap();
        assert_eq!((st.layout_id.as_deref(), st.problem), (Some("fm27-27.0"), None));
        assert!(st.unverified.contains(&"staff.attributes.gk_handling".to_string()));
        assert!(st.unverified.contains(&"player.morale".to_string()));
        assert!(st.unverified.contains(&"person.personality.ambition".to_string()));
        // what was checked against the game is not listed
        assert!(!st.unverified.contains(&"staff.attributes.coaching_attacking".to_string()));
        assert!(!st.unverified.contains(&"person.personality.adaptability".to_string()));

        // an older layout lists more: it was never checked
        let s26 = store_with_scan("fm26-26.3");
        assert!(layout_status(&s26, Some(&layouts)).unwrap().unverified.contains(&"staff.attributes".to_string()));
    }

    #[test]
    fn with_no_layouts_folder_the_built_in_layouts_are_used() {
        let s = store_with_scan("fm27-27.0");
        let st = layout_status(&s, None).unwrap();
        assert_eq!((st.layouts_dir, st.problem), (None, None));
        assert!(st.unverified.contains(&"player.morale".to_string()));
        assert_eq!(layout_status(&store_with_scan("fm99-99.9"), None).unwrap().problem.unwrap(), "layout 'fm99-99.9' is not in the built-in layouts");
    }

    #[test]
    fn a_layout_that_cannot_be_looked_up_is_a_problem_not_an_empty_list() {
        let layouts = repo_layouts();
        let s = store_with_scan("fm99-99.9");
        let st = layout_status(&s, Some(&layouts)).unwrap();
        assert!(st.unverified.is_empty());
        assert!(st.problem.unwrap().contains("fm99-99.9"));

        let s = store_with_scan("fm27-27.0");
        let missing = PathBuf::from("Z:\\no\\such\\layouts");
        assert!(layout_status(&s, Some(&missing)).unwrap().problem.unwrap().contains("cannot read"));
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
