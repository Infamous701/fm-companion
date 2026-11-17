# Save identity: Cloud and Local flag, Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (the user chose Native). Steps use checkbox syntax.

**Goal:** Tell two careers with the same save name apart by the game's Cloud/Local flag.

**Spec:** `docs/superpowers/specs/2026-11-17-save-identity-design.md`, section "Addendum, 2026-11-17: Cloud and Local saves". Builds on `docs/superpowers/plans/2026-11-17-save-identity.md` (already built on this branch).

## Global Constraints
- Same as the first plan: read-only scanner, no offsets in Rust code (`0x78` only in the layout file), a failed scan or migration leaves the database unchanged, stage files by name (the repo root holds `fm-companion.db.bak-20261117*`).
- The migration edit is in place in `db/migrations/011_save_name.sql`: version 11 has not shipped.
- After a change to a `fm-store` type: `UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings`. Run `npm test` from PowerShell.

## Review Focus
- Same name, flags differing: two saves, each found again by its own flag (Task 3).
- A scan whose flag cannot be read, on a database holding both a Cloud and a Local save of that name: uses the newest one, changes neither flag (Task 3).
- A flag value other than 0 or 1: unknown with a problem, not read as Cloud (Task 2).
- The unique index lets (name, NULL), (name, 0), (name, 1) coexist and rejects a repeat, ignoring case (Task 3).

### Task 1: Layout `save.cloud`
**Files:** `layouts/fm27-27.0.json`, `crates/fm-layout/tests/layouts.rs`
- [ ] Test `fm27_names_the_cloud_flag`: `field("save","cloud")` has offset `0x78`, type `FieldType::U32`, `verified`, class `.?AVSAVE_SYSTEM@@`. Run: FAIL.
- [ ] Add the field to the `save` section. Run `cargo test -p fm-layout`: PASS. Commit.

### Task 2: Reader returns the flag
**Files:** `crates/fm-scan/src/save_name.rs`
**Produces:** `SaveName { name: Option<String>, cloud: Option<bool>, problems: Vec<String> }`.
- [ ] Tests (fake memory; the fixture writes a u32 at object + the layout's `cloud` offset): `reads_a_cloud_save` (1 -> `Some(true)`), `reads_a_local_save` (0 -> `Some(false)`), `any_other_flag_value_is_unknown_with_a_problem` (2 -> `None`, problem mentions `save.cloud`), `a_layout_without_the_cloud_field_leaves_the_flag_unknown_without_a_problem`. The existing tests keep passing. Run: FAIL.
- [ ] `read_save_name` handles the fields `name` (string) and `cloud` (u32; 0 or 1), still reporting any other field name as unknown. Run `cargo test -p fm-scan`: PASS. Commit.

### Task 3: Store identity is (name, flag)
**Files:** `db/migrations/011_save_name.sql`, `crates/fm-store/src/data.rs` (`ScanData.save_cloud: Option<bool>`), `crates/fm-store/src/write.rs` (`resolve_save`), `crates/fm-store/src/profile.rs` (`ScanInfo.cloud: Option<bool>`, summary query), `crates/fm-store/tests/{store,migration,common/mod,size}.rs`
- [ ] Migration test: `cloud` column exists; `('A', 0)` and `('A', 1)` and `('A', NULL)` insert; `('a', 0)` is rejected. Store tests (all with `named_in(name, cloud)` helper): `the_same_save_name_in_cloud_and_local_is_two_saves`; `an_unknown_flag_uses_the_newest_save_with_that_name_and_changes_neither_flag`; `a_known_flag_completes_a_save_scanned_without_one`; `adoption_gives_the_save_its_flag_too`; `summary_reports_the_cloud_flag`. Run: FAIL.
- [ ] Add `cloud INTEGER` and the index `(save_name COLLATE NOCASE, COALESCE(cloud, -1)) WHERE save_name IS NOT NULL` to the migration SQL; implement the rule in the spec; `ScanData.save_cloud`; `ScanInfo.cloud`. Regenerate bindings. Run `cargo test --workspace`: PASS. Commit.

### Task 4: Show it, wire it
**Files:** `app/src/lib/saveLabel.ts` (+ test), `app/src/views/Summary.tsx`, `crates/fm-sync/src/scan.rs`, `crates/fm-cli/src/db.rs`
**Produces:** `saveStorage(scan: { cloud: boolean | null }): "Cloud" | "Local" | null`.
- [ ] Tests for `saveStorage` (true/false/null). Run: FAIL. Implement; the summary heading shows the storage muted beside the save name. `run_scan` sets `data.save_cloud` from the reader and prints it in the `save name` line; `fm-cli db` prints it. `cargo test --workspace`, `npm test`, `npm run build`: PASS. Commit.

### Task 5: Docs and game check
- [ ] `docs/verification.md` (`save.cloud` row with the four saves), `docs/design.md` bullet, `CLAUDE.md`, `docs/backlog.md` (move between Cloud and Local = new save). Re-run `migrates_the_real_backup`.
- [ ] Game check on a fresh copy of the version 10 backup: scan Liverpool (Cloud), then PSG Local, then PSG Cloud: three saves, two with the name "Test G - PSG" and different flags. Report what was run.
- [ ] Fresh reviewer on the range `3be57c0..HEAD`; fix Critical/Important with tests first. Push.
