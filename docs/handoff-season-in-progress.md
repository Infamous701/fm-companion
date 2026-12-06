# Handoff: read the season in progress from memory (2026-12-06)

For an agent continuing this work (e.g. Antigravity). Read `CLAUDE.md` first: its Rules and Working agreement bind
you (read-only scanner, no offsets in Rust code, failed scan leaves the database unchanged, report what was and was
not verified, start-screen tip check, screenshots after UI changes).

## State

- Branch `claude/season-stats`, 12 commits ahead of `origin` (not pushed; push only when the user says so).
  Working tree clean at the time of writing.
- Research is done; the build is not started. Full findings: `docs/season-stats.md` (sections "Fourth pass" and
  "Found (fifth pass)"). Backlog entry: `docs/backlog.md` (search "season in progress").
- FM27 27.1.1.0 is running (Aveley save, game date 2030-09-01), minimized. Navigate only if the user agrees; never
  press Continue, change anything or save.

## The problem

The app's season statistics (schema v30, `player_season_stats`; Top Performers on the Squad Overview; Players
fields `season_*` / `last_*`) come from the game's file `player_stats_hist_dt.cmt` (`fm-scan` / `fm-sync`
`season_stats.rs`). That file does not hold the season in progress (nothing for 2030/31), so mid-season the current
season is empty and Top Performers falls back to last season.

## What was found

The season in progress, for every player, competitive matches only, is in memory:

- `.?AVGAME_COMP_STATS@@`: 513 objects, 0x1318 bytes, one per competition and season.
  - `+0x7B8` pointer -> the `COMP` object; the competition id is the u32 at `COMP + 0xC` (equals
    `competition.competition_uid` in the database: League Two 14, EFL Cup 1301427, EFL Trophy 1301429).
  - `+0x125C` u32: `0xFFFFFFFF` = an archived (finished) season; anything else = the season in progress. 25
    competitions have both objects; the rest only one.
  - `+0x1278` vector (`begin`, `end` u64) of pointers to player records, 172 (0xAC) bytes each.
- Player record (offsets from the pointed-to address):

| Offset | Type | Field | Checked |
|---|---|---|---|
| +0x00 | u32 | player short id (`object.short_id`, person part + 0x8) | game |
| +0x04 | u32 | team short id (Aveley first team 7842) | game |
| +0x08 | u16 | sum of match ratings x 10 | game |
| +0x0A | u8 | appearances | game |
| +0x0B | u8 | rated appearances (rating = sum / (rated x 10)) | game |
| +0x0C | u8 | goals | game |
| +0x18 | f32 | xG | game |
| +0x1C | f32 | xA | game |
| +0x34 | u32 | minutes | game |
| +0x38 / +0x3A | u16 | probably passes attempted / completed | no |
| +0x46 | u16 | fouls committed | file 94% |
| +0x48 | u16 | fouls suffered | file 94% |
| +0x95 | u8 | appearances as a substitute (starts = apps - subs) | game |
| +0x9A | u8 | assists | game |
| +0x9F | u8 | yellow cards | game |
| +0xA0 | u8 | red cards | file 99.9% |
| +0xA1 | u8 | player of the match | game |

"game": matched the in-game Season stats card for 5 players (Stuttle, Rose, Brown of Aveley; David Kamara, FC
Halifax; Sean Smith, Rochdale). "file": the archived 2029/30 League Two object against the statistics file (755
players). Not in memory: friendlies (the non-competitive line) and seasons before the one just archived.

Research command that dumps it (about 10 s, FM running):

```
cargo run --release -p fm-cli -- probe --class .?AVGAME_COMP_STATS@@ --bytes-out comp.csv --list-at 0x1278 --key 0x7B8>0xC --len 172
```

(CSV: `address,key,element,bytes`; key = competition id.) The `+0x125C` flag is in the object itself
(`--bytes-out` without `--list-at`, `--len 4888`).

Things that do NOT work (do not repeat): `GAME_MATCH_PLAYER_STATS` / `GAME_MATCH_STATS` are a cache of about the
last two weeks of matches; the per-competition 0xC0 blocks seen after opening a profile are a screen cache.

## The build (suggested plan; follow the skills `scan-to-store-wiring` and `schema-migration`)

1. **Layout** (`layouts/fm27-27.0.json`; 27.1 extends it): add `class_names.comp_stats`
   (`.?AVGAME_COMP_STATS@@`) and a section, e.g. `comp_stats` { `comp` 0x7B8 pointer, `comp_id` 0xC on COMP,
   `archived` 0x125C u32, `players` 0x1278 vector, `record_size` 0xAC } and `comp_stats_record` with the fields
   above, unchecked ones in `unverified_keys`. Add the `fm-layout` accessors. No offsets in Rust.
2. **fm-scan**: a reader (e.g. in `season_stats.rs` or a new `comp_stats.rs`) that finds every instance of the class
   (the same class-instance search `probe --class` uses, see `crates/fm-cli/src/probe.rs`), skips archived ones,
   follows the vector and decodes records into the same `SeasonRecord` shape the file path produces (kind 1 league /
   2 cup: decide from the competition's type; check how the file path's `kind` is used and what the DB already knows
   about a competition). Every read through `ProcessMemory`, failures handled. Unit tests on `fm-memory::fake`.
3. **fm-sync** (`season_stats.rs`, `scan.rs`): map short id -> player uid (person part + 0x8, layout
   `object.short_id`) and team short id -> club; take the current season from memory, earlier seasons from the file
   as now; the current season's non-competitive line stays from the file if present, otherwise none. Season start
   year = the season of the scan's game date (a season starts in July; `first_season` exists). Calendar-year
   leagues (season = calendar year) need a decision: look at how the file path labels them.
4. **Store**: `player_season_stats` (v30) may already fit; add columns only if needed (xG/xA, minutes and
   fouls are new; schema is at v32, next migration 033). Keep the write in the scan's single transaction.
5. **Bindings and UI**: if store types change, `UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings`
   (use `CARGO_TARGET_DIR=target\bindings-check` if the user's `target\debug\fm-app.exe` is running). Top Performers
   should then use the season in progress; check `lib/overview.ts` and its tests.
6. **Verify against the game**: scan into a copy (`fm-cli scan --db <copy>`), then compare with the five players
   above (their numbers are in `docs/season-stats.md`). Then `cargo test --workspace`, `npm test` (from
   PowerShell, not Git Bash), `npm run build`, a UI screenshot check per `windows-ui-check` on a scratch database.
7. Update `docs/season-stats.md` ("In the app"), `docs/backlog.md`, `CLAUDE.md` (the v30 description and
   Top Performers), `docs/verification.md`; consider a start-screen tip (`app/src/lib/tips.ts`).

## Conventions to keep

- Commits end with the attribution line the session gives (previous: `Co-Authored-By: Claude Opus 5.5
  <noreply@anthropic.com>`); use the line your own tool requires.
- Edit files with UTF-8-safe tools (PowerShell `Set-Content` mangled en dashes before; use Node or the editor).
- Stop only processes you started; never use the root `fm-companion.db` for UI checks.
