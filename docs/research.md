# Research tracker

Research done alongside the build plan (`docs/design.md`). Each item says what it is for, what it needs and
where it stands. Results live in their own docs; this file only tracks them.

Status: **done**, **next**, **open**, **parked** (set aside on purpose), **dropped**.

## Done

| Item | Result | Where |
|---|---|---|
| Role ratings, in possession | Score fitted to the order FM27 lists roles in: key 3, preferable 1, unnecessary -1.5, position familiarity, `moves_to` on four roles. Kendall tau 0.83 on 181 in-game lists, 0.80 on 35 never used for fitting. Foot, versatility and a pace boost ruled out. | `roles/fm27.json` (branch `claude/role-ratings`) |
| CA from attributes | Per-position weighted sum. Displayed 1-20 values: about 4 CA error. Raw 0-100 values, max over the positions rated 15+, plus a cost for extra positions: about 2.1 CA, 72% within 2. Not exact. | `docs/potential.md` |
| Attributes at PA | Per-position regression, then fitted onto the target CA. About 1.3-1.5 per attribute for young players who grow; holds when extrapolating. A ceiling, not a forecast. | `docs/potential.md`, `models/fm27-potential.json` |
| Raw attribute export | `fm-cli raw-attributes --out file.csv`: CA, PA, positions and attributes as stored (0-100). | `crates/fm-cli/src/raw_attributes.rs` |
| Third-party role-weight table (FM24 roles, 0/1/3/5) | Not usable for FM27 role ratings (worse fit to the game's role order) or for CA (7.0 CA error against 2.3). | - |

## Next

### 0. Attributes at PA in the app

**Status:** profile done (2026-11-14, branch `claude/attributes-at-pa`): `fm-store::potential` (Rust port,
golden-tested against the research code), `PlayerProfile.at_pa`, a Now / At PA switch on the profile. Role ratings are in
the profile too (branch `claude/profile-roles`, 2026-11-14): `fm-store::roles`, a Roles card, and At PA uses his best role's
position and re-rates the roles on the projected attributes. Still to do: the Players list (stored values, columns, filters),
a position picker for At PA, and checking the Roles card against the game for a few players.
**Needs:** `models/fm27-potential.json`; a Rust port of the projection; UI in the profile (and later the list).

Each attribute's projected value at PA next to the current one, so users see which stats would grow. Design
notes: see "Item 0 in detail" below.

## Future

### 1. Growth forecast: how far and how fast a player will grow

**Status:** future (set aside 2026-11-13 in favour of item 0). **Needs:** the two scan databases we already
have; no game time.

Expected CA in about four years, with a range, and the chance of reaching PA, from age, CA, PA and personality.
Would feed the attributes-at-PA model with a realistic target instead of PA. Plan and caveats: see below.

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

The one systematic miss in the role order. Only worth it if it shows up as a problem in the app.

### 6. Raw attributes in the database

**Needs:** a schema change (fm-store migration) and a scanner change.

CA from attributes would be about twice as accurate (2.1 against 4.1 CA) and the projection a little sharper.
Only if a feature needs that precision.

## Parked

### 5. Out-of-possession roles

The user set this aside (2026-11-13). The roles file has OOP key attributes from the FM26 article only (no
preferable, no scoring). Needs the same screenshot rounds as in possession.

## Housekeeping

- [ ] Merge `claude/role-ratings` and `claude/potential-projection` (both add a note at the same place in
      CLAUDE.md: a small conflict).
- [ ] README: credit sortitoutsi.net / edgardavids8 for the base role lists.
- [ ] `docs/verification.md`: game 27.0.1.0 works with the `fm27-27.0` layout.
- [ ] `aveley-raw.csv` (53 MB) in the repo root: move or delete, do not commit.

## Item 0 in detail: attributes at PA in the app

**Show**
- Profile: beside each attribute, its value at PA (e.g. `11 → 16`), with the gain coloured by size; unchanged
  attributes stay plain. A header line: "If he reaches his PA (175)". A toggle for current / at PA / both.
- Only when PA is above CA by a few points (say 3+); otherwise "at his ceiling".
- Feet: never change (fixed in the model). Determination, leadership, aggression and jumping reach: shown
  dimmed or with a "?" (the model is off by 2-3 for them).
- Precision: values are about ±1.5; say so once (a tooltip), not on every number.

**Later**
- Players list: "at PA" attribute columns and filters (e.g. finishing at PA 17+), which needs the projection
  stored per player at scan time rather than computed on open.
- Role ratings at PA: the `roles/fm27.json` score on the projected attributes ("best role if he reaches PA").

**Build**
- Port the projection to Rust (fm-store, or a small model crate) reading `models/fm27-potential.json`; check it
  against `research/potential/from-json.js` on a fixed set of players (golden values).
- Profile first, computed on open (fast: one player). Storage and list filters after.

**Do not show** a probability of reaching PA or a timeline: that is item 1, not built.

## Item 1 in detail: growth forecast

**Question.** Given a player today (age, CA, PA, personality, club), what will his CA be in about four
in-game years, how wide is the range, and how likely is he to reach his PA?

**Why.** "Attributes at PA" answers "if he reaches his PA"; only 1-6% of players did within four years.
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
