# Milestone 4: squad (Best XI, depth, better options) — design

Date: 2026-11-19. Status: built through step 4 and two follow-ups, every position on the pitch and the role picker (2026-11-20; `2026-11-20-squad-all-positions-design.md`). Step 5, staff, is not built. As built, "Better options" is called "Transfer targets" and "Best anywhere" is "Best available"; the targets list the top 10 and can be filtered by age, Wonderkids, Contract ending and Transfer listed.

## Intent

The user plays FM and wants the companion app to answer three questions about their own club, for players and for
staff:

1. **Who is my best starting XI?**
2. **Does every position have enough cover?**
3. **Who elsewhere is better than what I have, now or in the future?** Shown two ways, chosen by the user: the best
   anywhere, and realistic targets.

Today the app can rate one player's roles in his profile, but nothing looks at a squad as a whole, and nothing ranks
players by role across the database. Milestone 4 in `docs/design.md` ("Best XI, squad analysis, recommended players and
staff") is this work.

## Goals

- A **Squad** screen for the user's club (the manager's club from the latest scan, `my_club_uid`), with a **Players**
  tab and a **Staff** tab.
- **Players: Best XI.** Eleven players, one per slot of a formation, each scored in the slot's role; each player used
  once; the total as high as possible.
- **The formation** comes from the user's own tactic, read from their save file (`docs/tactics.md`). When it cannot be
  read (no save file, an unknown format, a game version not checked), the app picks the best-fitting shape from a list
  of common formations (the "best fit" fallback, option B in the discussion). The user can also switch to best fit, or
  pick another shape, by hand.
- **Players: depth.** For each slot, everyone at the club (first team, B and youth teams; anyone under contract with
  the club) ranked by that slot's role score, with a cover verdict per slot.
- **Players: better options.** For each slot, players at other clubs who score higher in the slot's role. Two lists,
  switched by the user:
  - **Best anywhere:** everyone, ranked by score.
  - **Realistic:** the same ranking, limited by the user's limits (transfer value, wage, and optionally the player's
    club reputation compared with the user's club). The limits are per save.
  Each list has a **Now** view (current score) and an **At PA** view (score with attributes at potential, the existing
  projection), labelled as a ceiling, not a forecast.
- **Staff.** For each staff job, the club's people ranked by a job score, a cover verdict, and better options elsewhere
  with the same Best anywhere / Realistic switch (Realistic: wage and reputation). No At PA view for staff.
- Opening a candidate opens the existing profile drawer; the star and compare buttons work as elsewhere.

## Non-goals

- Out-of-possession roles (no scoring model holds; `docs/backlog.md` section 2). The XI uses the in-possession shape
  and roles; the out-of-possession shape is read but only shown.
- Live, unsaved tactic edits: the save file changes only when the game saves. The screen says when the tactic was
  saved.
- Injuries, suspensions, condition, match fitness, morale, international duty: not read by the scanner.
- Picking a team for a particular match or opponent.
- Writing anything to the game or the save file. The save is read from disk, never opened for writing.
- Transfer feasibility beyond the user's limits (whether the club would sell, whether the player would come). Not read.
- A growth forecast. "At PA" is the existing attributes-at-potential ceiling.

## Anti-goals (would make it a failure even if it works)

- Showing "Realistic" players the user could never sign, because the limits were ignored or defaulted badly.
- A Best XI that contradicts the game's own idea of a player's position (a player in a slot whose position he is
  not rated for).
- Presenting At PA as a prediction.
- A screen that takes seconds to open. Ranking all players in a role must be a database lookup, not a computation on
  open.

## Constraints

- Project rules (`CLAUDE.md`): the scanner is read-only; no offsets in Rust code (every offset in a layout file); a
  failed or partial scan leaves the database unchanged; `fm-memory` behind a trait.
- **New data source: the save file.** It is a second reader beside the memory scanner. It reads a copy of the bytes
  (open read-only, never lock or write). Its format knowledge (the tactic record's markers, the slot record layout,
  the position bit order) is data in the layout file, not Rust constants, so a game patch is a layout change.
