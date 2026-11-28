# Backlog

Everything we have discussed and not built, set aside, left unchecked or decided against, in one place. The build
order itself is in `docs/design.md`; the research behind some items is in `docs/research.md`, which is kept in step
with this file.

Last updated 2026-11-19: milestone 4 started (section 1; the tactic research is in `docs/tactics.md`), formation dots
updated (section 2), position and role filters for the Players list added (section 2). Before that 2026-11-18: section 7 brought up to date with PRs #19-#35 (shortlists, compare, save identity, the
date cross-check removed, UI polish); merged branches checked and the Genie Scout weights kept in `research/roles/`, the database backup gone (section 5). Before that 2026-11-17: CI added (section 7), its deferred parts in sections 2 and 6; shortlist undo and later ideas added (section 2). Before that 2026-11-16: sections 1 and 7 brought up to date with PRs #13-#18; start screen extras added (section 2). Before that 2026-11-15, out-of-possession roles
parked (section 2), and 2026-11-14, after PR #8 (role ratings, attributes at potential, the Best roles card).

**Status words:** **next** (the plan says so), **deferred** (wanted, not now), **parked** (set aside on purpose),
**open** (a question we have not answered), **unchecked** (built, but not seen or measured), **skipped** (offered or
discussed, not done), **decided against** (said no, with the reason, so it does not come back).

## 1. Next in the build plan

| Item | Notes |
|---|---|
| Names for contract job types | All 15 preferred jobs are named (matched in FM on 2026-11-14) and shown in the staff profile. The Staff list's Job column is the contract job only, and every code in the data is named. 12, 22, 26, 34 and 50 are named from a 100% pairing with the preferred job, the rest from one person per code checked in FM. The Staff list has a Preferred job column (built in #13, `lib/staffColumns.ts`; the backlog said it was missing until 2026-11-18). Preferred 8 is named "Chairperson", but Florentino Pérez (President) has it too. |
| National teams: what is left | The nation drawer (from profiles and the search box) and the profile lines are built (2026-11-18); the Nations screen was built and removed the same day at the user's request, so there is no list of nations to browse or sort. Not built: International filters in the filter panel and search box (the `intl_*` fields exist in the store), caps and goals (`INTERNATIONAL_PLAYER_DATA`). Unchecked: the women's view in the app, and the squads against the game's own screens. |
| Milestone 4: Best XI, squad depth, better options (players and staff) | Started 2026-11-19: steps 1-2 built (role scores stored by the scan, schema 14; the Squad screen with best XI, best fit, depth and cover), step 2a, the redesign (15+ to play a position, first-team cover per slot count, future cover, drawn pitch with photos, club header and card), and step 3 (the shape of the user's tactic, read from a Local save by the scan; the best-fit shape and the Your tactic | Best fit switch were built and then removed on 2026-11-19 at the user's request, so a save that cannot be read gives no XI, only the reason). Review of step 3 (2026-11-19), deferred minors: the tactic's name is read as ASCII text (a localised or accented name breaks; it is length-prefixed in the save, which would be exact); the back-three slots are drawn in the order the save holds them, not by side; the saves folder is guessed from `USERPROFILE\Documents` (a redirected Documents folder is missed; the "not found" note does not name the folders; no setting, only `FM_GAMES`); every scan decompresses the save again (0.5-4.6 s; skip when its size and time match the stored read); a few format rules are still in Rust (exactly one goalkeeper, the printable range, the 256-byte header search); `fm_save::fixtures` ships in the library; the plan's scan-level test of the tactic step was not written (only `find_save_tactic` is tested). Left from step 3, in `docs/tactics.md`: the tactic's roles (the role byte is not a stable number: needs a controlled experiment), Cloud saves (Xbox Connected Storage under `SystemAppData\wgs`), which tactic is "in use" once the user has more than one (the user had one on 2026-11-19), and the out-of-possession shape. Built since (2026-11-20): step 4, Transfer targets (the top 10 at a position, Best available or Realistic, with age, Wonderkids, Contract ending and Transfer listed filters), every position on the pitch (blank spots for positions the tactic does not use, each opening Squad and Transfer targets) and the role picker (step B). Not built: step 5, staff (jobs, cover, better staff elsewhere), sort options for the targets and the hidden link to the Players list (both below). The user wants their best starting XI, enough cover in every position, and players or staff elsewhere who are better now or will be. The formation can be read from the save file (`docs/tactics.md`; roles, the players in each slot and the active tactic still to decode); a best-fitting shape chosen by the app is the fallback. Needs role scores for whole squads (see "Position and role filters" in section 2). |
| `fm-input`, milestone 5; Mac support | In `docs/design.md`; not started. Mac support (milestone 3) is parked: the user has no Mac (2026-11-17). |

