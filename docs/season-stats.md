# Season statistics (research, 2026-12-05)

Found on FM27 27.1.1.0 with the Aveley save (in-game date 2030-07-03, four seasons played in the game) for stage 3
of the Squad Overview (Top Performers). Checked against the game's Career screen for two players. Built 2026-12-05 (schema version 30); see "In the app" below.

## Where the game keeps them

FM does not hold players' season statistics in memory. It keeps them in a file in its Temporary folder and reads
records when a screen needs them:

    %LOCALAPPDATA%\Sports Interactive\Football Manager 27\Temporary\player_stats_hist_dt.cmt

(289 MB for this save; 1,720,051 records for seasons 2025 to 2030). The file is uncompressed: 168-byte records at
whole multiples of 168 from the start of the file, the first slot holding the file header (`03 01 'tmc.' …`). Its length is 8 more than the length the game's
`SEGMENT_OUTPUT_STREAM` for the table records, which ties the file to the running game.

Memory holds only an index:

- `.?AVPLAYER_STATS_MANAGER@@` (one instance) `+0x20` -> a block whose `+0x0` -> the table object. The table object
  names its columns `player_stats_hist_id`, `player_stats_hist_dt`, `player_stats_hist_ls` (`+0x8`, `+0x10`, `+0x18`).
- Table `+0x78`: a vector (`begin`, `end`, `capacity`) of 24-byte lists, one per row (236,740 rows). Each list is a
  vector of u32 file offsets, one per record of that row.
- A player's row is the u32 at **player object + 0x374** (person part + 0xEC). Stuttle: 109476; Nwoko: 111715. It is
  not the person's short id (`object.short_id`).

`fm-cli stats-hist --index <table+0x78> --out <csv>` dumps the index (0.3 s).

## Record (168 bytes, little-endian)

