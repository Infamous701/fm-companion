# Desktop App Rules (`app/`)

These rules apply when working on the React + TypeScript frontend (`app/src/`) or the Tauri 2 shell (`app/src-tauri/`).

- **Generated bindings**: Never hand-edit `app/src/bindings.ts`. After changing any `ts-rs` type in `fm-store` or `fm-app`, regenerate it with:
  ```powershell
  $env:UPDATE_BINDINGS="1"; cargo test -p fm-app --test bindings
  ```
- **Icons**: `app/src/components/Icons.tsx` is the only file allowed to import from `lucide-react`. Add new icon exports there instead of importing `lucide-react` directly in views/components.
- **Drag and drop**: Use pointer events (`app/src/lib/pointerDrag.ts`), never HTML5 drag-and-drop (the Tauri WebView2 window does not pass HTML5 DnD through reliably).
- **Theme tokens**: All colors must use CSS tokens defined in `app/src/styles/tokens.css`. Run `npm test` (specifically `src/lib/themeCss.test.ts`) after styling changes to verify every theme remains complete and readable.
- **Running `npm test` on Windows**: Run `npm test` from PowerShell or `cmd.exe`, **not** Git Bash (`/d/...` paths cause Vitest to fail with `Cannot read properties of undefined (reading 'config')`).
- **Start-screen tips**: Check `app/src/lib/tips.ts` on every user-facing feature change (one sentence, ending in a full stop, describing what to do and where).
- **Testing against real data**: Point `FM_DB` at a copy of `fm-companion.db` when driving the app interactively or via CDP, since shortlists, notes, and settings write to the database.