- Role scores come from `fm-store::roles` (`roles/fm27.json`, in-possession only). The scoring was fitted to order one
  player's roles, not to rank different players at one role; ranking players by it is an assumption to check against
  the game (see Open questions).
- The save is about 200 MB decompressed (zstd frames). Reading it must not slow the scan or the window: it runs in
  the background and at most once per save file change.
- Data size: about 44,500 players in the current database; a role score per role at each position rated 12+ is
  roughly a million rows.

## Approaches

Three choices were weighed. The first was the user's; the other two are the builder's (Claude's) calls.

**1. Where the formation comes from (the user's choice, refined by research).**
- *You set it in the app:* the user picks a shape and a role per slot. One-off setup; no game reading.
- *The app picks the best-fitting shape:* no setup, but may not match how the user plays. The user chose this first.
- *Read it from the game:* tried in memory (2026-11-19) and set aside; found in the save file and confirmed by a
  controlled change. **Chosen: read from the save; best fit when it cannot be read; a manual pick always available.**

**2. When role scores are computed (builder's call).**
- *On open:* score the squad and every candidate when the screen opens. Needs every player's attributes (millions of
  rows) on each open: seconds. Rejected.
- *At scan time, stored (chosen):* the scan writes one row per player, position (rated 12+) and role, with the current
  score and the score at PA. Squad and candidate lists become indexed lookups. Same table later serves the Players
  list's role filter and columns (`docs/backlog.md`, "Position and role filters", option B).
- *Squad on open, candidates stored:* mixes two code paths for the same number. Rejected.

**3. How the tactic gets into the database (builder's call).**
- *Read the save during the scan (chosen):* the scan already knows the save (name and Cloud/Local flag, `save` table).
  After the memory scan's transaction, a second step reads the save's tactic and writes it in its own transaction. A
  missing or unreadable save never fails the scan; the Squad screen falls back to best fit and says why.
- *Read the save when the Squad screen opens:* fresher if the user saved after scanning, but 200 MB of decompression
  on open. Rejected; instead the screen offers "Re-read tactic" when the save file is newer than the stored tactic.

## Design

### Data

New tables (schema migration, version 14):

- `player_role (person_uid, position, role, score, score_at_pa)`: one row per player, position rated 12+ and
  role offered there; `score_at_pa` is null when PA is not above CA. Index on `(role, position, score)` and on
  `(role, position, score_at_pa)`. Written by the scan in the same transaction as the players, from `fm-store::roles`
  and `fm-store::potential` (the same functions the profile uses, so the numbers match the profile). It holds the
  latest scan only and is replaced by each scan, like the player table; no history (builder's call: a million rows
  per scan would be most of the database's growth). The write's cost is measured with the full-size benchmark
  (`cargo test -p fm-store --release --test size`).
- `tactic (save_id, slot, name, read_at, save_file_time, source)`: the user's tactics read from the save; `slot` is
  the game's tactic slot when known.
- `tactic_position (save_id, slot, index, phase, position, side, role_code, role)`: 11 rows per phase (`ip`, `oop`);
  `role_code` is the raw byte; `role` is the role name once the mapping is known, else null.
- `squad_limits (save_id, max_value, max_wage, max_club_reputation_gap)`: the Realistic limits, user data (never touched
  by a scan).
- `formations/fm27.json` (data, embedded at build time like `roles/fm27.json`): the common shapes for best fit, each
  slot with a position and a default role.
- `staff/fm27.json` (data): staff jobs, the contract job types that belong to each, and the attributes (with weights)
  that make the job score.
- The layout file gains a `save_tactic` block: the record markers, slot record layout and position bit order from
  `docs/tactics.md`.

### Best XI

- Slots: the in-possession shape of the active tactic (or best fit). A slot's role: the tactic's role when decoded;
  until then, for each player, his best role at that slot's position.
- Candidates for a slot: the club's players rated 12+ at the slot's position (the game lists roles only from 12).
- Assignment: maximise the sum of scores with each player in at most one slot (the assignment problem; 11 slots and a
  squad of at most about 60: an exact solver, such as the Hungarian method, runs instantly).
- Best fit: run the assignment for every shape in `formations/fm27.json` and pick the highest total. The screen
  shows the chosen shape and lets the user pick another.

### Depth

- For each slot, every club player rated 12+ at the position, ranked by score in the slot's role, the starter first.
- Cover verdict per slot: **Covered** when the best backup is within a set gap of the starter's score, **Thin** when
  the only backups are further behind, **None** when nobody else is rated 12+ there. The gap is a constant to tune
  against real squads (starting value: 1.0 point on the role score scale; builder's call).

### Better options

- For a slot: players at other clubs, rated 12+ at the slot's position, whose score in the slot's role is above the
  starter's. Now: current score; At PA: `score_at_pa`, compared with the starter's current score and shown beside the
  starter's own At PA.
- Best anywhere: top 50 by score. Realistic: the same, filtered by `squad_limits` (value, wage; the club reputation gap
  is optional). Gender follows the user's club (a women's club gets women players). Free agents are included in both.
- Realistic limits start unset; until the user sets them the Realistic list shows a short form with suggested values
  (value up to the club's balance, wage up to the club's highest current wage), so the list is never filtered by
  numbers the user has not seen (builder's call, from the anti-goals).
- The club reputation gap means: leave out players whose club's reputation is above the user's club's by more than
  the gap (a player at a much bigger club is unlikely to move). Off by default.
- The side of a doubled position (left or right DC) does not change the score: role scores do not use foot (ruled out
  in the role research).
- Each row: name, age, club, the score and how far above the starter, value, wage, and the usual star and compare
  buttons.

### Staff

- Jobs (first cut, to check against the game's staff screens): head coach and assistant; coaches per training area;
  goalkeeping coach; scouts; physios; sports scientists; analysts. Each job's score is a weighted average of the
  attributes `staff/fm27.json` lists (stored attributes include `coaching_attacking`, `coaching_defending`,
  `coaching_fitness`, `coaching_possession`, `coaching_tactical`, `coaching_technical`, `coaching_set_pieces`,
  `gk_shot_stopping`, `gk_handling`, `gk_distribution`, `tactical_knowledge`, `judging_player_ability`,
  `judging_player_potential`, `physiotherapy`, `sports_science`, `analysing_data`, `motivating`, `determination`,
  `people_management`, `working_with_youngsters`).
- The club's staff per job (by contract job type), ranked; cover per coaching area: Covered when at least two coaches
  score well in it (the threshold a constant to tune), Thin with one, None with none.
- Better options: staff elsewhere above the club's best in that job; Best anywhere and Realistic (wage, reputation).
  Staff job scores are computed on open: there are far fewer staff (about 120,000 people, a handful of attributes per
  job) and no projection, so this is a single query per job; if it proves slow, store it like `player_role`.

### Screen

```
Squad   [Players | Staff]          Tactic: Positive 4-3-3-0 DM Wide (your save, 19 Nov 10:58)  [Best fit ▾]
┌──────────────── pitch ────────────────┐ ┌──── slot: AMC ─────────────────────────────┐
│        Dembélé AMC 15.2  ● covered     │ │ Depth: Dembélé 15.2 · Doué 14.6 · Mayulu 12.1│
│  Kvara AML 14.8 ●    Doué AMR 14.6 ◐   │ │ Better options  (Best anywhere | Realistic)  │
│     ...                                │ │                 (Now | At PA)               │
│        Safonov GK 13.9 ○ none          │ │ name   age club   score  +gap  value  wage  │
└────────────────────────────────────────┘ └─────────────────────────────────────────────┘
```

- A new top-bar link, **Squad**. The pitch shows each slot with the starter, his score and a cover mark; clicking a
  slot fills the panel with depth and better options. Realistic limits are edited above the list and saved per save.
- Staff tab: a table per job group with the club's people, cover marks, and the same better-options panel.
- A start-screen tip (`app/src/lib/tips.ts`) for the Squad screen and for switching between your tactic and best fit.

### Squad screen redesign (agreed 2026-11-19, after steps 1-2 were built)

The first build worked but the user found the pitch too big and bland, the shape list unnecessary, and the depth and
cover rules too loose. Agreed changes:

- **Who can play a position:** rated **15+** there (the game's "Accomplished"; 12-14 is "Competent", checked in the
  game, `docs/verification.md`). This applies to the XI, depth and cover on this screen. The profile's role list keeps
  12+, the game's own listing threshold. `player_role` still holds 12+ rows; the screen filters on the rating.
- **Readiness:** only **first-team** players count as cover. Youth and B-team players are shown **dimmed** in the
  depth list and never count as cover today; one of them is **future cover** when his score at PA is within the gap
  of the starter. An age-based rule is deferred (the user's choice: "we can include those later").
- **Cover follows the formation:** a position used n times in the shape needs n backups. **Covered** when at least
  n first-team players outside the XI score within 1.0 of the slot's starter; **Thin** when there are fewer such
  backups, but at least one first-team backup at the position; **No cover** when there is none. Future cover is shown
  beside the verdict, not instead of it.
- **Depth list:** photo, flag, name, role, score; the slot's starter first, then by score; players starting elsewhere
  say where ("Starts at DM"); youth and B team dimmed; the top 5 with "Show all".
- **Formation control:** no list of shapes. A two-way switch **Your tactic | Best fit** once the tactic is read from
  the save (step 3), with when the save was written; until then, or when the save cannot be read, best fit only and
  no control. `formations/fm27.json` stays as the shapes best fit tries.
- **Pitch:** vertical, drawn like the profile's pitch (touchlines, boxes, centre circle, mown stripes) and sized to
  fit the window without scrolling. Each slot is a token: round photo, a small score badge, a nation flag, the name
  underneath, and a coloured ring for cover (and a mark for future cover).
- **Club header and card:** badge, name, league logo, nation flag; a card with reputation level, balance,
  facilities, head coach, captain, first-team average age and PA (all already in the database).
- **Out of possession:** not shown until out-of-possession roles have ratings (backlog, parked).

**Decision, 2026-11-19, after step 3 was built: best fit is removed.** The user asked to drop it. The Squad screen builds
the XI only in the shape of the user's tactic (read from the save, step 3). Without a usable tactic (a Cloud save, no
save file, an unreadable tactic) the view has no slots and says why; `needs_rescan` now means the database holds no
role scores at all. `formations/fm27.json`, the "Your tactic | Best fit" switch and the `source` argument of the
`squad` command are gone. The sections above that describe best fit (Goals, Approaches 1, the Best XI section, the
screen sketch) are kept as the history of the design.

### Build order

1. `player_role` written by the scan (and its read side), checked against the profile's role card for the same
   players. Also unblocks the Players list's role filter (backlog).
2. Best XI and depth with best fit (`formations/fm27.json`) and the Squad screen's Players tab.
2a. The redesign above, still on best fit.
3. Read the tactic from the save (positions; role names once decoded) and use it in place of best fit.
4. Better options for players (Best anywhere, Realistic, Now, At PA).
5. Staff tab: jobs, cover, better options.

Each step stops for verification, as `docs/design.md` asks.

## Open questions (left to research or the builder)

| Question | Why it matters | Who |
|---|---|---|
| Role byte in the save -> role name | Until known, the XI uses each player's best role at the slot's position, not the tactic's role. | Research (`docs/tactics.md`) |
| Which saved tactic is active | The save holds several tactic records. | Research |
| Ranking different players by role score | The score was fitted within one player; check the top few per role against the game (a scout report or the squad screen's suitability). | Research, before step 4 |
| Staff job attributes and weights | First cut is a guess; check against the game's staff ratings. | Research, before step 5 |
| Which save file is the user's | Local saves are in `Documents\Sports Interactive\Football Manager 27\games`; where Cloud saves are kept is not known. | Builder, step 3 |
| The cover gaps (players 1.0 point; staff "scores well") | Starting constants; tune on real squads. | Builder |
| The common shapes for best fit | Start from the game's preset shapes seen in the save (4-3-3 DM Wide, 4-2-3-1 DM AM Wide, 4-4-2 2DM, 4-1-4-1 DM, 5-2-3 DM Wide, 5-2-2-1 DM AM, 4-4-1-1 2DM). | Builder |
