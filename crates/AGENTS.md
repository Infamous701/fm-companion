# Rust Workspace Rules (`crates/`)

These rules apply when working on `fm-layout`, `fm-memory`, `fm-save`, `fm-scan`, `fm-store`, `fm-sync`, or `fm-cli`.

- **No hardcoded offsets**: All struct/field offsets, RTTI class names, ABI rules, and save-file format constants belong in `layouts/*.json`, never in Rust source.
- **Trait-backed memory access**: Keep `fm-memory` behind its trait so `fm-scan` tests run against fake memory images without a live FM process.
- **Whitelisted SQL queries**: Filters and sorts in `fm-store` are built in Rust from explicit whitelists. Never accept raw SQL fragments from the UI.
- **SQLite migrations**:
  - Add numbered migrations in `db/migrations/` (next is `024_*.sql`), keep `db/schema.sql` aligned, and add coverage in `crates/fm-store/tests/migration.rs`.
  - Keep scan writes transactional so a failed or partial scan leaves the database untouched.
- **TypeScript bindings**: Any change to a `ts-rs` exported type in `fm-store` requires regenerating `app/src/bindings.ts` via `UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings` (in PowerShell: `$env:UPDATE_BINDINGS="1"; cargo test -p fm-app --test bindings`).
- **Performance checks**: Use `--release` when running ignored benchmarks against real data:
  - `cargo test -p fm-store --release --test size -- --ignored --nocapture`
  - `cargo test -p fm-store --release --test real_db -- --ignored --nocapture`
