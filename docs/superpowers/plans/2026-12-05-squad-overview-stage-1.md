# Squad Overview, stage 1 — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add an Overview tab to the Squad screen (Best XI, Finances & Contracts, Injuries, Best Youth, a Top Performers placeholder), one header card that carries the tabs, a shared `All | Fit only` injury switch for the best-XI formations, and the Analysis clean-up — all from data already stored.

**Architecture:** Two store additions in `fm-store`: an `exclude_injured` option on Squad Analysis that narrows only the formation candidates, and a cheap `squad_overview()` query for the lists and the league comparison (sharing the league and contract-bucket code with Squad Profile, so the numbers agree by construction). The UI gets a pure `lib/overview.ts`, a `SquadHeader` replacing three bars, and a `SquadOverview` component; the Overview's Best XI is Squad Analysis with default options.

**Tech Stack:** Rust (rusqlite, serde, ts-rs), Tauri 2 commands, React + TypeScript, Vitest, plain CSS with tokens.

**Spec:** `docs/superpowers/specs/2026-12-05-squad-overview-design.md` (mock-up: `docs/superpowers/specs/2026-12-05-squad-overview-mockup.html`).

## Global Constraints

- Rules in `CLAUDE.md` apply: filters built in Rust from the whitelist; no offsets in Rust code; logic in `app/src/lib/*.ts` with Vitest tests, components thin; every colour from `app/src/styles/tokens.css` (`lib/themeCss.test.ts` enforces); icons only via `components/Icons.tsx`; minimal inline styles.
- After changing a Rust type the UI uses: `UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings`, and add each new type's `::decl()` to `app/src-tauri/tests/bindings.rs`.
- Run `npm test` from PowerShell, not Git Bash.
- Injury stages: `injured` = return day after the scan's game date; `returning` = back in training. Returning players count as fit everywhere.
- Switch copy: `All` and `Fit only`; local storage key `squad.bestXi.injured`, values `"all" | "fit"`, default `"all"`.
- Tab order and names: Overview, Players, Analysis, Staff. A user with no stored `squad.tab` lands on Overview.
- Balance leaves the header and appears in Finances & Contracts. League rank copy: `#3 of 20 by CA` (from `LeagueBenchmark.ca_rank` / `club_count`).
- Fit only narrows only the formation candidates (Best Formations, Selected Formation, Overview Best XI). Squad Profile, league numbers and both Concerns cards always use the full squad. "Your XI" is always FM's picked XI as it stands. An injured pinned player stays pinned.
- UI changes end with screenshots from the live app (`windows-ui-check`, a scratch copy of `fm-companion.db`), shared as Orca inline visuals.

## Review Focus

1. **No XI picked in FM** (`noXiPicked(view)` true, or `xi_known` false): the Best XI card shows no "vs your XI" or in/out lines, and no Starts tags appear anywhere — test in Task 3 (`bestXiDiff` with an empty picked set) and Task 5 step 1.
2. **Fit only empties a position** (the only player for a slot is injured): the formation still comes back with that slot empty, no panic — test in Task 1.
3. **Club with no league competition** (`league` is `None`): the header omits League rank and the wage tile omits its rank — test in Task 2 and Task 3 (`leagueRankText(null)` returns `null`).
4. **Empty lists** (no injuries, no youth, nothing expiring): each card shows its empty sentence instead of an empty table — copy fixed in Task 5, tested via `overviewEmptyText` in Task 3.
5. **PA or Forecast mode with Fit only**: injured players are still excluded and the switch still applies — test in Task 1 (PA mode).

---

### Task 1: Injury switch in Squad Analysis

**Files:**
- Modify: `crates/fm-store/src/squad_analysis.rs` (`SquadAnalysisOptions`, `FormationSlot`, `ClubPlayer`, `identify_top11`, `formation_from_picked_squad`, `score_formation`, `squad_analysis_with_options`, `load_club_players`)
- Modify: `crates/fm-store/src/squad.rs:113` (make `injury_status` `pub(crate)`)
- Test: `crates/fm-store/tests/squad_analysis.rs`

