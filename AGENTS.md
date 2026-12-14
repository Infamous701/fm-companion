# FM Companion — Agent Rules

A local desktop companion for Football Manager: a read-only Rust memory scanner writes the running game's database into SQLite, and a Tauri 2 + React desktop app searches, filters, and compares players, staff, clubs, and squad depth.

## Key Docs

Read these before making architectural or data-model changes:

- `docs/design.md` — architecture, repository layout, scanner design, build order, risks.
- `docs/verification.md` — what has been checked against the running game, and what has not.
- `docs/backlog.md` — deferred, open, unchecked, and out-of-scope items.
- `CLAUDE.md` — detailed history of what is currently built across milestones.
- `db/schema.sql` and `db/migrations/` — SQLite schema (currently version 23).
- `layouts/` — game memory layouts (offsets as data, e.g. `layouts/fm27-27.1.json`).

## Non-Negotiable Rules

1. **Strictly read-only scanner**: Open the game process with read and query rights only. Never write to game memory and never inject into the game.
2. **Safe memory reads**: Every memory read goes through the OS (`ReadProcessMemory`) and must handle failure. Never dereference a game address directly.
3. **No hardcoded offsets in Rust**: Every offset comes from a layout file in `layouts/`.
4. **Atomic scans**: A failed or partial scan must leave the SQLite database unchanged.
5. **Testable memory layer**: Keep `fm-memory` behind a trait so `fm-scan` stays unit-testable against fake memory images.
6. **Clean-room references**: Do not decode or decompile encoded Cheat Engine table scripts. Use published references (FMSuperScout, MIT) and the plain field names in tdg6661's FMCET Cheat Engine table. A local extraction of that table, `docs/field-map.xlsx`, may exist on a developer's machine; it is git-ignored and must never be committed (the table is not ours to redistribute). Keep credits for FMSuperScout and tdg6661 in `README.md`.
7. **Protect `fm-companion.db`**: Never run experimental scans or automated UI tests directly against the root `fm-companion.db`. Always use a copy via `--db <copy>` or `FM_DB=<copy>`.

## Working Agreement

- **Be explicit about verification**: Anything requiring the running game cannot be verified by unit tests. State clearly what was verified, what was not, the exact command to run against FM, and the expected output. Do not claim a step works until it has been verified.
- **Start-screen tips**: For every new user-facing feature, check `app/src/lib/tips.ts` and add a one-sentence tip (ending in a full stop, stating what to do and where) if a user could miss it. Remove or reword tips when behaviour changes. State in your report which tip was added, or why none was.
- **UI screenshots**: After finishing any UI-related change, automatically capture and share screenshots from the live desktop app (using the `windows-ui-check` workflow against a scratch copy of `fm-companion.db` and an isolated `WEBVIEW2_USER_DATA_FOLDER`, never the root database).

## Git Workflow

- **Never commit directly to `main`**: Always branch from `origin/main` (using descriptive prefixes like `feat/`, `fix/`, `perf/`, `docs/`, `chore/`), keeping local `main` synced with `origin/main`.
- **Short-lived branches & PRs**: Keep branches focused on one task, merge via PR once CI passes, and delete merged branches. Use squash-merge with a Conventional Commit PR title (`feat:`, `fix:`, `perf:`, `docs:`, `chore:`).
- **Parallel work**: Use separate git worktrees when running concurrent tasks or agent sessions, and merge frequently to avoid conflicts in `db/migrations/`, `layouts/`, or TypeScript bindings.
- **Releases**: Tag releases directly on `main` (`vX.Y.Z`) to trigger `.github/workflows/release.yml`.

## Core Commands

Cargo is in `%USERPROFILE%\.cargo\bin`. Use `--release` builds against the running game (debug scans are ~20x slower).

```powershell
# Rust workspace
cargo build --workspace
cargo test --workspace

# CLI against running FM27 (read-only; use --db <copy> for test scans)
cargo run --release -p fm-cli -- diagnose
cargo run --release -p fm-cli -- scan --db copy.db
cargo run --release -p fm-cli -- db --uid <n>

# TypeScript bindings (after changing any ts-rs type in fm-store or fm-app)
$env:UPDATE_BINDINGS="1"; cargo test -p fm-app --test bindings

# Frontend (run from app/ in PowerShell or cmd — NOT Git Bash)
npm test
npm run build
npm run tauri dev
```
