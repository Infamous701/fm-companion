# Backlog

Everything we have discussed and not built, set aside, left unchecked or decided against, in one place. The build
order itself is in `docs/design.md`; the research behind some items is in `docs/research.md`, which is kept in step
with this file.

Last updated 2026-11-16: start screen extras added (section 2). Before that 2026-11-14, after PR #8 (role ratings,
attributes at potential, the Best roles card).

**Status words:** **next** (the plan says so), **deferred** (wanted, not now), **parked** (set aside on purpose),
**open** (a question we have not answered), **unchecked** (built, but not seen or measured), **skipped** (offered or
discussed, not done), **decided against** (said no, with the reason, so it does not come back).

## 1. Next in the build plan

| Item | Notes |
|---|---|
| Club profile (the rest of build step 5) | Plan file in CLAUDE.md. The staff and club lists are built (fixed columns; rows of the club list open nothing yet); the club_profile command exists, no screen yet. Proposed: a club list (club, division, reputation, first-team players, average CA) and a club profile in the drawer (teams, squad, staff; a person opens with a back arrow). Verify: a club's squad against FM's squad screen (needs the game). |
| Staff list: the one-line filter box | Done (2026-11-16): on the Staff screen, filters and `col` typed in the top-bar search box read the staff field list and go to the Staff list (elsewhere they go to Players). Columns (picker, sets, move, resize, heading menu) and saved views were already shared with Players. Row can move to section 7 when that is next tidied. |
| Names for contract job types | All 15 preferred jobs are named (matched in FM on 2026-11-14) and shown in the staff profile. The Staff list's Job column is the contract job only, and every code in the data is named. 12, 22, 26, 34 and 50 are named from a 100% pairing with the preferred job, the rest from one person per code checked in FM. No Preferred job column in the list yet. Preferred 8 is named "Chairperson", but Florentino Pérez (President) has it too. |
| `fm-input`, milestone 5; Mac support | In `docs/design.md`; not started. |

## 2. Features not built

### Out-of-possession roles (data and role orders read 2026-11-14; no scoring rule found yet; code and UI open)

- **Data we have:** 39 roles in `roles/fm27.json`, all read from FM27 profile screenshots (Liverpool save, 2026-11-14):
  key (pink) and preferable (violet) attributes, and the role list the game shows at each position. The FM26 article's
  28 roles had only 2-3 key attributes each; FM27 shows more, and ten roles the article lacked (Goalkeeper,
  Centre-Back, Wide Centre-Back, Full-Back, Wing-Back, Defensive Midfielder, Central Midfielder, Wide Midfielder,
  Attacking Midfielder, Centre Forward). Role counts per position: GK 3, DC 6, DR 3, WBR 3, DM 5, MC 4, MR 3, AMC 4,
  AML 4, ST 4. The mirrored sides (DL, WBL, ML, AMR) list the same roles: checked in the role orders below. Tools and
  raw readings: `research/roles/` (`capture-role.ps1`, `oop-highlights.txt`, `apply-oop.js`).
- **Role orders (2026-11-14):** 80 lists from 33 Liverpool players, every position, in `research/roles/oop-orders.txt`
  (and `role-orders-oop.json`), with a scan taken at the same moment (`fm-oop.db`, outside the repo). The order is
  per player (Gomez at DR: Full-Back first; Araujo: Pressing Full-Back first), so it carries information.
