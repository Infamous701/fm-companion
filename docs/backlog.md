# Backlog

Everything we have discussed and not built, set aside, left unchecked or decided against, in one place. The build
order itself is in `docs/design.md`; the research behind some items is in `docs/research.md`, which is kept in step
with this file.

Last updated 2026-12-02: Added new user-requested backlog items (bug reporting, Ko-fi link, in-app seamless updates, transitions/animations, browse-for-save picker, player growth tracking over time, full player & staff profiles, and Cloud save / memory-only tactic reading investigation). Before that 2026-12-01: Squad Analysis + tactic mentality/instructions (schema 22), incremental diff writes (schema 23), startup auto-scan skip, Staff performance indexing, global loading bar, and `docs/macos.md` / `docs/release-plan.md` added. Before that 2026-11-28: milestone 4 marked complete (tactic roles, picked XI, 3-way CA | Forecast | PA, Players role filters & See all in Players, Squad Staff tab with job suitability/willingness, 10-position CA & 10-season forecast models, UI polish & modular CSS); milestone 5 ("Open in FM") parked at the user's request. Before that 2026-11-19: milestone 4 started (`docs/tactics.md`). Before that 2026-11-18: PRs #19-#35, CI, shortlists, compare, save identity.

**Status words:** **next** (the plan says so), **deferred** (wanted, not now), **parked** (set aside on purpose),
**open** (a question we have not answered), **unchecked** (built, but not seen or measured), **skipped** (offered or
discussed, not done), **decided against** (said no, with the reason, so it does not come back).

## 1. Next in the build plan

| Item | Notes |
|---|---|
| Milestone 4: Squad (Players, Staff & Analysis) — **done**, follow-ups only | Complete as of 2026-11-28 (expanded 2026-11-29/12-01 with Squad Analysis, tactic mentality/instructions schema 22, and division-calibrated Player Concerns): tactic shape, roles, picked XI, mentality, and 48 team instructions read from Local `.fm` saves; 3-way `CA \| Forecast \| PA` mode; depth, cover and Transfer targets with realistic reputation floor and "See all in Players"; Squad Staff tab with 3-department pills, coverage gaps, upgrade targets, job suitability and willingness rings; Squad Analysis tab with Best 11 Used, DEF/MID/ATT splits, weakest-slot diff, structural Areas of Concern, and division-calibrated Player Concerns. Remaining follow-ups: Transfer targets sort options and Transfer-listed vs Loan-listed split (section 2), plus save-file tactic gaps: Cloud saves (Xbox Connected Storage under `SystemAppData\wgs`), picking the active tactic when multiple exist, out-of-possession shape, non-ASCII tactic names, skipping re-decompression when size and mtime match, redirected Documents folder / saves-folder setting, and a scan-level tactic test. |
| National teams: what is left | The nation drawer (from profiles and the search box) and profile lines are built (2026-11-18); the Nations screen was removed at the user's request. The International filter section and search words (caps, goals, youth caps, `uncapped`) are built (2026-12-03, PR #51), with the one `traits` filter and its picker. Caps and goals are built (schema 24, 2026-12-03; person + 0x134, not `INTERNATIONAL_PLAYER_DATA`, see `docs/verification.md`). Unchecked: the women's view in the app, and the squads against the game's own screens. |
| Names for contract job types | All 15 preferred jobs and every contract job code in the data are named. Minor edge case: Preferred 8 is named "Chairperson", but Florentino Pérez (President) has it too. |
| `fm-input` (milestone 5, "Open in FM") | **Parked (2026-11-28)** at the user's request ("do this later"). |
| Public Windows release | **Next** once app features are ready: Tauri bundling, `layouts/` resource loading, GitHub Releases workflow, auto-updater, signing, `LICENSE` and README overhaul. Checklist in `docs/release-plan.md`. |
| Mac support (milestone 3) | **Parked (2026-11-17)**: the user has no Mac. Notes and plan for supporting macOS without owning one are in `docs/macos.md`. |

## 2. Features not built

### New user-requested items (added 2026-12-02)

