# Save identity Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Identify a save by the game's save name, so two careers with the same manager name are two saves in the database.

**Architecture:** The FM27 layout names the field (`SAVE_SYSTEM + 0x28`, an indirect FM string). `fm-scan` reads it like the clock (one object of a class, one string). `fm-store` gets schema version 11 (`save.save_name`, `manager_name` no longer unique) and a rule that picks the save for each scan, adopting the old save with the same manager name once. `fm-sync` passes the name through; the UI shows it.

**Tech Stack:** Rust (workspace crates `fm-layout`, `fm-scan`, `fm-store`, `fm-sync`, `fm-cli`), rusqlite/SQLite, Tauri 2 + React + TypeScript, ts-rs bindings, Vitest.

**Spec:** `docs/superpowers/specs/2026-11-17-save-identity-design.md` (read it first; it holds the research evidence and the decisions).

## Global Constraints

- The scanner is strictly read-only. Every memory read goes through `ProcessMemory` and handles failure; never dereference a game address directly.
- No offsets in Rust code: the offset `0x28` and the class `.?AVSAVE_SYSTEM@@` live only in `layouts/fm27-27.0.json`.
- A failed or partial scan leaves the database unchanged; a failed migration leaves it as it was.
- No existing save, shortlist, note, scan or history row may be lost or re-pointed by the migration or by adoption.
- Work on branch `claude/save-identity` (exists, holds the design). Stage files by name; never `git add -A` (the repo root holds `fm-companion.db.bak-20261117*` and the uncommitted research spike `crates/fm-cli/src/career_id.rs`, which must not be committed).
- Commit messages end with the session's attribution line. Run Rust from a shell with `%USERPROFILE%\.cargo\bin` on the PATH; run `npm test` from PowerShell, not Git Bash.
- After any change to a type in `fm-store` or `fm-app`: `UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings`.
- Save-name comparison ignores letter case (Windows file names are case-insensitive): my call, flagged in the handoff.

## Review Focus

- A save name that differs from a stored one only by letter case is the same save (Task 5).
- A name that is blank or unreadable, on a database whose saves all have names: fall back to the newest save with that manager name, and never overwrite a stored name with nothing (Task 5).
- A scan with save name B and a manager who already has a save named A is a new save, not an adoption of A (Task 5).
- Zero or two `SAVE_SYSTEM` objects (another game version): the scan carries on with a warning and the manager-name rule (Task 3).
- A scan that fails after adoption must not keep the adoption (Task 5).

---

### Task 1: Layout names the save-name field

**Files:**
- Modify: `layouts/fm27-27.0.json`
- Test: `crates/fm-layout/tests/layouts.rs`

**Interfaces:**
- Produces: `layout.field("save", "name")` on FM27: offset `0x28`, type `FieldType::IndirectString`, `verified: true`, `extra["class"] == ".?AVSAVE_SYSTEM@@"`. FM26 has no `save` section (`layout.section("save")` is `None`).

