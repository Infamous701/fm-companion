# National teams

Status (2026-11-18): **read by the scan, stored (schema versions 12 and 13) and shown in a nation's drawer, opened from profiles and the search box.** Found by probing
FM27 27.1; the layout marks every field unverified (`national_team_container` in `layouts/fm27-27.0.json`).

National teams are not `CLUB@db` objects, which is why the Clubs list has no England or Brazil.

## How the game holds them

- `NATIONAL_TEAM_CONTAINER@db` (502 objects): the owner of a nation's national teams, as a club owns its teams.
  Each of the 251 nations has two, a men's and a women's. Fields: the team vector at +0x18/+0x20 (as
  `club.teams_begin/end`), the men's/women's byte at +0xB9 (as `club.is_women`; 251 of each), and a pointer to the
  `NATION@db` at +0x170 (all 502 lead to a nation, each nation twice). Its own unique id is not the nation's.
- `NATIONAL_TEAM@db` (3,586 objects): one national team, **with the same layout as a club `TEAM`**: type byte +0x28,
  owner +0x30 (the container), squad +0x38/+0x40, competition +0x50, captain +0x88, vice captain +0x90, reputation
  +0xA8. So the scan reads it with the `team` section of the layout.
- `INTERNATIONAL_PLAYER_DATA@db` (8,710): dates of debut and first goal (Kane: 2015-03-27, his real debut), reached from player + 0x120; not read. Caps and goals themselves are two u16 on the person (person + 0x134, + 0x136), stored since schema 24.

The team has no name of its own; a display name is the nation's ("England", "England Women", "England U21").

## Team types

The type byte is the club team type code, so `app/src/lib/teamType.ts` names apply. What national teams confirm:

| Code | National reading | Evidence (scan of 2026-11-18, England) |
|---|---|---|
| 0 | Senior team | Men's: 23 players, captain Harry Kane. Women's: 23, captain Leah Williamson, in the UEFA Women's European Qualifiers Play-offs. |
| 9 | Under-23 | Women's: 23 players born 2003-2008. Men's: none named. |
| 10 | Under-21 | Men's: plays in the UEFA Under-21 Championship Qualifiers; born 2005-2009. |
| 11 | Under-19 | Men's and women's: born 2007-2010. |
| 12 | Under-18 | No squad named for England. |
| 18 | Under-20 | Men's: plays in the Under-20 Elite League; born 2007-2010. |
| 33 | Unknown | No squad named for England. Not a club team code. |

Each nation has one team of each code per gender (England: 7 men's, 7 women's). A team with no squad has not been
named by the game yet.

## In the database (schema version 12, `db/migrations/012_national_teams.sql`)

- `national_team`: nation, `is_women`, `team_type`, reputation, competition, captain and vice captain.
- `national_squad`: who is in each squad, in the game's order (`position`).

Both are current state, replaced on every scan like `team`. A national squad is not a contract: a player's club
contract is untouched.

## Checked

- The first live scan (FM27 27.1, save "Test G - PSG", 2026-07-20) read 3,586 national teams from 502 containers,
  0 without a nation, 0 unreadable, and every squad entry was a player the scan read. England's two captains and two
  competitions are the ones above.
- Not checked against the game's screens: the squads themselves, which gender byte is which beyond England's
  captains, and the reputation values.

## Tools (`fm-cli`, read-only)

- `diagnose`: lists every class with NATION in the name, and the club objects that fail the shape check.
- `probe --class '<rtti>' [--nth N --count K]`: dump instances of any game class.
- `probe --class '<rtti>' --count-at <offsets>[@8]`: count one field's values over every instance; `0x170>0xC`
  follows a pointer.
- `probe --national-squad <nation id> [--team-type <word>]`: the squad of one national team, by name.

## World ranking: not found (2026-11-18)

Searched on FM27 27.1 and not found anywhere the tools can see:

- No field of `NATION` (0x200 bytes) or `NATIONAL_TEAM` (0x108) behaves like a ranking (1..260 or 0..259, mostly distinct,
  falling as the senior team's reputation rises), nor like ranking points (u16, u32, f32, rising with reputation),
  nor does any object one pointer away from them (14 nation pointer slots, team +0xA0).
- No list of nation, national team or container pointers in memory is in ranking order: every long run (the longest
  3,084) is in id order, i.e. the game's own tables.
- Near misses, all ruled out: national team +0xC4 (u32 multiples of 242, ties; looks like a squad strength: France
  and Spain 163 x 242, then Brazil, England, Germany); nation +0x1A4 (Spain 44,143, Brazil 37,554; too large for
  points); `RANKING_RECORD` (1,832 small value-and-date records, probably best and worst rankings, not the table).
- `FIFA_RANKING_SORT_HELPER` exists, so the game sorts by something when it needs the ranking; it may compute
  it from match results when asked. Not followed further.

## National team staff (scanned since schema version 13, 2026-11-18)

National jobs are contracts that the person object does not point to (`person.contract` is a person's club job;
Thomas Tuchel has none). They are found from the contract classes themselves: `FULL_CONTRACT` (482 name a national
team) and `BASIC_CONTRACT` (1,494). In both: +0x8 the person (slot), +0x10 the team the job is with, +0x18 the
nation's senior team (the same for every job of the nation), +0x26 the job code (the club contract codes: 16 head
coach, 20 assistant manager, 2 coach, 34 scout, ...). Checked on England: senior team Thomas Tuchel (16) and Anthony
Barry (20); U21 Lee Carsley (16); U20 Darren Moore; U19 Ben Futcher; the women's teams have their own. Some are
players (Conor Coady, a coach of the U21s). Also: `team.manager` (+0x80) on a national team is its head coach (England:
Tuchel), and +0x78 its stadium.

`fm-cli probe --national-staff <nation id>` lists a nation's staff this way. The scan reads them the same way (layout:
`contract.person`, class_names `full_contract` and `basic_contract`; all unverified) into `national_staff` (schema
version 13). First live scan: 1,976 jobs, every person one the scan read; England's head coaches match the game
(Tuchel, Carsley, Futcher, Moore; Sarina Wiegman for the women). In the app: the Staff tab of a nation's drawer (by job,
head coach first; players who coach are marked), the head coach in its header, and a National team job line in staff
and player profiles that opens the nation.

## Still to do


1. International filters in the panel and search box (see `docs/backlog.md`).
2. ~~Players' caps and goals~~: built 2026-12-03 (schema 24; `person.intl_caps`, `intl_goals`).
