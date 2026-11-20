# Squad screen: role scores, Best XI and depth — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build steps 1 and 2 of milestone 4: every player's role scores stored by the scan, and a Squad screen that
shows the user's club's best XI in the best-fitting formation with depth and a cover verdict per slot.

**Architecture:** A pure function in `fm-store` turns a player's attributes and position ratings into one score per
(position, role), now and at PA, using the same code the profile uses; the scan writes the rows into a new
`player_role` table (schema version 14). A new `fm-store::squad` module reads the club's players and their rows,
solves the slot assignment exactly for each shape in `formations/fm27.json`, and returns a `SquadView`; a Tauri
command hands it to a new Squad screen.

**Tech Stack:** Rust (rusqlite, serde, ts-rs), Tauri 2, React + TypeScript (Vite, Vitest).

**Spec:** `docs/superpowers/specs/2026-11-19-milestone-4-squad-design.md` (build steps 1 and 2; steps 3-5, the
tactic from the save, better options and staff, get their own plans).

## Global Constraints

- Work on a branch named after the work: `claude/squad-best-xi`. Never commit to `main`.
- No offsets in Rust code; the scanner stays read-only. This plan reads nothing new from the game.
- A failed or partial scan leaves the database unchanged: `player_role` is written inside the scan's one transaction.
- Role scores come only from `fm-store::roles::rate` and `fm-store::potential::project`, so a stored score equals the
  profile's for the same player and scan.