- [ ] **Step 1: Write the failing tests** in `layouts.rs`: `fm27_names_the_save_name_field` (the four properties above; the offset via `.offset.get() == 0x28`) and `fm26_has_no_save_section` (`section("save").is_none()`). Follow how the file's existing tests load layouts.
- [ ] **Step 2: Run** `cargo test -p fm-layout --test layouts` — Expected: `fm27_names_the_save_name_field` FAILS (no field).
- [ ] **Step 3: Add a `save` section** to `fm27-27.0.json` beside `clock`: a `_note` (found 2026-11-17 by reading the loaded save's file name; Aveley "G Infamous - Journey", Liverpool "Test G - Liverpool"; see the spec) and `name` with offset `"0x28"`, type `"indirect_string"`, class `".?AVSAVE_SYSTEM@@"`, `"verified": true`.
- [ ] **Step 4: Run** `cargo test -p fm-layout` — Expected: all pass (the layout loader tolerates a `_note` in a section; `clock` already has one).
- [ ] **Step 5: Commit** `layouts/fm27-27.0.json crates/fm-layout/tests/layouts.rs` — "Layout: the save name field (FM27)".

### Task 2: One shared "single object of a class" helper

**Files:**
- Create: `crates/fm-scan/src/singleton.rs`
- Modify: `crates/fm-scan/src/clock.rs` (use it), `crates/fm-scan/src/lib.rs` (`pub mod singleton;`)

**Interfaces:**
- Produces: `pub fn single_object(cands: &Candidates, classes: &[ClassCount], class: &str) -> Result<u64, SingletonError>` returning the object's start address (slot minus class offset, counted by start as `read_clock` does today), and `pub enum SingletonError { Impossible, Count(usize) }` (`Impossible`: a slot below its class offset; `Count(n)`: n objects, not one).

- [ ] **Step 1: Move the object-collecting block of `read_clock`** (the `BTreeSet` of starts over `classes` and `cands.by_target`) into `single_object`. `read_clock` calls it and builds the same problem strings as today.
- [ ] **Step 2: Add unit tests in `singleton.rs`**: `one_object_gives_its_start`, `two_objects_is_count_two`, `no_object_is_count_zero`, built from a hand-made `Candidates`/`ClassCount` (see the fixtures in `clock.rs` tests).
- [ ] **Step 3: Run** `cargo test -p fm-scan` — Expected: all pass, including every existing `clock` test unchanged (that is the proof the refactor changed nothing).
- [ ] **Step 4: Commit** the three files — "fm-scan: share the single-object lookup".

### Task 3: Read the save name from the game

**Files:**
- Create: `crates/fm-scan/src/save_name.rs`
- Modify: `crates/fm-scan/src/lib.rs` (`pub mod save_name;` and `pub use save_name::{read_save_name, SaveName};`)

**Interfaces:**
- Consumes: `single_object` (Task 2); `layout.section("save")`, `Field.extra["class"]`, `layout.abi("string_text")`; `strings::indirect(mem, addr, text, max) -> Option<String>`.
- Produces: `pub struct SaveName { pub name: Option<String>, pub problems: Vec<String> }` (`Default`, `Debug`, `Clone`, `PartialEq`) and `pub fn read_save_name(mem: &dyn ProcessMemory, layout: &Layout, cands: &Candidates, classes: &[ClassCount]) -> Result<SaveName, LayoutError>`.

Behaviour: no `save` section gives `SaveName::default()` (no problems). Otherwise find the one object of the field's class (a count other than one: `name: None` and a problem naming the class and the count). Read the string at object + field offset with a 256-byte cap; trim it; an empty or blank result is `None` with no problem; an unreadable pointer is `None` with a problem. Never guess.

- [ ] **Step 1: Write failing tests** in the module, with a fake memory image like `clock.rs`'s: `reads_the_save_name` ("Test G - Liverpool"), `spaces_around_the_name_are_trimmed`, `a_blank_name_is_no_name_and_no_problem`, `a_null_pointer_is_no_name_with_a_problem`, `two_objects_give_no_name_and_a_problem`, `no_object_gives_no_name_and_a_problem`, `a_layout_without_a_save_section_is_unknown_not_an_error`. Each asserts `name` and whether `problems` is empty.
- [ ] **Step 2: Run** `cargo test -p fm-scan save_name` — Expected: FAIL (not defined).
- [ ] **Step 3: Implement `read_save_name`** as described, modelled on `read_clock`.
- [ ] **Step 4: Run** `cargo test -p fm-scan` — Expected: all pass.
- [ ] **Step 5: Commit** `save_name.rs lib.rs` — "fm-scan: read the loaded save's name".

### Task 4: Schema version 11 (migration)

**Files:**
- Create: `db/migrations/011_save_name.sql`
- Modify: `crates/fm-store/src/lib.rs` (`SCHEMA_VERSION = 11`, `MIGRATIONS` entry, run this one migration with foreign keys off)
- Test: `crates/fm-store/tests/migration.rs` (new)

**Interfaces:**
- Produces: table `save` with columns `save_id, manager_name, label, created_at, save_name TEXT`; no `UNIQUE (manager_name)`; `CREATE UNIQUE INDEX save_name_unique ON save(save_name COLLATE NOCASE) WHERE save_name IS NOT NULL`. Every row keeps its `save_id`; every table referencing `save(save_id)` is unchanged.

SQLite cannot drop a table constraint, so the SQL follows SQLite's documented table-rebuild steps (create `save_new`, copy, drop `save`, rename `save_new`). Dropping with foreign keys on would cascade-delete children, so foreign keys must be off for this migration: `PRAGMA foreign_keys` is a no-op inside a transaction, so set it off before the migration's transaction, run `PRAGMA foreign_key_check` inside it (any row returned is an error that rolls the migration back), and set it on again afterwards (also on failure).

- [ ] **Step 1: Write the failing test** `migrating_a_version_10_database_keeps_everything` in `migration.rs`: build a version 10 file by running `SCHEMA_SQL` and migrations 002–010 (`include_str!` of the files under `db/migrations/`); insert two saves (one manager name each), a scan each, a shortlist list and entry and a person note per save (plain SQL, `foreign_keys` on); count every table; `Store::open(path)`; assert `schema_version` is 11, every table's count is unchanged, `PRAGMA foreign_key_check` returns no rows, every `save_name` is NULL, and a third `INSERT INTO save (manager_name)` with an existing manager name now succeeds.
- [ ] **Step 2: Run** `cargo test -p fm-store --test migration` — Expected: FAIL (version still 10).
- [ ] **Step 3: Write `011_save_name.sql`** (header comment in the style of 010; ends with `UPDATE schema_version SET version = 11;`) and the runner change in `lib.rs`: `fn` or branch that wraps migration 11 as described.
- [ ] **Step 4: Add `a_failed_foreign_key_check_rolls_the_migration_back`** only if the runner is testable without a corrupt file; otherwise cover it by the real-backup test in Task 8. Run `cargo test -p fm-store` — Expected: all pass.
- [ ] **Step 5: Commit** the SQL, `lib.rs`, `migration.rs` — "Store: schema version 11, saves keyed by save name".

### Task 5: Choose the save for each scan

**Files:**
- Modify: `crates/fm-store/src/data.rs` (`ScanData.save_name: Option<String>`), `crates/fm-store/src/write.rs`
- Test: `crates/fm-store/tests/store.rs`

**Interfaces:**
- Consumes: the version 11 `save` table (Task 4); `ScanData.manager_name`.
- Produces: `ScanData { save_name: Option<String>, .. }` (doc: the game's save name; `None` when unknown); `fn resolve_save(tx: &Transaction, manager_name: &str, save_name: Option<&str>) -> Result<i64>` in `write.rs`, replacing the `INSERT … ON CONFLICT (manager_name)` block in `write_in`.

Rules (a blank `save_name` is `None`; names compared ignoring case; the manager name is refreshed as a label on every scan; a stored `save_name` is never overwritten by `None`; the rewind rule and everything else keyed by `save_id` stay as they are):
1. With a name: the save with that `save_name`; else the save with this `manager_name` and `save_name IS NULL` (newest scan first, then lowest `save_id`), which gets `save_name` set (adoption); else a new save.
2. Without a name: the newest save with this `manager_name` (any `save_name`); else a new save with no name.

- [ ] **Step 1: Write failing tests** in `store.rs` (use the `sample()` fixture and `count` helper; set `manager_name` the same in all):
  - `the_same_manager_with_two_save_names_is_two_saves`: names "A" then "B": different `save_id`s, `COUNT(*) FROM save` is 2, the second scan's `snapshots_written` is 6, each save has its own default list (`COUNT(*) FROM shortlist_list` is 2), and an entry added to A's list is not counted for B.
  - `the_first_named_scan_adopts_the_old_save`: a scan with no name, then "A": same `save_id`, `save_name` is "A", `COUNT(*) FROM save` is 1; then "B": a third distinct save (A is named, so not adopted).
  - `a_scan_without_a_name_uses_the_newest_save_of_that_manager`: after A then B, an unnamed scan returns B's `save_id`; both stored names are unchanged.
  - `save_names_differing_only_in_case_are_one_save`: "Test G - Liverpool" then "test g - liverpool".
  - `a_blank_save_name_is_no_name`: `Some("  ")` behaves like `None`.
  - `two_unclaimed_saves_adopt_the_newer`: after one scan, insert a second `save` row with the same manager name and a minimal `scan` row (SQL) with a higher `scan_id`; a scan named "X" returns the second row's `save_id`.
  - `adoption_is_rolled_back_when_the_scan_fails`: an unnamed scan, then a named scan that the store rejects after writing starts (copy the setup of `a_reference_to_something_not_written_rejects_the_whole_scan`): `SELECT save_name FROM save` is still NULL and there is still one save.
- [ ] **Step 2: Run** `cargo test -p fm-store --test store` — Expected: the new tests FAIL (or do not compile until the field exists).
- [ ] **Step 3: Add the field; implement `resolve_save`;** call it from `write_in`. Fix every place that builds `ScanData` without `..Default::default()` (`tests/size.rs`, `tests/common/mod.rs`, `tests/query.rs`, `crates/fm-sync/src/scan.rs`).
- [ ] **Step 4: Run** `cargo test -p fm-store` — Expected: all pass, including `a_rewound_save_drops_the_later_history`, `a_rewind_leaves_other_saves_alone` and `a_reload_to_the_same_date_keeps_the_history`.
- [ ] **Step 5: Commit** — "Store: a scan belongs to the save with its save name".

### Task 6: Show the save name

**Files:**
- Modify: `crates/fm-store/src/profile.rs` (`ScanInfo.save_name: Option<String>`; the summary query selects `v.save_name`), `app/src-tauri/src/lib.rs` (the `ScanInfo` fixture near line 671), `app/src/bindings.ts` (generated), `app/src/views/Summary.tsx` (line ~61), `crates/fm-cli/src/db.rs` (print `save_name` beside the manager)
- Create: `app/src/lib/saveLabel.ts`, `app/src/lib/saveLabel.test.ts`
- Test: `crates/fm-store/tests/store.rs`

**Interfaces:**
- Produces: `ScanInfo.save_name: Option<String>`; `export function saveLabel(scan: { manager_name: string; save_name: string | null }): string` — the save name when present and not blank, else the manager name.

- [ ] **Step 1: Write failing tests:** `summary_reports_the_save_name` in `store.rs` (a named scan, then `summary()`: `latest_scan.save_name == Some("A")`); `saveLabel.test.ts`: `uses the save name`, `falls back to the manager name when null`, `falls back when the save name is blank`.
- [ ] **Step 2: Run** `cargo test -p fm-store --test store summary_reports` and, from PowerShell in `app/`, `npm test -- saveLabel` — Expected: FAIL.
- [ ] **Step 3: Implement** the field, the query column, `saveLabel`, the `Summary.tsx` use (`saveLabel(scan)` where `scan.manager_name` is shown), the `db.rs` output and the fixture; regenerate bindings: `UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings`.
- [ ] **Step 4: Run** `cargo test --workspace` and, from PowerShell in `app/`, `npm test` and `npm run build` — Expected: all pass. (`startup.ts`'s greeting keeps using the manager name: it greets the person.)
- [ ] **Step 5: Start-screen tip check:** none added; nothing here is something a user has to find (the label just changes). Say so in the report.
- [ ] **Step 6: Commit** the files by name — "Show the save name in the summary and `fm-cli db`".

### Task 7: Scan passes the name through

**Files:**
- Modify: `crates/fm-sync/src/scan.rs`, `crates/fm-cli/src/scan.rs` (only if it prints the outcome)

**Interfaces:**
- Consumes: `read_save_name` (Task 3), `ScanData.save_name` (Task 5).
- Produces: `ScanOutcome.save_name: Option<String>`; a progress line `save name    <name>` (or `save name    unknown (not stored)` when `None`); each `SaveName.problems` entry sent as `Progress::Warning`.

- [ ] **Step 1: In `run_scan`,** after `read_clock`, call `read_save_name(s.mem.as_ref(), layout, &cands, &classes)?`; set `data.save_name` before `write_scan`; add the field to `ScanOutcome` and the progress lines. A name that cannot be read must not stop the scan.
- [ ] **Step 2: Run** `cargo build --release -p fm-cli` and `cargo test --workspace` — Expected: builds, all pass. (`run_scan` needs the game, so it is not unit-tested; Task 8 checks it against the game.)
- [ ] **Step 3: Commit** — "Scan: read the save name and give it to the store".

### Task 8: Check against real data, record it

**Files:**
- Modify: `docs/verification.md`, `docs/design.md` (the "Rewinding a save" bullet and the `save` table notes: identity rule and the limits from the spec), `CLAUDE.md` (current-state line: schema version 11, saves identified by save name), `docs/backlog.md` (the not-yet-tried game checks), `crates/fm-store/tests/real_db.rs`
- Delete (uncommitted, never staged): `crates/fm-cli/src/career_id.rs`; restore `crates/fm-cli/src/main.rs` (`git checkout -- crates/fm-cli/src/main.rs`)

- [ ] **Step 1: Add the ignored test** `migrates_the_real_backup` to `real_db.rs`: path from env `FM_MIGRATE_DB`, default `fm-companion.db.bak-20261117`; copy it (and its `-wal`/`-shm` if present) to a temp dir; read table counts (`save`, `scan`, `shortlist_list`, `shortlist_entry`, `person_note`, `person_snapshot`) with a plain connection; `Store::open` the copy; assert the counts are equal, version is 11, and `PRAGMA foreign_key_check` is empty.
- [ ] **Step 2: Run** `cargo test -p fm-store --release --test real_db migrates_the_real_backup -- --ignored --nocapture` — Expected: `1 passed`, the counts printed. If it fails, stop and fix Task 4 before going on.
- [ ] **Step 3: Check against the game** (FM running, a copy of the live database; the commands are for the user's machine): `cargo run --release -p fm-cli -- scan --help` to find the database option; scan the loaded save into a copy of `fm-companion.db`; `cargo run --release -p fm-cli -- db --sql "SELECT save_id, manager_name, save_name FROM save"` — Expected: the one existing save now has its `save_name` (e.g. "Test G - Liverpool"), its lists and notes unchanged. Load the other save and scan the same copy — Expected: a second row with that save name. Report what was and was not run.
- [ ] **Step 4: Write the docs:** a `save.name` row in `docs/verification.md` (Verified 2026-11-17: Aveley "G Infamous - Journey", unchanged after saving; Liverpool "Test G - Liverpool"; the string is rebuilt on a save so the pointer moves) and a short "how it was found" note (a dump-and-diff of single-instance objects found no ID; a memory string search for `.fm` found the path); in `docs/backlog.md` the checks not yet done (a second career with the same manager name; what a rename or "Save as" does to the field).
- [ ] **Step 5: Remove the spike:** delete `career_id.rs`, restore `main.rs`; `git status` shows neither.
- [ ] **Step 6: Run** `cargo test --workspace` and, from PowerShell in `app/`, `npm test` — Expected: all pass. Commit the named files — "Docs and real-data check for save identity". Push the branch and open the pull request only if the user asks.