- **Bug reporting from inside the app**: Give users an easy way to report bugs (e.g. a "Report a bug" button in Settings / header opening a pre-filled GitHub issue template or diagnostic bundle with app version, FM version/layout match, and sanitized logs).
- **Ko-fi support link**: Add a tasteful link to the author's Ko-fi page (e.g. in Settings / About or start screen).
- **In-app update check & seamless updates**: Check for new releases from inside the app and download/install updates seamlessly (via Tauri updater plugin + GitHub Releases, paired with `docs/release-plan.md`).
- **Transitions, animations & UI consistency**: Smooth, purposeful UI transitions and micro-animations (drawer/modal enter+exit, popover/dropdown pops, CSS-grid accordions, pitch tokens, bar/mode transitions, respecting `prefers-reduced-motion`) paired with CSS token & primitive unification. Full review and batched plan in `docs/ui-motion-review.md` (added 2026-12-06).
- **Browse to select a save file**: Let users manually browse and pick a `.fm` save file (useful for custom save locations, redirected Documents folders, or inspecting a specific save).
- **Player growth tracking over time**: Surface historical CA, PA, role ratings, and attribute changes across scans of the same save (charts/deltas/movers list — the database already stores per-scan history).
- **Full player and staff profiles**: Expand the player and staff profile drawers into richer, full-featured profiles (more career/contract/international/personality/history details and dedicated full-view layout).
- **Tactic from game memory (built 2026-12-03, still to check):** shape, roles, picked XI and team instructions are read from memory first (`docs/tactics.md`, "Reading the tactic from memory"); the save file is the fallback. A Cloud save was read on 2026-12-04 (needs a picked XI: with none, the tactic is not recognised as the user's). A cleared XI is read as no XI since 2026-12-04: the XI comes from the holders that list no tactic, which follow the live selection, not from the tactic copies, one of which can be a freed snapshot of an old XI (checked cleared, picked and two days on), and the Squad screen then shows the slots empty as FM does ("Not picked", "No XI picked in FM"). Open: after a match / a reload, recognising the tactic when no copy holds an XI, mentality (not found in memory; the save file still gives it), and whether the startup skip (save file unchanged) should also look at memory, since an unsaved tactic change shows only after Update.
- **Player injuries (started 2026-12-04):** only the hidden Injury Proneness attribute is read today; whether a player is injured is not, so Squad Depth, the Best XI and Transfer targets treat injured players as available. Plan: (1) **done 2026-12-04**: player + 0xF8 leads to the injury list; injury name, start date, days out and treatment (Physio / Specialist) match the game's Medical Centre for all 16 Liverpool injuries (`docs/verification.md`, "Injuries"; `fm-cli probe --injuries`); days to return (start of the "returned, not fully fit" stage) checked against Monitored Players; severity (Major / Slight) not found yet; (2) **done 2026-12-04**: read in `fm-scan` (`read_injuries`, fake-memory tests), stored in `player_injury` (schema 28, refilled every scan), in `PlayerProfile.injuries` with return and fit dates; a scan into a copy stored 2,785 injuries (2,784 players), the 16 of Liverpool's Medical Centre with matching dates (Kaide Gordon is on loan at Doncaster and stored there); (3) **done 2026-12-04**: a cross after the name in the Players list, tags in the club profile's squads and Squad Depth (dates in the tooltip), an Injury line in the profile, a cross on the Squad pitch, `injured` / `returning` / `!injured` filters, how long he is out (Out for: weeks or months, `out -3w`, min/max boxes with a Wk | Mo switch, a column) and a Condition section in the filter panel; injured players are left out of the computed Best XI, cover and future picks, while My XI keeps the game's picks, tagged. Open: severity (Major / Slight) and treatment codes 8 / 16 / 32 are unnamed. The game shows longer, uncertain estimates for other clubs' players (torn ACLs at Modena and Torino: 12-16 months in the game, 10-11.5 in the stored days; `docs/verification.md`, Injuries); the app shows the stored days. Open: whether the range can be worked out from the injury type's two floats (0.15 / 0.30 for a torn ACL) and the record's flag byte, which would need more players compared. Later: suspensions, condition, match fitness (same probing).

### Best XI toggle on the Squad screen (deferred 2026-11-24)

The Squad screen displays the user's picked XI read from the `.fm` save file (`My XI`), falling back to the computed XI only when no picked starters are stored yet. A UI toggle (`My XI | Best XI`) to switch to the highest-scoring lineup on demand was removed from the toolbar at the user's request (`SquadSelection::Best` remains in `fm-store` and `fm-app` if re-enabled later).

### Separate dark and light rating-scale palettes (deferred 2026-11-28)

Today `--v1`–`--v5` are defined once in `:root` and shared across all dark and light themes (`app/src/styles.css`, enforced by `app/src/lib/themeCss.test.ts`). Because a single mid-tone set must work on both near-black and paper-white surfaces, `v2`/`v5` sit below 4.5:1 on dark surfaces (`v5` `#129104` also appears slightly dimmer than `v4` `#678c01` on dark green attribute chips), and `v1`/`v3`/`v4`/`v5` sit between 3.1:1 and 3.9:1 on light surfaces. Wanted later: a shared dark-theme rating scale (brightening `v5` toward emerald/mint so luminance rises monotonically from 1 to 20) and a shared light-theme rating scale (deeper tones clearing WCAG AA 4.5:1), updating the shared-scale assertion in `app/src/lib/themeCss.test.ts`.

### UI polish items from design review (deferred 2026-11-28, expanded 2026-12-01)

- **Full-app UI & frontend audit tracker (2026-12-01)**: All 15 finding groups (Batches A–D: functional/layering bugs, cross-screen consistency, Settings modal clipping, popup/ARIA gaps, CSS tokens/contrast, and responsive polish) are tracked with checkboxes and line references in `docs/ui-audit.md`.
- **Shortlists double-sidebar on narrower screens**: On viewports under ~1500px, open the Shortlists Filter panel as an overlay drawer instead of stacking the `260px` lists sidebar beside the `360px` filter panel (tracked under D4 in `docs/ui-audit.md`).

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

### Attributes at PA (remaining deferred items)

Role-focused PA projection (10-position FM27 CA model), the 3-year/10-season growth forecast (`forecast_ca`, `role_forecast.*`), and Players-list role filters/columns (`role.*`, `role_forecast.*`, `role_pa.*`) are built. What remains deferred:

- **Per-attribute "at PA" columns & filters in the Players list (deferred):** e.g. "finishing at PA 17+", which would require storing projected attributes per player at scan time.
- **Age gates and guard rails (postponed by the user, 2026-11-13):**
  - Growth stops early in the data (median CA change by age at the start: 21-22 +2, 23-24 0, 25-26 -1, 27-28 -5,
    29-30 -16), so a PA above CA for a player over about 27 is a leftover number.
  - Ideas: a note for ages 24-27 ("little growth left"); no projection from 28 ("past his growth years"); refuse a
    CA gap beyond about 60; cap a single attribute's jump to the largest seen for that attribute and age.
- **A manual position picker (offered):** choose which of a player's positions rated 15+ drives the projection (defaults to his best role's position today).

