# What has been checked against the game

FM27, layout `fm27-27.0`. First checked on 2026-11-10 with `game_plugin.dll` 27.0.0.0 and one save ("G Infamous",
Aveley). From 2026-11-15 the game is version 27.0.1.0 and a new save (Liverpool): the same layout works unchanged,
full scans succeed, and the rows dated 2026-11-15 were checked on it. Rows dated earlier were checked on 27.0.0.0.
From 2026-11-18 the game is version 27.1 (Xbox app, product 27.1.0+2505117), read with layout `fm27-27.1`, which is
`fm27-27.0` under the new version number: a 27.1 scan of the Liverpool save at the same in-game date as the last
27.0.1.0 scan (2026-07-18) matched it in every read value of every original person, club, team and competition
(all 6.0 million player attribute values included); what differed was game state only (the evidence is in the
layout's `source`). So every row below holds for 27.1 as it was checked on 27.0; nothing was re-read off the
game's screens for 27.1.
From 2026-12-03 the game is 27.1.1.0 (Xbox package 0.9.2562.0); `fm27-27.1` matches it (layouts match by version prefix).
A 27.1.1.0 scan of the PSG save into a copy, at the same in-game date as the last 27.1 scan (2026-07-20, scan 107),
matched it exactly: the same counts and checksums for players (CA, PA, value, forecast CA), all 2.4 million player
attribute values, contracts and wages, all 624,786 role scores, staff attributes and club balances.
From 2026-12-09 the game is 27.2 (Xbox package 0.9.2667.0, product 27.2.0+2531741), read with layout `fm27-27.2`,
which is `fm27-27.1` under the new version number. A 27.2 scan of the Man Utd save into a copy, at the same in-game
date as the last 27.1.1.0 scan (2026-09-13, scan 204), compared by game ID: every original player's attributes,
CA, PA and person details, position ratings, staff attributes, injuries, traits, season statistics, staff job
preferences, nations, national teams and the finances of all 257 clubs with a budget matched; what differed was game
state only (the evidence is in the layout's `source`). The one change: `clock.start_date` no longer holds a date,
and nothing stores it (a scan logs it and no longer shows it as a date warning). Nothing was re-read off the game's
screens for 27.2.
The layout files carry the same status field by field (`verified`, `unverified_keys`, `_note`); this page is the summary.

**Verified** means a value read by the scanner was compared with what FM shows and matched.
**Consistent** means the data agrees with the game or with itself at scale, but no screen shows the exact value.
**Unverified** means stored, but not yet checked.

## Recognition

| What | Status | Evidence |
| --- | --- | --- |
| Players, staff, human managers, clubs, teams | Verified | Matched by RTTI type name (`ACTUAL_PLAYER@db`, `ACTUAL_NON_PLAYER@db`, `HUMAN_NON_PLAYER@db`, `CLUB@db`, `TEAM@db`); the layout's class offsets agree with the game for all of them. |
| Club gender (women's club) | Consistent | The byte at club+0xB9 (`club.is_women`). Found 2026-11-14 by comparing Arsenal, Chelsea and F.C. Barcelona with their women's clubs, then read on every club object (36,813): only 0 (32,497) and 1 (4,316) occur. A scan of the game sets it for 4,296 of 36,353 clubs and it agrees with the gender of the players for all 7,545 clubs that have players, and (earlier check) with the first team's competition for 12,281 clubs without players. Not compared with the game's own screens; FM26 not checked. |
| Club, team, competition links | Consistent | 204,003 of 217,617 players resolve contract → team → club → competition; no pointer failed the RTTI class check. |
| Which team a player is in (`team.players_begin` / `players_end`) | Verified | 2026-11-15, 27.0.1.0: a contract names the club's first team even for under-21 and under-18 players, so the scan uses each team's squad list (27,551 players moved to the team that lists them). Arsenal: 25 / 23 / 14, and the first team's 25 are the 25 on the game's Squad screen. Liverpool: 32 against the game's 33; the one missing, Araujo, is on loan from Barcelona and was counted there. Loans are read since 2026-12-04, see "Loans" below. |
| Club nation, league nation, professional status (`club.nation`, `league_nation`, `professional_status`) | Verified | 2026-11-15, 27.0.1.0: nations match the game's club header for Swansea (Wales, playing in England), FC Vaduz (Liechtenstein / Switzerland), Toronto FC (Canada / USA), Derry City (Northern Ireland) and Berwick Rangers (England / Scotland); status matches for 3 professional, 3 semi-professional and 3 amateur clubs, and reads 1-3 on all but 12 of 36,813 club objects. |
| Facilities: training, youth facilities, academy coaching, youth recruitment (`club_info.*`) | Verified | 2026-11-15: the game's words on the Facilities page match the stored level's band for about 30 clubs over every value, and for Arsenal, checked after the bands were fixed (Superb, Excellent, Excellent, Good). Exception: C.D. Eldense's academy coaching (stored 9, shown Good; 9 is Average elsewhere). Academy coaching 20 is Exceptional (F.C. Barcelona, also checked: training 19 Superb, youth facilities and recruitment 20). |
| Balance (`club_finance.balance`) | Verified | Liverpool's matches the game's Finances screen (EUR 216,032,810 = £185,579,075 at the game's rate 1.164); only the user's own club shows the number, so other clubs are checked for plausibility only (Man City £478M, Hornchurch £0.22M). |
| Transfer budget, wage budget, payroll (`club_budget.transfer_budget` via `club_finance.budgets`; `club_finance.wage_budget`, `wage_payroll`) | Verified (user's club) | 2026-12-05, 27.1.1.0, Liverpool save, against the game's Finances screen read through Orca's window tool: transfer budget £43,300,000 = EUR 50.4M shown; wage budget £5,636,397 = EUR 6,561,329 against EUR 6,561,336 shown (p/w); payroll £5,278,110 = EUR 6,144,248 against EUR 6,144,254 shown (93.6% of the budget), at the game's rate 1.16410. The budget record's +0xC (£5,759,602) was the first guess for the wage budget: it equals the finance object's figure for AI clubs but kept the board's figure for the user's club, so the finance object's +0x808 is read. Other clubs are plausible only: transfer budgets are round in each club's currency (Arsenal £152.7M, Barnsley 0; £21,475,798 = EUR 25.0M) and wage budgets track each English club's wage bill in every division. The payroll of AI clubs is not their real payroll (Man City's is its budget less £500,000), so the app uses it for the user's club only. Budgets exist for 900 of 36,353 clubs, those in the leagues the save runs. |
| Season statistics (`player.stats_row` 0x374 -> `PLAYER_STATS_MANAGER` index -> `player_stats_hist_dt.cmt` in the Temporary folder; `season_stats_record` fields) | Verified (two players) | 2026-12-05, 27.1.1.0, Aveley save at 2030-07-03, against the game's Career screen (per-category table) read through Orca: Jonny Stuttle 2027/28 to 2029/30 league, cup and non-competitive lines and Chibby Nwoko 2029/30 and 2026/27 (starts, subs, goals, assists, PoM, yellows, reds, fouls, fouls suffered, average rating) all match; the app's Top Performers shows Stuttle's 2029/30 as 33 (24), 25 goals, 4 assists, 6 PoM, 7.05 (league 6.99 over 38 rated, cup 7.26 over 10). Not checked: records of a season in progress (the save is pre-season), continental and international kinds, minutes (+0x56 not read). A scan reads 184,505 lines in 0.4 s. |
| Captain, vice captain (`team.captain`, `team.vice_captain`) | Verified | 2026-11-15: the first team's captain and vice captain match the game's club overview for Man City (Rúben Dias, none: "Not Available"), Newcastle (Dan Burn, Joelinton) and Arsenal (Martin Ødegaard, Bukayo Saka). 1,988 of 36,353 first teams have a captain in the game's data. |
| Reputation level and competition reputation (`club.reputation_level`, `competition.reputation`) | Verified | 2026-11-15: the level computed from the first team's reputation and the best league reputation of the club's league country matches the game's word for all 61 clubs read off the game (16 countries) and Chelsea Women. The competition reputation itself is not shown in the game as a number; it is checked through this. |

## Players

| Fields | Status | Evidence |
| --- | --- | --- |
| Name, nation, birth date, height, positions, attributes | Verified | `fm-cli players`, default sample of 20, compared with FM by the user ("Verified. Matches."). |
| Position rating words (familiarity bands) | Partly verified | 2026-11-19, 27.1, PSG save: the game shows **Competent** for ratings 12, 13 and 14 (Kvaratskhelia ST, Hakimi WBL, Marquinhos DR) and **Accomplished** for 15, 16 and 17 (Kvaratskhelia AMC, Marquinhos DM, Fabián AMC). So Competent ends at 14 and Accomplished starts at 15. Not checked: where Competent starts, the words below it, and whether Natural is 18+ or 20 only. The Squad screen's minimum is 15 (Accomplished); the profile's role list stays at 12+, the game's own listing threshold. |
| Nation name and code | Verified | Nation object probed (France/FRA, Norway/NOR); FM27 layout corrects fm26's labels. |
| Gender | Consistent | Female bit; 42,769 female, 174,848 male; known players come out right. Staff too (2026-11-15): set for Sonia Bompastor, Renée Slegers, Amy Woff, Michele Kang, Dee Haslam and other women, clear for Arteta, Jover, Andonovski, Tony Bloom. FM27 shows generated female staff with a man's face (Messiah Bright, Ivana Llera, Renee Neys, Zineb El Alami: women's names, female bit, male faces), so a face is no guide for them; the bit agrees with the names. |
| CA, PA | Consistent | Hidden in the game; always 1-200; top players are the expected ones. |
| Value (`guide_value`) | Consistent, unverified | Mbappé and Stretton fall inside the value ranges FM shows. 300,000,000 means "Not For Sale" (José Miguel Rojas). FM shows only ranges. |
| Not for sale | Verified | From the value marker; the contract's own flag bit is never set in FM27. No other value is stored for these players: on 2026-12-10 (27.2) every player object (first 1,536 bytes) and every player contract were searched for a field tracking the value, and none does (`docs/value.md`). Since schema 37 the app fills their value with the last one the game gave in the save, or its own estimate. |
| Morale | Unverified | Stored; always 0-20. |
| Personality | Partly | Adaptability verified (James Sharman, 16). The other seven are hidden in the game. |
| International caps and goals | Verified | Checked by the user against the game's own profiles on 2026-12-03 ("verified, looks good"). 2026-12-03, 27.1, game date 2026-07-20: two u16 at person + 0x134 / + 0x136 (layout `person.intl_caps`, `intl_goals`; the field map's `pero.Piap` and `Piap+2`). Over all 67,789 people the largest are the public records: Christine Sinclair 331 caps / 190 goals, Carli Lloyd 316/134, Christie Rampone 311, Abby Wambach 255/184 (staff, from their playing days), Spitse 247, Ronaldo 230/146, Messi 207/125, Modrić 202; Kane 121/85, Mbappé 106/66, Haaland 55/62, Yamal 33/7. 9,925 people have caps. The separate `INTERNATIONAL_PLAYER_DATA` object (player + 0x120) holds dates such as Kane's debut and first goal (2015-03-27), not counts; not read. |
| Youth international caps and goals | Verified | 2026-12-03, 27.1: two bytes at person + 0x138 / + 0x139 (layout `person.youth_caps`, `youth_goals`; the field map has goals at `Puia+0x2`, which does not fit). Match public U21/U20 records: Milner 46/9, Pirlo 46/16, Kane 14/8, Messi 18/14, Ronaldo 10/3; Yamal 0. 6,022 people have youth caps. Shown after the senior record on the National team line ("· Yth 18 caps, 14 goals"). Verified by the user on 2026-12-03. |
| Traits (preferred moves) | Verified | Checked by the user against the game's profiles on 2026-12-03 (Messi, Modrić, Koke, Yamal). Found as one 64-bit flag word at person + 0xC0 (layout `person.traits`, `bits`); 10,337 players have at least one, staff none. Bits 0-48 and 56-60 follow the field map's `Pprm` order (also consistent with who holds each bit: `Plays With Back To Goal` 274 of 283 ST, `Cuts Inside From Right Wing` on left-footed AMRs, `Brings Ball Out Of Defence` 560 of 712 DC). Byte 6 does not: bit 49 is Will Play Football As Long As Possible (Messi, Modrić), 51 Runs With Ball Often, 52 Runs With Ball Rarely (Koke), 55 Uses Long Throw To Start Counter Attacks (goalkeepers only), all confirmed in the game. Bit 22 (Dictates Tempo, 637 players, nearly all deep or central playmakers) was questioned because another tool showed Koke and Modrić without it, and confirmed by the user on 2026-12-03. Named by the user from the game's profiles on 2026-12-03, and matched by a scan into a copy (each player's whole list agreed): bit 50 Possesses Long Flat Throw (Kevin Danso, his only trait; 147 players), 54 Does Not Move Into Channels (Tomáš Chorý; 34), 61 Demands To Take Free Kicks (Harry Wilson; 49), 62 Demands To Take Penalties (Harry Kane; 68; Ronaldo has both). Bit 48 had been named Possesses Long Flat Throw from the field map's order and is not that trait: no longer named, so not read (3 players: Lucy Bronze, M'Baye Niang, Camora). It is not a trait the game shows: Lucy Bronze's profile lists only Shoots With Power, Arrives Late In Opponents' Area and Will Play Football As Long As Possible (checked by the user, 2026-12-03), the three the app reads. Nobody holds bit 15 (Marks Opponent Tightly in the field map's order), 53 or 63. 60 traits are now read, held by 10,403 players. |

## Contracts

| Fields | Status | Evidence |
| --- | --- | --- |
| Club, division | Verified | James Sharman (Manchester City); players checked in `fm-cli players`. |
| Weekly wage | Verified | Whole pounds: MacKenzie Stretton 945 shows as £950 (and €1.1k, $1.3k) after switching the game's currency. |
| Exchange rates (not stored; the app's fixed rates in `app/src/lib/money.ts`) | Read from memory | 2026-12-11, 27.2, 2036 save, `fm-cli probe`: nation + 0x100 leads to its currency (name at + 0x18, short name + 0x20), units per pound a float at + 0x38 (the field map's `nato.Ncur -> 38`). European Euro 1.164101 (35 nations), United States Dollar 1.347619 (16 nations), Algerian Dinar 179.75. The euro is the rate FM's screens use (£5,636,397 shows as €6,561,336, 2026-12-05, another save), so it does not seem to move in a career; the dollar is not checked on a screen. 2026-12-11, 27.2, a new save at its first date (2026-07-20), `fm-cli probe --class '.?AVCURRENCY_RECORD@db@@'` (173 currencies): Euro 1.164101, Dollar 1.347619, Algerian Dinar 179.7551, the same as the 2036 save ten seasons in, so the rates are fixed for the game, not moved during a career. Not in a layout: the scan does not read it. |
| Expiry | Verified | James Sharman, 30 Jun 2031. Expiry 1900-01-02 is the game's "none" and is stored as empty. |
| Squad number | Consistent | 255 is "none" and is stored as empty. |
| Listed for loan | Verified | Bit 1 of the status flags (offset 0x57). Found by probing Hamzad Rockall (uid 2002136230), listed for loan in FM27 (byte 0x02); players not listed read 0x00, 0x41 (transfer listed), 0x08 (listed by request) or 0x60 (release clause). A scan sets it for 7,064 of 206,678 player contracts (82 are also transfer listed). The user then compared several more players with the game and they matched (2026-11-11). |
| Transfer listed, listed by request, release clause | Consistent | 1,803 / 315 / 8,402 players; spot checks plausible (Doku, Ferran Torres listed). |
| Job type | Consistent | Each code lines up with one preferred job at 90-100% (14 Scout, 12 and 50 Physio, 34 goalkeeping coach, ...). Names are inferred. |
| Loans (`LOAN_CONTRACT`: team, squad number, end) | Partly checked | 2026-12-04, 27.1.1.0, Liverpool Cloud save: Araujo has a loan contract naming Liverpool's team, squad number 33 (as in the game) and an end of 30 Jun 2027, beside his Barcelona contract to 2031; he now counts at Liverpool and starts in the user's XI. 4,837 loan contracts, 4,717 players placed at the borrowing club, 7 not placed. Liverpool's 18 players out on loan (Elliott at Valencia, Chambers at Luton, Pécsi at Hartberg, ...) are not yet compared with the game's loan list; the loan end dates and first-team count of 28 are not checked either. |

## Staff

| Fields | Status | Evidence |
| --- | --- | --- |
| Every attribute FM shows (coaching, goalkeeping, mental, knowledge, scouting, medical) | Verified | James Sharman's profile, four tabs of screenshots, all match. FM's single "Goalkeeping" rating is `gk_shot_stopping`. |
| CA, PA, reputation | Consistent | Hidden or not shown as numbers. |
| Preferred job | Consistent | Highest entry matches the role (Sharman: Scout); matches contract job types. |
| Hidden attributes: `gk_handling`, `gk_distribution`, `dirtiness_allowance`, `eccentricity`, `versatility`, and the 23 tactical, chairman and non-tactical ones | Unverified | Not shown in the game. Every stored byte is in range across all 121,718 staff. |

## Game date

| Field | Status | Evidence |
| --- | --- | --- |
| `clock.current_date` (TRANSFER_MANAGER + 0x7F4) | Verified | 2026-11-15, 27.0.1.0, new save: the game's top bar showed Tue 7/14/2026 (next match Stoke 7/25 "in 11 days") and this field read 2026-07-14. |
| `clock.current_date_copy` (GAME_RULE_GROUP_MANAGER + 0x160) | Removed 2026-11-17, no longer read | It was only compared with `clock.current_date`, and the scan warned when they differed. It lags a day at times: current/copy read 07-14/07-13, 07-17/07-16 and 2030-07-03/07-02 (it matched at 07-18), so the warning fired on most scans and hid real problems. It was the primary until 2026-11-15, so earlier scans of the new save stored `game_date` a day early. |
| `clock.start_date` (GAME_RULE_GROUP_MANAGER + 0x164) | Unverified | Reads 2026-07-13; the save's oldest messages are dated Mon Jul 13th. |
| `save.cloud` (SAVE_SYSTEM + 0x78, a u32) | Verified | 2026-11-17, 27.0.1.0: 1 for a Cloud save, 0 for a Local one. Four saves: Liverpool (Cloud) 1, Aveley (Local) 0, and two careers called `Test G - PSG`, one saved in Cloud (1) and one in Local (0), with identical names and identical paths in memory, so this flag is the only difference between them. Unchanged when a day was played. The game allows one save name in each of Cloud and Local. The slot `+0x9C` looked similar for Liverpool but read 0 for the Cloud PSG, so it is not the flag. Scanned into a copy of the backup: the Cloud PSG and the Local PSG became two saves with the same name and different flags. Not yet seen: moving a career between Cloud and Local (expected to start a new save, like a rename). |
| `save.name` (SAVE_SYSTEM + 0x28, an indirect string) | Verified | 2026-11-17, 27.0.1.0: Aveley loaded reads `G Infamous - Journey` (unchanged after saving, though the string is rebuilt and its pointer moves, so it is read every scan); Liverpool loaded reads `Test G - Liverpool`. The game's own file is `...\Football Manager 27\games\G Infamous - Journey.fm`; versions of it `(v02)`..`(v05)` are named elsewhere in memory, not in this field. Identifies a save (career) in the database where the manager name cannot. See `docs/superpowers/specs/2026-11-17-save-identity-design.md`. How it was found: a dump-and-compare of every single-instance object across two days of one career and a second career found no ID (what differed was dates, pointers and heap bookkeeping); a search of game memory for `.fm` found the save's path, and the object that holds the name. A new career with the same manager name as Liverpool ("Test G" at Paris Saint-Germain, started 2026-11-17) reads `Test G - PSG`: the game's save name is "manager - club" by default, and the app made it a third save while Liverpool's stayed untouched. Not yet seen: two same-name careers at the same club (the game must give their files different names; unknown how), and what a rename or "Save as" does to the field. |

## Injuries (found 2026-12-04; scanned into `player_injury` from schema 28)

| Field | Status | Evidence |
| --- | --- | --- |
| `player.injuries` (player + 0xF8) -> `injury_list` (begin + 0x0, end + 0x8) | Checked, layout still `verified: false` | 27.1.1.0, Liverpool save at 2026-07-18. Found from Hugo Ekitike (ruptured Achilles tendon, 4-6 months): the game's catalogue of injury types is `.?AVINJURY@db@@` (136 types, name at + 0x18); the records that point at his type were followed back with `fm-cli probe --who-points-to` to a three-word list (begin, end, capacity) in a block his object points at. `fm-cli probe --injuries` reads every player's list: 2,785 injuries. The game's Medical Centre (Current Injuries) lists 16 Liverpool players; all 16 are read, with the right injury names, and no Liverpool player is read who is not listed. |
| `injury.kind` (+ 0x8), `injury_type.name` (+ 0x18) | Checked | The injury name for all 16 (the game shows the long name, "A ruptured Achilles tendon", at `injury_type.long_name` + 0x20). |
| `injury.start_date` (+ 0x20, fm_date) | Checked | The time the game shows ("3 months (Current Injury)", "5 days", "1 day") matches for all 16. |
| `injury.days_out` (+ 0x28, u16) | Checked | start_date + days_out falls inside the game's Returning range for all 16: Ekitike 4.8 months (4-6 months), Gomez 53 days (4 weeks - 2 months), Lucky 8 days (4-9 days), Endo 14 days (8 days - 2 weeks), Ewing 2 days (1-2 days). |
| `injury.treatment` (+ 0x30, u8) | Verified | 1 = Physio, 2 = Specialist verified for all 16 Liverpool injuries (2026-12-04). 8 = Send Home (Ben Hamed Touré, cold), 16 = Protective Gear (Oliver Edvardsen, sprained wrist ligaments), 32 = Club Doctor (Francesco Lo Celso, food poisoning) verified live in FM27 by the user on 2026-12-07 (across all 3,179 live injuries: 78 code 8, 20 code 16, 93 code 32). |
| `injury.days_to_return` (+ 0x2A, u16) | Checked | days_out - 30 for long injuries, 0 for slight ones. start_date + days_to_return is when he returns from injury: the Medical Centre's Monitored Players ("Returned from injury within the last 2 weeks", failed fitness tests, "Not recommended to be selected") lists exactly Endo (returned 11 days ago) and Jacquet (7 days), and not Lucky (22 days ago), who with Endo and Jacquet stays in Current Injuries until start_date + days_out. So an injury has two stages: injured, then returned but not fully fit. |
| `injury.team` (+ 0x18) | Checked, not useful | The team he was hurt with: Ewing and Esdaille (Liverpool youth players) read a youth team, not Liverpool's first team. The scan should use the player's own club. |
| `injury_type.severity` (+ 0x6C, u8) | Consistent, unverified | Found 2026-12-07 on `INJURY@db@@` across all 136 injury types: 1 = very serious (12 types: torn ACL, ruptured Achilles, fractured pelvis), 2 = major (41: torn knee ligaments, dislocated shoulder, ruptured hamstring), 3 = moderate (27: twisted ankle, moderate muscle strains), 4 = minor (32: hamstring/calf strain, food poisoning), 5 = slight (24: cold, flu, virus, tight thigh, bruised shin). Recorded in `layouts/fm27-27.0.json`; not yet compared with FM's Major/Slight label cut-off. |
| Other clubs' players: the game's estimate | Differs, explained in part | 2026-12-04, at 2026-07-18: the game's own estimate for three Serie A players with a torn ACL from the same day (2026-07-13) is longer than the stored days. Sersanti (Modena) 15-16 months, stored 322 to return / 352 to fully fit (10.5 / 11.5 months); Viti (Torino) 12-14 months, stored 289 / 319 (9.5 / 10.5); Sekulov (Torino) 8-9 months, stored 192 / 222 (6.2 / 7.2). Their records and the injury type were dumped (`probe --injuries` prints both as hex): no larger number is stored. The torn ACL type holds two floats, 0.15 and 0.30 (type + 0x30, + 0x34), where the ruptured Achilles type holds 0.001; the game's ranges sit at about 1.15-1.4 times the stored time to fully fit, so they look like an uncertain estimate built from those values. Liverpool's own players (two of them with a torn ACL) matched the stored days in the Medical Centre, so the app keeps the stored days. The record's top byte of `flags` (+ 0x2F) is 1 for Sersanti and 0 for the other two; what it means is not known. |
| Scan (schema 28) | Checked | 2026-12-04, a scan into a copy of the database: 2,785 injuries for 2,784 players, the same as `probe --injuries`; Liverpool's 16 with the start, return and fit dates above (15 at Liverpool, Kaide Gordon at Doncaster Rovers, where he is on loan; Liverpool's Medical Centre lists its loaned-out players too). |

