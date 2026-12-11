# FM companion app

A local desktop companion for Football Manager: it reads the running game's database from
memory (read-only) into SQLite, and a desktop UI searches, filters and compares players,
staff and clubs. Windows first, Mac later.

## Read these first

- `docs/design.md` — architecture, repository layout, scanner design, build order, risks.
- `db/schema.sql` and `db/migrations/` — SQLite schema, currently version 37 (migrations 002–037).
- `layouts/fm26-26.3.json`, `layouts/fm27-27.0.json`, `layouts/fm27-27.1.json`, `layouts/fm27-27.2.json` — game memory layouts (offsets as data).
- Field names come from tdg6661's FMCET Cheat Engine table. A local extraction of it, `docs/field-map.xlsx` (only rows
  marked "Known" have offsets), is not published: the table is not ours to redistribute (the file was removed from the
  public repo and its history on 2026-12-10), so it is git-ignored. Never commit it. Contributors without it get the
  table from its author; the layouts and `docs/verification.md` hold everything the code needs.
- `docs/fields.md` — every field read from the game: offset, type, checked or not, FM26 offset, SQLite column.
  Generated from the layouts and `db/` by `node scripts/fields-doc.mjs`; rerun it after changing either (CI checks it).
- `docs/verification.md` — what has been checked against the game, and what has not.
- `docs/backlog.md` — everything deferred, open, unchecked, skipped or decided against, and what each needs.

## Current state

- Milestone 1 (Windows scanner writing players, staff and clubs to SQLite) is built: build steps 1-9
  are done and run against FM27. `fm-cli scan` writes a full save to SQLite in under a minute.
