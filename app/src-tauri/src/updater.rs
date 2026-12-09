//! Updates: the app asks the website for `updates/latest.json` (the newest version, its installer's address and its
//! signature; written by the site's deploy, `site/scripts/prepare-downloads.mjs`), and on request downloads that
//! installer, checks its signature against the public key in `tauri.conf.json` and runs it. On Windows the installer
//! (NSIS, passive: a progress window, no questions) closes the app, installs over it and starts the new version.
//! Nothing about the person is sent: the request is a plain GET of a fixed address.

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;
use ts_rs::TS;

/// The event carrying download progress while an update installs.
pub const PROGRESS_EVENT: &str = "update-progress";

/// A newer version the website offers.
#[derive(Debug, Clone, Serialize, TS)]
pub struct UpdateInfo {
    pub version: String,
    pub current_version: String,
    /// The release notes, if the website gave any.
    pub notes: Option<String>,
}

/// How far the download has got.
#[derive(Debug, Clone, Serialize, TS)]
pub struct UpdateProgress {
    /// Bytes downloaded so far.
    pub downloaded: f64,
    /// The installer's size, when the server says it.
    pub total: Option<f64>,
}

/// The newer version on offer, or `None` when this one is the newest.
pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let update = updater.check().await.map_err(|e| e.to_string())?;
    Ok(update.map(|u| UpdateInfo { version: u.version.clone(), current_version: u.current_version.clone(), notes: u.body.clone() }))
}

/// Downloads the newer version, checks its signature and installs it; the app then closes (Windows) or restarts.
/// `Ok(false)` when there turned out to be nothing newer.
pub async fn install(app: &AppHandle) -> Result<bool, String> {
    let updater = app.updater().map_err(|e| e.to_string())?;
    let Some(update) = updater.check().await.map_err(|e| e.to_string())? else { return Ok(false) };
    let mut downloaded = 0f64;
    let emitter = app.clone();
    update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as f64;
                let _ = emitter.emit(PROGRESS_EVENT, UpdateProgress { downloaded, total: total.map(|t| t as f64) });
            },
            || {},
        )
        .await
        .map_err(|e| e.to_string())?;
    // Windows has already handed over to the installer by now; elsewhere, start the new version.
    app.restart();
}