| Offset | Type | Field | Checked |
|---|---|---|---|
| +0x09 | u32 | team: the internal id of the team (`object.short_id` of a `TEAM`; Aveley's first team 7842) | yes |
| +0x0D | u16 | a division or competition id (705 National League South, 150 National League, 7 Premier League; 65535 none) | partly |
| +0x0F | i32 | -1 for most; a fee or date on transfer rows (unclear) | no |
| +0x13 | u16 | season start year (2029 = 2029/30) | yes |
| +0x15 | u16 | sum of match ratings x 10; average = this / (rated apps x 10), rounded half up | yes |
| +0x1C | u8 | red cards | yes (Nwoko 2026/27 non-competitive: 1) |
| +0x1D | u8 | yellow cards | yes |
| +0x20 | u8 | starts | yes |
| +0x21 | u8 | appearances as a substitute (FM shows `starts (subs)`; Total Apps = starts + subs) | yes |
| +0x22 | u8 | rated appearances (the divisor for the rating) | yes |
| +0x23 | u8 | goals | yes |
| +0x24 | u8 | assists | yes |
| +0x25 | u8 | player of the match | yes |
| +0x27 | u8 | kind: 0 non-competitive, 1 league, 2 cup (continental and international not seen yet) | yes |
| +0x3E | u16 | fouls committed | yes |
| +0x40 | u16 | fouls suffered | yes |
| +0x56 | u16 | distance in units of 10 m (memory +0x4A) | mem |

More fields, "mem" (2026-12-08): found by pairing the 7,486 archived 2029/30 league records still in memory at the start
of 2030/31 (`comp_stats_record`, checked on the Performance screen) with the file's 2029 league lines of the same
team, goals, assists, PoM, yellows and fouls, in 21 leagues (`research/season-stats/filemap.mjs <comp.csv> <file>`).
Counts agree for 97-100% of pairs; every disagreement is a team whose play-off matches memory counts and the file's
league line leaves out.

| Offset | Type | Field | Memory |
|---|---|---|---|
| +0x17 | u16 | minutes | +0x34 |
| +0x19 | u8 | goals conceded (goalkeepers) | +0x0D |
| +0x1A, +0x1B | u8 | probably penalties taken, scored (names not checked on screen) | +0x96, +0x97 |
| +0x1E | u8 | clean sheets (goalkeepers) | +0xA3 |
| +0x30, +0x32 | u16 | passes attempted, completed | +0x38, +0x3A |
| +0x34, +0x36 | u16 | tackles attempted, won; goalkeepers: +0x98, +0x99 (probably penalties faced, saved) | +0x3C, +0x3E |
| +0x38, +0x3A | u16 | headers attempted, won; goalkeepers: saves held, parried | +0x68, +0x6A / +0x62, +0x64 |
| +0x3C | u16 | dribbles | +0x40 |
| +0x42, +0x44 | u16 | shots, on target | +0x42, +0x44 |
| +0x4E | u16 | xG faced, hundredths (goalkeepers) | +0x28 |
| +0x58 | u16 | offsides | +0x4C |
| +0x5A, +0x5C | u16 | memory +0x52, +0x54; goalkeepers: saves tipped, xG on target faced (hundredths) | +0x52, +0x54 / +0x66, +0x2C |
| +0x5E | u16 | key passes | +0x58 |
| +0x60, +0x62 | u16 | key tackles, key headers | +0x5A, +0x5C |
| +0x64 | u16 | interceptions | +0x5E |
| +0x66 | u16 | chances created | +0x70 |
| +0x6C, +0x6E | u16 | possession lost, won | +0x78, +0x76 |
| +0x70, +0x72 | u16 | xG, xA in hundredths (within 3% of memory for 99.4%; a few hundredths off, as if each match were rounded) | +0x18, +0x1C |
| +0x74 | u16 | clearances | +0x7A |
| +0x88 | u16 | sprints | +0x80 |
| +0x8C | u16 | progressive passes | +0x7E |
| +0x98, +0x9A | u16 | crosses attempted, completed | +0x4E, +0x50 |
| +0x9C | u16 | shots blocked | +0x6E |

For goalkeepers the file reuses outfield slots (a goalkeeper's headers and tackles are 0 in memory), so which meaning
applies is decided by the player's position. Also paired but not named: memory +0x6C -> +0x9E, +0x72 -> +0x68,
+0x7C (goalkeepers) -> +0x68, +0x82 -> +0x8E, +0x84 -> +0x90, +0x86 -> +0x92, +0x9D -> +0x2C, +0x9E -> +0x2E.

A season has one record per kind (and per club for a player who moved: 6,211 players have league or cup lines at
two or more clubs in 2029/30, 642 already in 2030/31; memory likewise keeps one record per player and team in each
competition, and a loan's lines go to the borrowing club). An all-zero record with only the kind byte
set is a placeholder.

Checked (Career screen, per-category table):

- Jonny Stuttle (uid 2000185023): 2027/28 league 7(11) 4 goals 1 assist 6.84; 2028/29 league 24(19) 26 goals 0 ast
  3 PoM 5 yel 54 fouls 41 suffered 7.20, cup 9(1) 7 goals 2 PoM 9 / 15 7.09, non-competitive 2(2) 4 goals 1 ast 1 PoM
  7.68; 2029/30 league 26(21) 17 goals 4 ast 4 PoM 3 yel 45 / 42 6.99, cup 7(3) 8 goals 2 PoM 7.26, non-competitive
  5(2) 9 goals 1 PoM 7.57. All match.
- Chibby Nwoko (uid 2000225031): 2029/30 league 38(7) 4 goals 2 ast 2 PoM 6.84; 2026/27 (Fulham) league 0(3) 6.50,
  non-competitive 22(9) 1 goal 4 ast 2 yel 1 red 13 / 17 6.78. All match.

## In the app

- Layout: `player.stats_row`, the `season_stats` section (the manager, its table, the index vector, the file's
  folder, name, header and record size) and `season_stats_record` (field offsets), plus `class_names.comp_stats`
  (`.?AVGAME_COMP_STATS@@`), `comp_stats` and `comp_stats_record` (172-byte player records for the season in
  progress) in `layouts/fm27-27.0.json`.
- `fm-scan` `season_stats.rs` reads the file index from memory and decodes file records; `fm-scan` `comp_stats.rs`
  reads every non-archived `GAME_COMP_STATS` object from memory (coalescing pooled record pointers into 64 KB chunks
  with per-record fallback) and decodes each 172-byte player record.
- `fm-sync` `season_stats.rs` reads earlier seasons from the statistics file (sorted, in 4 MB chunks; read-only) and
  merges the current season from memory (`merge_comp_stats`: league `kind = 1` when the competition uid is a team's
  league competition, else cup `kind = 2`; multiple cups per team merge into one line; for players present in memory,
  any current-season file lines are replaced so calendar-year leagues are never double-counted, while earlier seasons
  remain from the file). `FM_TEMP` overrides the folder. A failure of both sources is a scan warning ("season
  statistics not read"), not a failed scan; over 10% of file records off a record boundary rejects the file.
- Store: `player_season_stats` (migration 030), refilled every scan inside the scan's single transaction.
- Detailed statistics (schema version 34, 2026-12-08): 34 more columns on each line (`fm_scan::DETAIL_STATS` =
  `fm_store::SEASON_DETAIL_COLUMNS`, the same keys in both layout sections): minutes, xG and xA, passing, attacking,
  defending, possession, sprints, distance, and for goalkeepers goals conceded, clean sheets, saves held / parried /
  tipped, xG faced and xG on target faced. xG values are stored in hundredths, distance in units of 10 m. One decoder
  (`fm-scan` `stat_detail.rs`) reads them from either record by the layout's types (a float becomes hundredths);
  in the file a field marked `only` is kept for a goalkeeper's record or an outfield player's (a goalkeeper's record
  has goals conceded, a clean sheet or xG faced) and read as 0 for the other. NULL when the layout lacks any of them.
  Scan into a copy at 2030-09-01: season statistics still read in 0.5 s; the database grew 19 MB (1,368 to 1,387 MB);
  Pharrell Johnson's and Reggie Rose's 2030/31 League Two lines match the Performance screen (265 minutes, 150 / 127
  passes, 7 key headers, 11 interceptions, 12 / 12 headers, 9 clearances; 3 conceded, 2 clean sheets, saves 13 / 4 /
  2, xG on target faced 2.18), and 2029/30 lines come from the file (Ethan Brown 3,077 minutes, xG 2.80, xA 3.20,
  1,682 / 1,895 passes).
- The player profile's Stats tab (2026-12-08; `components/SeasonStatsView.tsx`, logic in `lib/seasonStats.ts`,
  `PlayerProfile.season` and `season_stats`, `SeasonLine` with the detail by column name): a season switch (this
  season and last), a row per club and kind of competition (League, Cups) with apps, minutes, goals, assists, xG, xA,
  PoM, cards and average rating, a total row when there are several, then Attacking, Passing, Defending and
  Possession and physical groups for the whole season (a goalkeeper gets Goalkeeping and Possession and physical:
  conceded, clean sheets, saves, save rate, xG prevented), Per 90 | Total (remembered as `profile.stats.mode`; per 90
  needs 90 minutes; clean sheets stay a total). Checked in the window against the Performance screen: Johnson's
  per-90 values (43.13 passes completed, 2.38 key headers, 5.43 progressive passes, 13.92 / 9.51 possession, 0.9 km)
  and Rose's xG prevented (-0.27 per 90) are the game's.
- Verified end-to-end 2026-12-06 (27.1.1.0, Aveley save at 2030-09-01, scan into a scratch copy): 61,367 current-season
  lines for 47,988 players from 214 active competitions (513 objects, 158 archived) read alongside the file in 0.4 s
  total; all 5 benchmark players (Stuttle, Rose, Brown, David Kamara, Sean Smith) match the in-game Season stats card
  for 2030/31 while keeping 2029/30 from the file, and Squad Overview's Top Performers shows "This season, 2030/31".
- Players fields (group "Season stats", a filter-panel section): `season_apps`, `season_goals`,
  `season_assists`, `season_pom`, `season_rating` and the same with `last_`, summed over competitions and clubs.
  A season starts in July: at 2030-07-03 "this season" is 2030/31.
- The Squad Overview's Top Performers card (`SquadOverview.top_performers`): the club's lines for this season, or
  last season until this one has a match; up to ten players at the club or out on loan from it, ranked by average
  rating among those with at least 30% of the most rated appearances (minimum 3), the rest after, dimmed. "See all"
  opens the Players list on that season's columns, most appearances first.
- `fm-cli stats-hist --index <table+0x78> --out <csv>` stays for research.

## Not known yet

- **The file lags the season in progress (checked 2026-12-06).** Aveley, game date 2030-09-01, had played four
  competitive matches of 2030/31 (Football League Trophy 2-0 at Forest Green on 20 Aug, League Two 3-0 at Burton on
  24 Aug and 0-0 at home to Accrington on 31 Aug, and a third league match by the table), seen on the game's Portal.
  A scan into a copy that day stored no 2030 line for any Aveley player, and no 2030/31 line for any European club:
  the only 2030 lines were calendar-year leagues (K League, MLS, New Zealand, Brazil, Argentina), plus 4,654 kind-4
  lines whose team maps to no club. The file's last write (2026-12-05 19:20) came after the matches. So the game keeps
  the season in progress somewhere else (memory, most likely, since the Career and Portal screens show it) and writes
  it to the file later: when is not known (on save, at the end of the season, or on a reload).
  Searching the whole file (not only the offsets the index gives) finds no record of Jonny Stuttle's League Two line
  that the game's Performance screen shows (0 starts, 3 subs, 3 rated, average 6.60, so a rating sum of 198; EFL Cup
  0 (1), EFL Trophy 0 (1)), and only four Aveley first-team records for 2030: three empty league placeholders and one
  non-competitive line. The game was loaded again on 2026-12-06 08:02 (its other Temporary files were rewritten then)
  and the statistics file was not, so loading does not write it either. The season in progress is therefore read from
  memory by the game's own screens.
  Next: look for the season in progress in memory (near `player.stats_row`, or in `PLAYER_STATS_MANAGER`), with
  Stuttle's lines above as the values to find; then whether a save writes the file (the user's action, not tried).
- **Looking for the season in progress in memory (2026-12-06, first session, not found yet).** Same save, game date
  2030-09-01. Values to find (the game's Performance and squad screens): Jonny Stuttle (stats row 109476, person part
  +0xEC) League Two 0 (3) 6.60, EFL Cup 0 (1) 6.50, EFL Trophy 0 (1) 6.50, non-competitive 2 (5) 4 goals 7.17, 138
  competitive minutes; Reggie Rose (row 110225) 5 apps, 450 minutes, 6.69. An average of 6.69 over 5 matches cannot come
  from ratings with one decimal, so in-season ratings are kept finer than the file's (rating x 10).
  Ruled out so far (`fm-cli find-fields`, `find-seq`, `probe --who-points-to`, `probe --class`):
  - the file's 168-byte record layout anywhere in memory (team 7842 at +0x09 with season 2030 at +0x13 finds only
    fixture-like records with a date at +0x11; Stuttle's League Two numbers at the file's offsets: no match);
  - the 142 words that point at Stuttle's player object: news, records, advice, contract, and lists of 20 player
    pointers (match squads); none holds his numbers;
  - the 29 places holding his stats row: among them arrays of 172-byte (0xAC) records headed `row u32, id u32, u16,
    u8, u8` (Stuttle id 3768: 656, 10, 10 and 67, 1, 1; Rose id 2795: 1234, 19, 18), which read like a rating sum x 10
    with appearances and rated appearances, but match none of this season's club lines (the id is per player, not
    the club; perhaps international or youth matches, or another context); Rose's 450 minutes are near none of his
    58 row hits;
  - `GAME_TEAM_COMP_STATS` (9,409 objects, about one per team per competition): no Stuttle row or pointer in the
    first 1 KB of any; `GAME_COMP_STATS` has 513 (one per competition), `GAME_PLAYER_SEASON_KEY_STATS`,
    `OFFICIAL_STATS_MANAGER` and `SIMULATED_STATS_MANAGER` one each, not yet followed.
  **Lead (second pass, same day): per-match records.** `.?AVGAME_MATCH_PLAYER_STATS@@` has 79,068 objects and
  `.?AVGAME_MATCH_STATS@@` 1,920 (about 41 players a match), 272 bytes (0x110) each, packed in arrays. +0x18 is the
  player's short id (person part + 0x8): Stuttle 131547, Rose 152827 and Brown 157874 each have 7. Read so far from
  Stuttle's 7 (`probe --class .?AVGAME_MATCH_PLAYER_STATS@@ --bytes-out`):
  - three of the seven are byte-for-byte copies (the same match held more than once) and one is all zero, so a reader
    must drop copies (by content: +0x54, first guessed as a match id, is not one; see below);
  - +0x1C and +0x20: the same f32 twice, 0.164 in one record and 0.0785 in another: his League Two xG is 0.16 and his
    EFL Trophy xG 0.08 on the Performance screen, so this looks like xG; +0x24 / +0x28 0.026 in another (League Two
    xA 0.03);
  - +0x80, +0x82, +0x84: u16 3813, 3419, 1684 (his home, current and world reputation are 3413 / 3807 / 1683, so a
    snapshot of the three, order not settled); +0x86: u16, the match rating x 100 (confirmed below);
  - the game's `GAME_PLAYER_SEASON_KEY_STATS` (one object) looks like screen set-up, not data.
  **Tied to matches (third pass, same day)**, against Stuttle's match list in the game (his profile > Performance
  > Form: date, came on, xG, rating per match). Copies dropped by comparing the record from +0x18 on:
  | record | +0x86 | +0x1C xG | +0x24 xA | +0xB3 | +0x68 f32 | match in the game |
  |---|---|---|---|---|---|---|
  | 1 | 661 | 0.164 | 0 | 52 | 5190 | Stevenage (L2), on 52, xG 0.16, 6.60 |
  | 2 | 650 | 0.079 | 0 | 61 | 3868 | Forest Green (Trophy), on 61, xG 0.08, 6.50 |
  | 3 | 665 | 0 | 0 | 85 | 1167 | Burton (L2), on 85, no rating shown (5 minutes) |
  | 4 | 661 | 0 | 0.026 | 51 | 4897 | Accrington (L2), on 51, 6.60 |
  So: +0x86 u16 is the match rating x 100 (the screen rounds to one decimal; a rating is kept even when the game shows
  none for a short spell); +0x1C f32 xG (repeated at +0x20); +0x24 f32 xA (repeated at +0x28); +0xB3 u8 the minute he
  came on, with +0xB2 = 100 for a substitute; +0x68 f32 probably distance in metres (a keeper about 4,000, Brown, an
  outfield starter, about 11,500). +0x54 is not a match id: it is 0xFFFFFFFF for every starter (Rose, Brown), so
  perhaps the short id of the player replaced. The bytes at +0xB0..+0xB3 read differently for starters (Rose 12, 11,
  0, 0), so the minute-on byte needs a second look before it is used.
  - Each player also has one record with rating 670 and nothing else (+0xB1 = +0xB2 = 100): a blank, to be ignored.
  - **Missing:** the EFL Cup match (Cambridge, 14 Aug, Stuttle on 63) has no record for Stuttle, and Rose and Brown
    each have 4 real records against the 5 apps the game counts (Rose 5 apps, 6.69: the four records average 6.80, so
    the fifth would be about 6.25; Brown 6.86 against 6.905). Cup matches may be held elsewhere, or dropped from memory
    once played. Friendlies have no records (Stuttle's 2-goal friendly against Maidstone is not there).
  - Goals, assists, cards and minutes played are not found yet (none of Stuttle's four had a goal; Rose and Brown, all
    90 minutes, show no 90 in the record).
  Next: find what links a record to its match and competition (the pointers at +0x38..+0x48 in two of Stuttle's
  records; `GAME_MATCH_STATS`); find the EFL Cup match; find goals with a player who scored in a competitive match.
  **Fourth pass (same day): the match records are a short cache, not the season.**
  - Each `GAME_MATCH_STATS` (0xE0 bytes, packed) leads to its match: `+0x18` -> `.?AVFIXTURE_RESULT@sicomps@@`
    (`+0x8` home `TEAM`, `+0x10` away `TEAM`, `+0x18` the referee (`OFFICIAL` part), `+0x20` -> `FIXTURE_NAME`
    whose `+0x18` is the `COMP` (League Two for Stevenage), `+0x28` `STADIUM`, `+0x4C` the date as an `fm_date`
    with flags above bit 9: 2030-08-17 for Stevenage). `+0x70` and `+0x78` point to the two sides' blocks; each has
    at `+0x250` a vector of pointers to that side's `GAME_MATCH_PLAYER_STATS` (18 for Aveley). The records sit in
    pools of 1,024 and are found only through these vectors. `probe --class … --bytes-out … --deref 0x18>0x20` now
    follows a pointer path, which is how the 1,920 matches were read.
  - The dates of all 1,920: 2030-08-19 to 2030-08-31 (the game date is 09-01), plus Aveley's own 08-17 and two
    from February and April. So memory keeps match details for about the last two weeks; the EFL Cup match on 08-14
    had gone, which is why its records were missing. These records cannot give a season.
  - The statistics file's index (`stats-hist`, now 1,840,035 records, up from 1,720,051 at 2030-07-03) has no
    2030 entry for Stuttle: his last are the three 2029/30 lines. The Temporary folder's files were last written
    2026-12-05 (real time), before these matches were played.
  - **Per-competition season records, but only for Stuttle:** three 0xC0-byte blocks side by side (168 bytes used: a
    descriptor before each says 0xA8), one per competition, with exactly the Performance screen's numbers: `+0x22`
    f32 xG and `+0x1E` f32 xA (both repeated), `+0x26` u16 minutes (League Two 82 = 39 + 5 + 38, EFL Cup 27 (the
    Cambridge match), Trophy 29), `+0x68` u16 rating sum x 10 and `+0x6C` rated apps (132 / 2, 65 / 1, 65 / 1),
    `+0x75` u8 apps as a substitute (3, 1, 1), `+0x97` u8 a competition code (10, 2, 3), `+0x9A` u32 short id,
    `+0x9E` u16 team (7842). Rose and Brown, whose screens were never opened, have no such blocks, so these are
    most likely built when a player's Performance screen opens; where the game builds them from is the open question.
  - A table of 16-byte rows, one per player (`+0x2` u16 rating sum x 10, `+0x4` u8 apps, `+0x5` u8 rated apps,
    `+0x6` u8 probably goals, `+0xA` u32 short id, `+0xE` u16 team), has every Aveley player, but its period is
    not this season (rows up to 25 apps; Stuttle 12 apps, 688 / 10, 3 goals, against his 12 matches since 13 July
    with 11 rated and 4 goals). Rose's row (271 / 4) equals his four match records.
  **Confirmed (same day): built when a profile opens.** Opening Reggie Rose's profile (Overview only; its Season stats
  card shows L2 3 apps 6.93, EFL Cup 1 6.40, Trophy 1 6.30, friendlies 2 (2) 7.00, total 5 6.70) made seven new
  blocks for him in the same pool (three distinct, copies of each): League Two 270 minutes, rating sum 208 over 3
  (6.93), EFL Cup 90 minutes 64 / 1 (6.40, xA 0.041), Trophy 90 minutes 63 / 1 (6.30). None for the friendlies.
  Before the profile opened he had none. So these blocks are a cache the screen fills, and a scan cannot rely on them;
  the game builds them from a source not yet found (the EFL Cup match of 08-14 is in it, though its match records
  have gone). The byte at +0x97 is 0 in all of Rose's, so it is not a competition code; his starts are not at +0x74.
  Next: find what the game reads when it builds them; candidates are what the blocks' descriptors point to (each is
  `{pointer, record, 0xA8, …}`, 0xA8 being the statistics file's record size) and the index of the statistics
  table (rows may hold the season in progress somewhere other than the file offsets).
  **Found (fifth pass, same day): the season in progress, for every player, in `GAME_COMP_STATS`.**
  `.?AVGAME_COMP_STATS@@` (513 objects of 0x1318 bytes, packed; one per competition and season):
  - `+0x7B8` -> the `COMP` (its id at `COMP + 0xC`: League Two 14, EFL Cup 1301427, EFL Trophy 1301429, as the
    database stores them);
  - `+0x125C` u32: 0xFFFFFFFF on an archived season, otherwise an index. 25 competitions (the leagues that have
    just started a new season, League Two among them) have both last season's object and this season's; the rest
    have only the one in progress;
  - `+0x1278` a vector (`begin`, `end`) of pointers to the players' records, 172 (0xAC) bytes each, kept in
    pools of 1,024. 99,471 records in 262 competitions at 2030-09-01. Competitive matches only: friendlies are not
    in it.
  Record (offsets from the address the vector holds):
  | Offset | Type | Field | Checked |
  |---|---|---|---|
  | +0x00 | u32 | player short id (`object.short_id`) | yes |
  | +0x04 | u32 | team short id (Aveley 7842) | yes |
  | +0x08 | u16 | sum of match ratings x 10 | yes |
  | +0x0A | u8 | appearances | yes |
  | +0x0B | u8 | rated appearances | yes |
  | +0x0C | u8 | goals (again at +0xA5) | yes |
  | +0x18 | f32 | xG (again at +0x24) | yes |
  | +0x1C | f32 | xA (again at +0x20) | yes |
  | +0x0D | u8 | goals conceded (goalkeepers) | Perf |
  | +0x28 | f32 | probably xG faced (goalkeepers; Rose 3.79, not on screen) | no |
  | +0x2C | f32 | xG on target faced: (this - conceded) x 90 / minutes = xG prevented per 90 | Perf |
  | +0x34 | u32 | minutes | yes (Stuttle 82, Rose 270) |
  | +0x38, +0x3A | u16 | passes attempted, completed | Perf |
  | +0x3C, +0x3E | u16 | tackles attempted, won | Perf |
  | +0x40 | u16 | dribbles | Perf |
  | +0x42, +0x44 | u16 | shots, shots on target | Perf |
  | +0x46 | u16 | fouls committed | file, Perf |
  | +0x48 | u16 | fouls suffered | file |
  | +0x4A | u16 | distance in units of 10 m (the file's +0x56) | Perf |
  | +0x4C | u16 | offsides | Perf |
  | +0x4E, +0x50 | u16 | crosses attempted, completed | Perf |
  | +0x58 | u16 | key passes | Perf |
  | +0x5A | u16 | key tackles | Perf |
  | +0x5C | u16 | key headers | Perf |
  | +0x5E | u16 | interceptions | Perf |
  | +0x62, +0x64, +0x66 | u16 | saves held, parried, tipped | Perf |
  | +0x68, +0x6A | u16 | headers attempted, won | Perf |
  | +0x6E | u16 | shots blocked | Perf |
  | +0x70 | u16 | chances created | Perf |
  | +0x76, +0x78 | u16 | possession won, lost | Perf |
  | +0x7A | u16 | clearances | Perf |
  | +0x7E | u16 | progressive passes | Perf |
  | +0x80 | u16 | sprints | Perf |
  | +0x95 | u8 | appearances as a substitute (starts = apps - this) | yes |
  | +0x9A | u8 | assists | yes |
  | +0x9F | u8 | yellow cards | yes |
  | +0xA0 | u8 | red cards | file |
  | +0xA1 | u8 | player of the match | yes |
  | +0xA3 | u8 | clean sheets (goalkeepers) | Perf |
  "yes": against the game's Season stats card for Stuttle, Rose, Brown (Aveley), David Kamara (FC Halifax: League
  Two 3 apps 3 goals xG 2.19 1 PoM 7.37; EFL Cup xG 0.12 6.60; Trophy 6.20) and Sean Smith (Rochdale: League Two 2
  goals 2 assists xG 1.40 1 PoM 7.40; EFL Cup a yellow 6.20; Trophy 1 goal xG 0.89 7.40), every number. "file": the
  archived 2029/30 League Two object against the statistics file's 2029 league lines of the same player and team
  (755 pairs): goals 98.8%, assists 98.7%, PoM 99.1%, yellows 98.3%, reds 99.9%, subs 96.7%, fouls 94%; apps, rated
  apps and rating sum 91.1%, the rest being whole teams with 2 or 3 more apps in memory (the play-offs, which the
  file's league line seems to leave out). The file's +0x56, which this page had as probably minutes, equals memory
  +0x4A (90.6%), not the minutes; the file's +0x0D is not the competition id (League Two is 10 there in 2029).
  "Perf" (2026-12-08, 27.1.1.0, same save at 2030-09-01): against the game's Performance screen (Attacking,
  Passing, Defending, Goalkeeping and Physical tabs, League Two) for seven Aveley players: Reggie Rose (GK, 270
  minutes), Ethan Brown, Bashil Lubega, Ashton Missin, Evan Humphries, Kalen Brunson and Pharrell Johnson. Every count, percentage and
  per-90 value the screen shows matches (per 90 = value x 90 / minutes; distance per 90 = value x 90 / minutes / 100
  km). Key tackles and key headers were told apart by Pharrell Johnson: Key Tackles 0 (+0x5A 0), Key Headers/90 2.38
  (+0x5C 7 over 265 minutes); his Fouls/90 0.34 also confirms +0x46 in memory.
  Not identified yet: +0x10 to +0x17 (flag-like), +0x52/+0x54 (a pair), +0x56, +0x6C, +0x72, +0x7C (goalkeepers),
  +0x82, +0x84, +0x86 (equals key passes except Humphries), +0x96 to +0x99 (perhaps penalties taken, scored, faced,
  saved), +0x9B/+0x9C (not matches won/played: Brunson 0 and 3 against the game's 2), +0xA2, +0xA6, +0xA7. Mistakes
  leading to goals was not found. The named fields are read and stored since schema version 34 (see "In the app").
  Read with `fm-cli probe --class .?AVGAME_COMP_STATS@@ --bytes-out <csv> --list-at 0x1278 --key 0x7B8>0xC --len 172`
  (about 10 s).
  Not here: the non-competitive line (friendlies), and seasons older than the one just archived (those are in the
  file).
  Earlier next steps: follow the two managers' pointers; search for Rose's 450 minutes and 5
  appearances as a pair at any distance up to 64 bytes; or match the 172-byte records' id against the database
  (club, nation, competition) to learn what they count.
- Kinds 3 and 4 appear in 2030 (110 and 4,807 lines); what they are (continental? friendlies under a new code?) is not
  checked.
- Continental and international kinds. Minutes, tackles, passes, dribbles, shots and the rest are mapped in memory
  for the season in progress (above, 2026-12-08); in the statistics file (past seasons) only +0x56 = distance is
  matched so far.
- Imported history (seasons before the save started, e.g. van Dijk's) is a different table: 44-byte career rows with
  apps and goals only, also read from disk on demand.

## Which season a line is in (2026-12-08, schema version 35)

Until v35 every in-memory line got one season from the game date (a season starts in July), so calendar-year leagues
(Brazil, Argentina, MLS, NWSL; their file lines carry the calendar year) were labelled "2030/31" and, from January to
June, their new season would have been stored as the previous year's and replaced it. Probed at 2030-09-01 (27.1.1.0,
Aveley save, `fm-cli probe --class .?AVGAME_COMP_STATS@@ --bytes-out ... [--deref 0x7B8]`):
- `GAME_COMP_STATS` holds no season year: comparing the 29 competitions that have both last season's (archived)
  object and this season's, no header field differs by one. `+0x1248` / `+0x1250` is a vector of the competition's
  all-time records (1,880 bytes, dates from 2002 on), not the season.
- The competition (`GAME_COMP_STATS + 0x7B8`) has its season's start and end as `fm_date` at `COMP + 0x148` and
  `+ 0x14C` (the year is the template's, 2025 or 2026; only the month and day are useful): Brasileirão 22 Jan -
  2 Dec, MLS 21 Feb - 7 Nov, Premier League 21 Aug - 30 May, League Two 2 Aug - 25 May, EFL Cup 7 Aug - 21 Mar.
  172 of 355 live competitions have it (22,807 + 21,673 player records); the 183 without it are youth, reserve and
  international competitions (24,090 records, e.g. Argentina's reserve and U20 divisions, Belgian U21).
- Leagues that had not started 2030/31 (Women's Super League, Première Ligue, Serie A Women: start in September)
  already had a live object with no player records, so a finished season is not left live with records into the
  next season's window (seen for these leagues only; the exact switch day is not known).
Built (`fm-sync` `season_stats.rs`: `country_calendars`, `season_at`, `SeasonClock`; `fm-scan` `CompSeason`):
- A team follows its country's football calendar: the dates of the top league (by reputation) among the first teams'
  leagues of clubs with the same league nation, men's and women's apart. The dates of lower, youth and cup
  competitions are not used, because the scan into a copy showed them unreliable: the Regionalliga, Primera
  Federación, Tercera Federación, Northern Premier League, the Primavera and English U21/U18 leagues and youth cups
  have January-to-March templates, and Ligue 3's says 17 October though its 2030/31 was under way in August. A country
  whose top league has no dates (not running in the save: Türkiye, Scotland, Israel, Russia here) keeps the July rule.
- Calendar year (`CompSeason::calendar`): the season starts by April and ends the same year. Such a country's season
  is the year of the latest start on or before the game date, counted as begun up to half the break (at most 28 days)
  early (the Brasileirão from 28 December). Every other country starts its season in July, as before.
- Every line stores `ago` (0 the season in progress, 1 the one before, by its own team) and `calendar`. The Players
  `season_*` / `last_*` fields, Top Performers and the profile's Stats tab use `ago`, so in March a Brazilian
  player's 2031 is "this season" while an English one's is 2030/31; labels read "2030" for calendar years. A file line
  is replaced by memory's only for the same season and team (before v35: any line of that season).
- Scan into a copy at 2030-09-01 (27.1.1.0, Aveley save): calendar lines only for Brazil (17,634), Argentina (14,950)
  and the United States (13,759 men's, 4,405 women's); Luciano Juba (Bahia) shows 2030 and 2029 (Fluminense) in the
  Stats tab, Aveley players 2030/31 and 2029/30 as before. Not checked: January to June (the save is in September),
  when a calendar-year league is a season ahead; the unit tests cover it (`in_march_a_calendar_year_league_is_a_season_ahead`).

## A new save's first season (2026-12-09)

New save "FM Companion - Man Utd" (27.1.1.0), game date 2026-09-13, after four league rounds and one Champions League
match: the scan stored no line for any Manchester United player. All 223 `GAME_COMP_STATS` objects had `+0x125C` =
0xFFFFFFFF, the "archived" value, though the Premier League's held this season (380 records, about 19 players and 63
appearances per team after four rounds). In an established save the season in progress holds an index there; in the
first season there is no earlier season, and the object in progress keeps 0xFFFFFFFF. Three competitions had two
identical objects (same records), so one copy per competition is taken.

Built (`fm-scan` `read_comp_stats`: `MemoryCompStats::archived_comps`, `live`; `fm-sync` `first_season_comps`,
`CompSeason::contains`): an archived competition counts as the season in progress when it has no live object and the
game date (month and day) is inside its own season dates. Last season's object of a competition that has rolled over
sits beside a live one and is still skipped; a finished tournament's is outside its dates. A competition without
dates (youth, reserve and international ones) is left out, so in a new save's first season the youth and reserve
leagues have no lines until the statistics file has them.

Checked: a scan into a copy read 10,459 lines from 27 first-season competitions (was 0); United's league and Champions
League lines match the game's selection screen before the derby (Mbeumo 3 goals 1 assist, Dalot 3 assists, Rashford 2,
Tielemans 1, Šeško 1) plus Fernandes' winner in it. Not checked: an established save after this change (it reads the
same live objects as before; `first_season_comps` adds nothing when every competition has a live object), and a new
save from January, when calendar-year leagues roll over while European ones are still in their first season (the
per-competition rule is meant to cover it).
