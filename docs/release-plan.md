# Public Release Plan

Last updated: 2026-12-15  
Target: Public Windows release (macOS tracked separately in `docs/macos.md`).

This checklist covers everything needed to take **FM Companion** from a working developer build to a public Windows release.

## Before the first public release (audit 2026-12-09)

Done: the repo is public and MIT; CI, the website deploy and the `Protect main` ruleset (required `test` check)
work; the Dependabot alerts are cleared; bug reports moved to this repo's issues; every package declares MIT; the
app carries the third-party licences (Settings > Help & About > Open-source licences). Still open, in order:

1. Done 2026-12-10: `docs/field-map.xlsx` (an extraction of tdg6661's FMCET Cheat Engine table, not ours to
   publish) is git-ignored and gone from the history; the repo was recreated under the same name, since GitHub keeps
   every pull request's commits (PRs #1 to #10 went with it). The private archive still has it.
2. Done 2026-12-10: `Infamous701/fm-companion-feedback` is archived; its README points here.
3. Clean-machine smoke test (Phase 1), including the Start Menu, taskbar and Add/Remove Programs icons. In progress:
   a tester without FM27 installed a dry-run build on 2026-12-10 (install and first open worked; the welcome's wording
   was fixed in #7). With FM27 (Xbox app) on 2026-12-10 (beta.2): the app read the save while the game was running, reopened
   cleanly, some screens were tried, and Report a bug opened the issue form (nothing was filed). The tester had no
   photo pack, so players showed the silhouette, as designed. The new icon shows in the Start menu, the taskbar and
   Add/Remove Programs. Still open: photos with a pack, the Squad screen, and the edge cases listed in Phase 1.
4. Done 2026-12-10: `0.9.0-beta.1` set (#8), tagged, published as a prerelease and listed in
   `site/src/data/releases.json` with its changelog entry; that created `/updates/latest.json`. `0.9.0-beta.2` (the new
   icon) released and listed the same way on 2026-12-10 (#11, #12). The in-app update from the website is proven: on
   2026-12-10 a tester with beta.1 installed from the Download page was offered beta.2 and updated to it in the app, with no admin prompt.
   `0.9.0-beta.3` released and listed on 2026-12-15 (#37, #38), alongside the refreshed Tactics Board site screenshots and interactive theme showcase (#36).
5. Done 2026-12-10: `README.md` rewritten for players (pitch, features, safety, getting started, feedback, then
   developers, credits, licence). Its status line names the current beta; keep it, the website's copy and
   the FAQ true of each release.
6. Optional: scan the real `fm-companion.db` with 27.2.

Kept, the user's choice (2026-12-09): the website screenshots show real player photos and club, league and nation
logos from the user's installed graphics packs.

---

## Phase 1 — Installable Windows build (must-have)

- [x] **Layouts built into the exe** (2026-12-09; embedded rather than a Tauri resource)
  - `crates/fm-layout/build.rs` embeds every `layouts/*.json` at build time; `LayoutSet::builtin()` / `LayoutSet::load(None)`.
  - A layouts folder is now only an override: `FM_LAYOUTS`, or a `layouts` folder in or above the working directory
    (`find_layouts()`, a development run). Otherwise the app uses the built-in layouts (logged as `layouts: built in`).
    `fm-cli` still reads `--layouts` (default `layouts`).
  - Checked 2026-12-09: the release exe, copied to a folder with no `layouts` above it and given a fresh `FM_DB`,
    attached to FM 27.1.1.0, picked `fm27-27.1` and wrote a full scan (69,847 people) in 15.6 s.
  - Without `FM_DB` or a repo database the app opens `%APPDATA%\dev.fmcompanion.app\fm-companion.db` (`find_db`'s
    fallback, unit tested); not yet seen on a fresh machine.
- [x] **Enable Tauri bundling & app metadata** (2026-12-09)
  - `bundle.active` is `true`, targets NSIS only (the MSI was dropped on 2026-12-09, see Phase 2); publisher, category
    and descriptions are set.
  - The NSIS installer installs for the current user only (`installMode: currentUser`, `%LOCALAPPDATA%\FM Companion`,
    no admin prompt, so updates install without one either; until 2026-12-09 it was `both`, which also offered
    `C:\Program Files\FM Companion` and asked admin users for rights on every install and update); it carries the app icon and a header and sidebar
    in the app's dark green (`app/src-tauri/installer/`, drawn by `make-images.ps1` from the app icon; rerun it when
    the icon changes). `npx tauri build --bundles nsis` builds `FM Companion_0.1.0_x64-setup.exe` (4.7 MB).
  - Tauri downloads NSIS on the first bundle; on a slow connection it times out (`timeout: global`). Fix: put
    `nsis-3.13.zip`'s folder at `%LOCALAPPDATA%\tauri\NSIS` and `nsis_tauri_utils.dll` (v0.5.3) under
    `Plugins\x86-unicode\additional\` there.
  - Left: the icons in the Start Menu, taskbar and Add/Remove Programs after installing; bump the version from `0.1.0`
    when cutting the first beta.
- [ ] **Clean-machine smoke test**
  - Get a test installer without tagging: Actions → Release → Run workflow with "dry run" ticked (the default). The run
    keeps the signed `-setup.exe` and `SHA256SUMS.txt` as a download on its page for 14 days (artifact
    `fm-companion-installer-<commit>`; downloading needs a GitHub sign-in, so pass the file on to testers).
  - Install and run the packaged `.exe` on a clean Windows environment (or Windows Sandbox / VM) with no Rust, Node, or repo files present:
    - First launch with FM closed → clean empty state, no errors.
    - Launch with FM27 running → scan completes, DB created in app data dir, restart loads previous scan cleanly.
    - Done 2026-12-10 by a tester (beta.2, FM27 from the Xbox app): first launch with FM closed, a scan with FM27
      running, reopening, Report a bug, a missing photo pack (silhouettes), and the icon in the Start menu, the taskbar
      and Add/Remove Programs. Photos from a pack and the Squad screen are not checked; Steam and Epic saves still untested.
    - Verify edge cases: OneDrive-redirected `Documents` folder, FM running as administrator, Steam vs. Epic vs. Xbox/Game Pass saves, missing photo pack.

---

## Phase 2 — Automated releases & updates

- **The code repo is public since 2026-12-09** (MIT, `LICENSE`), so GitHub's standard runners are free; before that a
  Free private repo ran out of Actions minutes and every job was blocked. It was published as a new repository with
  rewritten history (every commit's email set to the GitHub no-reply address, the author's real name and user path
  removed from all versions of `CLAUDE.md` and `docs/design.md`); the old private repo, with its 83 PRs, is kept as
  `Infamous701/fm-companion-archive`. Commit with the no-reply address (`git config user.email`).
- [x] **GitHub Releases workflow (`.github/workflows/release.yml`)** (added 2026-12-07)
  - Triggers on version tags (`v*`) and manual `workflow_dispatch` (with `dry_run` option).
  - Builds the Windows NSIS installer via `tauri-apps/tauri-action@v1` and publishes it (with its updater `.sig`) + `SHA256SUMS.txt` to a draft GitHub Release.
- [x] **In-app auto-updater (`tauri-plugin-updater`)** (built 2026-12-09; rehearsed end to end locally 2026-12-09; proven
  through the website 2026-12-10, a tester updating 0.9.0-beta.1 to beta.2)
  - Local rehearsal (2026-12-09, FM 27.2 out that day): signed test builds 0.1.1 (no 27.2 layout) -> 0.1.2 (`fm27-27.2`)
    -> 0.1.3 (fixes below), each built with `--config` setting `version` and pointing `plugins.updater.endpoints` at a
    Node server on `http://127.0.0.1:8765` (`dangerousInsecureTransportProtocol`, test builds only) that served a
    `latest.json` shaped like `updateManifest`. The installed per-user 0.1.1 found 0.1.2 5 s after start, showed the
    banner above the amber "New game version" one, downloaded, quit, installed passively and relaunched (not elevated)
    on 0.1.2 with the exact layout; 0.1.2 -> 0.1.3 the same, 6 s from click to relaunch. Found and fixed: the log and
    Settings > Help & About reported the crate version (0.1.0), not the app's (`package_info().version`); the first scan
    after an update that brings the exact layout was skipped as "save unchanged" yet showed "Up to date" (it now skips
    only when the last scan used the same game version and layout, `same_reader` in `fm-sync`).
  - The rehearsal builds used `nsis.installMode: both`, whose installer asks for the highest rights, so an admin user
    got a UAC prompt on every update. Switched to `currentUser` on 2026-12-09 (the user's choice), so updates need no
    prompt; the first `currentUser` update was a tester going from beta.1 to beta.2 on 2026-12-10, and it worked with no admin prompt.
  - No `.msi` (dropped 2026-12-09, the user's choice): WiX installs for all users in Program Files, but the updater
    always runs the NSIS `.exe` (the manifest has only its signature), so an MSI install would have gained a second,
    per-user copy on its first update. The app builds, the release workflow and the website offer only the `-setup.exe`;
    `prepare-downloads.mjs` ignores an `.msi` in a release.
  - The relaunched app does not keep the environment of the one that updated (`FM_DB` etc.); only matters for tests.
  - The app asks `https://fmcompanion.pages.dev/updates/latest.json` (the site serves the manifest and the installer,
    not GitHub; designed when the code repo was private, kept so the update address never changes). The site builds that file from `site/src/data/releases.json`: the newest
    release whose installer has a `.sig` (`updateManifest` in `site/src/lib/releases.ts`, `site/src/pages/updates/[file].ts`);
    no signed release, no file.
  - Release side: `release.yml` builds with `createUpdaterArtifacts` and signs with the repository secrets
    `TAURI_SIGNING_PRIVATE_KEY` / `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`; `site.yml` downloads the `.exe.sig` with the
    installer, and `prepare-downloads.mjs` puts the signature in the manifest. The public key is in `tauri.conf.json`
    (`plugins.updater.pubkey`). The private key lives outside the repo (`%USERPROFILE%\.tauri\fm-companion-updater.key`,
    no password); losing it means installed apps can never update again.
  - App side: `app/src-tauri/src/updater.rs` (commands `update_check`, `update_install`, the `update-progress` event,
    each logged to `app.log`); a quiet check 5 s after start in a release build (Settings > Help & About > Updates:
    Check now, and "Check when the app starts", `updates.auto` in local storage); a banner under the top bar offers
    the new version (Later hides it until the app restarts; Update now downloads, shows progress, installs passively
    and restarts). Logic in `app/src/lib/updates.ts`, the shared store in `lib/appUpdates.ts`, `components/UpdateBanner.tsx`.
  - Only versions built with the updater can update themselves: 0.1.0 and earlier need one manual install.
- [ ] **Keep in-app updates working** (added 2026-12-10). Each of these would leave every installed copy unable to
  update, so users would have to download and run the installer again by hand:
  - [x] **Back up the signing key off this PC.** Done 2026-12-10: a copy of
    `%USERPROFILE%\.tauri\fm-companion-updater.key` is in the owner's Google Drive. Keep it private (never shared): the
    key has no password, so anyone holding it can sign updates every install would accept. The GitHub secret cannot be
    read back, so losing every copy loses the key. A new key means a new `pubkey` in `tauri.conf.json`, which only reaches
    users through a manual install.
  - **Never let the update address die.** Installed copies always ask
    `https://fmcompanion.pages.dev/updates/latest.json`. If the site moves to another domain, keep that address serving
    the manifest, or redirecting to the new one, for as long as old versions are in use.
  - **Test every change to the updater with two releases.** Install version N, then update it to N+1, before a release
    depends on it (as beta.1 -> beta.2 does). A version whose update check or install is broken strands its users.
  - **Keep the app's identity.** Do not change the identifier (`dev.fmcompanion.app`), the product name or
    `nsis.installMode` (`currentUser`), and do not switch the installer type (MSI, Microsoft Store). Any of these
    installs a second copy beside the old one instead of updating it.
  - Updates only go forward. To undo a bad release, publish a fixed, higher version; never take a release down to
    "roll back".
- [ ] **Remote layout updates (recommended after beta)**
  - Fetch signed `layouts/*.json` updates from GitHub (as planned in `docs/design.md`) so FM game patches do not require shipping a full app rebuild.

### Getting a new layout to users after a game update (discussed 2026-11-18; both wanted, in this order)

Moved here from `docs/backlog.md` on 2026-12-08. Step 1 is built (2026-12-09): every layout is in the exe
(`LayoutSet::builtin`) and the app updates itself (above); moving the database is still open. After a game patch with no exact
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

- [x] **Public website** (built 2026-12-08, live 2026-12-09, Astro 7 since 2026-12-09) — `site/` (Astro), deployed by
  `.github/workflows/site.yml` to Cloudflare Pages at <https://fmcompanion.pages.dev>; bug reports go to this repo's
  issues (until 2026-12-09 to the issues-only repo `Infamous701/fm-companion-feedback`, made while the code was private). Design: `docs/superpowers/specs/2026-12-08-website-design.md`.
  - Set up (done 2026-12-09): a free Cloudflare account, a Pages project `fmcompanion` (Direct Upload; `fm-companion.pages.dev` belongs to someone else), an API token with
    *Account → Cloudflare Pages → Edit* only, and repository secrets `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID`;
    then run the Website workflow by hand.
  - **Release flow with the site:** tag `vX.Y.Z` → `release.yml` builds a draft GitHub release → publish the
    GitHub release (public, like the repo since 2026-12-09; the site redeploys unchanged) → then, on `main`, add the
    version to `site/src/data/releases.json` and a file in `site/src/content/changelog/` (`draft: false`) → that push
    runs the Website workflow, which downloads the listed installers, checks the 25 MiB Pages limit, hashes them and
    deploys. In this order: `gh release download` cannot see a draft, so listing a version before its release is
    published fails the run (nothing deploys).
  - Prerelease versions like `0.9.0-beta.1` are fine: only WiX (the `.msi`, no longer built) rejected them.

- [ ] **Windows code signing & SmartScreen**
  - **Public beta**: Ship unsigned on GitHub Releases with a clear README note explaining the Windows SmartScreen "More info → Run anyway" prompt.
  - **v1.0**: Configure **Azure Trusted Signing** (or an OV/EV code-signing certificate) in `.github/workflows/release.yml` so SmartScreen warnings are eliminated.
- [ ] **License & user-facing documentation**
  - [x] `LICENSE` (MIT, 2026-12-09); `license = "MIT"` in every crate and npm package; third-party notices in
    `app/src-tauri/THIRD-PARTY-NOTICES.txt` (`scripts/third-party-notices.mjs`: cargo-about for the Rust crates,
    accepted licences in `licenses/about.toml`, all permissive plus MPL-2.0 for five Tauri crates used unmodified;
    the app's npm production packages, including the OFL fonts; FMSuperScout's MIT notice), shown in the app and
    rebuilt by `release.yml`. The website's footer credits its OFL fonts and links the source.
  - Done 2026-12-10: rewrite `README.md` for end users: feature overview, screenshots, download link, quick-start guide, FAQ (read-only memory safety, SmartScreen, save locations, game updates), and preserve credits for FMSuperScout, tdg6661, and edgardavids8.
- [ ] **Supportability & issue triage**
  - [x] Add a **"Copy diagnostics"** / **"Open log folder"** action in the UI (app version, layout ID, game version, recent log lines — no personal data) for bug reports. Built 2026-12-09: Settings > Help & About (Report a bug opens the bug form with the versions filled in and copies the diagnostics; Copy; Open folder; a "What is copied" preview). `app/src-tauri/src/diagnostics.rs` leaves out the Windows user name, the home folder and the save's name.
  - [x] Add GitHub Issue templates (Bug report, New FM patch / layout request, Feature request) and PR template (added 2026-12-07 in `.github/ISSUE_TEMPLATE/` and `.github/pull_request_template.md`; replaced 2026-12-09 by the feedback repo's newer forms, which the app's Report a bug fills in by field id).
- [ ] **Soft launch → v1.0**
  - Release `v0.9.0-beta` to a small group of testers (e.g., Sortitoutsi, FM-Arena, FM Discord, `r/footballmanagergames`) to shake out Steam/Epic/Xbox Game Pass differences before tagging `v1.0.0`.
  - Soft-launch posts live for `v0.9.0-beta.3` (2026-12-15; Reddit and Discord held for later):
    - Sortitoutsi: <https://sortitoutsi.net/content/82069/fm27-fm-companion-public-beta-free-open-source-read-only-scouting-squad-planner-windows>
    - FM-Arena: <https://fm-arena.com/threads/fm-companion-public-beta-free-open-source-read-only-scouting-squad-planner-for-fm27.1031/>