## Not decoded yet

- Loan club, second nation, club and competition nation, nation EU membership.
- Staff tactical style, preferred formations, coaching qualification.
- **Condition, match sharpness & jadedness (2026-12-06, 27.1.1.0, Liverpool save at 2026-07-20):**
  - `player + 0x25C` (`u16`, 0–10000) is **Condition** (overrides `fm26-26.3.json`'s unverified `0x258`): Virgil van Dijk `10000` (Peak), Florian Wirtz `10000` (Peak), Harvey Elliott `8720` (Excellent); all 110,484 pure players fall in `1..=10000`.
  - `player + 0x258` (`u16`, 0–10000) is **Match Sharpness** (verified 2026-12-08, below): Van Dijk `6394` (63.9%), Wirtz `6242` (62.4%), Elliott `8000` (80.0%); all 110,484 pure players fall in `2900..=10000`.
  - `player + 0x25A` (`i16`, `-500..186` across 110,484 players; Van Dijk `-206`, Wirtz `-206`, Elliott `-158`) is **Jadedness / Fatigue** (not yet added to layout; needs `i16` field type when wired).
  - Both are scanned and stored since schema version 36 (`player.condition`, `player.match_sharpness`, 0-10000),
    not shown in the app. Scan into a copy 2026-12-08 (Aveley save at 2030-09-01): every one of 213,479 players read,
    condition 1-10000, sharpness 3050-10000; Aveley's first team from 10000 (Johnson, Rose, Brown, Missin and six
    more) down to 6000 (Katalay), Humphries 9700, Jonas-Dowling 9290, Kamga 7796, Pugh 6674.
  - **Match sharpness verified 2026-12-08** against the game (Aveley save at 2030-09-01; the profile's Fitness card and
    the squad list's Shp column, read through Orca): Katalay 6000 and Griffith 6200 "Severely lacking in match
    sharpness"; Nwoko 7000, Kamga 7796 and Corry 8400 "Lacking match sharpness"; Surridge 8700 "Match fit"; the
    squad list ticks every player from 8600 up (17 players) and shows rising arrows below. The game shows words and
    icons only, so the exact thresholds are not known (between 6200 and 7000, and between 8400 and 8600). Condition
    agrees again: 10000 "Peak" (Katalay, Griffith), 9022-9529 "Excellent", 7986 "Good" (Nwoko), 7294 "Fair" (Missin).
  - **Suspensions:** deferred until a player in the save is suspended.
- The user's tactic: read strictly from game memory (layout `tactic_memory`, `crates/fm-save` removed 2026-12-06). Live checks on 27.1.1.0: unsaved role and XI changes (2026-12-03), Cloud save + cleared XI (2026-12-04), team mentality at `tactic_memory + 0x105` (`u8`, verified live 2026-12-06: Balanced `4` → Positive `5` → Very Attacking `7`, all 4 live copies updated immediately without saving), and owning `team_short_id` at `holder - 0x1018` (`tactic_memory.team_short_id_back`, verified live 2026-12-07 on Liverpool First Team `0x22B`, U21 `0x9908`, U18 `0x9909`, and confirmed by the user across cleared XI, brand-new career with no XI, match, and reload).

## Known gaps in a full scan

- 922 contracts point to a team whose club is not collected; they are stored without a club.
- 107 competitions have no readable name; their teams are stored without a division.
- 482 club-class objects fail the shape check (no teams or no plausible name).
- 99,003 players store a value of 0 (mostly low ability); what FM shows for them is not checked.

## Verify-screen results (2026-11-10; the screen was removed 2026-11-18)

Five people checked: one match, four marked mismatch. Read from the `verification` table.

- **Kylian Mbappé** (85139014): stored wage £576,610/wk, value £201,971,520. Other tools show wage €671,232 and
  value €188M. The wage ratio is 1.164, which fits a EUR/GBP rate rather than a wrong field (the app default is
  1.13). Value at 1.164 is about 0.80 of the stored value: unexplained with one point. FM shows only a range.
- **Aitana Bonmatí** (2000168051) and **Dan Carter** (2000273970): "wage and value don't match other tools"; no
  figures recorded yet. Bonmatí has no value stored (the game's "not set" marker).
- **Matthew Jenkins** (2000486775, staff): FM says Assistant Manager for both contract job and preferred job.
  Stored contract code 20 and preferred index 1, which pair up across 1,706 staff, so the data is consistent;
  only the name was missing on screen. The app now names code 20 / index 1 (Assistant Manager) and 14 / 4 (Scout).

Follow-up, same day. The game's value moves as the save plays on, so the database (scan 5, 09:03 UTC) was stale:

| Player | In FM | Other tool | Scan 5 (stored) | Live game, fresh scan |
| --- | --- | --- | --- | --- |
| Mbappé | €169M to €237M | €187.4M | £201,971,520 | £161,577,216 (= €187.4M at 1.16) |
| Carter | €4k to €90k | €47k | £40,849 | £40,753 (= €47.3k at 1.16) |
| Bonmatí | Not for sale | €85.6M to €177.7M | no value (not for sale) | no value |

So `guide_value` (offset 0x234) is read correctly, and the other tools use about 1.16 EUR per GBP (the app
default is now 1.15). Wage: £576,610 x 1.164 = the other tool's €671,232. Value stays "Consistent" because FM
itself only shows ranges; it now agrees with an independent tool to within rounding. The three "mismatches" are
a stale scan and a currency rate, not decoding errors. Rescan before comparing values with another source.

## Still to do

- Milestone 1 is closed. The planned 20-person check was ended by the user at 5 people (see above). The Verify screen was removed on
  2026-11-18 (nothing left for it to do; after a game update the check is the scan-into-a-copy comparison). Fields still unverified (value,
  morale, hidden attributes, seven of eight personality values) are badged on screen from the layout.
- Scan history (`person_snapshot`) started clean on 2026-11-17: `fm-companion.db` was moved aside (kept as
  `fm-companion.db.bak-20261117`) and the Liverpool save rescanned. 110,762 players, 65,298 staff, 36,353 clubs, game
  date 2026-07-14; the scan dropped nothing. The earlier scans that stored `game_date` a day early (see
  `clock.current_date_copy` above) are gone with the old file.
- Rescan before comparing values with any other source: the game recalculates value as the save advances.

### Open checks after the Squad Overview stages (noted 2026-12-05)

Needs competitive matches played in the game (the user plays them; Claude only navigates):

1. ~~**This season's statistics during a season.**~~ Verified 2026-12-06 (27.1.1.0, Aveley save at 2030-09-01): the
   statistics file lags the season in progress, so the scanner now reads active `GAME_COMP_STATS` objects from memory
   (`fm-scan` `comp_stats.rs`, merged in `fm-sync` `season_stats.rs`; 61,367 lines for 47,988 players from 214 active
   competitions in 0.4 s total). Checked against the in-game Season stats card for 5 players (Stuttle, Rose, Brown of
   Aveley; David Kamara of FC Halifax; Sean Smith of Rochdale): every app, start/sub split, goal, assist, yellow, PoM,
   and rating matches while keeping 2029/30 from the file, and Squad Overview's Top Performers shows "This season,
   2030/31". Still unchecked in memory: `fouls_against` and `reds` (file-matched only).
   **More fields (2026-12-08, same save and date):** 28 more `comp_stats_record` fields (passes, tackles, dribbles,
   shots, distance, offsides, crosses, key passes, interceptions, headers, blocks, chances created, possession won and
   lost, clearances, progressive passes, sprints; for goalkeepers goals conceded, clean sheets, saves held, parried and
   tipped, xG on target faced) checked against the game's Performance screen for seven Aveley players (Rose, Brown,
   Lubega, Missin, Humphries, Brunson, Pharrell Johnson): every value matches, key tackles and key headers included
   (Johnson told them apart), and Johnson's Fouls/90 confirms `fouls` in memory. Marked verified in the layout;
   `xg_faced` (+0x28, not on screen) stays unverified. Stored since
   schema version 34 (scan into a copy matched Johnson and Rose again); evidence and the unidentified offsets in
   `docs/season-stats.md`. The same fields in the statistics file (past
   seasons) were found by pairing the 7,486 archived 2029/30 league records still in memory with the file's lines
   (97-100% agreement, the rest play-off matches; xG and xA in hundredths within 3%); goalkeepers' saves and penalties
   reuse outfield slots there.
2. **Continental and international competitions.** Their record `kind` is not seen yet (anything not 0 counts as
   competitive). Check with Liverpool after a Champions League match.
3. **A calendar-year league from January to June.** Since schema version 35 each line is dated by its country's top
   league (`comp_stats.season_start` / `season_end`, unverified fields): at 2030-09-01 only Brazil, Argentina and the
   United States came out as calendar years, and the Stats tab names their seasons "2030" and "2029"
   (`docs/season-stats.md`). FM names MLS seasons the same way: Lionel Messi's Career screen (2026-12-08) lists
   Inter Miami 2030 and 2029, and his stored lines match it (2030 league 14 (9), 1 goal, 1 assist; 2029 league 22 (8),
   2 goals, 8 assists; cup 1 (1), 2 assists). Not checked in a save between January and June, when such a league is a season ahead
   of a European one (the new season should be "this season" and the finished one "last season"), nor the day the
   game switches a league to its new season.

Can be checked on screen now:

4. **Nwoko's 2029/30 league red card** (Aveley save): the database has 1; his other 2029/30 figures match the Career
   screen, the red card was not on the screen read.
5. **Budgets of clubs other than the user's.** Plausible only; the payroll of AI clubs is known to be wrong, so the app
   uses it for the user's club only.
6. ~~Balance is the bank balance.~~ Verified 2026-12-05 for Aveley too: the scan's £1,665,286 = EUR 1,938,559 against
   the Club Overview's EUR 1,938,561.
7. ~~Wage bill against payroll.~~ Settled 2026-12-05 (Aveley, in-game 2030-09-01, the Payroll Budget screen): the game's
   "Spending Salary Budget" EUR 27,131 p/w = the scan's payroll £23,306 exactly, and its budget EUR 32,861 = the wage
   budget £28,229 exactly (82.6% on both). Its "Total Payroll" EUR 33K p/w (incl. youth grant income EUR 466) is about every
   contract (£29,229 = EUR 34.0K). Every player's wage (all teams) was £22,760 = EUR 26.5K and the staff £6,469 = EUR 7.5K,
   so the spending salary is the players' wages plus bonuses, without the staff. The Wages tile shows the spending salary, with
   the first team's share under it, and the bar the share of the budget it uses. The game's Available payroll budget (EUR 5.75K) is EUR 20 more than budget less spending
   (EUR 5.73K): not explained.
8. **Transfer budget left and spent.** Found and checked 2026-12-05 on Aveley (in-game 2030-09-01): the finance object's
   +0x7C4 £259,841 = EUR 302.48K "Available Budget" and +0x4CC £78,596 = EUR 91.494K "Spent This Season", while the budget
   record's transfer_budget read 0. Still to check: the same offsets on Liverpool (whose budget record matched EUR 50.4M
   before anything was spent), and how the budget record's figure relates to the available budget.
   2026-12-08: only the 895 clubs with a budget record have real wage budget, payroll, available and spent figures; the
   other 39,211 hold other data there (33,828 read 1,065,353,216 as Available, the float 1.0), which main still
   stores (nothing shows it). FM shows no budgets for clubs the user does not manage (Man City's Club Info says only
   "Rich"). Aveley's Transfer Budget page: Available EUR 302K and Spent EUR 91.49K match; Original Budget EUR 412K,
   Available Transfer Revenue 30%, Next Season's Minimum Guaranteed Budget EUR 608K are not read; the stored
   transfer_budget (0) matches none of them. Details and the parked fix: `docs/club-budgets.md`.

Checked in the app only with a scratch copy or a forced failure: the plain-sentence scan warnings, the Database
screen's warning list, and the tactic copy that is now logged instead of warned about. On the next real scan the
Database screen should show no warning box.

Not read at all (`docs/backlog.md`): minutes and FM's per-90 figures, seasons before the save started, FM's
"Available budget".

## After a game patch

1. `fm-cli diagnose`: the layout match, class names and class offsets (a mismatch is reported as a PROBLEM).
2. `fm-cli scan`: watch the counts of unreadable people, unplaced contracts and nameless competitions.
3. `fm-cli players` and `fm-cli staff`: compare a few profiles with the game.
4. `fm-cli probe --uid <n>` to find a field that has moved.
