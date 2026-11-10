# FM companion app

A local desktop companion for Football Manager: it reads the running game's database from
memory (read-only) into SQLite, and a desktop UI searches, filters and compares players,
staff and clubs. Windows first, Mac later.

## Read these first

- `docs/design.md` — architecture, repository layout, scanner design, build order, risks.
- `db/schema.sql` — SQLite schema, version 1. Loads cleanly; not yet tested with real scan data.
- `layouts/fm26-26.3.json`, `layouts/fm27-27.0.json` — game memory layouts (offsets as data).
- `docs/field-map.xlsx` — reference list of game fields. Only rows marked "Known" have offsets.
- `docs/verification.md` — what has been checked against the game, and what has not.

## Current state

- Milestone 1 (Windows scanner writing players, staff and clubs to SQLite) is built: build steps 1-9
  are done and run against FM27. `fm-cli scan` writes a full save to SQLite in under a minute.
- Development target: FM27, game build 27.0.0.2493426, `game_plugin.dll` file version 27.0.0.0,
  layout `fm27-27.0` (exact match).
- Verification status is in `docs/verification.md` and in the layout files (`verified`,
  `unverified_keys`, `_note`). Only the FM27 layout has been checked; FM26 has not.
- Milestone 1's formal 20-player spot-check of the stored data is deferred to the verification
  view in milestone 2. Until then, scan history is provisional (delete `fm-companion.db` after it).
- Classes are recognised by MSVC RTTI type name (`class_names` in the layout), with the class
  offset as a cross-check. MSVC RTTI and FM string conventions live in the layout's `abi` block.
- Milestone 2 (desktop app) is under way. Done: the in-game date is read (`layout.clock`, stored in
  `scan.game_date`), and `fm-store` has migrations (schema version 4) and the whole read side:
  filtered, sorted, paged player/staff/club lists, profiles, shortlist, saved filters, settings and
  verification marks. Filters are built in Rust from a whitelist, never from UI SQL.
  Next: the Tauri + React app (`app/`), starting with the verification view. Plan:
  `%USERPROFILE%\.claude\plans\read-claude-md-and-docs-design-md-valiant-grove.md`.
- Not created yet: `fm-input` (milestone 5) and `app/`.

## Stack

- Rust for everything native: Cargo workspace under `crates/` (`fm-layout`, `fm-memory`,
  `fm-scan`, `fm-store`, `fm-cli`, `fm-input`).
- Tauri 2 shell with a React + TypeScript UI under `app/` (milestone 2 onwards).
- SQLite is the only data store.

## Rules

- The scanner is strictly read-only. Open the game process with read and query rights only.
  Never write to game memory, never inject into the game on Windows.
- Every memory read goes through the OS (`ReadProcessMemory`) and must handle failure. Never
  dereference a game address directly.
- No offsets in Rust code. Every offset comes from a layout file.
- A failed or partial scan must leave the database unchanged.
- Keep `fm-memory` behind a trait so `fm-scan` can be unit-tested against a fake memory image.
- Do not decode or decompile the encoded Cheat Engine table scripts. Published references are
  FMSuperScout (MIT, github.com/mavarobli/FMSuperScout) and the plain field names in the field map.
- Credit FMSuperScout and tdg6661 in the README for the offsets.

## Working agreement

- Follow the build order in `docs/design.md`, one step at a time. Stop after each step and
  show how to verify it.
- Anything that needs the running game cannot be verified by tests. Say so, give the exact
  command to run, and say what output to expect.
- Report what was verified and what was not. Do not describe a step as working until it has
  been run against the game.

## Commands

```
cargo build --workspace
cargo test --workspace
cargo run --release -p fm-cli -- diagnose               # needs FM running with a save loaded
cargo run --release -p fm-cli -- scan                   # needs FM; writes fm-companion.db
cargo run --release -p fm-cli -- players --name "..."   # decode and print players (also: staff)
cargo run --release -p fm-cli -- probe --uid <n>        # dump an object's memory to find fields
cargo run --release -p fm-cli -- db --uid <n>           # read the database back; --sql for read-only queries
cargo test -p fm-store --release --test size -- --ignored --nocapture   # full-size write benchmark
```

Cargo is in `%USERPROFILE%\.cargo\bin`. Use release builds against the game: debug builds scan about
20 times slower.
