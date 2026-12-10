---
name: game-update-check
description: Safe step-by-step runbook for verifying and updating FM Companion after a Football Manager game patch or version update. Use when FM27 updates, when the app shows the amber "New game version" layout warning, or when adding a new layout file.
---

# Football Manager Update & Layout Check

Never scan into the live `fm-companion.db` right after a game patch. Follow this sequence with FM running and a save loaded.

## 1. Run Diagnostics (Read-Only)

Build release `fm-cli` (debug scans are ~20x slower) and check module version, RTTI recognition, and pointer counts:

```powershell
cargo run --release -p fm-cli -- diagnose
```

Record the reported `game_plugin.dll` file version and whether an exact layout matched.

## 2. Scan into a Scratch Copy

Scan into a separate database file so the real `fm-companion.db` stays untouched:

```powershell
$copy = Join-Path $env:TEMP "fmc-patch-check.db"
Remove-Item -ErrorAction SilentlyContinue $copy, "$copy-wal", "$copy-shm"
cargo run --release -p fm-cli -- scan --db $copy
```

## 3. Compare Against the Previous Scan

Compare counts and sample records between `fm-companion.db` and `$copy` using `fm-cli db --sql` (read-only):

- Check row counts across `player`, `staff`, `club`, `national_team`, `national_squad`, `national_staff`, `player_role`, and `squad_tactic`.
- Spot-check several known UIDs (`fm-cli db --uid <n>`) against both databases and against the running game's profile screens.
- Check `save.save_name`, `save.cloud`, and `scan.game_date`.

## 4. If Offsets Shifted

- Use `fm-cli probe --uid <n>` and `fm-cli find-value` to locate shifted fields (see the `field-probing` skill).
- Update only the layout JSON under `layouts/` — never hardcode offsets in Rust.
- Run `cargo test -p fm-layout` to validate the layout file schema and merge logic.

## 5. Finalise

1. Add or update the exact-match layout file in `layouts/` (e.g., `layouts/fm27-<ver>.json`) with a clear `source` note describing how it was checked.
2. Record what was verified (and anything left unverified) in `docs/verification.md`.
3. Regenerate the fields list: `node scripts/fields-doc.mjs` (CI fails when `docs/fields.md` is stale).
4. Only after verification passes, run a normal scan into `fm-companion.db`.
