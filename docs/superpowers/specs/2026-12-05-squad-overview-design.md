# Squad screen: Overview tab, one header, injury switch — design

Date: 2026-12-05. Status: approved for planning, not built.
Mock-up (real Liverpool data, 2560 × 1392 at 125%): `2026-12-05-squad-overview-mockup.html` beside this file; open it in
a browser at full screen.

## Intent

The Squad screen (`views/Squad.tsx`) has Players, Analysis and Staff tabs. The user wants it to answer more at a glance:
the team's strongest XI, injuries, money and contracts, the best youngsters, and (once scanned) who is playing well. They
were open to moving cards between tabs, adding tabs, and scanning new fields. Today the useful summaries are scattered
(the best XI is buried in the Best Formations explorer, contract counts sit inside Squad Profile, injuries show only as
tags), and the top of the screen spends about 150 px on three stacked bars.

The answer chosen: a new **Overview** tab in front, with five summary cards, each linking to the full view; one
redesigned header card that carries the tabs; and small clean-ups on Analysis. The Players tab is not changed.

## Goals

1. **Overview tab**, first in the tab row, with five cards laid out to fill a wide screen without scrolling (see Layout):
   Best XI, Finances & Contracts, Injuries, Best Youth, Top Performers.
2. **One header card** replacing `ClubHeader`, `ClubStrip` and `SquadToolbar`, with the tabs and the Judge-by switch along
   its bottom edge.
3. **Best XI injury switch** (`All | Fit only`), shared by the Overview card and the Analysis tab.
4. **Analysis clean-up:** drop the "Your Formation" pitch card; move the contracts block out of Squad Profile.
5. **New scanning:** the club's transfer and wage budgets (stage 2), then players' season stats (stage 3).

## Non-goals

- No change to the Players tab (pitch, Squad Depth, Transfer Targets) or the Staff tab, beyond the shared header.
- Areas of Concern and Player Concerns stay two cards; merging them is not part of this work.
- No full season-stats table on Analysis: stats become Players-list fields instead.
- No morale, condition, form, league table or homegrown status (not asked for here).

## Anti-goals

- The Overview must not change because of something clicked on another tab (Analysis pins, back-line filter, the slot
  picked on the Players pitch).
- No number on the Overview that disagrees with the same number elsewhere (Best XI vs Analysis, contract counts vs
  Squad Profile, injuries vs the tags in Squad Depth).
- Nothing shown as known that is not read: budget and stats tiles stay visibly empty until their scan exists.

## Constraints

- Project rules in `CLAUDE.md`: offsets only in layout files; scanner read-only; a failed scan leaves the database
  unchanged; filters built in Rust from a whitelist; UI conventions (logic in `app/src/lib/*.ts` with Vitest tests,
  colours from tokens only, icons via `components/Icons.tsx`, `useFocusTrap` for overlays); regenerate `bindings.ts`
  after type changes; check `lib/tips.ts` for a start-screen tip; screenshots via `windows-ui-check` on a copy of the
  database.
- The pitch, Squad Depth and Transfer Targets stay together on the Players tab: clicking a pitch slot drives the other two.
- Squad Analysis is expensive and today loads only when the Analysis tab is first opened (`analysisVisited`). The
  Overview needs its Best XI on open (see Performance).
- New fields need verification against the game (`docs/verification.md`), and anything that needs the running game
  must be stated as unverified until the user checks it.

## Approaches considered

- **A. One long page** (everything on one scroll, plus Staff): nothing hidden, but long, and the formation explorer ends
  far down.
- **B. Split by time** (This season / Planning / Formations / Staff): clear purpose per tab, but more tab switching, and
  Transfer Targets has to stay on "This season" because it follows the pitch.
- **C. Overview tab in front** (Overview / Players / Analysis / Staff): new summaries in one place seen first; working
  screens untouched. **Chosen by the user.**

## Design

### Tabs

`SquadTab` becomes `"overview" | "players" | "analysis" | "staff"`. Order: Overview, Players, Analysis, Staff. The
Players tab keeps its name (a "Squad" tab inside the Squad screen would read oddly). The remembered tab (`squad.tab`)
still wins; a user with no stored tab lands on Overview. The Overview is mounted like Analysis/Staff (kept mounted once
visited).

### Header card (replaces three bars)

One card, two rows:

- **Top row**, four zones left to right:
  1. Crest, club name, and under it nation · league · reputation (as today).
  2. People: Head coach, Captain, Vice captain, each a link that opens the person's profile in the drawer (today plain
     text; needs the person uid in `ClubRow`, see Data).
  3. Facilities: one line, "Training … · Youth … · Academy … · Recruitment …" (the game's words, as today).
  4. Metrics, right-aligned. Overview/Players/Analysis: First team, Avg CA / PA, Avg age, **League rank** (the CA rank
     from Squad Profile's league comparison, "#3 of 20 by CA"; hidden when no league comparison). The header must not
     force the full Squad Analysis to run on the Players tab: League rank comes from a small query of its own (the
     club's first-team average CA against the other clubs in its league), or, if the builder keeps it in Squad Analysis,
     it appears only once that has loaded. *(Claude's call.)* Staff tab: today's
     staff metrics, unchanged. **Balance leaves the header** (it moves to Finances & Contracts).
- **Bottom row**: underline tabs on the left; "Judge by" and the `CA | Forecast | PA` segmented switch on the right
  (Staff shows `CA | PA`, as today). The stale-tactic note keeps its place under the card on the Players tab.

At narrower widths the people and facilities zone wraps under the name; the builder chooses the breakpoint.

### Overview layout

Grid on a wide screen (2048 CSS px in the mock-up): four columns `470px 1.25fr 1fr 1fr`, two rows.

| Card | Column | Row |
|---|---|---|
| Best XI | 1 | 1–2 |
| Finances & Contracts | 2–3 | 1 |
| Injuries | 4 | 1–2 |
| Best Youth | 2 | 2 |
| Top Performers | 3 | 2 |

Below about 1500 px the builder may fall back to two columns; the page may scroll there.

### Card: Best XI

- The **#1 formation** from Squad Analysis run with the **default options** (back line All, symmetric shapes only, no
  pins), the current Judge-by mode, and the injury switch. It ignores the Analysis tab's own filters and pins.
- Header: "Best XI", the formation name, the `All | Fit only` switch, a link "Analysis →" that opens the Analysis tab.
- Pitch: as the Analysis Selected Formation pitch (role, score per player). Players not in the user's picked XI get a
  distinct ring. Injured players (in All) carry the red injury cross; players back in training carry the amber mark.
- Footer: XI average and the user's picked-XI average ("17.3 vs your XI 15.6"); the in/out list against the picked XI.
  In All: "N injured in this XI: name (out for …)". In Fit only: "Bradley (injured) → Frimpong" for each replacement
  (a slot-by-slot comparison of the two results; when the formation itself changed, say "Formation changes without
  injured players" instead of pairs).
- With no picked XI known (`xi_known` false, or "No XI picked in FM"), the comparison lines are left out.

### Injury switch

- `All | Fit only`, default **All**, remembered in local storage (`squad.bestXi.injured`).
- Shared by the Overview Best XI card and the Analysis tab (Best Formations table, Selected Formation pitch, the Your
  Formation row at the table's foot). One state, so both always agree.
- **Fit only** leaves out players whose injury stage is `injured` (return date after the scan's game date). Players
  `returning` (back in training) count as fit in both modes, as everywhere else in the app.
- In Fit only the best formation may change; that is intended.
- New Squad Analysis option, e.g. `exclude_injured: bool` on `SquadAnalysisOptions`. **It narrows only the candidates
  for the formation search** (Best Formations, Selected Formation, the Overview's Best XI). It does not filter
  `load_club_players` as a whole: Squad Profile, the league comparison (League rank, wage bill rank), and both
  Concerns cards keep using the full squad, so no number outside the formations moves when the switch flips.
  *(Claude's call, from the anti-goals.)*
- **"Your XI" is always FM's picked XI as it stands**, injured players included, in both modes: it is what the user has
  actually picked. Its average, and the "Your formation" row's delta and rank, do not move with the switch; the Best XI
  side does. *(Claude's call.)*
- **A pinned player who is injured stays pinned in Fit only**: a pin is an explicit choice and wins over the switch. He
  is shown with the injury cross, and the Analysis tab notes "Pinned despite injury". *(Claude's call.)*
- The Players tab is unchanged: its computed Best XI, cover and future picks keep leaving injured players out.

### Card: Finances & Contracts

First team; wages per week in the user's wage period setting (`lib/money.ts`).

- Left half:
  - Tiles: Transfer budget, Wage budget (stage 2; until then the tiles show "—" with a dashed amber "needs scan"
    marker), Wage bill (from Squad Profile, with its league rank, "#1"), Balance (moved from the header).
  - Bar: wage bill against wage budget, with the room left (stage 2; hidden or empty before).
  - Contracts by years left: the buckets Squad Profile computes today (≤ 6 mo, 6–12 mo, 1–2 yr, 2–3 yr, 3+ yr).
- Right half:
  - "Expiring within 12 months (N)": player, position, age, CA, wage, expiry; tags Starts (in the picked XI), Injured,
    Returning. Names are row links.
  - "Highest wages": the top five, one line.
- "See all in Players →": the Players list filtered to the club with contract and wage columns.

### Card: Injuries

- Every injured or returning player under contract with the club (all teams), from `player_injury`.
- Section 1, injured, longest out first: name, position, team tag (U21/U18; none for the first team), injury name, out
  for ("4 months", "8 weeks", "12 days"; the existing `outFor`).
- Section 2, "Back in training, not fully fit": name, position, team tag, injury, "fit <date>".
- Tags: Starts (in the picked XI), Best XI (in the Overview's Best XI).
- Header counts: "N out · N returning · N in your XI". Names are row links.

### Card: Best Youth

- The club's U21 and U18 players (team type ≥ 10), top 8 by PA, then CA.
- Columns: name, team, age, position, CA, 3Y (forecast CA), PA; Injured / On loan tags. Players out on loan at other
  clubs are included and tagged (they are still the club's youth).
- "See all →": the Players list filtered to the club, age ≤ 21, sorted by PA.
- *(2026-12-09: the card is the club's own players only, so players it has on loan from other clubs are left out, and
  See all filters on "Contracted to" the club (`contracted_to_uid`), so it lists the players out on loan too and
  matches the card.)*

### Card: Top Performers (stage 3)

*(Built 2026-12-05: up to eight players, ranked with at least 30% of the most rated appearances, the rest dimmed after; PoM added; last season is shown until this season has a match. See `docs/season-stats.md`.)*

- Top five of the club's players this season by average rating (minimum appearances; the builder sets it, about 5),
  with apps, goals, assists, average rating.
- Before stage 3: an empty dashed frame saying it needs the season stats scan.
- Pre-season (no games this season): show last season, labelled, if the game keeps it; otherwise say "No games yet
  this season".

### Analysis tab changes

- Remove the **Your Formation** pitch card (it shows the same XI as the Players tab). The top grid becomes Best
  Formations + Selected Formation. The "Your formation" row at the foot of the Best Formations table stays.
- **Squad Profile** loses its Contracts block (now on the Overview). The rest stays.
- Best Formations and Selected Formation follow the injury switch.

### Data

Already stored (stage 1 needs no scanning):

- Best XI: `squad_analysis` with the new option; the picked XI from the Squad view.
- Contracts, wages, wage bill rank, contract buckets: `contract`, Squad Profile's `contract_buckets` and `league`.
- Injuries: `player_injury`, the `injury_*` helpers in `query.rs` / `squad.rs`.
- Youth: `player.forecast_ca`, `potential_ability`, `team.team_type`, loan columns.
- Header people links: `ClubRow` carries names only (`head_coach`, `captain`, `vice_captain`); add their uids
  (`team.captain_uid`, `vice_captain_uid` exist; the head coach comes from the club's contracts).

Stage 2, budgets: the club's transfer budget and wage budget, expected in the `CLUB_FINANCE` object already read for the
balance (`club_finance` in the layout; `docs/design.md` deferred them "to milestone 6 ... with `fm-cli probe` against
your own club's on-screen numbers"). Workflow: `field-probing`, then `scan-to-store-wiring` and `schema-migration`
skills. Only the user's club shows budgets in the game, so verification is against the user's Finances screen.

Stage 3, season stats: apps, goals, assists, average rating (and minutes if found) per player for the current season,
and last season if available. Where FM keeps them is not known yet; finding them is the first task of the stage. They
become Players-list fields and filters as well as feeding Top Performers.

### Performance

The Overview needs Squad Analysis on open. Before wiring it, measure `squad_analysis` on the real database
(`cargo test -p fm-store --release --test real_db`). If it is slow enough to delay the screen noticeably (the builder
judges; a few hundred ms is acceptable with the loading bar), add a lighter query that computes only the best formation
for the default options. Each card loads independently and shows its own loading and error state; one failing card
does not blank the tab.

## Build stages

1. **Overview from stored data + header + switch + Analysis clean-up.** Everything above except budget and stats values.
2. **Budgets.** Probe, layout fields, scan, migration, show in Finances & Contracts.
3. **Season stats.** Find, layout, scan, migration, Players fields, Top Performers.

The implementation plan covers stage 1 in full; stages 2 and 3 get their own plans once their fields are found and
verified in the game (where season stats live is not known yet, so planning them now would be guesswork). *(Claude's
call, following the working agreement's one-step-at-a-time rule.)*

Each stage ends with tests, screenshots from the live app (`windows-ui-check`), and a report of what was verified in
the game and what was not.

## Left to the builder

- Component split (one file per card is expected), CSS class names, the breakpoints and narrow layouts.
- The lighter Best XI query, if Performance calls for it.
- Loading skeletons and empty states not specified above.
- Start-screen tips: likely one for the injury switch, and one saying the Overview's cards link to the full lists.