**Interfaces:**
- Produces: `SquadAnalysisOptions.exclude_injured: bool` (`#[serde(default)]`); `FormationSlot` gains `injury: Option<String>`, `injury_name: Option<String>`, `injury_return: Option<String>`, `injury_fit: Option<String>`, `injury_days: Option<i64>` (same meaning as `SlotPick` starters / `DepthEntry`; fills the UI's `InjuryFacts`).

- [ ] **Step 1: Write the failing tests** in `tests/squad_analysis.rs`. Extend `build_scan()` with a 12th player `mk(12, "Backup Striker", "ST", "2003-01-01", "2029-06-30", &[("finishing", 10), ("composure", 10)])` (weaker than 11), and add a helper `injure(d, uid)` that sets `injuries = vec![Injury { name: "ruptured Achilles tendon".into(), start_date: Some("2026-07-01".into()), days_to_return: 200, days_out: 230, treatment: 2 }]` (game date is 2026-07-15, so stage `injured`).

```rust
#[test]
fn fit_only_leaves_injured_players_out_of_the_formations_only() {
    // tactic as in the first test, Main Striker (11) injured
    let all = analysis(&store, false, vec![]);      // helper: squad_analysis_with_options, mode Now, exclude_injured flag, pins
    let fit = analysis(&store, true, vec![]);
    let st = |v: &SquadAnalysisView| v.formations[0].slots.iter().find(|s| s.position == "ST").unwrap().clone();
    assert_eq!(st(&all).uid, Some(11));
    assert_eq!(st(&all).injury.as_deref(), Some("injured"));
    assert_eq!(st(&fit).uid, Some(12));
    // Your XI is FM's picked XI in both modes
    assert_eq!(all.current_formation.as_ref().unwrap().xi_avg, fit.current_formation.as_ref().unwrap().xi_avg);
    assert!(fit.current_formation.as_ref().unwrap().slots.iter().any(|s| s.uid == Some(11)));
    // profile, league and concerns do not move
    assert_eq!(all.profile, fit.profile);
    assert_eq!(all.concerns, fit.concerns);
    assert_eq!(all.player_concerns, fit.player_concerns);
}

#[test]
fn an_injured_pinned_player_stays_in_fit_only() {
    let fit = analysis(&store, true, vec![PinnedPlayer { uid: 11, position: Some("ST".into()) }]);
    assert!(fit.formations.iter().all(|f| f.slots.iter().any(|s| s.uid == Some(11))));
}

#[test]
fn fit_only_with_the_only_keeper_injured_leaves_the_slot_empty() {
    // injure uid 1 (the only GK)
    let fit = analysis(&store, true, vec![]);
    assert!(!fit.formations.is_empty());
    assert!(fit.formations[0].slots.iter().any(|s| s.position == "GK" && s.uid.is_none()));
}

#[test]
fn fit_only_applies_in_pa_mode() {
    // Main Striker injured, mode Pa
    let fit = analysis_mode(&store, SquadMode::Pa, true);
    assert!(fit.formations[0].slots.iter().all(|s| s.uid != Some(11)));
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p fm-store --test squad_analysis`
Expected: FAIL to compile (`exclude_injured` and `FormationSlot.injury` do not exist).

- [ ] **Step 3: Implement**
  - `load_club_players`: add `{INJURY_ROW}` (from `crate::query`) to the select; store on `ClubPlayer` the stage via `squad::injury_status(&return_day, today)`, the name, return and fit days, and `days_until(return_day, today)`.
  - `score_formation(..., exclude_injured: bool)`: when true, a player whose stage is `injured` gets `None` in the matrix unless he is pinned, and is left out of the cover `backups`. Every `FormationSlot` it builds copies the player's injury fields.
  - `identify_top11(players, at_pa, exclude_injured)`: the same exclusion, so "Out:" lists do not name injured players in Fit only.
  - `formation_from_picked_squad`: unchanged selection; copy injury fields onto slots (from the matched `ClubPlayer` by uid).
  - `squad_analysis_with_options`: pass `opts.exclude_injured` to every `score_formation` and `identify_top11` call. Nothing else changes: the profile, the concerns and `starter_info` keep using `players` as today. Known limit, comment it in code: with no tactic slots, `starter_info` falls back to `formations.first()`, which follows the switch.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p fm-store --test squad_analysis`
Expected: PASS (all tests in the file, old ones included).

- [ ] **Step 5: Commit**

```bash
git add crates/fm-store/src/squad_analysis.rs crates/fm-store/src/squad.rs crates/fm-store/tests/squad_analysis.rs
git commit -m "Squad analysis: Fit only option leaves injured players out of the formations"
```

---

### Task 2: `squad_overview()` store query and Tauri command

**Files:**
- Create: `crates/fm-store/src/squad_overview.rs`
- Modify: `crates/fm-store/src/squad_analysis.rs` (extract `league_benchmark`, `contract_buckets`; make `months_until` `pub(crate)`)
- Modify: `crates/fm-store/src/lib.rs` (module + exports)
- Modify: `app/src-tauri/src/lib.rs` (command `squad_overview`, registered beside `squad_analysis`), `app/src-tauri/tests/bindings.rs`, `app/src/bindings.ts` (generated), `app/src/lib/api.ts`
- Modify: `crates/fm-store/tests/real_db.rs` (timing)
- Test: `crates/fm-store/tests/squad_overview.rs`, and one consistency test in `crates/fm-store/tests/squad_analysis.rs`

**Interfaces:**
- Produces (Rust, exported from `fm_store`, `ts` derive like the others):

```rust
pub struct OverviewPlayer {
    pub uid: u32, pub name: String, pub short_name: String, pub position: String, // best_position
    pub age: Option<i64>, pub team_type: Option<i64>,
    pub ca: i64, pub pa: i64, pub forecast_ca: Option<i64>,
    pub weekly_wage: Option<i64>, pub expires_on: Option<String>,
    /// Club name when he is out on loan from this club.
    pub on_loan_at: Option<String>,
    pub injury: Option<String>, pub injury_name: Option<String>, pub injury_return: Option<String>,
    pub injury_fit: Option<String>, pub injury_days: Option<i64>,
}
pub struct SquadOverview {
    pub club_uid: u32, pub game_date: String,
    pub league: Option<LeagueBenchmark>,
    pub contract_buckets: Vec<ProfileBucket>,
    pub expiring: Vec<OverviewPlayer>,   // first team, expires within 12 months (months_until <= 12), by expiry then CA desc
    pub top_wages: Vec<OverviewPlayer>,  // first team, top 5 by weekly wage
    pub injuries: Vec<OverviewPlayer>,   // every player under contract with the club, injured (longest out first) then returning (soonest fit first)
    pub youth: Vec<OverviewPlayer>,      // team_type >= 10 at the club, plus players out on loan from it aged <= 21; top 8 by PA, then CA
}
impl Store { pub fn squad_overview(&self) -> Result<Option<SquadOverview>> }   // None without my_club_uid
pub(crate) fn contract_buckets(expiries: &[Option<&str>], game_date: &str) -> Vec<ProfileBucket>
impl Store { pub(crate) fn league_benchmark(&self, club_uid: u32, today: &str) -> Result<Option<LeagueBenchmark>> }
```

  "First team" is the same pool as Squad Profile: contract at the club and `team_type = 0` (all the club's players if it has no first team).
- Produces (TS): `api.squadOverview(): Promise<SquadOverview | null>` calling command `squad_overview`.

- [ ] **Step 1: Write the failing tests** in `tests/squad_overview.rs`, building on `common::sample()` (set `game_date`, contracts, team types and injuries on its people as each test needs):

```rust
#[test] fn expiring_lists_first_team_contracts_ending_within_twelve_months() {
    // three first-team players expiring +3 months, +11 months, +14 months
    assert_eq!(uids(&o.expiring), vec![a, b]);               // +14 months left out, soonest first
}
#[test] fn top_wages_are_the_five_best_paid_in_the_first_team() { assert_eq!(o.top_wages.len(), 5); /* descending */ }
#[test] fn injuries_cover_every_team_injured_first() {
    // one first-team player injured 100 days, one U21 injured 10 days, one returning
    assert_eq!(stages(&o.injuries), vec!["injured", "injured", "returning"]);
    assert_eq!(o.injuries[0].injury_days, Some(/* the longer */));
}
#[test] fn youth_includes_players_out_on_loan_and_names_the_club() {
    // a U18 player at the club, and a 19-year-old with loan_from_club_uid = my club at another club
    assert!(o.youth.iter().any(|p| p.on_loan_at.as_deref() == Some("<borrowing club name>")));
}
#[test] fn no_league_competition_gives_no_benchmark() { assert!(o.league.is_none()); }
```

  In `tests/squad_analysis.rs`:

```rust
#[test]
fn overview_and_squad_profile_agree() {
    let o = store.squad_overview().unwrap().unwrap();
    let p = store.squad_analysis(SquadMode::Now).unwrap().unwrap().profile.unwrap();
    assert_eq!(o.contract_buckets, p.contract_buckets);
    assert_eq!(o.league, p.league);
}
```

- [ ] **Step 2: Run them to verify they fail**

Run: `cargo test -p fm-store --test squad_overview --test squad_analysis`
Expected: FAIL to compile (`squad_overview` not defined).

- [ ] **Step 3: Implement**
  - Split `load_league_benchmark` into `league_benchmark` (the competition lookup, per-club rows and ranks; unchanged SQL) and the attribute averages; `load_league_benchmark` calls `league_benchmark`.
  - Move the contract bucket counting and the five `ProfileBucket`s (labels and tones exactly as today) into `contract_buckets`; `build_squad_profile` calls it.
  - `squad_overview`: club from `my_club_uid` of the latest scan, date from `reference_date()`; one select over the club's contracts (`c.club_uid = ?1 OR c.loan_from_club_uid = ?1`) with `age_expr`, `{INJURY_ROW}`, `team_type`, and the borrowing club's name; build the four lists in Rust.
  - Command `squad_overview(state) -> Result<Option<SquadOverview>, String>`; bindings; `api.squadOverview`.
  - `real_db.rs`: `#[ignore]` test `squad_overview_speed` printing the time of `squad_overview()` and of `squad_analysis(SquadMode::Now)`, asserting `squad_overview` `< 100.0` ms.

