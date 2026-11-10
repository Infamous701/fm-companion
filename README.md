# FM companion

A local desktop companion for Football Manager. It reads the running game's database from
memory (read-only) into SQLite, and a desktop UI searches, filters and compares players, staff
and clubs. Windows first, Mac later.

Status: milestone 1 in progress (Windows scanner). See `docs/design.md` for the architecture and
build order.

## Credits

The memory offsets in `layouts/` come from:

- **FMSuperScout** (MIT licence), <https://github.com/mavarobli/FMSuperScout>, `core/Fields.cs`.
- **tdg6661**, whose Cheat Engine tables FMSuperScout's offsets credit.

This project has not yet verified those offsets against a running game. The scanner code here is
new Rust code; no encoded Cheat Engine script was decoded or decompiled.

## Build

```
cargo build --workspace
cargo test --workspace
```
