---
name: save-file-probing
description: Workflow for inspecting and decoding Football Manager .fm save files (tactics, formations, roles, picked XI, cloud saves) in crates/fm-save, keeping format constants in layouts/ and locking behavior with fixture tests. Use when working on save-file parsing or Milestone 4 tactic decoding.
---

# Probing & Decoding FM `.fm` Save Files

All save-file inspection is strictly read-only. Never modify the user's original `.fm` save files — always copy a save to a temporary path before inspecting or running experiments.

## 1. Check Existing Docs & Code First

- `docs/tactics.md` — known `.fm` save structure, tactic decoding progress, and open questions (roles, active tactic, out-of-possession shape, cloud saves).
- `docs/backlog.md` — Milestone 4 deferred items and caveats for `fm-save`.
- `crates/fm-save/src/lib.rs` — decompression and save-file parser.
- `crates/fm-save/src/fixtures.rs` and `crates/fm-save/tests/tactic.rs` — synthetic fixture builders and parser tests.
- `layouts/fm27-*.json` — layout-driven format constants.

## 2. Controlled Inspection Workflow

1. Copy the target `.fm` save (or Xbox Connected Storage file under `SystemAppData\wgs` for Cloud saves) to a working copy outside the game's saves folder.
2. For unknown bytes (e.g., tactic role IDs, active tactic flags, localized length-prefixed strings), run a **controlled A/B experiment**: make one minimal change in FM, save a second copy, and diff the decompressed payloads.
3. Keep all format constants (headers, markers, slot tables, field offsets) in `layouts/*.json` rather than hardcoding magic numbers in Rust.
4. Handle edge cases explicitly:
   - Missing or unreadable saves (return a clear reason, never fail the whole scan).
   - Non-ASCII / accented tactic names (prefer exact length-prefixed reads over ASCII scanning).
   - Redirected `Documents` folders and `FM_GAMES` overrides.
   - Skip redundant decompression when file size and mtime match the stored read.

## 3. Lock In Tests & Documentation

1. Add minimal synthetic test cases in `crates/fm-save/src/fixtures.rs` and `crates/fm-save/tests/tactic.rs` (do not commit raw `.fm` save files to the repo).
2. If scan-level integration changed, add coverage in `crates/fm-scan` / `crates/fm-store`.
3. Run tests:
   ```powershell
   cargo test -p fm-save
   cargo test --workspace
   ```
4. Record findings, controlled-experiment evidence, and any remaining unknowns in `docs/tactics.md` and `docs/verification.md`.
