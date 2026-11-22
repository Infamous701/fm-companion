---
name: schema-migration
description: Checklist for adding a new SQLite schema migration in fm-companion, keeping fm-store, tests, TypeScript bindings, and benchmarks in sync. Use when adding or modifying tables, columns, or indexes in db/.
---

# Adding a SQLite Schema Migration

Current schema version is 15 (`db/migrations/015_squad_tactic.sql`). Follow every step when changing the database schema.

## 1. Author the Migration

1. Check the highest numbered file in `db/migrations/` and create the next sequential file (e.g., `db/migrations/016_<short_name>.sql`).
2. Keep `db/schema.sql` aligned if it reflects the baseline/current structure, and register the new migration in `crates/fm-store` where migrations are embedded and applied.
3. Ensure upgrades from earlier schema versions are idempotent/safe on existing `fm-companion.db` files (handle existing rows with sensible defaults or backfill queries).

## 2. Update `fm-store` Read & Write Paths

- Update write paths (`crates/fm-store/src/write.rs` or feature modules) so a failed or partial scan still rolls back cleanly in one transaction.
- Update read paths (`query.rs`, `profile.rs`, `squad.rs`, `options.rs`, `user.rs`, etc.). Remember: all filters and sort columns must be whitelisted in Rust, never built from raw UI SQL.

## 3. Update Tests & Bindings

1. Add or update migration tests in `crates/fm-store/tests/migration.rs` verifying upgrade from the previous version to the new version.
2. Run the Rust test suite:
   ```powershell
   cargo test --workspace
   ```
3. If any `ts-rs` exported Rust struct changed, regenerate `app/src/bindings.ts`:
   ```powershell
   $env:UPDATE_BINDINGS="1"; cargo test -p fm-app --test bindings
   ```
4. From `app/` (in PowerShell/cmd, not Git Bash), run:
   ```powershell
   npm test
   npm run build
   ```

## 4. Check Real-DB Performance (When Query/Index/Write Volume Changes)

Run the ignored release benchmarks against real data (using `--release`):

```powershell
cargo test -p fm-store --release --test size -- --ignored --nocapture
cargo test -p fm-store --release --test real_db -- --ignored --nocapture
```
