# Backlog

What is open: wanted and not built, bugs, unchecked, parked, or decided against. Finished work is not kept here (see
git history and `CLAUDE.md`). Detail lives in the linked docs; each entry here is a line or two.

Last updated 2026-12-14 (added Similar Players role ratings to post-release backlog).

**Format:** **Title** (size) — what is needed. → where the detail is. Sizes are rough: **S** an hour or two, **M** a
day or so, **L** several days.

## 1. Now

Ranked. Pick from the top.

1. **Public Windows release** (L) — layouts are built into the exe and the NSIS installer builds (2026-12-09); left:
   the clean-machine smoke test, the updater, signing, `LICENSE`, README for users. → `docs/release-plan.md`

## 2. Features (deferred)

### Website (`site/`, `docs/superpowers/specs/2026-12-08-website-design.md`)
- **Bug-report form on the site** (M) — a form posting to a Cloudflare Worker that opens the issue in the feedback repo
  (fine-grained token, Turnstile, rate limit, labels `from-website` / `needs-triage`, screenshots to R2, no email in the
  public issue). Wanted once the beta shows people without GitHub accounts giving up.
- **Reviews** (M) — parked by the user 2026-12-08: star rating and short comment, held for approval, display name only;
  GitHub Discussions on the feedback repo is a candidate home.
- **Interactive demo** (L) — clickable Players / Compare screens on sample data, built on the Astro site.
- **Custom domain** (S, ~$10–12/yr) — `fm-companion.dev` (unregistered on 2026-12-08), pointed at the same Pages project.