- `player_role` holds the latest scan only (current state, replaced by each scan); no history.
- Candidates for a slot are players rated 12+ at its position (the roles model's `min_position_rating`).
- Cover gap: a slot is **Covered** when the best backup scores within **1.0** of the starter, **Thin** when backups are
  further behind, **None** when there is no backup. Backups are club players not in the XI.
- After changing a Rust type the UI sees, run `UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings`.
- Run `npm test` from PowerShell (from Git Bash every test file fails with "Cannot read properties of undefined").
- Every new user-facing feature gets a start-screen tip if a user could miss it (`app/src/lib/tips.ts`): one
  sentence, ending in a full stop, saying what to do and where.

## Review Focus

1. **A club that cannot fill the shape** (a youth-only squad, no goalkeeper rated 12+): the XI leaves those slots
   empty and the screen shows "Nobody rated 12+ here"; it must not crash or put an outfielder in goal. Test in Task 3.
2. **No club known, or an empty database** (`my_club_uid` null, first run): `squad` returns `None` and the screen
   says the latest scan found no club for the manager, like the My team quick filter. Test in Task 3.
3. **A database upgraded to version 14 without a rescan:** `player_role` is empty although the club has players; the
   screen says "Update the scan to see your squad" instead of an empty pitch (`SquadView.needs_rescan`). Test in Task 3.
4. **One player good at two of the shape's positions:** he is used once, and equal totals are broken the same way
   every time (lower `person_uid` first), so the XI does not flicker between opens. Test in Task 3.
5. **A player without a birth date, or with PA not above CA:** current scores are stored, `score_at_pa` is null, and
   nothing fails. Test in Task 1.

---

### Task 1: Role scores as one function shared with the profile

**Files:**
- Create: `crates/fm-store/src/role_scores.rs`
- Modify: `crates/fm-store/src/lib.rs` (add `pub mod role_scores;`, re-export `RoleScore`)
- Modify: `crates/fm-store/src/profile.rs:595-637` (`at_pa` uses the shared projection)
- Test: `crates/fm-store/tests/role_scores.rs`

**Interfaces:**
- Produces:
  - `pub struct RoleScore { pub position: String, pub role: String, pub score: f64, pub score_at_pa: Option<f64> }`
    (derive `Debug, Clone, PartialEq, Serialize`, and `ts_rs::TS` under the `ts` feature like `RoleRating`).
  - `pub fn role_scores(attributes: &HashMap<String, f64>, ratings: &HashMap<String, i64>, best_position: Option<&str>, ca: i64, pa: i64, age_years: Option<f64>) -> Vec<RoleScore>`:
    one entry per role at each position rated 12+ (the positions and roles `roles::rate` returns), in
    `roles::rate`'s order. `score_at_pa` is `Some` only when `pa > ca`, `age_years` is `Some` and the projection
    exists; it is that role's score in `roles::rate` on the projected attributes, at the same position.
  - `pub(crate) fn projected_attributes(position: &str, age_years: f64, ca: i64, pa: i64, current: &HashMap<String, f64>) -> Option<(Vec<ProjectedValue>, HashMap<String, f64>)>`:
    the rounded projection (as `profile.rs` builds it today: `p.value.round()`, attributes the model does not cover
    keep today's value) and the full map to rate.
- The projection's position is the best role's position, else `best_position` (as in `player_profile`).

- [ ] **Step 0: Create the branch and commit the design docs**

```bash
git switch -c claude/squad-best-xi
git add docs/tactics.md docs/research.md docs/backlog.md docs/verification.md docs/superpowers/specs/2026-11-19-milestone-4-squad-design.md docs/superpowers/plans/2026-11-19-squad-best-xi.md
git commit -m "Milestone 4 design and the tactic research"
```

- [ ] **Step 1: Write the failing tests** in `crates/fm-store/tests/role_scores.rs`, using the golden striker from
  `tests/fixtures/roles_golden.json` (`cases[0]`, Harry Kane) as `profile_roles.rs` does:

```rust
#[test]
fn current_scores_match_roles_rate() {
    let (attrs, ratings) = golden_kane();
    let rated = fm_store::roles::rate(&attrs, &ratings).unwrap();
    let rows = role_scores(&attrs, &ratings, Some("ST"), 150, 150, Some(30.0));
    let expected: Vec<(String, String, f64)> = rated.positions.iter()
        .flat_map(|p| p.roles.iter().map(move |r| (p.position.clone(), r.name.clone(), r.score)))
        .collect();
    let got: Vec<(String, String, f64)> = rows.iter().map(|r| (r.position.clone(), r.role.clone(), r.score)).collect();
    assert_eq!(got, expected);
    assert!(rows.iter().all(|r| r.score_at_pa.is_none())); // pa == ca
}

#[test]
fn at_pa_scores_match_the_profile() {
    // Write the sample with full players (as profile_roles.rs's data_with_full_players), read uid 3's profile.
    // For each role at each position of profile.at_pa.roles, role_scores(...) for uid 3's inputs
    // (age from birth 2008-07-21 at the scan's game date) has score_at_pa equal to it.
}

#[test]
fn no_birth_date_means_no_score_at_pa() {
    let (attrs, ratings) = golden_kane();
    let rows = role_scores(&attrs, &ratings, Some("ST"), 120, 170, None);
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|r| r.score_at_pa.is_none()));
}

#[test]
fn no_position_rated_12_means_no_rows() {
    let (attrs, mut ratings) = golden_kane();
    for v in ratings.values_mut() { *v = 11; }
    assert!(role_scores(&attrs, &ratings, Some("ST"), 120, 170, Some(18.0)).is_empty());
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fm-store --test role_scores`
Expected: FAIL to compile (`role_scores` not found).

- [ ] **Step 3: Implement `role_scores` and `projected_attributes`** in `role_scores.rs`; change `Store::at_pa` in
  `profile.rs` to call `projected_attributes` instead of building the projection itself (no change in output).

- [ ] **Step 4: Run the new tests and the profile tests**

Run: `cargo test -p fm-store --test role_scores --test profile_roles --test potential --test roles`
Expected: PASS (the profile tests prove the refactor changed nothing).

- [ ] **Step 5: Commit**

```bash
git add crates/fm-store/src/role_scores.rs crates/fm-store/src/lib.rs crates/fm-store/src/profile.rs crates/fm-store/tests/role_scores.rs
git commit -m "fm-store: role scores now and at PA as one function shared with the profile"
```

---

### Task 2: The `player_role` table, written by the scan

**Files:**
- Create: `db/migrations/014_player_role.sql`
- Modify: `crates/fm-store/src/lib.rs:44-62` (`SCHEMA_VERSION = 14`, add `(14, include_str!(...014_player_role.sql))`)
- Modify: `crates/fm-store/src/write.rs` (`CURRENT_STATE` gains `"player_role"` first, since it is a child of
  `player`; rows inserted after the players)
- Test: `crates/fm-store/tests/role_table.rs`; `crates/fm-store/tests/migration.rs` (version 14 check)
- Modify: `CLAUDE.md` (schema version 14 and the table in "Current state")

**Interfaces:**
- Consumes: `role_scores(...)` from Task 1.
- Produces: table
  `player_role (person_uid INTEGER NOT NULL REFERENCES player(person_uid) ON DELETE CASCADE, position TEXT NOT NULL, role TEXT NOT NULL, score REAL NOT NULL, score_at_pa REAL, PRIMARY KEY (person_uid, position, role)) WITHOUT ROWID`,
  indexes `player_role_score ON player_role(role, position, score)` and
  `player_role_at_pa ON player_role(role, position, score_at_pa)`. The migration ends `UPDATE schema_version SET version = 14;`.
- Ages for the projection come from SQLite, in the scan's transaction, after the people are inserted:
  `SELECT person_uid, (julianday(?1) - julianday(birth_date)) / 365.25 FROM person WHERE birth_date IS NOT NULL`
  with `?1` = `data.game_date` when it is an ISO date, else `date('now')` (the same rule as `reference_date`), so the
  ages equal the profile's.

- [ ] **Step 1: Write the failing tests**

```rust
// role_table.rs
#[test]
fn the_scan_stores_the_profiles_role_scores() {
    // Write data_with_full_players() (copy the helper from profile_roles.rs into tests/common if both need it).
    // For every player uid: the rows of player_role for that uid, ordered by position then role, equal
    // player_profile(uid).roles (positions x roles, score) and, where at_pa exists, at_pa.roles' scores as
    // score_at_pa (compare with (a - b).abs() < 1e-9).
}

#[test]
fn a_second_scan_replaces_the_rows() {
    // Write the sample twice; count(&store, "SELECT COUNT(*) FROM player_role") is the same after both.
}

// migration.rs: a version 13 database opens at version 14 with an empty player_role table.
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fm-store --test role_table --test migration`
Expected: FAIL (no such table: player_role).

- [ ] **Step 3: Write the migration, bump the version, and insert the rows in `write_in`**, one prepared statement,
  in uid order like the other tables, with the age map built by the query above.

- [ ] **Step 4: Run the whole store suite**

Run: `cargo test -p fm-store`
Expected: PASS.

- [ ] **Step 5: Measure the write cost on a full-size scan**

Run: `cargo test -p fm-store --release --test size -- --ignored --nocapture`
Expected: passes; note the new total and the `insert` phase time in the commit message. If the scan's total grows by
more than 10 seconds, stop and report before going on.

- [ ] **Step 6: Commit**

```bash
git add db/migrations/014_player_role.sql crates/fm-store/src crates/fm-store/tests CLAUDE.md
git commit -m "fm-store: store every player's role scores, now and at PA (schema 14)"
```

---

### Task 3: Best XI, best fit and depth in `fm-store::squad`

**Files:**
- Create: `formations/fm27.json`
- Create: `crates/fm-store/src/squad.rs`
- Modify: `crates/fm-store/src/lib.rs` (`mod squad;`, re-export the types, `Store::squad`)
- Test: `crates/fm-store/tests/squad.rs`

**Interfaces:**
- Consumes: the `player_role` table (Task 2); `scan.my_club_uid` of the latest scan; contracts (`contract.club_uid`)
  for every team of the club.
- Produces (all `Serialize`, `ts_rs::TS` under `ts`):
  - `pub enum Cover { Covered, Thin, None }`
  - `pub struct DepthEntry { pub uid: u32, pub name: String, pub role: String, pub score: f64, pub starter: bool }`
  - `pub struct SlotPick { pub index: usize, pub position: String, pub starter: Option<DepthEntry>, pub cover: Cover, pub depth: Vec<DepthEntry> }`
    (`depth`: every club player rated 12+ at the position, by his best role score there, highest first, ties by uid;
    `cover` from the best entry in `depth` who is not in the XI).
  - `pub struct SquadView { pub club_uid: u32, pub club_name: String, pub formation: String, pub best_fit: bool, pub formations: Vec<String>, pub slots: Vec<SlotPick>, pub total: f64, pub needs_rescan: bool }`
  - `pub fn assign(scores: &[Vec<Option<f64>>]) -> Vec<Option<usize>>`: `scores[slot][member]`, `None` = not
    eligible; returns the member for each slot maximising the sum, each member at most once, a slot `None` when no
    eligible member is left. Exact: the Hungarian (Kuhn-Munkres) method on a square matrix padded with dummy members
    worth 0 and ineligible pairs at a large negative value; ties broken towards lower member index.
  - `pub fn cover(starter: f64, best_backup: Option<f64>) -> Cover` with gap 1.0 (`Covered` when
    `starter - backup <= 1.0`).
  - `impl Store { pub fn squad(&self, formation: Option<&str>) -> Result<Option<SquadView>> }`: `None` when the
    latest scan has no `my_club_uid` or the club has no players; `formation: None` = best fit (the shape with the
    highest total, ties by the file's order, `best_fit: true`); a name not in the file is `StoreError::Invalid`.
    `needs_rescan` is true when the club has players but none of them has a `player_role` row (slots empty).
- `formations/fm27.json` (embedded with `include_str!` like `roles/fm27.json`):

```json
{ "_note": "Shapes the Squad screen tries for best fit (milestone 4). In-possession positions only; slots use each player's best role at the position until the tactic's roles are read from the save.",
  "formations": [
    { "name": "4-3-3 DM Wide",      "positions": ["GK","DR","DC","DC","DL","DM","MC","MC","AMR","AML","ST"] },
    { "name": "4-2-3-1 DM AM Wide", "positions": ["GK","DR","DC","DC","DL","DM","DM","AMR","AMC","AML","ST"] },
    { "name": "4-4-2",              "positions": ["GK","DR","DC","DC","DL","MR","MC","MC","ML","ST","ST"] },
    { "name": "4-1-4-1 DM",         "positions": ["GK","DR","DC","DC","DL","DM","MR","MC","MC","ML","ST"] },
    { "name": "4-4-1-1",            "positions": ["GK","DR","DC","DC","DL","MR","MC","MC","ML","AMC","ST"] },
    { "name": "4-3-1-2",            "positions": ["GK","DR","DC","DC","DL","DM","MC","MC","AMC","ST","ST"] },
    { "name": "3-5-2 WB",           "positions": ["GK","DC","DC","DC","WBR","WBL","DM","MC","MC","ST","ST"] },
    { "name": "5-2-3 DM Wide",      "positions": ["GK","WBR","DC","DC","DC","WBL","DM","MC","AMR","AML","ST"] }
  ] }
```

- [ ] **Step 1: Write the failing tests** in `tests/squad.rs`:

```rust
#[test]
fn assign_beats_greedy() {
    // x: A 10, B 9; y: A 9.5, B 1. Greedy gives x->A, y->B (11); best is x->B, y->A (18.5).
    let s = vec![vec![Some(10.0), Some(9.5)], vec![Some(9.0), Some(1.0)]];
    assert_eq!(assign(&s), vec![Some(1), Some(0)]);
}
#[test]
fn assign_leaves_a_slot_empty_when_nobody_fits() {
    let s = vec![vec![Some(5.0)], vec![None]];
    assert_eq!(assign(&s), vec![Some(0), None]);
}
#[test]
fn assign_uses_a_player_once_and_breaks_ties_by_index() {
    let s = vec![vec![Some(7.0), Some(7.0)], vec![Some(7.0), Some(7.0)]];
    assert_eq!(assign(&s), vec![Some(0), Some(1)]);
}
#[test]
fn cover_gaps() {
    assert_eq!(cover(15.0, Some(14.0)), Cover::Covered);
    assert_eq!(cover(15.0, Some(13.9)), Cover::Thin);
    assert_eq!(cover(15.0, None), Cover::None);
}
#[test]
fn squad_is_none_without_a_club() { /* sample() with my_club_uid = None -> Ok(None) */ }
#[test]
fn squad_with_no_role_rows_needs_a_rescan() { /* club players written, then DELETE FROM player_role -> needs_rescan */ }
#[test]
fn best_fit_picks_the_highest_total_and_a_named_shape_is_honoured() {
    // A club with 1 GK, 4 DC-rated, 2 DR/DL, 3 MC, 2 ST-rated players (attributes from the golden file):
    // squad(None) has best_fit true and the max total over all shapes; squad(Some("4-4-2")).formation == "4-4-2";
    // squad(Some("9-0-1")) is an Invalid error.
}
#[test]
fn a_shape_the_club_cannot_fill_leaves_slots_empty() {
    // No player rated 12+ at GK: the GK slot has starter None and cover None; the others are filled.
}
```

- [ ] **Step 2: Run them to see them fail**

Run: `cargo test -p fm-store --test squad`
Expected: FAIL to compile.

- [ ] **Step 3: Implement `formations/fm27.json` and `squad.rs`**: one query for the club's players with their
  `player_role` rows; per player and position, his best role there; build the score matrix per shape; `assign`;
  depth and cover per slot.

- [ ] **Step 4: Run the store suite**

Run: `cargo test -p fm-store`
Expected: PASS.

- [ ] **Step 5: Check the speed on the real database**

Add to `crates/fm-store/tests/real_db.rs` (ignored like its other timings) a timing of `store.squad(None)`.
Run: `cargo test -p fm-store --release --test real_db -- --ignored --nocapture`
Expected: `squad(None)` under 100 ms. (The real database needs a rescan after Task 2 to have role rows; until then it
reports `needs_rescan`, which is also worth seeing once.)

- [ ] **Step 6: Commit**

```bash
git add formations/fm27.json crates/fm-store/src crates/fm-store/tests
git commit -m "fm-store: best XI by exact assignment, best-fit formation, depth and cover"
```

---

### Task 4: The `squad` command

**Files:**
- Modify: `app/src-tauri/src/lib.rs` (a `squad` command beside `club_profile`, added to `generate_handler!`)
- Modify: `app/src/lib/api.ts` (`squad: (formation: string | null) => call<SquadView | null>("squad", { formation })`)
- Modify: `app/src-tauri/tests/bindings.rs` if it lists the exported types (add `SquadView`, `SlotPick`,
  `DepthEntry`, `Cover`, `RoleScore`)
- Regenerate: `app/src/bindings.ts`

**Interfaces:**
- Consumes: `Store::squad` (Task 3).
- Produces: `#[tauri::command] fn squad(state: tauri::State<AppState>, formation: Option<String>) -> Result<Option<SquadView>, String>`
  using `with_store` like `club_profile`; `api.squad` in the UI.

- [ ] **Step 1: Add the command and the API call; regenerate the bindings**

Run: `UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings`
Expected: PASS, and `app/src/bindings.ts` now exports `SquadView`, `SlotPick`, `DepthEntry`, `Cover`.

- [ ] **Step 2: Check the bindings are current and the app builds**

Run: `cargo test -p fm-app --test bindings` then `cargo build -p fm-app`
Expected: PASS; builds.

- [ ] **Step 3: Commit**

```bash
git add app/src-tauri app/src/lib/api.ts app/src/bindings.ts
git commit -m "app: squad command"
```

---

### Task 5: The Squad screen

**Files:**
- Create: `app/src/lib/squad.ts`, `app/src/lib/squad.test.ts`
- Create: `app/src/views/Squad.tsx`, `app/src/components/SquadPitch.tsx`
- Modify: `app/src/components/TopBar.tsx` (`View` gains `"squad"`; a "Squad" link after Clubs, icon from
  `components/Icons.tsx`, the only importer of `lucide-react`), `app/src/App.tsx` (render `Squad`; `page wide`)
- Modify: `app/src/styles.css` (styles from the design tokens only; `lib/themeCss.test.ts` must still pass)
- Modify: `app/src/lib/tips.ts` (one tip), `CLAUDE.md` ("Current state": the Squad screen), `docs/backlog.md`
  (milestone 4 row: steps 1-2 built)

**Interfaces:**
- Consumes: `api.squad`, `SquadView`, `SlotPick`, `Cover` (Task 4); `POSITION_SPOTS` from `lib/pitch.ts`;
  `Drawer` and `OpenPerson` (`components/ClubProfileView.tsx`) for opening a player.
- Produces (`lib/squad.ts`):
  - `export function slotSpots(positions: string[]): { x: number; y: number }[]`: each position at its
    `POSITION_SPOTS` spot; a position used n times is spread across: n = 2 -> x - 15 and x + 15, n = 3 -> x - 25, x,
    x + 25, clamped to 5..95; the order of the copies follows the slots' order.
  - `export function coverLabel(c: Cover): string`: `"Covered"`, `"Thin cover"`, `"No cover"`.
  - `export function slotEmptyText(): string` -> `"Nobody rated 12+ here"`.

Screen behaviour:
- Header row: "Squad · <club name>", the formation pick (`Best fit (<name>)` first, then every shape), the total.
- Pitch (`SquadPitch`): one card per slot at its spot: position, starter's name and score (one decimal), a cover mark
  (Covered / Thin / None by colour token and the `coverLabel` text in its tooltip); an empty slot shows
  `slotEmptyText()`. Clicking a card selects the slot.
- Side panel for the selected slot: the depth list (name, role, score; the starter marked); a name opens the player in
  the `Drawer` with `OpenPerson`.
- `null` from `api.squad`: the same sentence as the My team quick filter's `unavailable` text
  (`app/src/lib/quick.ts`). `needs_rescan`: "Update the scan to see your squad." with the scan pill's Update action
  available as usual.
- Tip: `{ id: "squad-best-xi", added: "2026-11-19", text: "Open Squad in the top bar to see your best XI, and click a position to see who covers it." }`.

- [ ] **Step 1: Write the failing tests** in `lib/squad.test.ts`:

```ts
test("a lone position sits on its spot", () => {
  expect(slotSpots(["GK"])).toEqual([POSITION_SPOTS.GK]);
});
test("two centre-backs spread 15 either side", () => {
  const [a, b] = slotSpots(["DC", "DC"]);
  expect([a.x, b.x]).toEqual([35, 65]);
  expect(a.y).toBe(POSITION_SPOTS.DC.y);
});
test("three centre-backs spread 25 apart", () => {
  expect(slotSpots(["DC", "DC", "DC"]).map((s) => s.x)).toEqual([25, 50, 75]);
});
test("cover labels", () => {
  expect(coverLabel("Covered")).toBe("Covered");
  expect(coverLabel("Thin")).toBe("Thin cover");
  expect(coverLabel("None")).toBe("No cover");
});
```

- [ ] **Step 2: Run them to see them fail**

Run (PowerShell, from `app/`): `npm test -- squad`
Expected: FAIL (module not found).

- [ ] **Step 3: Implement `lib/squad.ts`, `SquadPitch.tsx`, `views/Squad.tsx`, the link, the route, styles and the tip.**

- [ ] **Step 4: Run the front-end tests and the type-check build**

Run (PowerShell, from `app/`): `npm test` then `npm run build`
Expected: all PASS (including `themeCss.test.ts` and the tips tests); build succeeds.

- [ ] **Step 5: See it in the real app**

Rescan (the database needs a scan after Task 2), then launch the built app against a **copy** of the database with
`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` and screenshot the Squad screen in two themes.
Expected: PSG's XI fills the pitch; switching the formation re-lays the pitch; an empty slot shows the text; a name
opens the profile. Then ask the user to compare the XI and the depth with their own judgement in FM (this cannot be
verified by tests).

- [ ] **Step 6: Commit**

```bash
git add app/src docs/backlog.md CLAUDE.md
git commit -m "app: Squad screen with best XI, formation pick and depth"
```
