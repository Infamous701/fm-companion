# FM companion app

A local desktop companion for Football Manager: it reads the running game's database from
memory (read-only) into SQLite, and a desktop UI searches, filters and compares players,
staff and clubs. Windows first, Mac later.

## Read these first

- `docs/design.md` — architecture, repository layout, scanner design, build order, risks.
- `db/schema.sql` — SQLite schema, version 1. Loads cleanly; not yet tested with real scan data.
- `layouts/fm26-26.3.json`, `layouts/fm27-27.0.json` — game memory layouts (offsets as data).
- `docs/field-map.xlsx` — reference list of game fields. Only rows marked "Known" have offsets.
- `docs/verification.md` — what has been checked against the game, and what has not.
- `docs/backlog.md` — everything deferred, open, unchecked, skipped or decided against, and what each needs.

## Current state

- Milestone 1 (Windows scanner writing players, staff and clubs to SQLite) is built: build steps 1-9
  are done and run against FM27. `fm-cli scan` writes a full save to SQLite in under a minute.
- Development target: FM27 27.1 (Xbox app, installed at `D:\Games\Football Manager 27`), `game_plugin.dll` file
  version 27.1 (product 27.1.0+2505117), layout `fm27-27.1` (exact match), which is `fm27-27.0` under the new version:
  checked 2026-11-18 by scanning into a copy at the same in-game date as the last 27.0.1.0 scan and comparing every
  table (identical for every original person; see the layout's `source`). The project was built on 27.0.0.0 and 27.0.1.0.
  After a game update: run `fm-cli diagnose`, scan into a copy (`fm-cli scan --db <copy>`), compare it with the last
  scan, and only then add a layout and scan the real database. When the layout is only the nearest match
  (`ScanOutcome.layout_exact`, passed to the window in `ScanFinished`), the scan pill turns amber ("New game version")
  and an amber banner says the app has not been checked with that version (the pill's tooltip names the layout) (`layoutWarning` in `lib/scanBar.ts`; Dismiss hides it until
  the app restarts); the scan is still written, and the Database screen keeps its "no exact match" badge.
- Verification status is in `docs/verification.md` and in the layout files (`verified`,
  `unverified_keys`, `_note`). Only the FM27 layout has been checked; FM26 has not.
- Milestone 1 is closed: the user ended the spot-check at 5 people on 2026-11-10 (1 match, 4 explained
  differences: currency rate, stale scan, a missing job name; see `docs/verification.md`) instead of 20.
  Scan history started clean on 2026-11-17: the old database was moved aside and the Liverpool save rescanned
  (scan 1 of save 1, game date 2026-07-14). The user has no Mac, so Mac support (milestone 3) is parked.
- Classes are recognised by MSVC RTTI type name (`class_names` in the layout), with the class
  offset as a cross-check. MSVC RTTI and FM string conventions live in the layout's `abi` block.
- Milestone 2 (desktop app) is complete as planned in `docs/design.md` (2026-11-17; the shortlists were its last item). Built: the in-game date is read (`layout.clock`, stored in
  `scan.game_date`); `fm-store` has migrations (schema version 14; version 14 adds `player_role`, every player's score in every role at every position rated 12+, now and at PA, written by each scan from `fm-store::role_scores` (the function the profile uses too; 625k rows for a 44.5k-player save, about +15% of the file; `docs/superpowers/specs/2026-11-19-milestone-4-squad-design.md`); version 12 adds national teams, `national_team` and `national_squad`, read from the game's own national team classes (`national_team_container` in the layout; `docs/national-teams.md`), shown in a nation's drawer (`components/NationalProfileView.tsx`: a button per team, men's and women's at every age level as the Gender setting shows, the squad in the game's order; names and order in `lib/nationalTeams.ts`). There is no Nations screen (removed 2026-11-18 at the user's request): the drawer opens in place from a profile, from the nation under the name or a National team line (`WithPlaceProfile` in `ClubProfileView.tsx`, which opens clubs the same way), and over any screen from the search box (a nation pick; Shift+Enter or "Players from this nation" filters Players instead); `fm-store` `national.rs`, player fields `intl_nation`, `intl_nation_uid`, `intl_team_type`; version 13 adds national team staff, `national_staff`, read from the game's contract objects that name a national team (`contract.person`; a national job is not the person's club contract), shown in a Staff tab of the nation's drawer and as a National team and Job pair in profiles; a profile's facts come in three groups, club, national teams, person); `club.is_women` is read from the game, and the Clubs tab follows the Gender setting; version 7 adds first-team average PA, average age and the head coach, computed per scan in `CLUB_FIRST_TEAM_SQL`; version 8 adds the club details read from the game: nation, league nation, professional status, facility levels, balance; version 9 replaces the single shortlist with named lists per save, `shortlist_list` and `shortlist_entry`, and a note per person, `person_note`; version 10 gives every save one default list; version 11 identifies a save by the game's save name and Cloud/Local flag, `save.save_name` and `save.cloud`, read from `SAVE_SYSTEM + 0x28` and `+ 0x78` (`layout.save`), so two careers with the same manager name, or the same save name in Cloud and Local, are two saves) and the whole read side
  (filtered, sorted, paged player/staff/club lists, profiles, shortlist, saved filters, settings and
  verification marks; filters are built in Rust from a whitelist, never from UI SQL); and the app
  scaffold (`app/`: Tauri 2 shell `app/src-tauri` = crate `fm-app`, React + TypeScript + Vite UI)
  showing a summary of the database (the Verify view, a match/mismatch check of single people against the game, was
  built for the milestone 1 spot-check and removed on 2026-11-18; its 5 marks stay in the `verification` table, no longer read by
  the app; unverified fields are still badged from the layout), and step 7: the app scans the game itself (`fm-sync` crate = the pipeline shared with
  `fm-cli scan`; a background thread, `scan-status` events, a bar under the header with an Update button).
  The app scans when it opens if FM is running; if not, it shows the last scan. Step 4 is built: the
  Players tab (filters are typed on one line in the top-bar search box, e.g. `pa 150- age -21 fin 15 pos st,aml`;
  a filter panel beside the results (collapsible sections per category with active-filter counts, min/max boxes,
  a pitch for best position, quick filters; `components/FilterPanel.tsx`, section logic in `lib/panel.ts`; resizable by dragging its edge, width logic in `lib/panelWidth.ts`); chips;
  money typed in the chosen currency; sortable and choosable columns; 50 rows per page with numbered
  pages, a go-to box and `[` `]` / Ctrl+Home / Ctrl+End keys (`components/Pager.tsx`, logic in `lib/paging.ts`);
  profile in a side panel whose arrows carry on across pages). Columns can be resized (drag a header's right
  edge, double-click to fit, arrow keys on the handle) and moved (drag a header, or the up/down buttons in the
  Columns menu); Name is pinned first and sticky; order and widths are saved in local storage
  (`lib/columns.ts`, `lib/useColumnLayout.ts`, a fixed-layout table with a `<colgroup>` in `views/Players.tsx`).
  Dragging uses pointer events (`lib/pointerDrag.ts`), not HTML5 drag and drop, which the Tauri window does not
  pass through; a single glowing `.drop-line` shows the landing spot, and only where a drop would change the order.
  The parsing is in `app/src/lib/command.ts`, the field-box logic in `sheet.ts`, the pitch layout in `pitch.ts`.
  Transfer and loan listing are one field, "Listed for" (a derived `listing` field in `fm-store`: none, transfer,
  loan, both; toggles in the sheet, `listed`/`loan`/`!loan` in the search box; logic in `lib/listing.ts`).
  The sheet and search box hide fields that are not useful (`HIDDEN_FIELDS` in `sheet.ts`: the foot columns
  that repeat the attributes, the sweeper rating, which is 1 for every player in FM27, and `female`, since gender
  is a global setting). The UI design pass is done: ten
  colour themes plus "System", dark by default (`lib/theme.ts` lists them; each is one token block in `styles.css`;
  `lib/themeCss.test.ts` checks every theme is complete, readable and that no colour sits outside the tokens), a top bar with the links and the scan status pill, fonts
  bundled from `@fontsource-variable` (Hanken Grotesk for text, Sofia Sans Condensed for headings and figures) so
  the app works offline, design tokens at the
  top of `app/src/styles.css`. Per-viewer choices (theme, filters, columns) are kept in local storage. Step 5 of the plan (staff and club lists, club profile) is
  built: the Staff tab is built (`views/Staff.tsx`: standard columns from `lib/staffColumns.ts`, plus any staff field as a column
  and saved views, with the same shared pieces as Players: `lib/useColumnDrag.ts`, `components/TableHead.tsx`,
  `ColumnsMenu.tsx`, `HeaderMenu.tsx`, `lib/useSavedViews.ts`; layout kept under `staff.*`; sortable, the filter panel with a
  staff layout (`lib/panel.ts`, no player quick filters), filter chips, a pager, and the staff profile in the drawer; the Tauri
  commands `list_staff`, `list_clubs` and `club_profile` exist). The Clubs tab is built (`views/Clubs.tsx`, standard columns in `lib/clubColumns.ts`, filter panel with Club and Squad sections) with the same table as Staff since 2026-11-18: any club field as a column (only Short name and Women's club beyond the standard ones), columns that move and resize, the heading menu, Comfortable/Compact rows, saved views (`club`), column sets Squad and Facilities (`clubSets`), profile arrows across pages, and filters typed in the search box on the Clubs screen go to the Clubs list (`clubFilters`, with `col`; `rep` means a club's reputation there). Layout kept under `clubs.*`; `TableHead`'s `nameLead={false}` drops the star spacer. No tick boxes, stars or Compare for clubs. The club levels (training and youth facilities, academy coaching, youth recruitment, reputation level, professional status) are filtered by the game's words, toggles in the filter panel (`WordToggles`; `WORD_FIELDS`, `pickedWords`, `wordsFilter` in `lib/clubLevels.ts`): each word filters on exactly the stored values it covers (an `in` filter), so the list shows only the words picked, and chips read in words; typed numbers still work and their chip says which words they reach ("≥ 15 (part of Great, …)"). The club profile is built (`components/ClubProfileView.tsx`, in the drawer from a Clubs row, a search pick or the club link in a person's profile: team buttons, Players | Staff tabs, sortable squad tables (`lib/squadSort.ts`); a person opens from a squad with a back arrow). Step 5 is done; what is next is in `docs/backlog.md` section 1. The plan:
  `%USERPROFILE%\.claude\plans\read-claude-md-and-docs-design-md-valiant-grove.md`.
- Search and global settings (top bar). One search box (`components/SearchBar.tsx`, logic in `lib/search.ts`;
  `/` or Ctrl+K focuses it) does both jobs: a line that parses cleanly as filters previews as chips and Enter adds
  them to Players; anything else is a name (or `#id`) looked up with `search_players` (closest name first, then
  world reputation, then PA), plus club and nation shortcuts (`search_places`). Enter with nothing picked lists all
  matches in Players; an arrowed row opens the profile. Recent players and searches are kept per save in local
  storage (`lib/history.ts`). Currency, wage period (`/wk`, `/mo`, `/yr`; `lib/money.ts`) and Gender (both, male,
  female; `lib/gender.ts`, applied to the list query, never a chip) are global settings saved in the database, changed in the Settings dialog
  (`components/SettingsDialog.tsx`: a gear at the right of the top bar, or Ctrl+,; it also holds the theme and the Photos folder).
  The filter panel's text boxes use their own suggestion list (`components/Suggest.tsx`, the `suggest` command:
  any word, closest first, then better known, up to 30 with an "and N more" line). Several text values mean
  "contains any of them" (`Op::Contains` takes a list); nations and positions stay exact. Icons are Lucide
  (`components/Icons.tsx` is the only importer of `lucide-react`). Names in the filter panel are Title Case
  (`lib/titleCase.ts`). The search also lists staff (job and club; `search_staff`; a pick opens the Staff tab
  with the profile in the drawer) and clubs (a pick opens the club profile on the Clubs tab; "Players at this club" or
  Shift+Enter filters Players instead); nations still filter Players. Clubs follow the Gender setting. The recent list
  mixes players, staff and clubs (`opened`; an older players-only history is read as players).
- Shortlists (milestone 2's last item; built, 2026-11-17): several named lists per save and one note per
  person (schema versions 9 and 10; `fm-store` `user.rs`). Lists hold players and staff together. Every save has
  exactly one default list (`shortlist_list.is_default`, a unique partial index): a scan makes it, called "Shortlist",
  with the save; it cannot be deleted but can be renamed, and another list can be made the default (`shortlist_set_default`).
  The filter fields `shortlisted` (any list), `list.<id>` (one list,
  named in the field list) and `note` start from the lists or notes, so they cost well under a millisecond. Every
  list member is held in the window (`lib/shortlists.tsx`, the `shortlist_entries` command; logic in `lib/shortlist.ts`),
  so every star agrees. The star (`components/Star.tsx`) sits before the name in the Players and Staff lists and the club
  profile's squad tables (shown on row hover unless filled) and in the profile header (the search dropdown has none: its
  rows are buttons, and a star is one too): a click puts someone on no list on the default list; a click
  on someone who is on the default list and nowhere else takes them off it; on anyone else, or on a right-click, it
  opens the list menu (tick lists, default first and tagged, New list, Remove from all lists). S does the same in a
  profile. The note (`components/NoteBox.tsx`) is
  under the profile's facts and saves as you type. The search box reads `short`, `!short` and `short:<list name>`;
  the filter panel has a Shortlists section. The Shortlists screen (`views/Shortlists.tsx`, a top-bar link) has the
  save's lists on the left (pick, make, rename, make default, delete with a confirmation, not on the default; "All
  shortlisted" on top, then the default tagged "Default") and the Players
  or Staff table on the right: the same components as those screens, given a `scope` (`ListScope` in `lib/shortlist.ts`):
  their own saved filters, sort, columns and widths under `shortlist.players` / `shortlist.staff`, a locked filter for
  the selected list (not shown as a chip), the note as a default column, and the table's own filter panel folded
  away by default. The picked list and tab are remembered. The list's name is centred above the table (in the count row:
  tabs left, name middle, toolbar right) and renames the list when its pencil is clicked (only the pencil; Enter or leaving the box saves, Escape
  cancels). The tables have a tick box before each name (`scope.selectable`) and, while rows are ticked, a tick-all box in the Name
  heading (the page; a dash when only some is ticked) and, while rows are ticked, the actions
  (in the title row, taking the toolbar's place on the right, so the table does not move; `components/SelectionBar.tsx`, logic in `lib/selection.ts`; "Select all N" ticks everyone the table matches, up to 2,000)
  to add them to another list, move them (from the list
  shown) or remove them (from all lists when looking at all of them); each asks first, in place in the same row
  ("Move 3 people from Shortlist to Next?" with Move and Cancel; Enter goes ahead, Escape cancels; a new list is made
  only on confirm; names are used for up to three people), and the store does each as one step (`shortlist_add_many`,
  `shortlist_move`, `shortlist_remove_many`). Undo is deferred (`docs/backlog.md`). The `added` field is the date someone went on the
  list the table shows (the `list.<id>` filter names it; with none, the first time on any list); it and the note are
  default columns there, and a column added to the defaults later reaches a saved layout once (`withNewExtras`).
  Compare: with two to five people ticked (`MAX_COMPARE`) in the Players, Staff or Shortlists tables the bar offers
  Compare (disabled above five). The Players and Staff screens have the tick boxes too (`selectable` is on when there is no
  `scope`), with only Compare and "Add to…" (`SelectionBar`'s `manage` prop leaves Move and Remove to the Shortlists
  screen). It opens a wide drawer (`components/CompareSheet.tsx`, rows and "best" logic in `lib/compare.ts`, built from the
  profiles the screens already read, so no store work): the title, hint and "Reset order" sit in the
  drawer's top bar (a portal into `Drawer`'s `DrawerSlot`), and the `CA | PA` switch in the header's corner above the row labels; a column each, its header stacked rows of photo, name, club with
  its badge and role (name opens that profile, a cross takes them out;
  below two it closes; the drawer's width follows the number of people, 620 / 830 / 1010 / 1180 px for two to five, by `:has(.cmp[data-cols])` in `styles.css`) with a compact summary (age and position, height and foot merged; shorter reputation labels), roles
  (each one's top three role-and-position pairs; only the single best score of all the role rows is tinted), attributes by
  group (goalkeeping only with a goalkeeper), Personality and Hidden (players; Personality for staff too; folded by default,
  never judged or coloured) and positions rated 12+ for players, or the summary, attribute groups and Personality for
  staff; the best in each judged row is tinted. Section headings fold away (kept in local storage per kind). A row's label
  orders the people by it: highest first, lowest first, then the original order (`orderBy`, `nextSort`; "Reset order" link;
  not remembered; Value and Wage sort by their numbers, `withText`). In a judged row with three or more numbers the lowest is
  tinted red (`worstIndexes`); "Gap to best" (`gapText`) is built in `lib/compare.ts` but not shown (deferred, backlog). Players get a `CA | PA` switch (kept as
  `compare.attrView`, separate from the profile's): attributes and roles use `at_pa` where a player has one, the summary
  stays as today. Players and staff are not mixed (each table compares its own kind). The compare tray
  (`lib/compareTray.tsx` context, `lib/tray.ts` rules, `components/CompareTray.tsx`: `CompareTrayBar`, one compact line in the count row of the Players, Staff and Clubs screens, between the count and the toolbar (inside `.list-spacer`, so not on the Shortlists tables), and `CompareTraySheet`, the drawer, kept at the app level;
  `components/CompareButton.tsx`): the scale button beside the star in the player and staff profile headers and the
  club squad tables puts someone in (up to five, one kind; in memory only); the bar offers Compare from two, a name in the
  comparison opens that profile, a cross takes someone out of the sheet and the tray. Not built: "Differences only"
  (`withoutEqualRows` exists and is tested but unused), side-by-side attribute groups, saved comparisons
  (`docs/backlog.md`).
- Photos: the profile header shows the picture the game uses, read from the game's own graphics folder; nothing
  is copied or stored. The folder is, in order: the one chosen in the Settings dialog's Pictures section (saved in the
  `graphics_dir` setting; a folder above `graphics` steps into it), `FM_GRAPHICS`, then the newest
  `Documents\Sports Interactive\Football Manager NN\graphics` (OneDrive too).
  `app/src-tauri/src/photos.rs` builds an ID -> file lookup from every pack `config.xml`
  (`to="graphics/pictures/person/<id>/portrait"`, regens as `r-<id>`; first mapping wins), in the background at
  start (about 10 s), and rebuilds it on a miss at most every 30 s so a re-run regen tool shows up. No mapping =
  a neutral silhouette (the game's own generated faces are not readable). The same lookup reads logo packs:
  club badges (`club/<id>/logo`), competition logos (`comp/<id>/logo`) and nation flags (`nation/<id>/flag`), keyed by
  the game IDs the database stores (`PictureKind`). They are served at a `pic` address (`pic://club/676`; the window sees
  `http://pic.localhost/club%2F676`; registered in `lib.rs`, allowed for images only in the CSP; a 404 when no pack has
  one), so a list page's dozens load in parallel and are cached by the window (`lib/pictures.ts`,
  `components/Badge.tsx`, which draws nothing until loaded and nothing on a 404). Shown in the player/staff profile
  header (flag, club badge, league logo), the club profile header, and (`ListBadge`, the "Badges in lists" setting,
  `list_badges` in the database) the Players, Staff and Clubs lists, the club profile's squad tables and the search.
  Photos go to the same places through the same address (`person/<id>`; `ListPhoto`, round, initials underneath until
  it loads; "Photos in lists", `list_photos`). A miss from the `pic` address never rebuilds the lookup (a rebuild takes
  about 2 s and held a page's photos up); only a profile's `person_photo` does.
  Configs are searched 8 levels deep (logo packs nest deeper than face packs). Real-folder check:
  `cargo test -p fm-app --release --lib photos::tests::real_graphics -- --ignored --nocapture`.
- The app writes `app.log` (start, window close, exit, panics) to `%APPDATA%\dev.fmcompanion.app\`.
  Env overrides: `FM_DB`, `FM_LAYOUTS`, `FM_GRAPHICS`. A UI can be driven and screenshotted without touching the mouse
  by launching the built exe with `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` and
  connecting over the DevTools protocol (use a copy of the database, since the shortlist stars and notes write).
- The UI's types are generated from the Rust types: `app/src/bindings.ts` (ts-rs). After changing a
  type in `fm-store` or `fm-app`, run `UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings`.
- Attributes at potential (research, a detour from the plan): `models/fm27-potential.json` projects a player's
  attributes to a target CA (normally his PA): a per-position regression, then a CA formula (linear, per-position
  weights) shifts the result onto the target; the feet stay fixed. Method, evidence and limits in
  `docs/potential.md`; scripts in `research/potential/`. It is a ceiling, not a forecast (few players reach PA), with
  about +-1.5 per attribute; determination, leadership, aggression and jumping reach are uncertain. In the app:
  `fm-store::potential` (the model embedded at build time; `tests/potential.rs` checks it against golden values
  from the research code) fills `PlayerProfile.at_pa` when PA > CA; the profile has a `CA 172 | PA 200` switch in the
  Positions and roles heading that drives that card and Attributes (the labels carry the values; tooltips say what the PA view is based on; gains in
  green, losses in red, rough guesses dashed; in the PA view the Attributes card carries a `PA` pill, without the number; players at their ceiling get the
  same, working switch; logic in `lib/atPa.ts`, choice kept in local storage). The projection uses the growth patterns and CA costs of
  his best role's position (Messi: Free Role, so AMC), and At PA also re-rates his roles on the projected attributes. Not yet in
  the Players list. Research tracker: `docs/research.md`.
- Role ratings (a detour from the plan, in-possession only): `roles/fm27.json` holds every FM27 role's key,
  preferable and unnecessary attributes, the positions it is offered at, and a `scoring` block fitted to the order
  the game lists roles in (key 3, preferable 1, unnecessary -1.5, a position-familiarity term, `moves_to` on four
  roles, roles listed only at positions rated 12+). The block's `_note` has the evidence and what was ruled out
  (foot, versatility). In-game stars are not used: they depend on the viewing club's staff. In the app:
  `fm-store::roles` (the file embedded at build time; `tests/roles.rs` checks it against an independent JS version and
  against 25 of the game's own role orders) fills `PlayerProfile.roles`; the profile has one Positions and roles card (`components/RolesCard.tsx`,
  `PositionsRolesCard`): the pitch of position ratings on the left and his top 5 role-and-position pairs over every
  position rated 12+ on the right (the same role can appear at two positions), with the position's rating, a score bar; in the At PA view each shows its change; click a row to highlight
  its key, preferable and counts-against attributes in the Attributes card and its position on the pitch (logic in `lib/roles.ts`). The
  plain list of positions rated 10+ is shown in place of the roles only when he has none. No per-position view. Out-of-possession roles have key
  attributes only and no scoring, so are not shown.
- Squad screen (milestone 4, steps 1-2, built 2026-11-19; `docs/superpowers/specs/2026-11-19-milestone-4-squad-design.md`): the top-bar link Squad (`views/Squad.tsx`, `components/SquadPitch.tsx`, `lib/squad.ts`; redesigned the same day, step 2a) shows the user's club: a header (badge, nation, league, reputation level), the best XI on a drawn vertical pitch (`components/PitchLines.tsx`, shared with the profile; tokens with photo, score, flag, a cover ring and a dot for future cover) in the shape of the user's own tactic only (the "best fit" shape and the switch were removed on 2026-11-19 at the user's request: with no usable tactic there is no XI, and the screen shows the club header, the club card and the reason), a club card (`ClubRow` from `club_profile`) and the picked slot's depth (top 5 and Show all; youth and B team dimmed; a player who starts in another slot is never listed as a backup; tokens show a silhouette when there is no photo), with the profile in a drawer. Rules (`fm-store::squad`): a player plays a position here only when rated 15+ (`MIN_SQUAD_RATING`, the game's Accomplished; Competent is 12-14, checked in FM); only first-team players outside the XI count as cover; a position used n times needs n backups within 1.0 of the starter for Covered, else Thin, None with no first-team backup; a youth or B-team player within 1.0 at PA is future cover. A "CA | PA" switch (beside the Depth | Transfer targets tabs; remembered in local storage; `Store::squad(at_pa)`) re-picks the XI and judges depth and cover on every player's score at PA (his current score where there is nothing to project): who starts, the scores shown and who covers all change, youth and B team count as backups like anyone else and nobody is "future cover"; PA scores are a projection (`docs/potential.md`) and can be lower than today's for an older player. `fm-store::squad` (`Store::squad`, exact assignment by the Hungarian method) reads `player_role`; the tactic's shape is read from the loaded Local save file by the scan (build step 3, 2026-11-19: crate `fm-save`, format in the layout's `save_file` block, `fm-sync/src/tactic.rs`, table `squad_tactic`, schema 15; `docs/tactics.md`): the in-possession positions only, the first tactic record in the file; roles are not read (the role byte is not a stable role number), Cloud saves are not read (Xbox Connected Storage), and the tactic is as of the last time the game saved; a failed read keeps the last good tactic and leaves a note on the screen. Better options (step 4, built 2026-11-19): a Depth | Transfer targets tab under the club card (`components/BetterOptions.tsx`, `fm-store::options`, command `squad_options`) lists players at other clubs or free agents rated 15+ at the slot who beat the starter in his role (judged on the CA | PA view), Best available or Realistic (limits on value and weekly wage, kept per club in local storage, starting at the club's balance and top wage), the top 10 only (a link to the Players list, `targetFilters`, is built but hidden; `docs/backlog.md`). Every position is on the pitch (2026-11-20, `docs/superpowers/specs/2026-11-20-squad-all-positions-design.md`): the ones the tactic does not use are blank spots (a dashed ring with the position, no player) (`SquadView.other_positions`, `OtherPosition`, built in the same pass as the XI) that open the same panel: "Squad" (the club's players rated 15+ there, each in his best role, tagged "Starts at ..." when he is in the XI; no cover verdict) and Transfer targets, where `OptionsQuery.role` is `None`, each candidate is scored in his best role (a window over `player_role`, 40-140 ms on a real scan) and the bar to beat is the club's best there; a slot with nobody rated 15+ does the same. A Role picker beside the tabs (step B, built 2026-11-20; `SidePanels` in `views/Squad.tsx`, `roles::roles_at`, `Store::squad_role`, commands `squad_role` and `roles_at`) scores both lists in one chosen role at the picked position: the Squad list becomes the club's players rated 15+ there in that role (the XI tagged), the transfer targets are scored in it against the club's best in it; "Starter's role" (a slot) or "Best role" (an unused position) is the unchanged default, and the choice resets when another position is picked. Transfer targets can also be narrowed by an age range and three on/off filters, Wonderkids (21 or under, PA 150+, as in the Players list), Contract ending (ends within a year of the game date; a free agent has no contract) and Transfer listed (for transfer or loan), kept for every club in local storage (`OptionFilters` in `fm-store::options`, `TargetFilters` in `lib/squad.ts`). Staff are not built.
- Not created yet: `fm-input` (milestone 5).

## Stack

- Rust for everything native: Cargo workspace under `crates/` (`fm-layout`, `fm-memory`,
  `fm-scan`, `fm-store`, `fm-sync`, `fm-cli`, `fm-input`).
- Tauri 2 shell with a React + TypeScript UI under `app/` (milestone 2 onwards).
- SQLite is the only data store.

## UI conventions

- **React + TypeScript**: Named `export function` components in `app/src/components/` and top-level views in `app/src/views/`, with inline prop types and brief JSDoc comments describing behaviour and keyboard shortcuts.
- **Plain modular CSS + tokens (no Tailwind)**: Feature stylesheets live in `app/src/styles/` and are imported in cascade order by `app/src/styles.css`. Every colour must come from a CSS custom property in `app/src/styles/tokens.css` (enforced by `app/src/lib/themeCss.test.ts`, along with WCAG contrast and OKLab spacing).
- **Minimal inline styles**: Use semantic CSS classes; reserve inline `style={...}` for genuinely dynamic values (e.g. coordinates, menu positions, or per-instance CSS variables like `--dd-w`).
- **Icons**: Import `lucide-react` icons only through `app/src/components/Icons.tsx`.
- **Logic and tests in `app/src/lib/`**: Keep `.tsx` components thin; put pure state/formatting/navigation logic in `app/src/lib/*.ts` with Vitest tests alongside them.
- **Overlays and accessibility**: Modals and drawers set `role="dialog"` + `aria-modal="true"`, trap and restore focus with `useFocusTrap` (`app/src/lib/useFocusTrap.ts`), and close on `Escape` when `!e.defaultPrevented`.

## Rules

- The scanner is strictly read-only. Open the game process with read and query rights only.
  Never write to game memory, never inject into the game on Windows.
- Every memory read goes through the OS (`ReadProcessMemory`) and must handle failure. Never
  dereference a game address directly.
- No offsets in Rust code. Every offset comes from a layout file.
- A failed or partial scan must leave the database unchanged.
- Keep `fm-memory` behind a trait so `fm-scan` can be unit-tested against a fake memory image.
- Do not decode or decompile the encoded Cheat Engine table scripts. Published references are
  FMSuperScout (MIT, github.com/mavarobli/FMSuperScout) and the plain field names in the field map.
- Credit FMSuperScout and tdg6661 in the README for the offsets.

## Working agreement

- Follow the build order in `docs/design.md`, one step at a time. Stop after each step and
  show how to verify it.
- Anything that needs the running game cannot be verified by tests. Say so, give the exact
  command to run, and say what output to expect.
- Report what was verified and what was not. Do not describe a step as working until it has
  been run against the game.
- Name branches after the work, e.g. `claude/color-themes` or `claude/staff-list`, not random
  words. If a session hands you a generated branch name, rename it before opening a pull request.
- Every new user-facing feature: check whether it deserves a start-screen tip (`app/src/lib/tips.ts`), and add one
  if a user could miss it (a shortcut, a hidden gesture, a setting, a screen-specific behaviour). One sentence,
  ending in a full stop, saying what to do and where; true of the app as built. Say in the report which tip was
  added, or why none was. Remove or reword a tip when the feature it describes changes.

## Commands

```
cargo build --workspace
cargo test --workspace
cargo run --release -p fm-cli -- diagnose               # needs FM running with a save loaded
cargo run --release -p fm-cli -- scan                   # needs FM; writes fm-companion.db
cargo run --release -p fm-cli -- players --name "..."   # decode and print players (also: staff)
cargo run --release -p fm-cli -- probe --uid <n>        # dump an object's memory to find fields
cargo run --release -p fm-cli -- db --uid <n>           # read the database back; --sql for read-only queries
cargo test -p fm-store --release --test size -- --ignored --nocapture   # full-size write benchmark
cargo test -p fm-store --release --test real_db -- --ignored --nocapture # read-side timings on fm-companion.db

# the app (from app/; the database is fm-companion.db in the repo root, or FM_DB)
npm install                      # once
npm run tauri dev                # opens the window with hot reload
npm test                         # front-end unit tests;  npm run build  type-checks and builds
                                 # run npm test from PowerShell/cmd: from Git Bash (/d/... paths) every file
                                 # fails with "Cannot read properties of undefined (reading 'config')"
UPDATE_BINDINGS=1 cargo test -p fm-app --test bindings                  # regenerate app/src/bindings.ts
```

Cargo is in `%USERPROFILE%\.cargo\bin`. Use release builds against the game: debug builds scan about
20 times slower.
