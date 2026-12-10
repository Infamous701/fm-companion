---
name: scan-to-store-wiring
description: End-to-end checklist for wiring a discovered Football Manager field from layouts/*.json through fm-layout, fm-scan (with fake-memory tests), and fm-store (migrations, transactional writes, whitelisted queries, and release benchmarks). Use after discovering an offset with field-probing.
---

# Wiring a Scanned Field (`layouts/` -> `fm-scan` -> `fm-store`)

Use this checklist after discovering and verifying a game field with `field-probing`, before wiring it into the UI with `tauri-command-wiring`.

## 1. Layout & Model (`layouts/` -> `crates/fm-layout`)

1. Add the field offset or rule to `layouts/fm27-*.json` (never hardcode offsets in Rust).
   - Keep it in `unverified_keys` until verified against multiple real in-game profiles.
   - Regenerate `docs/fields.md` with `node scripts/fields-doc.mjs` (also after a migration adds the column; CI checks it).
2. Update the typed layout struct in `crates/fm-layout` with sensible defaults/optionality so older layout files still parse cleanly.

## 2. Scanner & Fake-Memory Tests (`crates/fm-scan`)

1. Read the field through the `fm-memory` trait (every read must handle failure gracefully — never dereference raw addresses).
2. Add or extend unit tests in `crates/fm-scan` using `fm-memory::fake` to test normal values, null pointers, and out-of-range/missing data without a live FM process.
3. Run scanner tests:
   ```powershell
   cargo test -p fm-layout -p fm-memory -p fm-scan
   ```

## 3. Storage & Benchmarks (`db/` -> `crates/fm-store`)

1. Follow the `schema-migration` skill to add the next numbered migration in `db/migrations/`, keep `db/schema.sql` aligned, and add upgrade coverage in `crates/fm-store/tests/migration.rs`.
2. Update transactional scan write paths in `crates/fm-store` so a partial or failed scan rolls back completely.
3. Expose the field in read queries (`query.rs`, `profile.rs`, etc.) using explicit Rust whitelists for any new filter or sort column.
4. Run full workspace tests and, if the field adds large tables/indexes or per-player rows, check `--release` real-DB performance:
   ```powershell
   cargo test --workspace
   cargo test -p fm-store --release --test size -- --ignored --nocapture
   cargo test -p fm-store --release --test real_db -- --ignored --nocapture
   ```

## 4. Live Verification Against FM (Safe DB Copy)

Never scan into the root `fm-companion.db` while testing:

```powershell
Copy-Item fm-companion.db test-copy.db
cargo run --release -p fm-cli -- scan --db test-copy.db
cargo run --release -p fm-cli -- db --db test-copy.db --uid <n>
```

Verify decoded values against in-game screens (including edge cases like free agents, youth, women's teams, or national teams), remove the key from `unverified_keys` once confirmed, and log the evidence in `docs/verification.md`.
