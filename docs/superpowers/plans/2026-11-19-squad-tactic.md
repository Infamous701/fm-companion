# Squad step 3: your tactic's shape, read from the save — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans (inline). Steps use checkbox (`- [ ]`) syntax.

**Goal:** The Squad screen uses the formation of the user's tactic, read from their Local save file, with a
**Your tactic | Best fit** switch; best fit stays as the fallback.

**Architecture:** A new crate `fm-save` reads a save file (zstd frames, streamed) and returns the in-possession
positions of the first saved tactic. The file format constants live in the layout file (`save_file` block), not in
Rust. `fm-sync` calls it after the memory scan and stores the result in a new table `squad_tactic`; a failed read never
fails the scan. `fm-store::squad` can take the tactic's positions as its shape. The UI shows the switch.

**Tech Stack:** Rust (ruzstd, serde_json, rusqlite), React + TypeScript.

**Spec:** `docs/superpowers/specs/2026-11-19-milestone-4-squad-design.md` (build step 3); research in `docs/tactics.md`.

## Facts from the research (`docs/tactics.md`)

- A save is `02 01 'fmf.'` + header, then zstd frames (magic `28 b5 2f fd`). 208 MB / 1.26 GB decompressed for the
  PSG / Journey saves; decoding takes 0.7 s / 4.6 s with `ruzstd`.
- A tactic is a run of **22 slot records**, 11 slots x (in possession, out of possession). A record starts
  `44 00 02`, then a `u16` position (one bit), a side byte, `00 00 01 01`, a role byte, ... Records are 0x20-0xB0 bytes
  apart. The first record's `44` is the last letter of the 5-letter style code (`TNOCD`, `TUORD`): do not key on it.
- Position bits: `GK SW DR DL DC WBR WBL DM MR ML MC AMR AML AMC ST` (bit 0 to 14). Checked on two saves; ST and AMC
  by moving a player in the game, the rest by matching the shape of the user's tactics (4-3-3, 5-2-3, 4-3-3 in a
  second career).
- The save holds three tactics, twice. The first record run in the file is the tactic in the user's (only) tactic
  list entry; the user has no tactic slots (2026-11-19). Roles (the byte) are **not** read.
- The name: the printable text before the `22 64` marker that precedes the style name.
- Local saves: `Documents\Sports Interactive\Football Manager NN\games\<save name>.fm` (also under OneDrive).
  Cloud saves (Xbox Connected Storage) are not read: the scan says so.

## Global Constraints

- Branch `claude/squad-best-xi`. Never write to a save file: open read-only, read bytes.
- No format constants in Rust: marker bytes, position order, counts come from the layout's `save_file` block.
- A scan that cannot read the save still succeeds; the tactic row keeps its last good value and records a note.
- SW is not a position players are rated at; a tactic's SW slot is treated as DC.
- `UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings` after Rust type changes; `npm test` from PowerShell.

## Review Focus

1. A save with no tactic record, a truncated file, a file that is not zstd: `read_tactic` returns an error or `None`,
   never panics or hangs (Task 2).
2. A run of 22 records that is not a tactic (random bytes): rejected by the validity checks (one GK in possession,
   single-bit positions, gaps) (Task 2).
3. A save name with characters that are not valid in a file name, or a missing file: a note, not an error (Task 4).
4. A Cloud save or a layout without `save_file`: best fit, with the reason shown (Tasks 3-5).
5. The scan's database is unchanged when the tactic step fails (Task 4).

---

### Task 1: the format block in the layout

**Files:** Modify `layouts/fm27-27.0.json` (27.1 extends it), `crates/fm-layout/src/lib.rs`; Test in
`crates/fm-layout/src/lib.rs` tests.

**Interfaces (produces):** `Layout::save_file: Option<serde_json::Value>` (the raw `save_file` object, notes removed),
`pub fn save_file(&self) -> Option<&Value>`. The block:
```json
"save_file": {
  "_note": "...",
  "tactic": {
    "record_marker": "44 00 02",
    "slots": 11, "records_per_slot": 2,
    "max_record_gap": 1024,
    "position_bits": ["GK","SW","DR","DL","DC","WBR","WBL","DM","MR","ML","MC","AMR","AML","AMC","ST"],
    "name_marker": "22 64"
  }
}
```