- Development target: FM27 27.2 (Xbox app, installed at `D:\Games\Football Manager 27`, package 0.9.2667.0), `game_plugin.dll`
  file version 27.2 (product 27.2.0+2531741), layout `fm27-27.2` (exact match), which is `fm27-27.1` under the new version:
  checked 2026-12-09 by scanning into a copy at the same in-game date as the last 27.1.1.0 scan and comparing every table
  by game ID (see the layout's `source`); only the unverified, unstored `clock.start_date` stopped reading (a log line, not
  a warning: `warnings::game_date` warns only when the current date is missing). A startup scan of an unchanged save is
  skipped only when the last scan used the same game version and layout (`same_reader` in `fm-sync` `scan.rs`), so an app
  update that brings the exact layout reads the save again. Before that, 27.1 (product 27.1.0+2505117) read with
  `fm27-27.1`, which is `fm27-27.0` under the new version:
  checked 2026-11-18 by scanning into a copy at the same in-game date as the last 27.0.1.0 scan and comparing every
  table (identical for every original person; see the layout's `source`). 27.1.1.0 (2026-12-03) reads with `fm27-27.1` unchanged: a scan into a copy at the same in-game date matched the last scan exactly. The project was built on 27.0.0.0 and 27.0.1.0.
  After a game update: run `fm-cli diagnose`, scan into a copy (`fm-cli scan --db <copy>`), compare it with the last
  scan, and only then add a layout and scan the real database. When the layout is only the nearest match
  (`ScanOutcome.layout_exact`, passed to the window in `ScanFinished`), the scan pill turns amber ("New game version")
  and an amber banner says the app has not been checked with that version (the pill's tooltip names the layout) (`layoutWarning` in `lib/scanBar.ts`; Dismiss hides it until
  the app restarts); the scan is still written, and the Database screen keeps its "no exact match" badge.
  A scan that finds neither clubs nor players in memory is "No save loaded" (`SaveNotInMemory`: start menu or still
  loading), whatever the version; one that cannot read the game (players but no clubs, or any read failure with a
  nearest-match layout) is `UnreadableVersion`: an amber "New game version" banner in plain words, with Details and Copy
  for the technical reason (`components/VersionBanner.tsx`, `ScanFinished.detail`); nothing is written.
  A save where no single human manager has a club (the user between jobs, or several human managers) is
  `ChooseManager` (`fm-sync` `ManagerUnknown`, `pick_manager`): nothing is written, and an amber banner
  (`components/ManagerBanner.tsx`; on a first run, the welcome screen's buttons in place of Update) has one "I'm <name>"
  button per manager (`ScanFinished.managers`); a click remembers the name for that save only (the `scan.managers` setting, a JSON
  object keyed by `save_key`: the game's save name with Cloud or Local, kept in `ScanFinished.save_key`, not sent to
  the window) and scans again (`scan_as_manager`), so a pick for one career never touches another; a save with no
  pick is read as the only manager with a club, without a warning. A picked name no longer in its save (or a
  `fm-cli scan --save` name not in the save) falls back to the only manager with a club, with a warning. With no club the Squad screen says so (`NO_CLUB_TEXT`) and Players, Staff and Clubs work as usual.
- Verification status is in `docs/verification.md` and in the layout files (`verified`,
  `unverified_keys`, `_note`). Only the FM27 layout has been checked; FM26 has not.
- Milestone 1 is closed: the user ended the spot-check at 5 people on 2026-11-10 (1 match, 4 explained
  differences: currency rate, stale scan, a missing job name; see `docs/verification.md`) instead of 20.
  Scan history started clean on 2026-11-17: the old database was moved aside and the Liverpool save rescanned
  (scan 1 of save 1, game date 2026-07-14). The user has no Mac, so Mac support (milestone 3) is parked.
- Classes are recognised by MSVC RTTI type name (`class_names` in the layout), with the class
  offset as a cross-check. MSVC RTTI and FM string conventions live in the layout's `abi` block.
- Milestone 2 (desktop app) is complete as planned in `docs/design.md` (2026-11-17; the shortlists were its last item). Built: the in-game date is read (`layout.clock`, stored in
  `scan.game_date`); `fm-store` has migrations (schema version 37: v37 adds `player.value_as_of`: a player who is not for sale (the game gives no value) gets, every scan, the app's estimate (`models/fm27-value.json`, gradient-boosted trees fitted by `research/value/fit.js` on three saves (rows kept in the git-ignored `research/value/rows/`), moved by how the game values the club's first-team players (`CLUB_SHRINK`), lifted for men above CA 165 (the model's `top`, since the trees fall short of the game at the very top), trimmed near the top with no cap (above half the game's top value in the scan an estimate grows at 70%, `top_trim`), typically within about x1.4-1.5; `fm-store` `value.rs`, `docs/value.md`, which also records who is not for sale (31+, top ten, a year or more left; not the club's staff) and how FM's own value ranges behave), `value_is_estimate` 1 either way, kept out of the history and Squad development; shown as the same figure on every screen, `NFS ~€256M`, the figure in italics with a dotted underline, no "unverified" badge in the profile (`components/PlayerValue.tsx`, `lib/valueEstimate.ts`: Players, the profile with "estimate" after it, Compare, Squad Depth, transfer targets, Similar players, the Versus ladder; those last four read the flag from `value::ValueMarks`), the range in its tooltip, x1.6 either way below CA 100, x1.5 from 100 (`rangeFactor`); the last value the game gave was used first until 2026-12-11 and was dropped at the user's request (`value_as_of` is kept in the schema and only cleared); v36 adds `player.condition` and `player.match_sharpness`, 0-10000 as the game stores them (layout `player.condition` +0x25C, verified; `player.match_sharpness` +0x258, verified 2026-12-08 against the Fitness card's words), scanned and stored only, not shown in the app (the user's choice, 2026-12-08); v35 adds `ago` and `calendar` to every `player_season_stats` line: seasons ago (0 this season, 1 last) and whether it is a calendar-year season ("2030", not "2030/31"), dated by the team's country's top league (its `comp_stats.season_start` / `season_end` month and day; calendar year when it starts by April and ends the same year; otherwise, and without dates, a season starts in July; `fm-sync` `country_calendars`, `season_at`, `SeasonClock`), so the Players `season_*` / `last_*` fields, Top Performers and the Stats tab use `ago`, not one date for everyone (`docs/season-stats.md`); v34 adds 34 detailed statistics to every `player_season_stats` line (minutes, xG / xA in hundredths, passing, tackling, headers, possession, sprints, distance in 10 m, and goalkeepers' conceded, clean sheets, saves, xG faced), read from the same memory and file records by `fm-scan` `stat_detail.rs` (`DETAIL_STATS` = `fm_store::SEASON_DETAIL_COLUMNS`), checked 2026-12-08 against the Performance screen and by pairing memory with the file (`docs/season-stats.md`), shown in the player profile's Stats tab (`components/SeasonStatsView.tsx`, `lib/seasonStats.ts`; `PlayerProfile.season_stats`: a row per club and League / Cups, totals, stat groups Per 90 | Total, Goalkeeping for keepers), not yet as Players columns; v33 adds `player_attribute_history`; v32 adds `club.transfer_available` and `club.transfer_spent`, the game's Available Budget and Spent This Season under Transfer Budget (`club_finance` +0x7C4 / +0x4CC, checked on Aveley's Finances screen 2026-12-05), shown on the Overview's Transfer budget tile as "€302K left · €91K spent this season" (`transferBudget` in `lib/overview.ts`; the tiles are Transfer budget and Balance, then Wages (the game's Spending Salary: players' wages and bonuses in every team, without the staff; the first team's share under it) and Wage budget; the bar is the share of the wage budget used); v31 adds `scan.warnings`, what a scan could not read as plain sentences for the user (`fm-sync` `warnings.rs`, `ScanWarning`: the sentence for the app, the technical reason for `app.log` only), listed on the Database screen with the latest scan and in the scan pill's tooltip; v30 adds `player_season_stats`, every player's competitive lines (league, cup) of the last and the current season per club (starts, subs, goals, assists, PoM, cards, rated apps and rating sum, fouls): earlier seasons read from the game's statistics file `player_stats_hist_dt.cmt` in its Temporary folder through its index in memory (`player.stats_row` -> `PLAYER_STATS_MANAGER`; `fm-scan` / `fm-sync` `season_stats.rs`), and the season in progress read live from `GAME_COMP_STATS` in memory (`comp_stats` / `comp_stats_record`, `fm-scan` `comp_stats.rs`, merged in `fm-sync` `season_stats.rs`; `docs/season-stats.md`), checked against the Career screen 2026-12-05 and the in-season Season stats card for 5 players 2026-12-06; Players fields `season_*` / `last_*` (apps, goals, assists, pom, rating; a Season stats section in the filter panel; each line dated by its country's calendar since v35) and the Top Performers card (shows "This season" once a match is played, falling back to last season pre-season); v29 adds `club.wage_payroll` (stage 2 of the Squad Overview, below); v28 adds `player_injury`, every player's current injuries (name, start date, days to return, days out, treatment code 1 Physio / 2 Specialist), read from player + 0xF8 (`player.injuries` -> `injury_list` -> `injury`, named by `injury_type`; `fm-scan` `read_injuries`), checked against the game's Medical Centre on 2026-12-04, refilled every scan; `PlayerProfile.injuries` (`InjuryView`, with return and fit dates worked out in SQL); shown in the app (2026-12-04): stage `injured` (return date after the scan's game date) or `returning` (back in training, not fully fit), a red or amber cross after the name in the Players list (`InjuryMark`), a tag in the club profile's squads and Squad Depth (`InjuryTag`; injured rows dimmed); every injury tooltip outside the profile (cross, tag, pitch) says only the injury and how long he is out, "Ruptured Achilles tendon: out for 4 months" (13 days / 3 weeks / 4 months), or "Back in training after …"; the profile's Injury line is minimal, "Ruptured Achilles tendon · out for 4 months" and the Injured or Returning tag, with the dates and treatment in the tooltip of the line and its tag (`injuryLine`, `injuryDetail`, `outFor`; `injury_days` on list rows and squad entries, `InjuryView.days_left`, from `days_until` in `query.rs`), a cross on a My XI starter on the Squad pitch, an Injury line first in the profile's person facts; Players fields `injury` (status, the only injury filter) and `injury_name`, `injury_return`, `injury_fit` (columns only, `HIDDEN_FIELDS` + `COLUMN_ONLY_FIELDS` in `sheet.ts`), and `injury_out` ("Out for": days until he returns from injury, only while injured, none once in training; typed in weeks or months only, `out -3w`, `out 2m-`, `out 1m-3m`, a month 30 days; in the filter panel min/max boxes with a Wk | Mo switch (`OutFor`; a typed value the unit cannot show exactly moves the switch, `fitsUnit`); the column reads "3 wks", "4 mo") (`injury_*!` macros in `query.rs`, a Condition section with Injured / Returning / Fit toggles in the filter panel, `injured`, `returning`, `!injured` in the search box; logic in `lib/injury.ts`); injured players never enter the computed Best XI, the cover or the future picks (returning players count normally), but My XI keeps the game's picks, tagged; v27 adds `contract.loan_until` and fills `contract.loan_from_club_uid`: a player on loan is stored at the borrowing club, read from the game's loan contracts (`.?AVLOAN_CONTRACT@db@@`, `class_names.loan_contract`; same field offsets as a club contract; the lending club's squad list keeps its loaned-out players, so only the borrowing club's lists place him), shown as an "On loan" line in the player profile; the user's own players out on loan show in Squad Depth only behind an "On loan (n)" pill (`filterDepth`, `awayText` in `lib/squad.ts`; `DepthEntry.on_loan_at` / `loan_until`), never in the XI or the cover, and are not Transfer targets; the club profile has an "Out on loan (n)" team button after the club's teams (`ClubProfile.loaned_out`, the hidden `loan_from_club_uid` player field) listing them tagged "At <club> · back <month>" (the only loan tag with a date; the full date in its tooltip), and tags a player the club has loaned in, in its own squads, "On loan from <club>" with no date (the date in the tooltip; `loanedInTag`, `squadLoanTag`) (`ClubProfile.loans`, `loanTag` / `loanTitle` in `lib/squads.ts`); the Squad Depth tag is "At <club>" too, its tooltip the end date (`awayTitle`); a player loaned in is tagged "On loan from <club>" there too, no date, the date in its tooltip (`DepthEntry.loaned_from`, `loanedInText` / `loanedInTitle`), and counts like any of the club's players; v26 adds `squad_tactic.source`, `game` when the tactic was read from memory, `save` from the `.fm` file; v25 adds `person.youth_caps` / `youth_goals` (person + 0x138 / + 0x139, shown after the senior record: "207 caps, 125 goals · Yth 18 caps, 14 goals"); v24 adds `person.intl_caps` / `intl_goals` and `player_trait` (traits, a 64-bit flag word at person + 0xC0 named by the layout's `person.traits` bits; shown as a Traits column beside Personality and Hidden, unconfirmed names dashed with "?"; caps and goals follow the National team line, or an Internationals line when the person is in no national squad; both verified in the game 2026-12-03; Players filters: an International section (caps, goals, youth caps; `uncapped`, `caps 50-` in the search box) and one `traits` filter, a list of layout keys, `!key` ruled out, `contains` = all / `in` = any, picked in the panel's Traits section (`components/TraitPicker.tsx`, groups and helpers in `lib/traits.ts`) or typed as `trait curls` / `!trait dives`; a chip per trait (its × drops only that trait); a Traits list column, and a ✓ column per trait (`trait.<key>`, `col trait:curls`), shown by itself for each wanted trait while the filter matches Any (`autoTraitColumns`, not saved)); v14 adds `player_role`, every player's score in every role at every position rated 12+, now and at PA; v15 adds `squad_tactic`; v16 adds `tactic_roles`; v17 adds `picked_xi`; v18 adds `role_forecast`; v19 adds `forecast_ca`; v20 adds `staff_job_preferences`; v21 adds `staff_job_score`; v22 adds `mentality` and `instructions` on `squad_tactic`; v23 adds incremental diff hashes for player attributes, positions, and roles; v12 adds national teams, `national_team` and `national_squad`, read from the game's own national team classes (`national_team_container` in the layout; `docs/national-teams.md`), shown in a nation's drawer (`components/NationalProfileView.tsx`: a button per team, men's and women's at every age level as the Gender setting shows, the squad in the game's order; names and order in `lib/nationalTeams.ts`). There is no Nations screen (removed 2026-11-18 at the user's request): the drawer opens in place from a profile, from the nation under the name or a National team line (`WithPlaceProfile` in `ClubProfileView.tsx`, which opens clubs the same way), and over any screen from the search box (a nation pick; Shift+Enter or "Players from this nation" filters Players instead); `fm-store` `national.rs`, player fields `intl_nation`, `intl_nation_uid`, `intl_team_type`; version 13 adds national team staff, `national_staff`, read from the game's contract objects that name a national team (`contract.person`; a national job is not the person's club contract), shown in a Staff tab of the nation's drawer and as a National team and Job pair in profiles; a profile's facts come in three groups, club, national teams, person); `club.is_women` is read from the game, and the Clubs tab follows the Gender setting; version 7 adds first-team average PA, average age and the head coach, computed per scan in `CLUB_FIRST_TEAM_SQL`; version 8 adds the club details read from the game: nation, league nation, professional status, facility levels, balance; version 9 replaces the single shortlist with named lists per save, `shortlist_list` and `shortlist_entry`, and a note per person, `person_note`; version 10 gives every save one default list; version 11 identifies a save by the game's save name and Cloud/Local flag, `save.save_name` and `save.cloud`, read from `SAVE_SYSTEM + 0x28` and `+ 0x78` (`layout.save`), so two careers with the same manager name, or the same save name in Cloud and Local, are two saves) and the whole read side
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
  profile in a side panel whose arrows carry on across pages). A row is not clickable: in the Players, Staff and Clubs lists (and the Shortlists tables, the club profile's squads and the nation drawer's squad and staff tables) the name, club and nation are links (`components/RowLink.tsx`: `RowLink`, `PlaceLink`; what they open comes from `RowNavProvider` in `lib/rowNav.ts`); a club or nation opens in the drawer over an open profile with a back arrow (`WithPlaceProfile`, controlled by `place` / `onPlace`), or in its own drawer when none is open (`OpenPlace`); with no profile open, ↑ ↓ move between the name links (`rowArrowKeys`) and Enter opens one. Columns can be resized (drag a header's right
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
  `lib/themeCss.test.ts` checks every theme is complete, readable and that no colour sits outside the tokens), a top bar with the links, the club chip (your club's badge and name, or the manager between jobs, and the in-game date; a click opens a card with the manager, the save, the game, the last scan and buttons to Squad, Update and the Database screen; `components/ClubChip.tsx`, `lib/clubChip.ts`, the `latest_scan` command; before the first scan a Database button stands in for it) and the scan status pill, fonts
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
  storage (`lib/history.ts`). Currency (ten of the 51 FM offers, a dropdown, at the game's fixed rates; `docs/currencies.md`), wage period (`/wk`, `/mo`, `/yr`; `lib/money.ts`) and Gender (both, male,
  female; `lib/gender.ts`, applied to the list query, never a chip) are global settings saved in the database, changed in the Settings dialog
  (`components/SettingsDialog.tsx`: a gear at the right of the top bar, or Ctrl+,; since 2026-12-09 a fixed-size dialog with a
  sidebar of three pages, General (gender, currency, wages, Ask before closing), Appearance (theme; Pictures: Photos and
  Badges in lists and the Graphics folder) and Help & About (bug report, diagnostics, versions, credits); each group a panel
  with a line between its rows (`set-group`); the open page a filled pill with its icon in the accent colour, the page last open remembered (`lib/settingsPages.ts`, `settings.page`
  in local storage), tabs across the top on narrow windows).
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
  never judged or coloured), Traits (players: a check per trait anyone has, traits everyone shares first and tinted; `traitsSection`) and positions rated 12+ for players, or the summary, attribute groups and Personality for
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
  is copied or stored. The folder is, in order: the Graphics folder chosen on the Settings dialog's Appearance page (saved in the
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
  Settings > Help & About reports bugs (2026-12-09): Report a bug opens the bug form in this repo's issues (`.github/ISSUE_TEMPLATE/bug_report.yml`; the separate feedback repo `Infamous701/fm-companion-feedback` was retired 2026-12-09;
  versions and the banner question filled in by `lib/bugReport.ts`, the platform left to the person) and copies the diagnostics; Copy diagnostics; Open folder (the log's); a
  "What is copied" preview. The report (`diagnostics_report`, `app/src-tauri/src/diagnostics.rs`) has the app's and the
  game's versions, the layout match, the latest scan, the database and the last 60 log lines, with the Windows user name,
  the home folder and the save's name left out; `open_issues` opens only this repo's issues address. Help & About also has a Licence line and an "Open-source licences" fold-out showing `app/src-tauri/THIRD-PARTY-NOTICES.txt` (embedded; `third_party_notices` command), written by `node scripts/third-party-notices.mjs` (cargo-about with `licenses/about.toml` / `about.hbs`, the app's npm production packages, FMSuperScout's MIT notice) and rebuilt by every release build; rerun it after changing dependencies.
  It asks "Close FM Companion?" before the window closes (`components/CloseConfirm.tsx`, `app/src-tauri/src/close_guard.rs`:
  the window arms the guard once it is listening and the `confirm_close` setting is on; a close it does not answer
  within 2 s goes ahead, so a hung page cannot hold the app open; "Don't ask again", or Settings > General > Ask before
  closing, turns it off).
  Every `layouts/*.json` is built into the binaries (`crates/fm-layout/build.rs`, `LayoutSet::builtin`); the app
  uses a layouts folder only when `FM_LAYOUTS` names one or a `layouts` folder is in or above its working directory
  (a development run), so an installed app needs none. `npx tauri build --bundles nsis` (from `app/`) builds the
  per-user installer (`installMode: currentUser` since 2026-12-09, so installs and updates need no admin prompt;
  `docs/release-plan.md` Phase 1). The app's version is Tauri's (`tauri.conf.json`, `app.package_info().version`, in
  `app.log` and Settings), not the crates' `CARGO_PKG_VERSION`. The updater was rehearsed end to end locally on
  2026-12-09 (signed test builds and a localhost manifest; `docs/release-plan.md` Phase 2).
  The app updates itself (2026-12-09, `tauri-plugin-updater`): it reads `https://fmcompanion.pages.dev/updates/latest.json`,
  which the site builds from the newest signed release in `site/src/data/releases.json`; a quiet check 5 s after start
  (release builds only), a banner (`components/UpdateBanner.tsx`) and Settings > Help & About > Updates (`lib/updates.ts`,
  `src-tauri/src/updater.rs`). Releases are signed with the key in `%USERPROFILE%\.tauri\fm-companion-updater.key` (never in
  the repo; GitHub secrets `TAURI_SIGNING_PRIVATE_KEY` / `_PASSWORD`); details in `docs/release-plan.md` Phase 2.
  Env overrides: `FM_DB`, `FM_LAYOUTS`, `FM_GRAPHICS`, `FM_TEMP` (the game's Temporary folder, for the season statistics file). A UI can be driven and screenshotted without touching the mouse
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
  his best role's position (Messi: Free Role, so AMC), and At PA also re-rates his roles on the projected attributes. Role PA scores (`role_pa.*`) are available as filters and columns in the Players list; per-attribute "at PA" columns remain deferred. Research tracker: `docs/research.md`.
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
- Squad screen (milestone 4, complete as of 2026-11-28, expanded with Squad Analysis 2026-11-29/30): the top-bar link Squad (`views/Squad.tsx`, `components/SquadPitch.tsx`, `components/BetterOptions.tsx`, `components/StaffSquad.tsx`, `components/SquadAnalysis.tsx`, `lib/squad.ts`, `lib/staffSquad.ts`) has **Overview**, **Players**, **Analysis** and **Staff** tabs (`components/SquadHeader.tsx`: one header card with the people links, facilities line, League rank, the tabs along its bottom and the Judge-by switch) (kept mounted for instant switching) and persists its active tab, selected slot, panel, view mode, and staff category in local storage.
  - **Overview tab (2026-12-05, stage 1):** `components/SquadOverview.tsx`, logic `lib/overview.ts`, styles `styles/squad-overview.css`, store `fm-store` `squad_overview()` (`squad_overview.rs`, command `squad_overview`, sharing `league_benchmark` and `contract_buckets` with Squad Profile; about 28 ms on the real database). Cards: Best XI (Squad Analysis' #1 formation with default options, or with the `Best XI | Your XI` switch (2026-12-08; default Best XI, setting `squad.bestXi.shape`, `components/ShapeSwitch.tsx`, `pickShape` / `shapeCaption` / `shapeHeading` in `lib/overview.ts`) the XI picked in FM, the analysis' `current_formation`, injured starters marked; both come in one answer, so switching does not refetch; the switch shows only when FM has an XI picked; the heading follows it, the caption is the formation's name, a CA / Forecast / PA pill beside the heading; on Your XI the In/Out table and "vs your XI" are hidden and Fit only is greyed out showing All (`InjurySwitch`'s `disabledTitle`); the Injuries card always marks the Best XI; an `All | Fit only` switch shared with Analysis, setting `squad.bestXi.injured`, `components/InjurySwitch.tsx`; `SquadAnalysisOptions.exclude_injured` narrows only the formation candidates, Your XI never moves), Finances & Contracts (transfer and wage budgets from stage 2, 2026-12-05, schema v29: `club.transfer_budget` from the finance object's budget record, `club_finance.budgets` -> `club_budget.transfer_budget`; `club.wage_budget` and `club.wage_payroll` (the game's payroll, bonuses included) from `club_finance.wage_budget` / `wage_payroll`; checked against the user's Finances screen; stored for the ~900 clubs in the leagues the save runs; a bar of the payroll against the wage budget with the game's percentage, falling back to every contract with the club, `SquadOverview.wage_payroll` / `club_wage_bill`, `payroll` and `wageRoom` in `lib/overview.ts`; first-team wage bill and league rank; balance moved here from the header; contracts by years left; expiring within 12 months; highest wages), Injuries (every team; tiles Out / Returning / Longest out / Back within 2 weeks, and the first team available by area, GK / DEF / MID / ATT by best position, red when a third or more are out: `SquadOverview.availability`, `injurySummary` and `areaRows` in `lib/overview.ts`), Best Youth (the club's own players aged 21 or under, in any team, first team included, plus those out on loan, not players it has on loan from other clubs; its See all list is the same players: the hidden Players field `contracted_to_uid`, the club holding the contract (the lending club for a player on loan, else his club), with the chip "My team, incl. out on loan: Aveley"; not offered in the panel, columns or search box, since Loaned From covers the rest (the user's choice, 2026-12-09)) and Top Performers (stage 3, 2026-12-05: `SquadOverview.top_performers`, the club's players this season, or last season until this one has a match, ranked by average rating with at least 30% of the most rated appearances; "See all" opens the Players list on that season's columns; helpers in `lib/overview.ts`, `matchRating` / `matchRatingBand` in `lib/ratings.ts`). Analysis lost its Your Formation card (`FormationPreviewCard` has its own file) and Squad Profile its Contracts block. Stage 3's open questions and stage 2's: `docs/backlog.md` and `docs/superpowers/specs/2026-12-05-squad-overview-design.md`.
  - **Players tab:** shows the user's club header, a vertical pitch in the shape of the user's tactic, read live from the game's memory (layout section `tactic_memory`, `fm-scan` `tactic.rs`; `choose_memory_tactic` in `fm-sync/src/tactic.rs` keeps the copies whose picked XI is mostly the user's players and takes the version most of them agree on, a tie is no answer; the XI itself comes from the holders that list no tactic, `MemoryTactics.selections`, which follow the live selection, so a cleared XI is stored as none), so Cloud saves and unsaved changes show; when memory gives none, from the Local `.fm` save file (`fm-save`; tables `squad_tactic` / `tactic_roles` / `picked_xi`; the caption's tooltip says which, `tacticSourceText` in `lib/squad.ts`), showing the user's picked XI as FM has it: a slot FM leaves empty says "Not picked" (`notPicked`, `NOT_PICKED_TEXT`), and with no XI picked at all every slot is empty and the caption says "No XI picked in FM" (`noXiPicked`; the selection is known when the scan stored one entry per slot, `Formation.xi_known`, a cleared XI stored as empty entries); an empty slot's ring and Squad Depth badge are judged from the club's best player who could fill it, its Transfer targets against him (`slotTarget`), and the Analysis tab's Your Formation shows the best XI in the shape with a note; the computed Best XI is used only when the selection is not known (an older read, or a save file whose selection was not found) with their tactic roles, cover rings, future-cover dots, and dim spots for unused positions. A 3-way `CA | Forecast | PA` switch re-scores the XI, depth, and Transfer targets using current ability, 3-year growth forecast (`forecast_ca`, `role_forecast`, 10-season model), or role-focused PA projection (10-position FM27 CA model; role scores calibrated to a 1–20 CA-equivalent scale). Transfer targets filter by Best available / Realistic (value, wage, and 10-season transfer-willingness reputation floor), age range, Wonderkids, Contract ending, and Transfer listed, with a "See all in Players" link that opens the Players list with matching role/limit filters. Players list also supports role score filters and columns (`role.*`, `role_forecast.*`, `role_pa.*`), Forecast CA filters, and a Contract Ending quick filter.
  - **Staff tab:** 3-department pills (Coaching, Recruitment, Medical) with split cards, coverage gaps, upgrade targets, job suitability/willingness filters (`staff_job_preferences`, `staff_job_score`, schemas 20–21), top jobs with willingness rings, and shortlist stars.
  - **Analysis tab:** uses the 48 team instructions (from memory or the save file; mentality, schema 22, is stored when read from the save file and not shown anywhere; `fm-store::squad_analysis`) for Best 11 Used breakdown, DEF/MID/ATT unit splits, weakest-slot diff, and tactic-fit / per-player concerns (chips capped at 4 with `+N more` toggle).
  - **Profiles, Compare & Performance:** Player profiles and Player compare both have the 3-way `CA | Forecast | PA` switch; Staff compare has `CA | PA`. Startup auto-scan skips when the Local `.fm` save file and in-game date match the last scan; schema v23 uses incremental diff writes for player attributes, positions, and roles; a slim global loading bar sits under the top navigation bar. The app enters automatically once the database and settings load.
- Public website (2026-12-08): `site/`, an Astro static site (features and changelog as Markdown, downloads from
  `site/src/data/releases.json`), deployed by `.github/workflows/site.yml` to Cloudflare Pages
  (<https://fmcompanion.pages.dev>); bug reports go to this repo's issues (the footer also links the source code and credits the OFL fonts).
  `cd site && npm run build && npm test`. Design: `docs/superpowers/specs/2026-12-08-website-design.md`; the release
  flow is in `docs/release-plan.md` Phase 3. Keep the site's feature copy and FAQ true of the app as built.
  Private analytics (2026-12-10, not shown on the site; `docs/site-analytics.md`): Pages Functions on `/download/*` and
  `/updates/*` (`site/functions/`, logic `site/src/lib/count.ts`) count website downloads, updater downloads and update
  checks as daily totals in D1 (binding `DB`, set in the Cloudflare dashboard; without it they only serve the file), no
  IP or user agent kept; page visits come from Cloudflare Web Analytics, switched on in the dashboard. The site needs
  Node 22.23.4+ (`nvm` has 22.23.5).
- Parked: `fm-input` (milestone 5, "Open in FM", parked 2026-11-28) and Mac support (milestone 3, no Mac; see `docs/macos.md`). Public Windows release checklist: `docs/release-plan.md`.

## Stack

- Rust for everything native: Cargo workspace under `crates/` (`fm-layout`, `fm-memory`,
  `fm-save`, `fm-scan`, `fm-store`, `fm-sync`, `fm-cli`; `fm-input` is parked and not created yet).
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
- After finishing any UI-related change, automatically capture and share screenshots from the live desktop app
  (using the `windows-ui-check` workflow against a scratch copy of `fm-companion.db` and an isolated
  `WEBVIEW2_USER_DATA_FOLDER`, never the root database).

## Commands

```
cargo build --workspace
cargo test --workspace
cargo run --release -p fm-cli -- diagnose               # needs FM running with a save loaded
cargo run --release -p fm-cli -- scan                   # needs FM; writes fm-companion.db
cargo run --release -p fm-cli -- players --name "..."   # decode and print players (also: staff)
cargo run --release -p fm-cli -- probe --uid <n>        # dump an object's memory to find fields
cargo run --release -p fm-cli -- db --uid <n>           # read the database back; --sql for read-only queries
cargo run --release -p fm-cli -- stats-hist --index <addr> --out <csv>  # dump the season statistics index (research)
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
