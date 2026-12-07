# Public Release Plan

Last updated: 2026-12-07  
Target: Public Windows release (macOS tracked separately in `docs/macos.md`).

This checklist covers everything needed to take **FM Companion** from a working developer build to a public Windows release.

---

## Phase 1 — Installable Windows build (must-have)

- [ ] **Bundle `layouts/` as a Tauri resource**
  - Currently `find_layouts()` in `app/src-tauri/src/lib.rs` only checks `FM_LAYOUTS` or walks up parent directories of the working directory.
  - Add `layouts/*.json` to `bundle.resources` in `app/src-tauri/tauri.conf.json`.
  - Update `find_layouts()` to fall back to Tauri's `resource_dir()` so installed builds always locate bundled layouts.
  - Verify `find_db()` creates and opens `fm-companion.db` cleanly inside the OS app data directory (`%LOCALAPPDATA%`) on a fresh machine.
- [ ] **Enable Tauri bundling & app metadata**
  - Set `bundle.active` to `true` in `app/src-tauri/tauri.conf.json`.
  - Configure Windows installer targets (NSIS `.exe` and/or MSI), publisher metadata, and verify icons across Start Menu, taskbar, and Add/Remove Programs.
  - Bump version from `0.1.0` when cutting the first beta/release.
- [ ] **Clean-machine smoke test**
  - Install and run the packaged `.exe` on a clean Windows environment (or Windows Sandbox / VM) with no Rust, Node, or repo files present:
    - First launch with FM closed → clean empty state, no errors.
    - Launch with FM27 running → scan completes, DB created in app data dir, restart loads previous scan cleanly.
    - Verify edge cases: OneDrive-redirected `Documents` folder, FM running as administrator, Steam vs. Epic vs. Xbox/Game Pass saves, missing photo pack.

---

## Phase 2 — Automated releases & updates

- [x] **GitHub Releases workflow (`.github/workflows/release.yml`)** (added 2026-12-07)
  - Triggers on version tags (`v*`) and manual `workflow_dispatch` (with `dry_run` option).
  - Builds Windows NSIS/MSI installers via `tauri-apps/tauri-action@v0` and publishes installer artifacts + `SHA256SUMS.txt` to a draft GitHub Release.
- [ ] **In-app auto-updater (`tauri-plugin-updater`)**
  - Wire `tauri-plugin-updater` against GitHub Releases (`latest.json`) so users receive updates automatically without manual reinstalls.
- [ ] **Remote layout updates (recommended after beta)**
  - Fetch signed `layouts/*.json` updates from GitHub (as planned in `docs/design.md`) so FM game patches do not require shipping a full app rebuild.

---

## Phase 3 — Trust, polish & launch prep

- [ ] **Windows code signing & SmartScreen**
  - **Public beta**: Ship unsigned on GitHub Releases with a clear README note explaining the Windows SmartScreen "More info → Run anyway" prompt.
  - **v1.0**: Configure **Azure Trusted Signing** (or an OV/EV code-signing certificate) in `.github/workflows/release.yml` so SmartScreen warnings are eliminated.
- [ ] **License & user-facing documentation**
  - Add a `LICENSE` file (e.g., MIT or GPL-3.0).
  - Rewrite `README.md` for end users: feature overview, screenshots, download link, quick-start guide, FAQ (read-only memory safety, SmartScreen, save locations, game updates), and preserve credits for FMSuperScout, tdg6661, and edgardavids8.
- [ ] **Supportability & issue triage**
  - [ ] Add a **"Copy diagnostics"** / **"Open log folder"** action in the UI (app version, layout ID, game version, recent log lines — no personal data) for bug reports.
  - [x] Add GitHub Issue templates (Bug report, New FM patch / layout request, Feature request) and PR template (added 2026-12-07 in `.github/ISSUE_TEMPLATE/` and `.github/pull_request_template.md`).
- [ ] **Soft launch → v1.0**
  - Release `v0.9.0-beta` to a small group of testers (e.g., FM Discord, Sortitoutsi, `r/footballmanagergames`) to shake out Steam/Epic/Xbox Game Pass differences before tagging `v1.0.0`.
