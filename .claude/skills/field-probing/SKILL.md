---
name: field-probing
description: Clean-room workflow for discovering and verifying new Football Manager memory fields using fm-cli probe, find-value, and raw-attributes, then recording offsets in layouts/ and docs/verification.md. Use when reverse-engineering or verifying game fields.
---

# Probing & Verifying FM Memory Fields

All memory inspection is strictly read-only. Never write to game memory, never inject into the game, and never decode or decompile encoded Cheat Engine table scripts.

## 1. Check Existing References First

- `docs/field-map.xlsx`, if present: a local extraction of tdg6661's FMCET Cheat Engine table (known vs. unmapped game fields). Not published and git-ignored; never commit it. Without it, start from the layouts and `docs/verification.md`.
- `layouts/fm27-*.json` — existing offsets, `class_names` (MSVC RTTI), `abi`, `verified`, and `unverified_keys`.
- `docs/verification.md` — what has already been verified against the game.
- Published clean-room reference: FMSuperScout (`core/Fields.cs`, MIT).

## 2. Inspect Live Objects with `fm-cli`

Always use `--release` against the running game:

```powershell
# Dump an object's memory slot-by-slot (highlights strings and pointers)
cargo run --release -p fm-cli -- probe --uid <n>

# Search for a specific known value (e.g., an in-game date)
cargo run --release -p fm-cli -- find-value ...

# Decode players or staff to compare against in-game profile screens
cargo run --release -p fm-cli -- players --name "<name>"
cargo run --release -p fm-cli -- staff --name "<name>"

# Export raw 0-100 attributes for research/model fitting
cargo run --release -p fm-cli -- raw-attributes ...
```

## 3. Add the Offset as Data

1. Add the discovered offset to the layout JSON in `layouts/` — never hardcode offsets in Rust.
2. Keep the new key in `unverified_keys` until it has been checked against multiple real in-game profiles (including edge cases like free agents, youth/B-team, women's teams, or national teams as applicable).
3. Add a unit test in `crates/fm-scan` using fake memory (`fm-memory::fake`) to lock in the decoding logic.
4. Document what was checked, how it was checked, and any remaining caveats in `docs/verification.md`.
5. Regenerate the fields list: `node scripts/fields-doc.mjs` (CI fails when `docs/fields.md` is stale).