### Position-rating extras in the Players list (deferred)

Role filters, sortable role-score columns (`role.*`, `role_forecast.*`, `role_pa.*`), and `role <name> <score>` search syntax are built (`af2f3d0`, `76de011`, `326bd02`). Small position-rating extras still not built:
- a search-box word for a position rating (`st 15` = ST rated 15+);
- position ratings as sortable list columns;
- familiarity word toggles (Natural 20, Accomplished 15-19, ...) in the filter panel, like `WordToggles` for club levels.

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

### People who leave the game, retire or change role (looked at 2026-12-04, deferred by the user)

How it works today (from the code; no retirement has been watched between two scans):
- Each scan replaces the current state, matched by game ID. A player who becomes a member of staff (`ACTUAL_NON_PLAYER`)
  moves from the Players list to the Staff list at the next scan; his player rows (attributes, positions, roles,
  injuries) are deleted. Shortlist entries and his note are keyed by game ID, so they follow him.
- A player who also has a staff job (`player_staff`) is read as a player only: he stays in Players and counts in the
  Squad Staff tab and a nation's staff, but is not in the Staff list and his staff attributes and job scores are not stored.
- Someone FM deletes (most retirements without a job) drops out of the database: no profile; shortlists count him as
  "N left the game" (`views/Shortlists.tsx`), and his note and `person_snapshot` rows stay. Not checked: whether FM27 keeps
  some retired people as jobless non-players (they would show as staff without a club).

