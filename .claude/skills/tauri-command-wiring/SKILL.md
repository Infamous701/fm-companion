---
name: tauri-command-wiring
description: End-to-end checklist for adding or changing a Tauri command and wiring it into the React + TypeScript UI in fm-companion. Use when adding new backend queries, commands, or user-facing UI features.
---

# Wiring a New Feature End-to-End (Rust -> Tauri -> React)

Follow this checklist whenever adding or modifying a command between `fm-store`, `app/src-tauri`, and `app/src`.

## 1. Backend (`crates/fm-store` -> `app/src-tauri`)

1. Implement the pure query/logic and unit tests in `crates/fm-store/src/`.
   - Filters/sorts must be whitelisted in Rust.
   - Derive `ts_rs::TS` on any request/response structs exposed to the UI.
2. Expose the Tauri command in `app/src-tauri/src/lib.rs` and register it in `tauri::generate_handler![...]`.
3. Regenerate TypeScript bindings (never hand-edit `app/src/bindings.ts`):
   ```powershell
   $env:UPDATE_BINDINGS="1"; cargo test -p fm-app --test bindings
   ```

## 2. Frontend (`app/src`)

1. Keep pure logic (formatting, filtering, sorting, state transforms) in `app/src/lib/*.ts` with matching `*.test.ts` unit tests.
2. Follow UI conventions:
   - Import Lucide icons **only** via `app/src/components/Icons.tsx`.
   - Use pointer events (`app/src/lib/pointerDrag.ts`) instead of HTML5 drag-and-drop.
   - Keep all colors inside CSS tokens in `app/src/styles.css` (verified by `app/src/lib/themeCss.test.ts`).
3. Check `app/src/lib/tips.ts`:
   - If the feature introduces a shortcut, gesture, setting, or screen-specific behaviour a user could miss, add a one-sentence tip ending in a full stop.
   - Reword or remove outdated tips if behaviour changed.
   - Mention in your final summary which tip was added, or why none was needed.

## 3. Verify

Run from PowerShell or `cmd.exe` (not Git Bash):

```powershell
cargo test --workspace
cd app
npm test
npm run build
```

If the change is visual or interactive, verify it in the real Tauri window using the `windows-ui-check` skill against a copy of `fm-companion.db`.