- **What fits (`oop-fit.js`, Kendall tau against the game's order):**
  - Listing threshold: roles are shown at positions rated 12+ and not below (Ngumoha at ST, rated 10: "No suitable
    best roles for this position"). Same as in possession.
  - The in-possession formula (key 3, preferable 1, averaged) fits poorly: tau 0.51, 30 of 80 lists exact.
  - Key attributes only (averaged): tau 0.61, 28 exact, and it holds on held-out halves (0.62 / 0.61). Any weight on
    the preferable attributes makes it worse; summing instead of averaging is far worse (0.10).
  - Per-role `moves_to` destinations (greedy search, as for in possession): 0.74 on the lists fitted, but 0.62-0.64
    held out, so no real gain; several picked destinations make no sense (Winger -> AML). Not adopted.
  - Worst positions: AMC (0.03), wingers and strikers (0.33-0.40), DC (0.44); best: DM, MR, DL, WBL (0.80-1.0).
- **Not tried yet:** reading the star ratings too (most lists have equal stars, so the order within a star level
  decides); attribute weights other than key/preferable (the role's full weight table may not be what the profile
  highlights); a second save to rule out a Liverpool-only pattern.
- **Next:** decide whether key-only (tau 0.61) is good enough to show, with a caveat, or keep digging first.
- **Code:** a scoring block per phase in the roles file; `fm-store::roles` rates both (today it filters to the one
  scored phase); `PlayerRoles` per phase in the profile; At PA re-rates both (the projection keeps using the
  in-possession best role's position).
- **UI:** a second short list on the card ("Out of possession: top 3") is my recommendation; an In / Out switch is
  the alternative. The game highlights out-of-possession roles pink and violet: using them needs two more colour
  tokens in each of the 10 themes (the theme test checks completeness), or reuse green and blue.

### Club details from the game (steps 1-3 done 2026-11-15)

Step 1 added first-team average PA, average age and the head coach (contract job 16), derived from data already
read. Step 2 read new fields from the game (FM27 layout, all checked against the game's screens; evidence in
`layouts/fm27-27.0.json` and `docs/verification.md`): the club's nation and the nation whose league it plays in,
professional status, training and youth facilities, academy coaching, youth recruitment and the balance. The app
shows the game's words for the levels (`app/src/lib/clubLevels.ts`); the Clubs table has them in its Columns menu.

Step 3: the captain and vice captain are read (`team.captain` +0x88, `team.vice_captain` +0x90, pointers to the
person; checked on Man City, Newcastle and Arsenal); only 1,988 of 36,353 first teams have one in the game's data.
**Team personality** ("Highly Ambitious", "Determined") is not stored: for 13 clubs in five personality groups no
byte of the club object, anything it points to, or the first-team object separates the groups, so the game works it
out from the squad (like "Rich" for the finances); the first team's average personality (ambition, professionalism,
determination, loyalty, pressure, temperament) does not separate the groups either (Determined clubs span the lowest
and some of the highest averages), so the game probably uses the squad's leaders (the hierarchy, not read); not shown.
**Reputation level**: done (below). Also open: C.D. Eldense shows Good for a stored 9 (Average for three other clubs), so the game's word may take
something else into account. "Rich" etc. is the game's verdict
on the finances, not stored: the app shows the balance.

- **Reputation level: done (2026-11-15).** The game's word (Obscure ... Worldwide) is fixed at the top and relative
  below: Continental from a first-team reputation of 7325, Worldwide from 8200, whatever the country; under that, the
  reputation over the best league reputation (`competition.reputation`, +0x162, found the same day) of the country
  whose league the club plays in, same gender: National from 0.642, Regional from 0.406, Local from 0.188, else
  Obscure. Computed per scan (`club.reputation_level`, lib.rs `CLUB_FIRST_TEAM_SQL`); it reproduces the game's word for
  all 61 clubs read off the game (England, Italy, Spain, France, Russia, Belgium, Netherlands, Denmark, Norway,
  Greece, Wales, Scotland, Northern Ireland, Liechtenstein's FC Vaduz, the USA and Canada), and Chelsea Women. The
  cut-offs are midpoints between the nearest clubs read on either side, so a club right at a cut-off may differ.

### Attributes at PA

- **In the Players list (deferred):** projections stored at scan time (not computed on open), "at PA" attribute
  columns, filters such as "finishing at PA 17+", and a best-role-at-PA column. Same for role fit: a column and filter
  on a chosen role.
- **Age gates and guard rails (postponed by the user, 2026-11-13):**
  - Growth stops early in the data (median CA change by age at the start: 21-22 +2, 23-24 0, 25-26 -1, 27-28 -5,
    29-30 -16), so a PA above CA for a player over about 27 is a leftover number.
  - Ideas: a note for ages 24-27 ("little growth left"); no projection from 28 ("past his growth years"); refuse a
    CA gap beyond about 60; cap a single attribute's jump to the largest seen for that attribute and age.
  - Today only the range limits are in (the regression covers at most 40 CA, age held to 15-24 for growth, the rest
    spread by CA cost), so Messi at 43 gives sane numbers for "if his CA were 200", not a forecast.
- **A position picker (offered):** choose which of his positions rated 15+ drives the projection. It defaults to the
  best role's position today. It matters with a lot of CA to find (Messi, +103 CA: acceleration 17 as an AMC against 15
  as a winger) and barely with a little (1-2 points at +28).
- **Role-focused development (idea, not validated):** "if trained as a Free Role" would steer the growth towards the
  role's key and preferable attributes, like individual role training. The scans do not record training focus, so
  how strong the steer is would be our choice, not measured. It would have to be labelled an estimate.
- **Growth forecast (future):** expected CA in about four years with a range, and the chance of reaching PA. Full
  plan and caveats in `docs/research.md` (item 1).

### Start screen extras (offered 2026-11-16, deferred by the user)

The start screen (`components/StartScreen.tsx`) has the greeting, the steps, a tip and the drawn pitch
(`components/PitchArt.tsx`). Three additions were liked and set aside:

- **Quick-start buttons (deferred):** beside Get started, shortcuts such as My squad, Wonderkids and Free agents, each
  opening the Players list with that quick filter (`lib/quick.ts`). Not on the first-run welcome (the database is
  empty, so they would open empty lists); they appear once the first scan has written its data (a scan writes all or
  nothing). My squad is greyed out, with the same note as the My team filter, when the scan found no club for the
  manager. On later launches they open the last scan's data while a new scan runs, and the lists refresh after it.
- **The manager's club badge (deferred):** large and faint over the centre circle. The badge comes from the user's
  logo pack, not the game: pack `config.xml` files map `graphics/pictures/club/<id>/logo` to a file, the same format
  `app/src-tauri/src/photos.rs` already reads for portraits (the lookup would collect club logos in the same pass and a
  command would return one; read from the folder each time, nothing copied). Checked 2026-11-16 on the user's
  folder: the TCM26 Megapack has about 70,000 such mappings, including Liverpool (676 -> `TCM1_676.png`). The game's
  built-in badges sit inside its archives and cannot be read, so without a pack the club's name is shown faintly
  instead; on a first run (no club known) neither. The same lookup could later give badges to the club profile and
  the Clubs list.
- **Formation dots (deferred, needs research first):** the user's eleven on the pitch in the last-used shape. The
  scanner does not read tactics: formations are under "Not decoded yet" in `docs/verification.md`, and no layout
  covers them. It needs the club's tactic found in FM27's memory, added to the layout file and checked against the
  game, before any UI.

## 3. Research still open

| Item | What it needs |
|---|---|
| **Track one save over time** | The user plays the Liverpool save on; a scan and a `fm-cli raw-attributes` export every few in-game months. Tests the projection and any forecast on one world, and removes the "young players' PA is re-rolled in another save" problem. |
| **Published CA formula** | A web search (FM-Arena, FM Scout threads on attribute CA costs). If one exists, check it against the raw-value exports; it may close the last ~2 CA. |
| **Winger at ML/MR, and near-ties** | More in-game role lists of wide players. The one systematic miss left in the role order; only worth it if it shows up as a problem in the app. |
| **Raw 0-100 attributes in the database** | A schema migration and a scanner change. CA from attributes would be about twice as accurate (2.1 against 4.1 CA) and the projection a little sharper. Only if a feature needs it. |

## 4. Built, but not checked

- **A player with no position rated 12+.** The Best roles card is hidden for him; covered by unit tests only, not seen
  in the app.
- **The Verify view** with the new profile. The switch's indent there is 23 px (the cards' inset) and was never
  opened or measured; 20 px would match the drawer's 3 px offset.
- **Role order against the game.** Only the players collected so far were compared (about 216 lists). The top 5 is
  untested against the game's own screen for most players.
- **Left and right sides.** In-possession role lists seen on one side only are assumed mirrored (DL/DR, WBL/WBR,
  ML/MR, AML/AMR).
- **Hover tooltips** were checked as text, not as pop-ups.

## 5. Housekeeping

- [ ] README: credit sortitoutsi.net and edgardavids8 ("FM26: Important Attributes for Every Role", content 75078)
      for the base role lists.
- [ ] `docs/verification.md`: game 27.0.1.0 works with the `fm27-27.0` layout.
- [ ] `PlayerRoles.close` (0.3) is still sent with every profile and nothing in the UI uses it. Remove it with the
      next change to the Rust types and bindings.
- [ ] The database holds scans of two different saves (Aveley and Liverpool). CLAUDE.md already says scan history is
      provisional: delete `fm-companion.db` and rescan once.
- [ ] The remote branch `ccr-cd1bc86e-rzieq3` predates this work; find out what it is, then keep or delete it.

## 6. Decided against or skipped

| What | Why |
|---|---|
| **Showing all roles / a per-position view** on the profile | The card shows his top 5 role-and-position pairs instead; the game already has the per-position detail. |
| **Listing each role once** | The same role may appear at two positions (decided 2026-11-14). |
| **The ≈ near-tie marker and its legend** | Clutter; removed. The 0.3 threshold is still in the data (see housekeeping). |
| **The "new" badge** on a role entering the top 5 at PA | Removed; the PA scores and the +N changes already show what rises. |
| **Long explanatory text** (the At PA note, the Best roles footnote, "Ceiling, not a forecast") | Cut down to short hover texts, then removed. The PA tooltip says "projected as AMC (Free Role)" and nothing about a ceiling. |
| **Showing no changes for players within 3 CA of their PA** | "No need": Kane (CA 188, PA 190) keeps small +-1 changes, which are inside the model's noise. |
| **Greying out the PA segment for players at their ceiling** | The segment works like any other. |
| **A side-by-side in / out of possession layout** | Cramped at the profile's 700 px width. |
| **Words on the switch** ("Current / Potential") | Kept `CA 172 \| PA 200`; the values are on the switch, the pills are a bare `PA` and only in PA mode. |
| **Removing the CA / PA tiles from the header** | They are the identity card and the Verify view's comparison with the editor. |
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
| **Projecting by CA cost alone**, without the regression | Fine for Messi, worse for real players: 1.82 against 1.35 per attribute for young growers. |

## 7. Closed recently

- PR #8 merged 2026-11-14: role ratings, attributes at potential, the Best roles card, `fm-cli raw-attributes`.
- The merged branches (`claude/role-ratings`, `claude/potential-projection`, `claude/attributes-at-pa`,
  `claude/profile-roles`) are deleted, locally and on GitHub; `aveley-raw.csv` is out of the repo.
- `docs/research.md` verified against the repo and brought up to date (2026-11-14); a stale "nothing in the app uses
  it yet" line in `docs/potential.md` fixed.