## 2. Features not built

### Best XI toggle on the Squad screen (deferred 2026-11-24)

The Squad screen displays the user's picked XI read from the `.fm` save file (`My XI`), falling back to the computed XI only when no picked starters are stored yet. A UI toggle (`My XI | Best XI`) to switch to the highest-scoring lineup on demand was removed from the toolbar at the user's request (`SquadSelection::Best` remains in `fm-store` and `fm-app` if re-enabled later).

### Separate dark and light rating-scale palettes (deferred 2026-11-28)

Today `--v1`–`--v5` are defined once in `:root` and shared across all dark and light themes (`app/src/styles.css`, enforced by `app/src/lib/themeCss.test.ts`). Because a single mid-tone set must work on both near-black and paper-white surfaces, `v2`/`v5` sit below 4.5:1 on dark surfaces (`v5` `#129104` also appears slightly dimmer than `v4` `#678c01` on dark green attribute chips), and `v1`/`v3`/`v4`/`v5` sit between 3.1:1 and 3.9:1 on light surfaces. Wanted later: a shared dark-theme rating scale (brightening `v5` toward emerald/mint so luminance rises monotonically from 1 to 20) and a shared light-theme rating scale (deeper tones clearing WCAG AA 4.5:1), updating the shared-scale assertion in `app/src/lib/themeCss.test.ts`.

### UI polish items from design review (deferred 2026-11-28)

- **Unify segmented controls & tab styles**: Consolidate `.squad-switch` (pill soft-tint switch on Squad toolbar & Transfer Targets) with `.seg` (solid `--accent` fill used in Player Profile, Compare, Filter Panel, and Settings) so mode/scope switches share one visual language across dark and light themes.
- **Squad Depth panel cover verdict**: Display `coverLabel(slot.cover, slot.needed)` and `Future cover` badges beside the `Squad Depth · <POS>` heading (matching the status pills in `StaffSquad.tsx`) to tie the pitch coverage ring directly to the depth table.
- **Shortlists double-sidebar on narrower screens**: On viewports under ~1500px, open the Shortlists Filter panel as an overlay drawer instead of stacking the `260px` lists sidebar beside the `360px` filter panel.

