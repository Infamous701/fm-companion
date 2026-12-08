# Research tracker

Research done alongside the build plan (`docs/design.md`). Each item says what it is for, what it needs and
where it stands. Results live in their own docs; this file only tracks them. The project-wide list of what is
open, deferred, unchecked or decided against is `docs/backlog.md`.

Last verified 2026-12-01: updated for the 10-position FM27 CA (RCA) model, 10-season growth forecast, role-rating calibration (1–20 CA-equivalent scale), and save-file tactic roles, picked XI, and team mentality/instructions (schema 22).

Status: **done**, **open** (a question we can still answer), **future** (wanted, not now), **parked** (set aside
on purpose).

## Done

| Item | Result | Where |
|---|---|---|
| Role ratings, in possession | Score fitted to the order FM27 lists roles in (key 3, preferable 1, unnecessary -1.5, position familiarity, `moves_to`, 12+ threshold), later calibrated per position onto a CA-equivalent 1–20 scale (`c3d22e8`). | `roles/fm27.json`, `fm-store::roles` |
| CA from attributes (10-position RCA) | Reverse-engineered 10-position FM27 CA formula and wired into role-focused PA projection (`8b9d35c`, `0769d6b`). | `docs/potential.md`, `models/fm27-potential.json`, `fm-store::potential` |
| 10-season growth & peak forecast | 10-season FM27 growth, staff potential & transfer willingness analysis (#47, #48); 3-year growth forecast (`forecast_ca`, `role_forecast.*`) and realistic reputation floor shipped across Squad, Profiles, Compare and Players list. | `research/growth/`, `fm-store::forecast` |
| User's tactic, picked XI & instructions from save files | Formation (schema 15), all 40 in-possession tactic roles (schema 16), picked XI (schema 17), and team mentality + 48 instructions (schema 22) decoded from Local `.fm` saves. Cloud saves, active-tactic selection and OOP shape remain open. | `docs/tactics.md`, `crates/fm-save/`, `crates/fm-sync/src/tactic.rs` |
| Attributes at PA | Per-position regression + CA fit, role-focused PA projection, exposed via 3-way `CA \| Forecast \| PA` toggle on Profiles, Compare and Squad. | `docs/potential.md`, `models/fm27-potential.json`, `fm-store::potential` |
| Raw attribute export | `fm-cli raw-attributes --out file.csv`: CA, PA, positions and attributes as stored (0-100). | `crates/fm-cli/src/raw_attributes.rs` |
| Third-party role-weight table (FM24 roles, 0/1/3/5) | Not usable for FM27 role ratings (worse fit to the game's role order) or for CA (7.0 CA error against 2.3). | - |

## Open

### 2. Track one save over time

**Needs:** the user plays the Liverpool save on; a scan (`fm-cli scan --db ...` and `fm-cli raw-attributes`)
every few in-game months.

Real development of the same players in the same world. Tests the projection and the forecast directly, shows
how CA changes turn into raw attribute changes, and whether learning a new position uses up growth. Also fixes
the forecast's biggest weakness: young players' PA is re-rolled in a different save.

### 4. Winger at ML/MR, and near-ties

**Needs:** more in-game role lists of wide players (Claude Code desktop prompt, as before).

The one systematic miss in the role order, and the many roles whose scores are within about 0.3 of each other,
which the game may order the other way (the app no longer marks these). Only worth it if it shows up as a problem
in the app.

### 6. Raw attributes in the database

**Needs:** a schema change (fm-store migration) and a scanner change.

CA from attributes would be about twice as accurate (2.1 against 4.1 CA) and the projection a little sharper.
Only if a feature needs that precision.

### 7. The user's tactic: remaining gaps

Formation, in-possession roles, picked XI, mentality and team instructions are read from game memory for Cloud and Local saves alike (2026-12-07; the `.fm` save-file reader was removed). **Needs:** the out-of-possession shape, and a sure answer for which tactic is active when several are saved (today the version most memory copies agree on; a tie is no answer) (`docs/tactics.md`).

## Parked

### 5. Out-of-possession roles

Set aside 2026-11-13, restarted 2026-11-14, parked 2026-11-15. `roles/fm27.json` has 39 out-of-possession roles read from FM27 profile screenshots (key and preferable attributes, role lists per position). 164 role orders (80 Liverpool, 84 Arsenal) were collected; no scoring rule holds on the second club: the best rules fitted on Liverpool reach Kendall tau 0.52-0.57 on Arsenal (0.80 for in possession on a held-out club). Only the 12+ listing threshold and an Outlet penalty hold on both. Not shown in the app. Evidence, and what reopening it needs, in `docs/roles-oop.md`; data and scripts in `research/roles/`.

## Attributes at PA & Forecast in the app: what was built, what is left

**Built (PR #8, #47–#48, `0769d6b`, `d6c19d5`, `8c5aa5c`, `c7e3a36`, `af2f3d0`, `326bd02`).** A 3-way `CA | Forecast | PA` switch on Player Profiles, Player Compare and Squad (and `CA | PA` on Staff Compare), backed by the 10-position FM27 CA (RCA) model, role-focused PA projection, and the 10-season / 3-year growth forecast (`forecast_ca`, `role_forecast.*`). Role-score filters/columns (`role.*`, `role_forecast.*`, `role_pa.*`) and `forecast_ca` filters are in the Players list.

**Left, all in `docs/backlog.md`:** per-attribute "at PA" columns/filters in the Players list, age gates and guard rails, and a manual position picker for the projection.

## Historical note: original Item 1 plan (growth forecast, now built)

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