- [ ] Failing test: a layout JSON with a `save_file` block loads and `save_file()` returns it; one without returns `None`;
  the block is not mistaken for a memory section (`sections` has no `save_file`).
- [ ] Implement: a `"save_file"` arm in `build_layout`. Add the block to `fm27-27.0.json` with a `_note` (evidence).
- [ ] `cargo test -p fm-layout` and the real layouts load (`cargo test -p fm-layout`, `fm-cli diagnose` not needed).
- [ ] Commit.

### Task 2: the `fm-save` crate

**Files:** Create `crates/fm-save/Cargo.toml`, `crates/fm-save/src/lib.rs`; add to the workspace `Cargo.toml`;
Test `crates/fm-save/tests/tactic.rs`.

**Interfaces (produces):**
- `pub struct TacticFormat` (serde `Deserialize`, from the layout's `save_file.tactic`) and
  `TacticFormat::from_layout(&Layout) -> Option<TacticFormat>`.
- `pub struct SaveTactic { pub name: String, pub positions: Vec<String> }` — 11 in-possession positions, goalkeeper
  first when present, as stored (SW kept; the store maps it).
- `pub fn read_tactic(path: &Path, fmt: &TacticFormat) -> Result<Option<SaveTactic>, SaveError>`: streams the frames of
  the file, searches each (with the tail of the previous one) for the first valid run, `Ok(None)` when none.
- `pub fn find_tactic(data: &[u8], fmt: &TacticFormat) -> Option<SaveTactic>` (pure, for tests).
- `pub fn save_path(games_dir: &Path, save_name: &str) -> Option<PathBuf>`: `<games_dir>/<name>.fm`; `None` for a name
  with a path separator or `..` (never leave the folder).
- `pub fn games_dirs(home: &Path, game: &str) -> Vec<PathBuf>`: `Documents` and `OneDrive\Documents` under `home`,
  `Sports Interactive\Football Manager <NN>\games` (NN from `game`, "FM27" -> "27"); `FM_GAMES` overrides.

Validity of a run: 22 records whose starts are at most `max_record_gap` apart, each with a single-bit position and
bytes `00 00 01 01` after the side byte (`+6..+10`), and exactly one `GK` among the in-possession (even-indexed) ones.

- [ ] Failing tests: `find_tactic` on a synthetic buffer (junk, then a run of 22 records, then a second run) returns
  the first run's positions and name; a run with two in-possession goalkeepers, a gap over the limit, 21 records, or a
  multi-bit position is rejected; the real 5-2-3 and 4-3-3 position lists from `docs/tactics.md` decode to
  `GK WBR DC DC DC WBL DM DM AMR ST AML`-style lists (as the records give them, in order); `save_path` refuses
  `..\x` and `a/b`; `read_tactic` on a file built with the `ruzstd` encoder in several frames, with the run split
  across a frame boundary, finds it; a file with no tactic returns `None`; a file that is not zstd or is truncated
  returns `Err` (no panic).
- [ ] Implement.
- [ ] `#[ignore]` test `real_saves` (`FM_SAVE=<path>`): prints the tactic of a real save.
  Run it on the PSG save: expect the name "Positive 5-2-3 DM Wide - Custom Control Possession" and 11 positions;
  and on `G Infamous - Journey.fm`: "Positive 4-3-3 DM Wide - Route One".
- [ ] `cargo test -p fm-save`. Commit.

### Task 3: the store

**Files:** Create `db/migrations/015_squad_tactic.sql`; Modify `crates/fm-store/src/lib.rs` (version 15),
`crates/fm-store/src/squad.rs`; Test `crates/fm-store/tests/squad.rs`, `tests/migration.rs` style check.

**Interfaces (produces):**
- Table `squad_tactic (save_id INTEGER PRIMARY KEY REFERENCES save(save_id) ON DELETE CASCADE, name TEXT,
  positions TEXT, saved_at TEXT, read_at TEXT, note TEXT)`; `positions` comma-separated.
- `Store::set_squad_tactic(save_id: i64, outcome: &TacticOutcome)`, with
  `pub enum TacticOutcome { Read { name: String, positions: Vec<String>, saved_at: Option<String> }, Unavailable { note: String } }`.
  `Read` replaces the row; `Unavailable` keeps the last good tactic and sets `note` (inserting a row with no tactic
  when there is none).
- `pub enum SquadSource { Tactic, BestFit }`; `Store::squad_from(&self, source: SquadSource) -> Result<Option<SquadView>>`
  (`Tactic` uses the stored positions when there is a tactic, else falls back to best fit and sets
  `SquadView::tactic_note`); `Store::squad(formation)` stays as it is (named shapes, used by tests and best fit).
- `SquadView` gains `source: String` ("tactic" | "best_fit" | "named"), `tactic: Option<TacticInfo { name, saved_at }>`
  (the stored tactic, whichever source is shown) and `tactic_note: Option<String>`.
- SW in a tactic's positions is mapped to DC; an unknown position name or a count other than 11 makes the tactic
  unusable (note, best fit).

- [ ] Failing tests: migration 14 -> 15 adds the table; `Read` then `squad_from(Tactic)` shows that shape and
  `source == "tactic"`; a later `Unavailable` keeps the shape and sets the note; no tactic -> best fit with a note;
  a 5-2-3 tactic yields three DC slots and `needed == 3`; SW becomes DC; a bad position list is unusable.
- [ ] Implement (refactor `squad` internals into `squad_for_shape(&Formation, best_fit: bool, source)`).
- [ ] `cargo test -p fm-store`. Commit.

### Task 4: read it during the scan

**Files:** Modify `crates/fm-sync/Cargo.toml`, `crates/fm-sync/src/scan.rs`; `crates/fm-cli` prints the new line for free.

**Interfaces:** after `write_scan` in `run_scan`: `read_tactic_step(layout, &data, &sum, &mut progress)` which

1. skips with a note when the save is a Cloud save ("Cloud saves are not read yet") or has no name, or the layout has
   no `save_file` block;
2. finds `save_path(games_dir, save_name)` in `games_dirs(home, game)`; none -> note "the save file was not found";
3. `read_tactic`; `Ok(Some)` -> `TacticOutcome::Read` (with the file's modified time as `saved_at`, ISO local time);
   `Ok(None)` -> note "no tactic in the save"; `Err` -> note with the error;
4. `Store::set_squad_tactic`; progress line `tactic       <name> (saved <time>)` or the note as a warning.
Nothing here returns an error to the scan.

- [ ] Failing test: with `FM_GAMES` pointing at a temp folder holding a small synthetic save, a scan of a fake
  memory image (the existing sync tests' fixture) stores the tactic; with no file it stores a note and the scan result
  is still `Ok`; a Cloud save stores the Cloud note.
- [ ] Implement. `cargo test -p fm-sync`. Commit.
- [ ] Real check (needs the game): `cargo run --release -p fm-cli -- scan --db <copy>`: the output has the line
  `tactic       Positive 5-2-3 DM Wide - Custom Control Possession (saved ...)`.

### Task 5: the screen

**Files:** Modify `app/src-tauri/src/lib.rs` (`squad(source: Option<String>)`), `app/src/lib/api.ts`,
`app/src/views/Squad.tsx`, `app/src/lib/squad.ts`, `app/src/lib/squad.test.ts`, `app/src/styles.css`,
`app/src/lib/tips.ts`, `CLAUDE.md`, `docs/backlog.md`, `docs/tactics.md`, `app/src/bindings.ts` (regenerated).

UI: a two-way switch **Your tactic | Best fit** in the header, shown only when the stored tactic is usable (the
`tactic` field is set); it defaults to Your tactic and remembers the choice (`squad.source` in local storage). The
pill under the club name reads `Your tactic · <name>` with a tooltip "Saved <time>. Roles are not read yet: each
position uses the player's best role there"; for best fit `Best fit · <shape>`. With no tactic, the pill is best fit
and its tooltip is `tactic_note` (for example "Cloud saves are not read yet"). `lib/squad.ts`:
`savedLabel(iso: string | null): string` ("Saved 19 Nov 14:53"), `sourceChoice(stored, hasTactic): "tactic" | "best_fit"`.
Tip: "Press Update after you save in FM to see your tactic on the Squad screen." (true as built: the tactic is read
from the save file during the scan).

- [ ] Failing tests for `savedLabel` and `sourceChoice` (stored choice kept only when a tactic exists).
- [ ] Implement; `npm test`, `npm run build`.
- [ ] Rescan a copy of the database with the debug build running on it and look at the Squad screen: your tactic's
  5-2-3 on the pitch; the switch moves between it and best fit; light and dark themes.
- [ ] Docs; commit.