### Out-of-possession roles (parked 2026-11-15: no scoring rule holds on a second club; not shown in the app)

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
- **Second round (2026-11-15), all figures held out:**
  - Offsets per role type (`oop-prior.js`, leave one player out on Liverpool): Outlet -0.75 and Holding +0.5 took tau
    from 0.61 to 0.72; one offset per role type 0.725; one per role 0.716.
  - "Unnecessary" penalties at DC and GK (`oop-unnecessary.js`): the game does not highlight unnecessary attributes
    and the FM26 article lists none out of possession, so they were searched. Held out they made it worse (0.45 to
    0.28) and the picks made no sense (crossing on Line-Holding Goalkeeper).
  - **A second club:** 84 lists from 21 Arsenal players in the same save (10 at DC, 4 at GK), captured by Claude Code
    driving the game window, in `research/roles/oop-orders-arsenal.txt`; scan of the same moment `fm-oop2.db` and
    `raw-2026-07-14.csv`, outside the repo. Every rule fitted on Liverpool, scored on Arsenal (`oop-arsenal-test.js`):
    key average 0.52, + Outlet only 0.565, + Outlet and Holding 0.55, one offset per role type 0.57, one per role 0.47.
    Raw 0-100 attributes instead of 1-20 change nothing (0.52-0.57). DC stays 0.44, GK 0.17.
  - What holds on both clubs: the 12+ listing threshold, and Outlet roles rank lower than their key attributes say.
    The Holding bonus was a Liverpool pattern (it hurts Arsenal's full-backs).
- **Decision:** not shown in the app. About 0.55 on a club never fitted means the order would often be wrong; in
  possession reached 0.80 on a held-out club. The game uses something we do not read (perhaps a full weight table
  per role that the highlights do not show).
- **To reopen it needs** a source for the weights (like the FM26 article was for in possession), or many more lists
  (several hundred) to fit per-attribute weights. Stars stay ruled out (section 6).
- **If it is ever built:** a scoring block per phase in the roles file; `fm-store::roles` rates both (today it filters
  to the one scored phase); `PlayerRoles` per phase in the profile; a second short list on the card ("Out of
  possession: top 3").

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

### Position and role filters in the Players list (discussed 2026-11-19, deferred by the user)

Asked for: show every player who is best at a given position or role. Overlaps with the role-fit column under
Attributes at PA above.

- **Positions, mostly there already:** `pos st,aml` (best position, one per player) and the Position ratings section of
  the filter panel (min/max per `pos.<P>`). Small gaps, about half a day:
  - a search-box word for a rating (`st 15` = ST rated 15+);
  - position ratings as list columns, so the list sorts by ST rating;
  - optionally the game's familiarity words as toggles (Natural 20, Accomplished 15-19, ...), like `WordToggles` for
    the club levels.
- **Roles, not possible today:** role scores are computed only when a profile opens (`fm-store::roles::rate`), so the
  list cannot filter or sort on them. Options weighed:
  - **A. Best role only:** best role, its position and score as three player columns, stored at scan time. Filter
    "best role is Advanced Playmaker". Tiny.
  - **B. Every role offered (recommended, includes A):** a table of the score for each role at each position rated 12+,
    filled at scan time (a schema migration; roughly 2-3M rows, to be measured against the write time and size).
    Gives a Role picker in the filter panel, a minimum score, a sortable Role score column, and a search word such as
    `role ap 70`. A few days. Later the same scores feed "role score at PA" and the milestone 4 Best XI.
  - **C. Computed in SQL per query:** decided against for now; attributes are stored as rows, so it would have to pivot
    them on every query.
- **Open before B:** the `scoring` block was fitted to order roles *within one player* (the game's list). Ranking
  *different players* at one role has not been tested; the position-familiarity term may favour or punish players
  unlike the game. Spot-check against the game's own screens (e.g. a scout's or the squad view's role ratings).

### Shortlists: undo and later ideas (offered 2026-11-17, deferred by the user)

- **Undo for the bulk actions (deferred):** Add to, Move to and Remove now ask first (an inline question in the title row).
  The idea kept for later is an **Undo** link in the confirmation sentence for about 8 seconds ("Moved 3 people to
  Next · Undo"), also covering the star's "Remove from all lists". What each undo needs:
  - *Move:* move the same people back from the target to the source (the store's `shortlist_move` already does it).
  - *Add:* take off only the people who were new to the list; the app must note who they were before the action (the
    provider already holds who is on which list), since the store only reports a count.
  - *Remove:* put them back on the list with their original "Added" dates, which needs a store function that takes
    the dates (a plain add would stamp today). Read the dates before removing.
  - A new list made by the action stays (or is removed with the undo, if it is still empty).
- **Not built, offered the same day:** copying a list's names to the clipboard, and keyboard movement in the lists panel
  (Up / Down, `N` for a new list). The compare view was built later (two to five people, from the Players, Staff and
  Shortlists tables).
- **Compare, deferred:** "Gap to best" (a "−3" beside each number below the best in its row; built, then taken out of the
  sheet 2026-11-17 as too noisy until you know what it is for). `gapText` and the role rows' `top` stay in `lib/compare.ts`,
  tested and unused; to bring it back, show `gapText(value, top)` in `Row` with a remembered tick box.
- **Compare, not built:** a "Differences only" toggle (the helper `withoutEqualRows` exists and is tested, nothing uses
  it); attribute groups side by side (Technical and Mental next to each other, with face headings repeated per block);
  **saved comparisons** (name a set of people and reopen it later; overlaps with shortlists, so deferred, 2026-11-17);
  staff's hidden group (about 28 tactical-style values, little use); a compare button on the Players and Staff list rows
  (the tick boxes cover it today).

### Start screen extras (offered 2026-11-16, deferred by the user)

The start screen (`components/StartScreen.tsx`) has the greeting, the steps, a tip and the drawn pitch
(`components/PitchArt.tsx`). Three additions were liked and set aside:

- **Quick-start buttons (deferred):** beside Get started, shortcuts such as My squad, Wonderkids and Free agents, each
  opening the Players list with that quick filter (`lib/quick.ts`). Not on the first-run welcome (the database is
  empty, so they would open empty lists); they appear once the first scan has written its data (a scan writes all or
  nothing). My squad is greyed out, with the same note as the My team filter, when the scan found no club for the
  manager. On later launches they open the last scan's data while a new scan runs, and the lists refresh after it.
- **The manager's club badge (deferred):** large and faint over the centre circle. The badge comes from the user's
  logo pack, not the game. Since PR #17 the picture lookup (`app/src-tauri/src/photos.rs`) already reads club logos
  and serves them at `pic://club/<id>` (`components/Badge.tsx`), so only the start-screen placement is left. Checked
  2026-11-16 on the user's folder: the TCM26 Megapack has about 70,000 such mappings, including Liverpool (676 ->
  `TCM1_676.png`). The game's built-in badges sit inside its archives and cannot be read, so without a pack the
  club's name is shown faintly instead; on a first run (no club known) neither.
- **Formation dots (deferred, needs research first):** the user's eleven on the pitch in the last-used shape. The
  scanner does not read tactics from memory (tried 2026-11-19 and set aside); the formation is read from the save file
  instead (`docs/tactics.md`), so this can follow the milestone 4 work that reads it.

### Saves: merge after a rename (deferred 2026-11-17, by the user)

A save is identified by the game's save name and its Cloud/Local flag
(`docs/superpowers/specs/2026-11-17-save-identity-design.md`). A rename or "Save as" in the game, or moving a career
between Cloud and Local, gives a new identity, so the next scan makes a new, empty save and the old one (with its
history, shortlists and notes) is left behind. Wanted later: a "this is the same career as..." action, probably in
Settings, that gives the new identity to the old save and drops the empty new one. Also not checked in the game:
whether `SAVE_SYSTEM+0x28` changes at once on a rename or at the next save, and what moving a career between Cloud and
Local does to the flag. Built 2026-11-17 and checked against a copy of the version 10 backup: Liverpool and Aveley
each adopted their old save with its lists intact; a career with the same manager name at PSG became a third save
("Test G - PSG"); with the Cloud PSG and the Local PSG (the same name, identical paths) scanned into one copy they
became two saves with flags 1 and 0, and the first scan of one did not touch the other. The adoption warning showed
once and not on a repeat scan. Note: the first scan after the upgrade adopts the one unnamed save with that manager
name, whatever career it is. Scan the older career first (for Test G, Liverpool) so it keeps its lists.

### CI: Mac job and release build (deferred 2026-11-17)

CI today is one Windows job (`.github/workflows/ci.yml`). Two additions were discussed and set aside:

- **Mac job (deferred by the user, "can be done later"):** only makes sense with milestone 3 (Mac support), which needs a
  Mac and a library loaded into the game (`docs/design.md`). Until then a Mac runner would only repeat the front-end
  tests.
- **Release build (not recommended yet):** the installer someone else downloads. Make one when there is someone else to
  run it: the app is run without the dev tools, handed to another person, a Mac build needs testing (milestone 3), or a
  tagged version is wanted to roll back to. It would run on a version tag (`v0.1.0`), not on every push. Before the
  first one: switch `bundle.active` on in `app/src-tauri/tauri.conf.json` (it is `false`), decide on code signing
  (unsigned Windows installers show a SmartScreen warning) and on updates.

### Getting a new layout to users after a game update (discussed 2026-11-18; both options wanted, in this order)

Today the app reads layouts only from a `layouts` folder in or above the folder it starts from, or from `FM_LAYOUTS`, so
it works only from the repo. After a game patch with no exact layout the app still scans with the nearest one and
warns: the scan pill says "New game version" and an amber banner says "This app hasn't been checked with FM 27.1 yet,
so some figures may be wrong. An app update will fix this." (`layoutWarning` in `app/src/lib/scanBar.ts`). Two ways
for a user to get the fix, both wanted, belonging with the release build above:

1. **A new version of the exe (first).** Build every layout into the exe (embedded at build time, like
   `roles/fm27.json`), so it needs no `layouts` folder, and add Tauri's signed updater when the installer is made. Each
   game patch is a new app release. Simple, one thing to ship, every layout shipped with the code it was tested
   with; covers every patch, including ones that need code (new classes, a changed string format). Cost: a full
   release for what is usually one small file, and users see the banner until they update. Same step: move the
   database from the repo root to `%APPDATA%\dev.fmcompanion.app\`.
2. **Update the layout from within the app (on top of 1).** When the game version has no exact layout, the app
   fetches a small signed index from the project's GitHub releases (game version, file, checksum), downloads the
   matching layout into `%APPDATA%\dev.fmcompanion.app\layouts\` (it overrides a built-in layout with the same id),
   checks its signature against an ed25519 public key in the app, and rescans; the banner then goes. The request
   sends nothing about the user. Fixes most patches (like 27.1, which only changed the version) minutes after a layout
   is published, without a reinstall. Needs: the index and signing on the release side, the download, the signature
   check, an offline fallback. The banner would offer it ("A layout for FM 27.2 is available — Update") and keep
   "An app update will fix this" when none exists yet.

Related, not decided: a scan with a nearest layout is still written. Scanning into a temporary database and comparing
it with the last scan (values in range, original people's attributes barely changed) before replacing anything was
discussed the same day. Also, a Steam and an Xbox build with the same version may differ: a layout could record the
DLL's size or hash as well as its version.

## 3. Research still open

| Item | What it needs |
|---|---|
| **Track one save over time** | The user plays the Liverpool save on; a scan and a `fm-cli raw-attributes` export every few in-game months. Tests the projection and any forecast on one world, and removes the "young players' PA is re-rolled in another save" problem. |
| **Published CA formula** | A web search (FM-Arena, FM Scout threads on attribute CA costs). If one exists, check it against the raw-value exports; it may close the last ~2 CA. |
| **Winger at ML/MR, and near-ties** | More in-game role lists of wide players. The one systematic miss left in the role order; only worth it if it shows up as a problem in the app. |
| **Raw 0-100 attributes in the database** | A schema migration and a scanner change. CA from attributes would be about twice as accurate (2.1 against 4.1 CA) and the projection a little sharper. Only if a feature needs it. |

## 4. Built, but not checked

- **A player with no position rated 12+.** The Positions and roles card shows the pitch and the plain position list in place of the roles; covered by unit tests only, not seen
  in the app.
- **Role order against the game.** Only the players collected so far were compared (about 216 lists). The top 5 is
  untested against the game's own screen for most players.
- **Left and right sides.** In-possession role lists seen on one side only are assumed mirrored (DL/DR, WBL/WBR,
  ML/MR, AML/AMR).
- **Hover tooltips** were checked as text, not as pop-ups.

## 5. Housekeeping

- [x] README: credit sortitoutsi.net and edgardavids8 ("FM26: Important Attributes for Every Role", content 75078)
      for the base role lists. Done 2026-11-16.
- [x] `docs/verification.md`: game 27.0.1.0 works with the `fm27-27.0` layout. Done 2026-11-16 (the header).
- [x] `PlayerRoles.close` (0.3) was sent with every profile and nothing in the UI used it. Removed 2026-11-16 (#20);
      the 0.3 stays in `roles/fm27.json` as a research finding (near-ties in the game's role order).
- [x] The database held scans of two different saves (Aveley and Liverpool). Rescanned clean 2026-11-17: only the
      Liverpool save is in `fm-companion.db`. The old file was kept as `fm-companion.db.bak-20261117` (with its Aveley
      save, shortlists and notes); by 2026-11-18 it was gone (not under `D:\Study\Code`, on the Desktop, in
      Documents or in the Recycle Bin), so the Aveley save's shortlists and notes are lost unless a copy exists elsewhere.
- [x] The remote branch `ccr-cd1bc86e-rzieq3` (2026-11-13) held two commits adding Genie Scout's default rating
      coefficients (with a Winger tab). Kept as reference data (the user's choice, 2026-11-18): the file is now
      `research/roles/genie-scout-default-weights.json`, used by nothing. The branch can be deleted once that is on `main`.
- [x] The branches of PRs #19-#35 (and the closed probe #29, `claude/ruleset-probe`) are gone from GitHub; checked
      2026-11-18 with `git fetch --prune`. Only `main` and `ccr-cd1bc86e-rzieq3` are left on the remote, and only
      `main` locally.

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
| **Removing the CA / PA tiles from the header** | They are the identity card (and were the Verify view's comparison with the editor, until it was removed 2026-11-18). |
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
| **Cross-checking the in-game date against the rule manager's copy** (`GAME_RULE_GROUP_MANAGER + 0x160`) | Removed 2026-11-17 (the user's choice over a tolerance of 0 or 1 day). The copy lags the verified date by a day on most scans, so the warning fired nearly every scan and said nothing useful. Cost: if a game patch moves `TRANSFER_MANAGER + 0x7F4`, the scan no longer has a second reading to notice; the date would show as unknown (not a date) or wrong. Check the date against the game's top bar after a patch (the date is the first row to re-verify in `docs/verification.md`). |
| **Projecting by CA cost alone**, without the regression | Fine for Messi, worse for real players: 1.82 against 1.35 per attribute for young growers. |
| **Enforcing the `test` check before merging** (GitHub Pro, or a public repo) | Checked 2026-11-17. A ruleset requiring `test` was saved on `main`, but a private repo on the Free plan does not enforce it: a throwaway PR showed `UNSTABLE`, not `BLOCKED`, while the check was queued, and the rules endpoints return 403 ("Upgrade to GitHub Pro or make this repository public"). Left as it is for a solo project: the check is read before merging. Revisit if the repo goes public or gets other contributors. |

## 7. Closed recently

- PRs #32-#35 merged 2026-11-17:
  - Save identity (#32, #33): a save is the game's save name plus its Cloud/Local flag (`SAVE_SYSTEM + 0x28`, `+ 0x78`;
    schema version 11), so two careers with the same manager name are two saves. Tests show a rewind leaves other saves
    alone and a same-day reload keeps the history. Design in `docs/superpowers/specs/2026-11-17-save-identity-design.md`;
    merging saves after a rename is deferred (section 2).
  - The date cross-check against the rule manager's copy is removed (#34; why in section 6).
  - UI polish (#35): one Positions and roles card in the player profile (the pitch beside the top 5 roles, the CA | PA
    switch in its heading, a clicked role lights its position); the note folds to "Add note" or a two-line preview; the
    ID under the photo; the taskbar shows the app icon; the start screen opens only from its button, Enter or Space; the
    Settings row "Show" is now "Gender". New tip: `role-pick`.
- Docs and CI follow-ups merged 2026-11-17: CI recorded in the docs (#26), CI on docs-only pull requests too (#27),
  the deferred CI parts and the unenforced ruleset (#30), the clean rescan and milestone 3 parked (#31). #29 was a
  throwaway probe of the ruleset, closed unmerged.
- PRs #19-#24 merged 2026-11-16/17:
  - Housekeeping (#19, #20): the README credits the role-list article, `docs/verification.md` notes game 27.0.1.0, and
    `PlayerRoles.close` is no longer sent.
  - Shortlists (#21-#23): named lists per save with a default, a note per person, the star, the Shortlists screen with
    rename, bulk actions that ask first and the Added column; stars in the club squad tables; menus above the profile
    drawer. Milestone 2 marked complete.
  - Compare (#24): two to five people from the tables or the tray, At PA, ordering by a row, folding sections.
- CI (#25, merged 2026-11-17): `.github/workflows/ci.yml` runs `npm ci`, `npm test`, `npm run build` and
  `cargo test --workspace` on Windows for every pull request and push to `main` (docs-only changes included, because the `test` check is required). First run
  15 min cold, about 4 min cached, green. `actions/checkout` and `actions/setup-node` bumped to v7 (Node 20 deprecation
  warning, #28). The ruleset requiring `test` is not enforced on a private Free-plan repo (section 6). The Mac job and
  a release build are in section 2.
- PRs #13-#18 merged 2026-11-15/16:
  - Club profile (the rest of build step 5, #13): opens from a Clubs list row, a search pick or the club link in a
    player or staff profile (#18, with a back button to the person). It has team buttons (First team, U21, U18...),
    Players | Staff tabs and sortable squad tables; a person opens from a squad with a back arrow. Checked against the
    game: Arsenal's first team is the 25 on the Squad screen, and all 82 staff match on name, age, team and job.
  - Staff list: filters and `col` typed in the top-bar search box go to the Staff list on the Staff screen.
  - Settings dialog (#14), start screen and a centred search box (#15), the pitch backdrop (#16), badges, flags and
    photos across the app, and unseen tips first (#17).
- The merged branches `claude/badges-headers` and `claude/club-link` are deleted, locally and on GitHub.
- PR #8 merged 2026-11-14: role ratings, attributes at potential, the Best roles card, `fm-cli raw-attributes`.
- The merged branches (`claude/role-ratings`, `claude/potential-projection`, `claude/attributes-at-pa`,
  `claude/profile-roles`) are deleted, locally and on GitHub; `aveley-raw.csv` is out of the repo.
- `docs/research.md` verified against the repo and brought up to date (2026-11-14); a stale "nothing in the app uses
  it yet" line in `docs/potential.md` fixed.

## Better options review (2026-11-19), deferred minors

- The value limit starts as "no limit" until the club card loads, so Realistic can query twice and flash; if the club card fails it stays unlimited with no sign.
- The value box rounds (26.4M shows as "26M") while the query uses the exact balance.
- Own players out on loan may be listed as options if the scan stores the borrowing club in `club_uid` (`loan_from_club_uid` is never written): check against the game.
- An invalid limit leaves the text and alert up; no `aria-invalid`/`aria-describedby`; the Depth | Transfer targets switch is not a tablist; "Looking…" has no `aria-live`.
- The panel choice (Depth or Transfer targets) is not remembered.
- Test gaps: women's club with male candidates, PA view with limits, no manager club, limit 0 or over 200, staff on the top wage, month and year wage conversion in `limitFromText`.

- Transfer targets: a link under the top 10 that opens the Players list with the position (rated 15+) and the Realistic limits as filters (`targetFilters` in `lib/squad.ts`, tested, unused). Built and checked, then hidden at the user's request (2026-11-20): the list cannot filter on a role's score, so it shows more than the targets, your own players included. Needs a role or position score filter first (see the Players-list role filters item).

- Squad step B, the role picker, is built (2026-11-20; see CLAUDE.md). Not done: remembering the picked role, a role picker in the cover/depth verdicts of a slot (a slot's Depth still judges cover on the starter's role).
- Squad, other positions: no cover verdict, no future cover, no cap on the list but the "Show all" fold; the blank spots show no player.
- Squad all-positions review (2026-11-20), deferred minors: Tab order puts the dim spots before the XI in the pitch and the group is still labelled "Best XI"; an empty dim spot prints its position twice; at the narrowest pitch width a dim spot 14-15% of the height from a used token (4-3-3 AMC under ST, DM under MC, WBL/WBR over DL/DR) can still be partly covered; the role-less options query joins the 15+ rating twice; the role-less tie-break is not tested against squad.rs's.

- Transfer targets, sort options (2026-11-20, asked for later): sort the top 10 by best score, youngest, cheapest, or wage; today it is always best score first. Needs an `order` in `OptionsQuery` and a control in `BetterOptions`.
- Transfer targets filters: a contract-ending window other than a year, a "listed for transfer" versus "listed for loan" split (today either), and a club-reputation gap limit.
- Review of the role picker and target filters (2026-11-20), deferred minors: one error message slot is shared by the age and the money boxes (a valid entry in one hides the other's error); the empty list says "Nobody matches these filters." whenever a filter is on, even if nobody beats the bar without them; the bar in a picked role can be a youth or B-team player (the spec says the club's best); a failed `squad_role` or `roles_at` shows as an empty list, not an error; `isTargetFilters` checks types but not the 14-60 range; "Transfer listed" also matches loan-listed (the tooltip says so); the filters effect keys on `JSON.stringify(filters)` where `filters` would do; store tests lack the exact boundaries (age equal to the limits, Wonderkid 21 vs 22 and PA 149 vs 150, an already-expired contract, a contract ending exactly a year out).