- [ ] **Step 4: Run the tests to verify they pass**

Run: `cargo test -p fm-store` then `UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings` then `cargo test -p fm-app --test bindings`
Expected: PASS; `app/src/bindings.ts` gains `SquadOverview`, `OverviewPlayer`, and the new `FormationSlot` / `SquadAnalysisOptions` fields.

- [ ] **Step 5: Measure on the real database** (a copy: `FM_DB=<copy>`)

Run: `cargo test -p fm-store --release --test real_db squad_overview_speed -- --ignored --nocapture`
Expected: both times printed; `squad_overview` under 100 ms. Note the `squad_analysis` time in the commit message: if it is over about 500 ms, say so in the final report (the spec's lighter Best XI query becomes a follow-up).

- [ ] **Step 6: Commit**

```bash
git add crates/fm-store app/src-tauri app/src/bindings.ts app/src/lib/api.ts
git commit -m "Store: squad_overview for the Squad Overview tab, sharing league and contract code with Squad Profile"
```

---

### Task 3: Overview logic (`lib/overview.ts`)

**Files:**
- Create: `app/src/lib/overview.ts`, `app/src/lib/overview.test.ts`

**Interfaces:**
- Consumes: `FormationFit`, `FormationSlot`, `SquadView`, `SlotPick`, `LeagueBenchmark`, `OverviewPlayer`, `Filter` from `../bindings`; `outFor` from `./injury`.
- Produces:

```ts
export type BestXiInjured = "all" | "fit";
export const BEST_XI_INJURED_KEY = "squad.bestXi.injured";
export const isBestXiInjured: (v: unknown) => v is BestXiInjured;
export function pickedUids(view: SquadView): Set<number>;                       // starters of view.slots; empty when noXiPicked(view)
export function bestXiDiff(best: FormationFit, picked: Set<number>): { incoming: string[]; outgoing: string[] } | null; // null when picked is empty; names are short_name
export function injuredInXi(best: FormationFit): FormationSlot[];               // slots whose injury === "injured"
export function replacements(all: FormationFit, fit: FormationFit): { out: string; in: string }[] | "formation"; // "formation" when names differ
export function leagueRankText(league: LeagueBenchmark | null | undefined): string | null; // "#3 of 20 by CA"
export function injuryCounts(rows: OverviewPlayer[], picked: Set<number>): { out: number; returning: number; inXi: number };
export function teamTag(teamType: number | null): string | null;              // 10-11 "U21", >= 12 "U18", else null
export function overviewEmptyText(card: "injuries" | "youth" | "expiring"): string;
export function contractsSeeAll(clubUid: number): { filters: Filter[]; columns: string[] };
export function youthSeeAll(clubUid: number): { filters: Filter[]; columns: string[]; sort: { field: string; desc: boolean } };
```

  Check `team_type` values against `depthEntryTeamLabel` in `lib/squad.ts` and reuse it if it already maps them; then `teamTag` delegates to it.

- [ ] **Step 1: Write the failing tests** (`overview.test.ts`), with small hand-built objects:

```ts
it("diffs the best XI against the picked XI by uid", () => {
  expect(bestXiDiff(best /* uids 1..11 */, new Set([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 99]))).toEqual({ incoming: ["P11"], outgoing: [] });
});
it("gives no diff when FM has no XI picked", () => { expect(bestXiDiff(best, new Set())).toBeNull(); });
it("pairs replacements slot by slot in the same formation", () => {
  expect(replacements(allXi /* ST uid 11 injured */, fitXi /* ST uid 12 */)).toEqual([{ out: "Striker", in: "Backup" }]);
});
it("says the formation changed when it did", () => { expect(replacements(allXi, otherShape)).toBe("formation"); });
it("words the league rank", () => {
  expect(leagueRankText({ ...league, ca_rank: 3, club_count: 20 })).toBe("#3 of 20 by CA");
  expect(leagueRankText(null)).toBeNull();
});
it("counts injuries and those in the picked XI", () => {
  expect(injuryCounts(rows /* 2 injured, 1 returning, uid 5 injured */, new Set([5]))).toEqual({ out: 2, returning: 1, inXi: 1 });
});
it("has an empty sentence per card", () => {
  expect(overviewEmptyText("injuries")).toBe("No injuries.");
  expect(overviewEmptyText("youth")).toBe("No U21 or U18 players.");
  expect(overviewEmptyText("expiring")).toBe("No first-team contracts end in the next 12 months.");
});
it("builds the See all filters for the club", () => {
  expect(contractsSeeAll(676).filters).toContainEqual({ field: "club_uid", op: "eq", value: 676 });
  expect(contractsSeeAll(676).filters).toContainEqual({ field: "team_type", op: "eq", value: 0 });
  expect(contractsSeeAll(676).columns).toEqual(["wage", "expires"]);
  expect(youthSeeAll(676).filters).toContainEqual({ field: "age", op: "lte", value: 21 });
  expect(youthSeeAll(676).sort).toEqual({ field: "pa", desc: true });
});
```

- [ ] **Step 2: Run them to verify they fail**

Run (PowerShell, in `app/`): `npm test -- overview`
Expected: FAIL ("Cannot find module './overview'").

- [ ] **Step 3: Implement the functions** listed in Interfaces. Check the `Sort` type in `bindings.ts` and shape `youthSeeAll(...).sort` to it.

- [ ] **Step 4: Run them to verify they pass**

Run: `npm test -- overview`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add app/src/lib/overview.ts app/src/lib/overview.test.ts
git commit -m "Overview logic: best XI diff, replacements, league rank, injury counts, See all filters"
```

---

### Task 4: One header card with the tabs (`SquadHeader`)

**Files:**
- Create: `app/src/components/SquadHeader.tsx`
- Modify: `app/src/views/Squad.tsx` (remove `ClubHeader`, `ClubStrip`, `SquadToolbar`; `SquadTab` gains `"overview"`; default tab `"overview"`; load `api.squadOverview()` on mount and on `dataVersion` / `attempt`, independent of the tab)
- Modify: `app/src/styles/squad.css` (header rules; remove the old `.squad-head`, `.squad-club-strip`, `.squad-toolbar` rules that nothing uses any more)

**Interfaces:**
- Consumes: `ClubRow` (`head_coach_uid`, `captain_uid`, `vice_captain_uid` and names, facility levels), `SquadOverview.league`, `leagueRankText` (Task 3), `SQUAD_VIEWS`, the staff metrics code moved from `ClubHeader` unchanged.
- Produces:

```tsx
export type SquadTab = "overview" | "players" | "analysis" | "staff";
export function SquadHeader(props: {
  view: SquadView; club: ClubRow | null; tab: SquadTab; onTab: (t: SquadTab) => void;
  mode: SquadViewChoice; onMode: (m: SquadViewChoice) => void;
  league: LeagueBenchmark | null;            // from squad_overview; null hides League rank
  staffView: StaffSquadView | null; staffCaps: Record<string, number>;
  onOpenPerson: (kind: "player" | "staff", uid: number) => void;
}): JSX.Element
```

  Layout per the spec: top row = crest + name + facts | people (Head coach → staff, Captain / Vice captain → player, as buttons styled as links calling `onOpenPerson`; plain text when the uid is null) | facilities line (`Training … · Youth … · Academy … · Recruitment …`, words from `levelWord`) | metrics (First team, Avg CA / PA, Avg age, League rank; Staff tab: today's staff metrics). Bottom row = `role="tablist"` underline tabs Overview, Players, Analysis, Staff, then "Judge by" + the segmented switch (Staff: `CA | PA`, as today). Keep the stale-tactic note under the card on the Players tab. Tabs: ←/→ move between tabs (roving `tabIndex`), Enter/Space select.

- [ ] **Step 1: Implement** `SquadHeader` and wire it into `Squad.tsx`. The Overview tab body is a placeholder `<p className="muted">Overview</p>` until Task 5. `isTab` accepts `"overview"`; `loadJson(TAB_KEY, "overview", isTab)`.

- [ ] **Step 2: Type-check and run the tests**

Run (PowerShell, `app/`): `npm run build` then `npm test`
Expected: build succeeds; all tests PASS (`themeCss.test.ts` included).

- [ ] **Step 3: Check in the live app** (`windows-ui-check`, scratch DB): the header is one card; the tabs switch; the head coach and captain open their profiles in the drawer; League rank shows; Staff tab still shows the staff metrics; a narrow window wraps the people zone under the name without horizontal scroll.

- [ ] **Step 4: Commit**

```bash
git add app/src/components/SquadHeader.tsx app/src/views/Squad.tsx app/src/styles/squad.css
git commit -m "Squad: one header card carrying the tabs and the Judge-by switch; Overview tab added"
```

---

### Task 5: The Overview tab

**Files:**
- Create: `app/src/components/FormationPreviewCard.tsx` (moved out of `SquadAnalysis.tsx`, extended)
- Create: `app/src/components/SquadOverview.tsx` (the tab and its five cards)
- Create: `app/src/styles/squad-overview.css`; import it in `app/src/styles.css` after `squad-analysis.css`
- Modify: `app/src/components/SquadAnalysis.tsx` (import the moved card), `app/src/views/Squad.tsx` (render the Overview; load its Best XI)

**Interfaces:**
- Consumes: Task 1 (`exclude_injured`, slot injury fields), Task 2 (`SquadOverview`), Task 3 (all of `lib/overview.ts`), `InjuryMark` / `InjuryTag` (`components/InjuryTag.tsx`), `outFor`, `formatWage` / `formatMoney` (`lib/money.ts`), `useNav().openPlayers`, `ListPhoto`, `CompareButton` not needed.
- Produces:

```tsx
export function FormationPreviewCard(props: {
  formation: FormationFit; heading: string; mode: SquadMode; onOpen: (uid: number) => void;
  rank?: number | null; note?: string | null;
  /** Slots whose player is not in the user's picked XI get the "new" ring. */
  newUids?: Set<number>;
  /** Extra controls in the card head (the injury switch). */
  controls?: ReactNode;
  /** Shown under the pitch. */
  footer?: ReactNode;
}): JSX.Element
export function SquadOverview(props: {
  view: SquadView; overview: SquadOverview | null; overviewError: string | null;
  bestXi: { state: "loading" } | { state: "error"; message: string } | { state: "ready"; value: FormationFit | null; other: FormationFit | null };
  injured: BestXiInjured; onInjured: (v: BestXiInjured) => void;
  mode: SquadViewChoice; balance: number | null;
  onOpen: (uid: number) => void; onAnalysis: () => void;
}): JSX.Element
```

  `bestXi.other` is the formation from the opposite switch setting, when loaded, used only by `replacements()` for the Fit only footer; when it is not loaded the footer shows only the injured count.

- [ ] **Step 1: Wire the data in `Squad.tsx`**
  - State `injured: BestXiInjured` from `loadJson(BEST_XI_INJURED_KEY, "all", isBestXiInjured)`, saved on change; shared with Task 6.
  - When the Overview has been visited (like `analysisVisited`): `api.squadAnalysis({ mode, back_line: "all", allow_asymmetric: false, pinned: [], exclude_injured: injured === "fit" })` → `formations[0] ?? null`; in Fit only also fetch with `exclude_injured: false` for `other` (and vice versa is not needed: the All footer uses `injuredInXi`).
  - `pickedUids(view)` for Starts tags and the diff; when `noXiPicked(view)` it is empty (Review Focus 1).

- [ ] **Step 2: Build the cards** in `SquadOverview.tsx`, grid per the spec (`470px 1.25fr 1fr 1fr`, two rows; Best XI col 1 rows 1–2; Finances & Contracts cols 2–3 row 1; Injuries col 4 rows 1–2; Best Youth col 2 row 2; Top Performers col 3 row 2; below 1500 px two columns, page may scroll). Exact copy:
  - **Best XI:** heading "Best XI", formation name, switch `All | Fit only` (`aria-pressed` buttons, like the Judge-by switch), link "Analysis →" (`onAnalysis`). Footer: "XI average {avg} vs your XI {picked avg}" (picked avg = `view` starters' mean score, as the Analysis "Your formation" row; omit "vs your XI …" when no XI picked); "In: … · Out: …" from `bestXiDiff`; All: "{n} injured in this XI: {name} ({outFor})…" when `injuredInXi` is non-empty; Fit only: "{out} (injured) → {in}" per pair, or "Formation changes without injured players" for `"formation"`. Injured slots show `InjuryMark` on the token; returning players the amber mark.
  - **Finances & Contracts:** heading "Finances & Contracts", sub "first team · wages per {period}". Tiles: "Transfer budget" and "Wage budget" show "—" with the dashed amber needs-scan style (stage 2 fills them); "Wage bill" = `league.weekly_wage` with "#{wage_rank}" when `league` is present (else the sum of first-team wages is **not** recomputed in the UI: show "—"); "Balance" = `club.balance`. Bar "Wage bill against budget" rendered empty with "needs scan". "Contracts by years left": the five `contract_buckets`. Right: "Expiring within 12 months ({n})" table (Player, Pos, Age, CA, Wage, Expires; tags Starts / Injured / Returning) or `overviewEmptyText("expiring")`; "Highest wages" line from `top_wages`; "See all in Players →" via `openPlayers(contractsSeeAll(club_uid))`.
  - **Injuries:** heading "Injuries", counts "{out} out · {returning} returning · {inXi} in your XI" (drop the last part when no XI picked). Section 1 table (Player + position + team tag, Injury, Out for = `outFor(injury_days)`); section "Back in training, not fully fit" (Player, Injury, "fit {d MMM}" from `injury_fit`); tags Starts and Best XI. Empty: `overviewEmptyText("injuries")`.
  - **Best Youth:** heading "Best Youth", sub "U21 and U18 by PA", columns Player, Team, Age, Pos, CA, 3Y, PA; tags Injured, "At {club}" when `on_loan_at`; "See all →" via `youthSeeAll`. Empty: `overviewEmptyText("youth")`.
  - **Top Performers:** dashed frame, heading "Top Performers", sub "needs season stats scan", five skeleton rows, note "Season stats are not read yet."
  - Every player name is a link-styled button calling `onOpen(uid)` (the Squad drawer), as elsewhere on this screen. Each card shows its own loading text and error with a "Try again" button; one failing card does not blank the tab.

- [ ] **Step 3: Type-check and run the tests**

Run: `npm run build` then `npm test`
Expected: PASS.

- [ ] **Step 4: Check in the live app** (`windows-ui-check`, scratch DB, window maximised): compare with the mock-up; flip `All | Fit only` (Bradley leaves the Best XI in Fit only on the Liverpool save; the footer names the replacement); flip CA / Forecast / PA; open a profile from each card; See all links land on the Players list with the club filter; a save with no XI picked shows no "vs your XI".

- [ ] **Step 5: Commit**

```bash
git add app/src/components app/src/views/Squad.tsx app/src/styles
git commit -m "Squad: Overview tab with Best XI, Finances & Contracts, Injuries, Best Youth"
```

---

### Task 6: Analysis tab changes

**Files:**
- Modify: `app/src/components/SquadAnalysis.tsx`, `app/src/views/Squad.tsx`, `app/src/styles/squad-analysis.css`
- Test: `app/src/lib/squadAnalysis.test.ts` (only if a helper changes)

**Interfaces:**
- Consumes: `injured` / `onInjured` from `Squad.tsx` (Task 5 state), `FormationPreviewCard` (Task 5).
- Produces: `SquadAnalysis` props gain `injured: BestXiInjured; onInjured: (v: BestXiInjured) => void`; prop `noXi` and the "Your Formation" card are removed.

- [ ] **Step 1: Implement**
  - Remove the `FormationPreviewCard heading="Your Formation"` block; `sa-top-grid` always has two columns (drop `data-cols="3"` rules). The "Your formation" `tfoot` row stays.
  - Put the `All | Fit only` switch in the Best Formations controls, beside the back-line toggles; pass `exclude_injured: injured === "fit"` in the Analysis `squadAnalysis` call in `Squad.tsx` (add `injured` to its effect's dependencies).
  - Pins: in Fit only, a pinned player whose slot has `injury === "injured"` shows the injury mark on his pin chip and the note "Pinned despite injury".
  - `SquadProfileCard`: remove the Contracts block (the `sa-prof-pair` keeps Age Curve alone, full width).

- [ ] **Step 2: Type-check and run the tests**

Run: `npm run build` then `npm test`
Expected: PASS.

- [ ] **Step 3: Check in the live app**: Analysis shows two top cards; the switch on Analysis and on the Overview is the same setting (flip one, the other follows); Squad Profile has no Contracts block; pin an injured player in Fit only and see the note.

- [ ] **Step 4: Commit**

```bash
git add app/src/components/SquadAnalysis.tsx app/src/views/Squad.tsx app/src/styles/squad-analysis.css
git commit -m "Analysis: shared injury switch, Your Formation card and Squad Profile contracts removed"
```

---

### Task 7: Tips, docs and the final check

**Files:**
- Modify: `app/src/lib/tips.ts`, `CLAUDE.md` (the Squad screen paragraph in Current state), `docs/backlog.md` (stages 2 and 3 as open items, the lighter Best XI query if Task 2 step 5 called for it)

- [ ] **Step 1: Add tips** (date `2026-12-05`):

```ts
{ id: "squad-overview", added: "2026-12-05", text: "Open the Squad screen's Overview tab for your best XI, injuries, contracts and best youngsters, each with a link to the full list." },
{ id: "best-xi-fit-only", added: "2026-12-05", text: "On the Squad screen, switch Best XI to Fit only to leave injured players out of the best XI and the Analysis formations." },
```

- [ ] **Step 2: Run everything**

Run: `cargo test --workspace` then (PowerShell, `app/`) `npm test` and `npm run build`
Expected: all PASS.

- [ ] **Step 3: Screenshots** with `windows-ui-check` on a scratch copy of the database: Overview (All and Fit only), Players tab under the new header, Analysis, Staff tab header. Share them as one Orca inline visual, cropped, a caption each.

- [ ] **Step 4: Commit**

```bash
git add app/src/lib/tips.ts CLAUDE.md docs/backlog.md
git commit -m "Squad Overview: tips, CLAUDE.md and backlog"
```
