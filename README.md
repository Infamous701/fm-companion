# FM companion

A local desktop companion for Football Manager. It reads the running game's database from
memory (read-only) into SQLite, and a desktop UI searches, filters and compares players, staff
and clubs. Windows first, Mac later.

Status: milestone 1 (the Windows scanner) is done; milestone 2 (the desktop app) is under way. See
`docs/design.md` for the architecture and build order.

## Credits

The memory offsets in `layouts/` come from:

- **FMSuperScout** (MIT licence), <https://github.com/mavarobli/FMSuperScout>, `core/Fields.cs`.
- **tdg6661**, whose Cheat Engine tables FMSuperScout's offsets credit.

The FM27 offsets used have been checked against a running game; what was checked, and how, is in
`docs/verification.md`. The scanner code here is new Rust code; no encoded Cheat Engine script was
decoded or decompiled.

The base list of each role's key and preferable attributes (`roles/fm27.json`) comes from:

- **edgardavids8**, "FM26: Important Attributes for Every Role", on **sortitoutsi.net** (content
  75078, 2025-11-08). The FM27 lists were then checked against the game's own profile screens.

## Build

```
cargo build --workspace
cargo test --workspace
```