Deferred:
- **"Left the game" list:** on the Shortlists screen, the people behind "N left the game", by their last-known name,
  club and date (from `person_snapshot` and older scans; the `person` row is gone, so the name must be kept or found),
  with a way to clear them from the list.
- **Player-to-staff break in history:** a `person_snapshot` series jumps from playing CA to staff CA when someone
  changes role; mark or split it before any CA history view is built.
- **Player-staff staff part:** store the staff block of `player_staff` people too, so player-coaches appear in the Staff
  list with their coaching attributes and job scores.

### Start screen extras (offered 2026-11-16, deferred by the user)

Note: as of `6e58329`, the app enters automatically once the database and settings load, so the start screen is mainly seen on first run / while loading. Three additions were liked earlier and set aside:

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
  tactic is read from memory since 2026-12-03, the save file being the fallback (`docs/tactics.md`), so this can follow
  the milestone 4 work that reads it.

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

### CI: Mac job and release build (tracked in `docs/macos.md` & `docs/release-plan.md`)

CI today is one Windows job (`.github/workflows/ci.yml`).

- **Mac job:** tracked in `docs/macos.md` (milestone 3, parked while no Mac is available).
- **Release build:** planned for public Windows release — see `docs/release-plan.md` for the full checklist (`bundle.active`, `layouts/` resource bundling, `.github/workflows/release.yml`, `tauri-plugin-updater`, and Windows code signing).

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
| **Track one save over time** | The user plays the Liverpool save on; a scan and a `fm-cli raw-attributes` export every few in-game months. Tests the projection and forecast on one world, and removes the "young players' PA is re-rolled in another save" problem. |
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

- 2026-12-06 (branch `claude/season-stats`):
  - **Squad Overview polish:** Best Youth and Top Performers in the right column, Injuries under Finances & Contracts; Injuries got summary tiles (Out, Returning, Longest out, Back within 2 weeks) and the first team available by area (`SquadOverview.availability`); the expiring, youth and performers tables match the Players tab (photos, star, compare, sizes) and follow Judge by.
  - **Overview fixes:** a loan contract naming no club and no team no longer errors the whole overview (`squad_overview.rs` read `club_uid` as `u32`); returning players with no fit date sort last (defensive: the store always gives one today); Longest out skips an injury with no known length.
  - **Season in progress from memory:** `GAME_COMP_STATS` (`comp_stats` / `comp_stats_record` in `fm27-27.0.json`, `fm-scan` `comp_stats.rs`, merged in `fm-sync` `season_stats.rs`) now supplies every player's live competitive stats for the season in progress while earlier seasons stay from `player_stats_hist_dt.cmt`; verified against the game for five players at 2030-09-01 (Aveley, FC Halifax, Rochdale) and in the live Squad Overview ("This season, 2030/31").
- 2026-11-29 – 2026-12-01 (main commits through `ca3e8a2` + docs):
  - **Squad Analysis & tactic instructions (schema 22):** decoded team mentality and 48 team instruction bits from Local `.fm` saves (`docs/tactics.md`); added Squad Analysis tab with Best 11 Used breakdown, DEF/MID/ATT unit splits, weakest-slot diff, and capped concern chips (`a7888c5`, `025a3f8`); removed instruction-gated Tactic Fit rules from Areas of Concern, exposed all position key-attribute shortfalls per player, and calibrated scaling hidden attributes (Consistency, Important Matches, Professionalism) against division averages.
  - **Scan & UI performance (schema 23):** incremental diff writes for player attributes, positions, and roles (`9cfaa12`); skip startup auto-scan when Local `.fm` save file and in-game date match last scan (`a17d8f1`, `ca3e8a2`); parallel player role/forecast scoring and single-pass `CLUB_FIRST_TEAM_SQL` (`3afe136`, `f2d85c7`); Staff `staff_options`/job sort index and `COUNT(*)` optimization (`d1e6993`); slim global top loading bar replacing per-table bars (`495c65d`, `937dbde`).
  - **Planning docs:** added `docs/macos.md` (Milestone 3 plan without owning a Mac) and `docs/release-plan.md` (public Windows release checklist).
