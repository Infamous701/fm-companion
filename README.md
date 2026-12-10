# FM companion

Website (downloads, features, FAQ): <https://fmcompanion.pages.dev>. Bug reports and feature requests:
[this repo's issues](https://github.com/Infamous701/fm-companion/issues/new/choose).

A local desktop companion for Football Manager. It reads the running game's database from
memory (read-only) into SQLite, and a desktop UI searches, filters and compares players, staff
and clubs. Windows first, Mac later.

Status: milestones 1 (Windows scanner), 2 (desktop app), 4 (squad depth, tactic analysis & growth forecasting), and 6 (club finances & facilities) are built for FM27 (27.0 to 27.2; SQLite schema v36). Milestones 3 (macOS, `docs/macos.md`) and 5 ("Open in FM") are parked. See `docs/design.md` for architecture, `docs/backlog.md` for open items, and `docs/release-plan.md` for the public release checklist.

## Credits

The memory offsets in `layouts/` come from:

- **FMSuperScout** (MIT licence), <https://github.com/mavarobli/FMSuperScout>, `core/Fields.cs`.
- **tdg6661**, whose Cheat Engine tables FMSuperScout's offsets credit.

The FM27 offsets used have been checked against a running game; what was checked, and how, is in
`docs/verification.md`; every field read, with its offset and whether it is checked, is listed in
`docs/fields.md` (generated from the layouts). The scanner code here is new Rust code; no encoded Cheat Engine script was
decoded or decompiled.

The base list of each role's key and preferable attributes (`roles/fm27.json`) comes from:

- **edgardavids8**, "FM26: Important Attributes for Every Role", on **sortitoutsi.net** (content
  75078, 2025-11-08). The FM27 lists were then checked against the game's own profile screens.

## Build

```
cargo build --workspace
cargo test --workspace
```

## Licence

MIT; see `LICENSE`. The licences of the open-source software built into the app are in
`app/src-tauri/THIRD-PARTY-NOTICES.txt` (shown in the app under Settings > Help & About; rebuilt by
`node scripts/third-party-notices.mjs`, and by every release build). The game data this app reads belongs to Sports Interactive; FM Companion is a fan-made
tool, not affiliated with Sports Interactive or SEGA.
