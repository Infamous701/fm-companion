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

### Getting a new layout to users after a game update (discussed 2026-11-18; both wanted, in this order)

Moved here from `docs/backlog.md` on 2026-12-08. Today the app reads layouts only from a `layouts` folder in or above
the folder it starts from, or from `FM_LAYOUTS`, so it works only from the repo. After a game patch with no exact
layout the app still scans with the nearest one and warns (`layoutWarning` in `app/src/lib/scanBar.ts`).

1. **A new version of the exe (first).** Build every layout into the exe (embedded at build time, like
   `roles/fm27.json`), so it needs no `layouts` folder, and add Tauri's signed updater. Each game patch is a new app
   release: simple, every layout shipped with the code it was tested with, and it covers patches that need code (new
   classes, a changed string format). Cost: a full release for what is usually one small file. Same step: move the
   database from the repo root to `%APPDATA%\dev.fmcompanion.app\`.
2. **Update the layout from within the app (on top of 1).** When the game version has no exact layout, fetch a small
   signed index from the project's GitHub releases (game version, file, checksum), download the matching layout into
   `%APPDATA%\dev.fmcompanion.app\layouts\` (overriding a built-in layout with the same id), check its signature
   against an ed25519 public key in the app, and rescan. The request sends nothing about the user. Needs: the index
   and signing on the release side, the download, the signature check, an offline fallback. The banner would offer it
   ("A layout for FM 27.2 is available — Update") and keep "An app update will fix this" when none exists yet.

Not decided: scanning with a nearest layout into a temporary database and comparing it with the last scan before
replacing anything; recording the DLL's size or hash in a layout, since Steam and Xbox builds of one version may differ.

---

## Phase 3 — Trust, polish & launch prep

- [x] **Public website** (built 2026-12-08, not deployed yet) — `site/` (Astro), deployed by `.github/workflows/site.yml`
  to Cloudflare Pages at <https://fm-companion-4a8.pages.dev>; bug reports go to the public, issues-only repo
  `Infamous701/fm-companion-feedback`. Design: `docs/superpowers/specs/2026-12-08-website-design.md`.
  - To go live: a free Cloudflare account, a Pages project `fm-companion` (Direct Upload), an API token with
    *Account → Cloudflare Pages → Edit* only, and repository secrets `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID`;
    then run the Website workflow by hand.
  - **Release flow with the site:** tag `vX.Y.Z` → `release.yml` builds a draft GitHub release (private, like the
    repo) → publish the GitHub release (it stays private; the site redeploys unchanged) → then, on `main`, add the
    version to `site/src/data/releases.json` and a file in `site/src/content/changelog/` (`draft: false`) → that push
    runs the Website workflow, which downloads the listed installers, checks the 25 MiB Pages limit, hashes them and
    deploys. In this order: `gh release download` cannot see a draft, so listing a version before its release is
    published fails the run (nothing deploys).
  - WiX (the `.msi`) rejects prerelease versions like `0.9.0-beta.1` unless `bundle.windows.wix.version` is set; the
    site needs only the `-setup.exe`.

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
