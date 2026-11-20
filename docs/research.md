# Research tracker

Research done alongside the build plan (`docs/design.md`). Each item says what it is for, what it needs and
where it stands. Results live in their own docs; this file only tracks them. The project-wide list of what is
open, deferred, unchecked or decided against is `docs/backlog.md`.

Last verified 2026-11-14, after PR #8: every path below exists, and the numbers match `roles/fm27.json` (its
`scoring._note`) and `docs/potential.md`.

Status: **done**, **open** (a question we can still answer), **future** (wanted, not now), **parked** (set aside
on purpose).

## Done

| Item | Result | Where |
|---|---|---|
| Role ratings, in possession | Score fitted to the order FM27 lists roles in: key 3, preferable 1, unnecessary -1.5, position familiarity 0.12 per point, `moves_to` on four roles (Inside Forward, Inside Winger, Playmaking Winger to AMC; Advanced Centre-Back to DM), roles listed at positions rated 12+. Kendall tau 0.83 on 181 in-game lists, 0.80 on 35 never used for fitting. Foot, versatility and a pace boost ruled out. | `roles/fm27.json`, `fm-store::roles` |
| CA from attributes | Per-position weighted sum. Displayed 1-20 values: about 4 CA error. Raw 0-100 values, max over the positions rated 15+, plus a cost for extra positions: about 2.1 CA, 72% within 2. Not exact. | `docs/potential.md` |
| Attributes at PA | Per-position regression, then fitted onto the target CA. About 1.3-1.5 per attribute for young players who grow (1.13 over all held-out players); holds when extrapolating. The regression is used only inside its range (at most 40 CA of change, age held to 15-24 for growth); beyond that the CA fit spreads the rest by CA cost. A ceiling, not a forecast. | `docs/potential.md`, `models/fm27-potential.json`, `fm-store::potential` |
| Which position the projection uses | The group of his best in-possession role's position (Messi: Free Role, so AMC), not his best-rated position. | `docs/potential.md` |
| Raw attribute export | `fm-cli raw-attributes --out file.csv`: CA, PA, positions and attributes as stored (0-100). | `crates/fm-cli/src/raw_attributes.rs` |
| Role ratings and attributes at PA in the app | A Best roles card (top 5 role-and-position pairs), a `CA | PA` switch, the PA view with its changes, role highlighting in the Attributes card. Rust scoring checked against an independent JS version and 25 of the game's own role orders. | PR #8; `app/src/components/RolesCard.tsx`, `app/src/lib/roles.ts`, `app/src/lib/atPa.ts` |
| Third-party role-weight table (FM24 roles, 0/1/3/5) | Not usable for FM27 role ratings (worse fit to the game's role order) or for CA (7.0 CA error against 2.3). | - |

## Open

### 2. Track one save over time

**Needs:** the user plays the Liverpool save on; a scan (`fm-cli scan --db ...` and `fm-cli raw-attributes`)
every few in-game months.

Real development of the same players in the same world. Tests the projection and the forecast directly, shows
how CA changes turn into raw attribute changes, and whether learning a new position uses up growth. Also fixes
the forecast's biggest weakness: young players' PA is re-rolled in a different save.

### 3. Look for the published CA formula

**Needs:** a web search; the raw-value CSVs we have.

FM-Arena and FM Scout threads on attribute CA costs. If a real formula exists (per-position weights, feet, extra
positions), check it against the raw data; it might close the last 2 CA.

### 4. Winger at ML/MR, and near-ties

**Needs:** more in-game role lists of wide players (Claude Code desktop prompt, as before).

The one systematic miss in the role order, and the many roles whose scores are within about 0.3 of each other,
which the game may order the other way (the app no longer marks these). Only worth it if it shows up as a problem
in the app.

### 6. Raw attributes in the database

**Needs:** a schema change (fm-store migration) and a scanner change.

CA from attributes would be about twice as accurate (2.1 against 4.1 CA) and the projection a little sharper.
Only if a feature needs that precision.

### 7. The user's tactic (formation and roles), for the milestone 4 Best XI

**Needs:** the open items in `docs/tactics.md`: role byte to role name, the players in each slot, which saved tactic
is active, a second save.

Started 2026-11-19. The formation is read from the save file: each tactic is a packed record found by name, 11 slots
with an in-possession and an out-of-possession position each (a position bitmask), checked by moving a striker to AMC
and saving. Memory was tried first and set aside. Players are referred to by a short ID at person + 0x8.

## Future

### 1. Growth forecast: how far and how fast a player will grow

**Status:** future (set aside 2026-11-13 in favour of showing the attributes at PA). **Needs:** the two scan
databases we already have; no game time.

Expected CA in about four years, with a range, and the chance of reaching PA, from age, CA, PA and personality.
Would feed the attributes-at-PA model with a realistic target instead of PA. Plan and caveats: see below.

## Parked

### 5. Out-of-possession roles

Set aside 2026-11-13, restarted 2026-11-14, parked 2026-11-15. `roles/fm27.json` has 39 out-of-possession roles read from FM27 profile screenshots (key and preferable attributes, role lists per position). 164 role orders (80 Liverpool, 84 Arsenal) were collected; no scoring rule holds on the second club: the best rules fitted on Liverpool reach Kendall tau 0.52-0.57 on Arsenal (0.80 for in possession on a held-out club). Only the 12+ listing threshold and an Outlet penalty hold on both. Not shown in the app. Evidence, and what reopening it needs, in `docs/backlog.md`; data and scripts in `research/roles/`.

## Attributes at PA in the app: what was built, what is left

**Built (PR #8).** A `CA 172 | PA 200` switch above the Best roles and Attributes cards. In the PA view each
attribute shows its projected value with the change beside it (green up, red down); determination, leadership,
aggression and jumping reach are dashed (the model is off by 2-3 for them); the feet never change. The roles are
re-rated on the projected attributes and a bare `PA` pill marks both card headings. Players at their ceiling get the
same switch. No probability of reaching PA and no timeline is shown: that is item 1, not built.

**Left, all in `docs/backlog.md`:** the Players list (stored projections, "at PA" columns and filters, role-fit
columns), age gates and guard rails, a position picker for the projection, role-focused development.

## Item 1 in detail: growth forecast

**Question.** Given a player today (age, CA, PA, personality, club), what will his CA be in about four
in-game years, how wide is the range, and how likely is he to reach his PA?

**Why.** "Attributes at PA" answers "if he reaches his PA"; at most 6% of any age group did within four years.
The forecast answers "what will he probably become", and its expected CA can be fed into the same projection
model to show likely attributes, not just the ceiling.

**Data.** The 59,905 players matched between the Liverpool save (2026-07-13) and the Aveley save (2030-06-21),
3.94 years apart. For each: CA and PA in both saves, age, position, and from the 2026 scan the hidden
personality (adaptability, ambition, loyalty, pressure, professionalism, sportsmanship, temperament,
controversy), the attributes determination, injury proneness and consistency, his own reputation (home,
current, world), and his club with its first team's reputation.

**Method.**
1. Target: CA in 2030 (or CA gained). Inputs: 2026 age, CA, PA - CA (headroom), position group, personality,
   determination, injury proneness, his reputation, his club's reputation.
2. Baseline: the average gain for the player's age and headroom only.
3. Model: a regression (or a small tree model) on the inputs; also predict the spread (10th and 90th
   percentile), so the app can show a range.
4. Chance of reaching PA: share of similar players (same age band, headroom, personality band) whose 2030 CA is
   within 2 of PA.
5. Test on a held-out fifth: does personality beat the age-and-headroom baseline, and by how much?

**What the app would show (example).** "In 4 years: CA about 152 (range 138-163). Chance to reach his PA of
175: about 15%." Then the attributes at that expected CA from the projection model.

**Known problems, to handle or state.**
- **Young players' PA was re-rolled.** Only 6-16% of players aged 20 or under have the same PA in both saves.
  For them, the Aveley CA grew towards a different PA. Options: fit on players whose PA is the same in both
  saves (mostly 21+), use the Aveley PA as the target's headroom for training only, and say how much this
  limits the forecast for teenagers. Item 2 removes the problem.
- **One time step.** Only a four-year gap exists; one-, two- and three-year forecasts would be interpolated.
- **No playing time or training.** Minutes played, training facilities and coaching are not in the scan, and in
  FM they matter. Club reputation is a stand-in.
- **Players who retired or left the database** in four years are missing from the Aveley scan, which favours
  survivors among older players.
- **Two independent saves.** The pairs show what tends to happen, not this player's actual future.

**Output, when done.** A section in `docs/potential.md` (or its own doc), the model in `models/`, the
scripts in `research/potential/`. Nothing in the app until the user decides to build it.