### Post-release
- **Season stats in the Players list** (M) — stage 3 of the season stats work: Players columns and filters for the
  detailed statistics stored since schema version 34 (xG, xA, minutes, key passes, tackles, per-90 values), ranked
  only with at least 30% of the most minutes in the squad (never under 90); perhaps xG and minutes on Top Performers.
  Stages 1 (storage) and 2 (the profile's Stats tab) are built, and seasons are dated by each country's calendar
  (schema version 35; January to June not yet checked in a save, `docs/verification.md`). → `docs/season-stats.md`
  Plan (explained 2026-12-08, deferred by the user): about 20 fields as this / last season pairs (minutes, xG, xG/90,
  shots/90, dribbles/90, xA/90, key passes/90, chances created/90, pass %, progressive passes/90, tackles won/90,
  interceptions/90, headers won %, possession won/90, distance/90, sprints/90; keepers: save %, xG prevented/90,
  clean sheets); per-90 blank below 30% of the most minutes at his club (never under 90); grouped like the Stats tab
  in the filter panel, short search-box names (`xg90 0.4-`), a "Season stats" column set; a per-player, per-season
  totals table written by the scan (v36, ~10 MB) so sorting 213k players stays fast. Open: all 34 or ~20, both
  seasons or this one only, club or league minutes for the 30%.
- **Condition and match sharpness** (M) — both are scanned and stored since schema version 36 (`player.condition`,
  `player.match_sharpness`, 0-10000; 2026-12-08), not shown anywhere yet (the user's choice); sharpness verified
  against the game 2026-12-08. Left: Players filters/columns, the profile and Squad Depth (FM shows words: Severely
  lacking / Lacking / Match fit). Jadedness (`+0x25A`) is in `docs/verification.md`.
- **Similar Players: role picker and role ratings** (S, deferred post-release 2026-12-14) — enhance the player
  profile's Similar tab (`crates/fm-store/src/similar.rs`, `app/src/components/SimilarPlayersView.tsx`) without
  adding a hard default role-rating filter (which would hide younger/cheaper stylistic matches): (1) a role picker
  defaulting to the target's best role that re-weights Key/Preferable attributes and adjusts compatible positions,
  (2) a Role Rating column showing each candidate's rating in the selected role (computed in memory on the already-fetched
  450 candidates via `roles::rate`), and (3) an optional `Role fit` toggle (e.g. within 1.5 of target) or `Sort by:
  Match % | Role Rating | PA` switch.

### Settings
- **More currencies** (S) — the app offers 10 of the 51 currencies FM's Preferences list (2026-12-11); the other 41
  are in `docs/currencies.md` with how to read their rates. A searchable dropdown would suit the full list.

### Players list
- **Per-attribute "at PA" columns and filters** (M) — e.g. finishing at PA 17+; needs projected attributes stored per
  player at scan time.
- **Position-rating extras** (S each) — a search word (`st 15` = ST rated 15+); position ratings as sortable columns;
  familiarity word toggles (Natural 20, Accomplished 15-19, ...) like `WordToggles` for club levels.
- **In-game date picker** (M) — a calendar popover for the date filters (Contract expires, Loan ends, Returns from
  injury, Fully fit, Added to shortlist), anchored to the save's `game_date` with shortcuts (today, +6m, +1y, 30 Jun),
  keeping `yyyy-mm-dd` typing.

### Profiles
- **Player profile Progress tab** (M, hidden by the user 2026-12-11) — hidden from `PlayerProfileView` for now to do
  more research before re-enabling; `ProgressView.tsx`, `lib/progress.ts`, `AbilityTiles`'s CA delta pill, and the
  `person_snapshot` / attribute history queries remain in place.
- **Full player and staff profiles** (L) — richer drawers or a full-view layout: career, contract, international,
  personality and history detail.
- **Multi-season career history** (M) — store all seasons from `player_stats_hist_dt.cmt` (today only the last one;
  about 3–4 MB per 61k rows). → `docs/season-stats.md`
- **At PA guard rails** (S, postponed by the user 2026-11-13) — growth stops early (median CA change from age 27-28 is
  -5), so a PA above CA past about 27 is a leftover number. Ideas: a note at 24-27, no projection from 28, refuse a CA
  gap beyond about 60, cap a single attribute's jump. → `docs/potential.md`
- **Manual position picker for the projection** (S) — choose which position rated 15+ drives it (today his best role's).

### Squad
- **Best XI toggle** (S, removed at the user's request 2026-11-24) — `My XI | Best XI` on the Players tab;
  `SquadSelection::Best` is still in `fm-store` and `fm-app`.
- **Squad role picker** (S) — remember the picked role, and use it in the slot's cover and depth verdicts (today
  judged on the starter's role).
- **Suspensions** (M) — deferred until a player in the save is suspended, to find the field.

### Compare and shortlists
- **Compare: attribute groups side by side** (M) — Technical and Mental next to each other, headings per block.
- **Saved comparisons** (M, deferred 2026-11-17) — overlaps with shortlists.
- **"Left the game" list** (M) — on the Shortlists screen, the people behind "N left the game" by last-known name, club
  and date (from `person_snapshot`; the `person` row is gone), with a way to clear them.

### People and saves
- **Player-coaches in the Staff list** (M) — store the staff block of `player_staff` people (today read as players only).
- **Player-to-staff break in history** (S) — mark or split a `person_snapshot` series that jumps from playing CA to
  staff CA, before any CA history view is built.
- **Merge a save after a rename** (M, deferred 2026-11-17) — a "this is the same career as…" action, probably in
  Settings: give the new identity to the old save, drop the empty new one. → `docs/superpowers/specs/2026-11-17-save-identity-design.md`
- **Browse any save without loading it in FM** (L, asked 2026-12-10) — today the database holds one world: every scan
  replaces players, staff, clubs and the rest (`write.rs`), and only each save's scans, history, shortlists and notes
  stay. Wanted: keep each save's last world and pick the save in the app. Likely one database file per save's world
  (user data and settings shared), a save picker in the top bar or Settings, and the scan writing into the file of
  the save it read. Open: disk use (a few hundred MB per save; the history-heavy real database is 1.3 GB with 4
  saves), what the Squad screen and startup scan do for a save that is not loaded, and deleting an old save's world.

### Start screen (deferred 2026-11-16; the app now skips it once data loads, so mainly first run)
- **Quick-start buttons** (S) — My squad, Wonderkids, Free agents beside Get started, opening Players with that quick
  filter (`lib/quick.ts`); hidden until the first scan; My squad greyed when the manager has no club.
- **The manager's club badge** (S) — large and faint over the centre circle, from `pic://club/<id>`; the club's name
  faintly when no pack has it.
- **Formation dots** (S) — the user's eleven in their shape; the tactic is now read from memory.

### Release and distribution → `docs/release-plan.md`
- **In-app updates: first end-to-end try** (S) — built 2026-12-09 (`docs/release-plan.md` Phase 2); a real update
  needs two signed releases on the site. Not built: release notes in the banner beyond the changelog link.
- **New layouts after a game patch** (M then L) — first every layout embedded in the exe with the updater; then
  signed layout downloads from within the app. → `docs/release-plan.md`, "Getting a new layout to users"
- **Ko-fi support link** (S) — in Settings / About or the start screen.

## 3. Bugs and minors

### Correctness
- **Season stats edge cases** — a same-size stale `player_stats_hist_dt.cmt` would read as wrong numbers (only caught
  when over 10% of offsets miss); a player loaned out last season has his loan club's line under that club;
  continental and international competition `kind` values not seen yet (any non-zero counts as competitive).
  In a new save's first season, competitions without season dates (youth, reserve, international) are not read from
  memory (their in-progress object is flagged archived like a finished one; `first_season_comps`,
  `docs/season-stats.md`); unchecked from January, when calendar-year leagues roll over first.

## 4. Open research and unchecked

### Open questions (game data)
- **Injury severity** — FM's Major/Slight cut-off on `injury_type.severity` 1..=5; whether other clubs' uncertain
  return estimates come from the injury type's two floats and the record's flag byte.
- **Club finances** — the budget record's other words (+0x0, +0x8, +0x10, +0x14) are unexplained; the budget
  record's `transfer_budget` read 0 for Aveley while the game offered EUR 302K (it is only a fallback now); the
  Available Budget and Spent This Season tile is checked on Aveley only.
- **Season stats not read** — imported history (seasons before the save started, a separate 44-byte career table);
  penalties (paired but not named on screen); a cup line per competition (cups are merged into one line per team).
  → `docs/season-stats.md`
- **Tactic** — out-of-possession shape; which tactic is active when several are saved. → `docs/research.md` item 7
- **Club details** — team personality ("Highly Ambitious", "Determined") is not stored and no club, team or squad
  average separates the groups (perhaps the squad's leaders); C.D. Eldense shows Good for a stored academy level 9
  (Average elsewhere).
- **Save identity** — whether `SAVE_SYSTEM+0x28` changes at once on a rename or at the next save, and what moving a
  career between Cloud and Local does to the flag.
- **People leaving the game** — not watched between two scans: whether FM27 keeps some retired people as jobless
  non-players (they would show as staff without a club).
- **Contract job names** — Preferred 8 is named "Chairperson", but Florentino Pérez (President) has it too.

### Research tracks → `docs/research.md`
- **Track one save over time** — a scan and `fm-cli raw-attributes` export every few in-game months, to test the
  projection and forecast on one world.
- **Winger at ML/MR, and near-ties** — more in-game role lists of wide players; only if it shows as a problem.
- **Raw 0-100 attributes in the database** — CA from attributes about twice as accurate (2.1 vs 4.1); a migration and
  scanner change, only if a feature needs it.

### Built, but not seen in the game
- National teams: the women's view in the app; the squads against the game's own screens.
- A player with no position rated 12+ (the Positions and roles card's fallback list; unit tests only).
- Role order against the game beyond the ~216 lists collected; left/right mirroring of role lists.
- Hover tooltips (checked as text, not as pop-ups).

## 5. Parked

| Item | Since | What would reopen it |
|---|---|---|
| Mac support (milestone 3) | 2026-11-17 | Access to a Mac. Plan in `docs/macos.md`. |
| `fm-input`, "Open in FM" (milestone 5) | 2026-11-28 | The user's call ("do this later"). |
| Out-of-possession roles | 2026-11-15 | A source for the weights, or several hundred more role lists. → `docs/roles-oop.md` |
| Budgets on the Clubs screen | 2026-12-08 | The user's call ("park this for future"). Built on the local branch `claude/club-budget-columns` with a scan fix for junk budgets on ~39,000 clubs; what to ship (drop Transfer budget and Payroll, lead with Available) is undecided. → `docs/club-budgets.md` |
| Enforcing the `test` check before merging | 2026-11-17 | The repo goes public, gets GitHub Pro, or gets other contributors (a Free private repo does not enforce rulesets). Done 2026-12-09: ruleset "Protect main" requires `test` (GitHub Actions), and blocks force pushes and deleting `main`. |

## 6. Decided against or skipped

| What | Why |
|---|---|
| **Reading exchange rates every scan** | 2026-12-11: FM's rates do not move during a career. A new save at its first date and a save ten seasons in have the same euro, dollar and dinar rates (`docs/verification.md`), so the fixed rates in `app/src/lib/money.ts` are right. If a game update changes them, update those numbers. |
| **Browse for a save file** | 2026-12-06: tactics are read from game memory; `crates/fm-save` and the `.fm` reader were removed. |
| **Save-file tactic minors** (Xbox Connected Storage, UTF-8 tactic names, re-decompression, saves-folder setting) | Obsolete with the save-file reader removed; Cloud saves are read from memory. |
| **"Differences only" in Compare** | 2026-12-07: most attributes differ anyway; replaced by the `vs. Baseline` toggle. |
| **Staff hidden group in Compare** | About 28 tactical-style values, little use. |
| **Showing all roles / a per-position view** on the profile | The card shows his top 5 role-and-position pairs instead; the game already has the per-position detail. |
| **Listing each role once** | The same role may appear at two positions (decided 2026-11-14). |
| **The ≈ near-tie marker and its legend** | Clutter; removed. The 0.3 threshold stays in `roles/fm27.json` as a research finding. |
| **The "new" badge** on a role entering the top 5 at PA | Removed; the PA scores and the +N changes already show what rises. |
| **Long explanatory text** (the At PA note, the Best roles footnote, "Ceiling, not a forecast") | Cut down to short hover texts, then removed. The PA tooltip says "projected as AMC (Free Role)" and nothing about a ceiling. |
| **Showing no changes for players within 3 CA of their PA** | "No need": Kane (CA 188, PA 190) keeps small +-1 changes, which are inside the model's noise. |
| **Greying out the PA segment for players at their ceiling** | The segment works like any other. |
| **A side-by-side in / out of possession layout** | Cramped at the profile's 700 px width. |
| **Words on the switch** ("Current / Potential") | Kept `CA 172 \| PA 200`; the values are on the switch, the pills are a bare `PA` and only in PA mode. |
| **Removing the CA / PA tiles from the header** | They are the identity card. |
| **A provisional out-of-possession ranking** from the article's key attributes | Names and positions are unconfirmed and 2-3 attributes cannot separate roles. |
| **A clickable mockup page** of the layouts | Offered, not needed. |
| **The in-game stars** as a signal for role ratings | They depend on the viewing club's staff and do not always follow the list's order (Burrowes at AML: a 1-star role above a 1.5-star one); the order is the signal. |
| **A pace and acceleration boost on roles** (the FM24 weight table, 0/1/3/5) | Made the fit to the game's order worse: tau 0.834 to 0.801 (Liverpool lists) and 0.800 to 0.718 (Aveley lists). |
| **That table as CA weights** | 7.0 CA typical error against 2.3 for the fitted weights. |
| **Foot ratings and versatility** as role-order factors | Foot: Saka and Dembele keep the same order on both wings. Versatility: no pattern (Madueke, Paixao and Jota, versatility 6-7, kept the same order on both wings; Bruninho and Burrowes, also 6-7, did not; high-versatility players went both ways). The cause is the position rating. |
| **Per-role offsets** in the role score | Fitted on half the players and tested on the other half, they did not hold up (tau +0.015 on one half, -0.002 on the other, fewer exact orders on both). |
| **Other role moves** (False Nine, Second Striker, Wide Forward to AMC / ST) | A tiny gain on the Liverpool lists (tau 0.796 to 0.800) and worse on the Aveley ones (0.728 to 0.693). |
| **Weighting non-highlighted attributes** in a role | Not adopted. A small weight (0.2) helped a little (Liverpool tau 0.796 to 0.811, Aveley 0.728 to 0.771), more hurt, and it did not fix the centre-back order; the unnecessary-attribute penalty did. Could be revisited. |
| **"Eccentricity counts against No-Nonsense Goalkeeper"** (the article) | The data says passing only. |
| **Cross-checking the in-game date against the rule manager's copy** (`GAME_RULE_GROUP_MANAGER + 0x160`) | Removed 2026-11-17 (the user's choice over a tolerance of 0 or 1 day). The copy lags the verified date by a day on most scans, so the warning fired nearly every scan. Cost: if a patch moves `TRANSFER_MANAGER + 0x7F4`, the date shows as unknown or wrong with no second reading; check it against the game's top bar after a patch (the first row to re-verify in `docs/verification.md`). |
| **Projecting by CA cost alone**, without the regression | Fine for Messi, worse for real players: 1.82 against 1.35 per attribute for young growers. |

## Housekeeping

- The remote branch `ccr-cd1bc86e-rzieq3` can be deleted: its Genie Scout weights are kept as
  `research/roles/genie-scout-default-weights.json`.