- 2026-11-20 – 2026-11-28 (PRs #38-#49 and main commits through `7be0807`):
  - **Milestone 4 complete (Squad Players & Staff, schemas 14–21):** tactic shape, tactic roles (`3b9592e`) and picked XI (`c7e3a36`) read from Local `.fm` saves; 3-way `CA | Forecast | PA` mode on Squad, Player Profile (`d6c19d5`) and Player Compare (`8c5aa5c`), plus `CA | PA` on Staff Compare (#49); Squad state persistence (`326bd02`); Squad Staff tab with 3-department pills, coverage gaps, upgrade targets, job suitability/willingness filters, top jobs with willingness rings and shortlist stars (`2d0cccc`–`a21b00b`).
  - **Models & Players list:** 10-season peak / 3-year growth forecast and realistic transfer-willingness reputation filter (#47, #48); 10-position FM27 CA (RCA) formula and role-focused PA projection (`8b9d35c`, `0769d6b`); role ratings calibrated onto 1–20 CA-equivalent scale (`c3d22e8`); Players list role filters/columns, Reputation section, Forecast filters, Contract Ending quick filter, and "See all in Players" re-enabled from Squad Transfer targets (`af2f3d0`, `f5693e1`, `326bd02`, `84621ea`).
  - **Platform, National teams & UI polish:** FM 27.1 layout + nearest-match warning (#39); Verify tab removed (#40); National teams & national staff (#42); Clubs table parity (#38); auto-enter app on startup (`6e58329`); modular CSS, shared focus trap, Squad 3-column layout and accessibility polish (`006a8dc`, `ea83e1e`, `7be0807`).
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

## 8. Squad & Transfer targets — deferred items and review minors

- **Squad role picker:** remembering the picked role, and using a picked role in the cover/depth verdicts of a slot (a slot's Depth still judges cover on the starter's role).
- **Save-file tactic minors:** Cloud saves (Xbox Connected Storage), active tactic selection when multiple tactics exist, out-of-possession shape, length-prefixed UTF-8 tactic names (currently ASCII), skipping re-decompression when size and mtime match, redirected Documents folder / saves-folder setting, and a scan-level tactic test.
- **Other deferred minors (2026-11-19/20 reviews):**
  - The value limit starts as "no limit" until the club card loads, so Realistic can query twice and flash; if the club card fails it stays unlimited with no sign; the value box rounds (`26.4M` -> `26M`) while the query uses the exact balance.
  - Loans are read since 2026-12-04 (`LOAN_CONTRACT`): a player on loan is at the borrowing club, with `contract.loan_from_club_uid` and `loan_until` (schema 27); own players out on loan are no longer the user's squad. Squad Depth lists them behind an "On loan (n)" pill (off by default; "At <club>", the end date in its tooltip; never in the XI, the cover verdicts or future cover), and they are not Transfer targets. The club profile has an "Out on loan (n)" team button (the club's players at other clubs, each tagged "At <club>" with the loan's end date as the tooltip). Not built yet: a loan filter or column in Players, and the loan in Compare.
  - An invalid limit leaves the text and alert up; no `aria-invalid`/`aria-describedby`; the Depth | Transfer targets switch is not a tablist; "Looking…" has no `aria-live`.
  - One error message slot is shared by the age and money boxes; empty list says "Nobody matches these filters." whenever a filter is on even if nobody beats the bar without them; failed `squad_role` or `roles_at` shows as empty rather than an error; `isTargetFilters` does not check the 14-60 range.
  - Tab order puts dim spots before the XI on the pitch; at narrowest pitch width a dim spot 14-15% from a used token can be partly covered; the role-less options query joins the 15+ rating twice.
  - Test gaps: women's club with male candidates, PA view with limits, no manager club, limit 0 or over 200, staff on top wage, month/year wage conversion in `limitFromText`, exact age/Wonderkid/contract-expiry boundaries in store tests.

- **Squad Overview, later stages (2026-12-05; design in `docs/superpowers/specs/2026-12-05-squad-overview-design.md`):**
  - Stage 2, budgets (done 2026-12-05, checked on the game's Finances screen): the budget record's other words are unexplained: +0x0 (near the balance), +0x8 (equal to the transfer budget everywhere read), +0x10, +0x14; and the finance object's +0xD98 holds the game's Available Budget (Liverpool £365,844 = EUR 425K shown), which is not the budget less the payroll (EUR 417K), so it is not read yet.
  - Transfer budget (2026-12-05): the Overview now shows the game's Available Budget and Spent This Season (`club_finance.transfer_available` +0x7C4, `transfer_spent` +0x4CC, schema 32), checked on Aveley only. The budget record's `transfer_budget` (+0x4) read 0 for Aveley while the game offered EUR 302K, so what it holds is unclear (maybe the board's budget before sales or a request); it is the tile's fallback for older scans.
  - Budgets on the Clubs screen: `transfer_budget` and `wage_budget` are stored and on `ClubRow` but are not columns or filters; the wage budget needs the wage-period handling that only the `wage` field has today (`lib/filters.ts`, `lib/money.ts`).
  - Stage 3, season stats (built 2026-12-05; season in progress from memory built and verified 2026-12-06; `docs/season-stats.md`). Open:
    - ~~The statistics file lags the season in progress~~ — solved 2026-12-06: the season in progress is now read from `GAME_COMP_STATS` in memory (`fm-scan` `comp_stats.rs`, merged into `player_season_stats` in `fm-sync` `season_stats.rs`), while earlier seasons come from `player_stats_hist_dt.cmt`.
    - **Season stats follow-ups (deferred, 2026-12-06):**
      - Store `xG`, `xA`, and `minutes` (migration 033; already decoded in `fm-scan` `CompPlayerRecord`) and expose them in Players filters/columns and Top Performers.
      - Add a **Season stats** card to the **Player Profile** (this season + last season, league vs. cup).
      - Store all previous seasons from `player_stats_hist_dt.cmt` (relaxing `first_season = current_season - 1`; ~3–4 MB per 61k rows) for multi-season career history in profiles.
    - Continental and international competitions: their `kind` values are not seen yet; anything not 0 is kept and counted as competitive.
    - Minutes (+0x56, probably), tackles, passes, shots and the other per-90 figures are not read.
    - Imported history (seasons before the save started) is a separate 44-byte career table and is not read.
    - A file that does not belong to the running game is caught only when over 10% of the indexed offsets miss a record boundary; a same-size stale file would read as wrong numbers.
    - The Players fields count the club's records only when the team maps to a club (`club_uid` not null); a player loaned out last season has his loan club's line under that club.
    - The spec asked for a top five; the card shows ten (2026-12-05), ranked with at least 30% of the club's most rated appearances.
  - The Best Youth card lists the club's players aged 21 or under in any team plus those out on loan (2026-12-05); its "See all" (`youthSeeAll`: the club and age 21 or under) cannot show the ones out on loan, so the Players count can be lower than the card's.
  - `score_formation` in `squad_analysis.rs` takes many positional arguments (clippy `too_many_arguments`); group them in a struct.
  - The Squad tabs have no Home/End keys and no `aria-controls` / `tabpanel` wiring.
  - Best XI footer in Fit only: with two or more injured starters, `replacements()` pairs "A (injured) → B" by list order, not by the slot B takes, so a pair can name the wrong replacement; pair by slot or position.
  - `Squad.tsx`: a Best XI error from an older switch/mode can show for one frame before the refetch clears it.
  - `.ov-grid` height uses `calc(100vh - 266px)`, coupled to the header's height; derive it from the layout instead.
