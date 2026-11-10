# What has been checked against the game

FM27, `game_plugin.dll` 27.0.0.0, layout `fm27-27.0`, one save ("G Infamous", Aveley). Checked on 2026-11-10.
The layout files carry the same status field by field (`verified`, `unverified_keys`, `_note`); this page is the summary.

**Verified** means a value read by the scanner was compared with what FM shows and matched.
**Consistent** means the data agrees with the game or with itself at scale, but no screen shows the exact value.
**Unverified** means stored, but not yet checked.

## Recognition

| What | Status | Evidence |
| --- | --- | --- |
| Players, staff, human managers, clubs, teams | Verified | Matched by RTTI type name (`ACTUAL_PLAYER@db`, `ACTUAL_NON_PLAYER@db`, `HUMAN_NON_PLAYER@db`, `CLUB@db`, `TEAM@db`); the layout's class offsets agree with the game for all of them. |
| Club, team, competition links | Consistent | 204,003 of 217,617 players resolve contract → team → club → competition; no pointer failed the RTTI class check. |

## Players

| Fields | Status | Evidence |
| --- | --- | --- |
| Name, nation, birth date, height, positions, attributes | Verified | `fm-cli players`, default sample of 20, compared with FM by the user ("Verified. Matches."). |
| Nation name and code | Verified | Nation object probed (France/FRA, Norway/NOR); FM27 layout corrects fm26's labels. |
| Gender | Consistent | Female bit; 42,769 female, 174,848 male; known players come out right. |
| CA, PA | Consistent | Hidden in the game; always 1-200; top players are the expected ones. |
| Value (`guide_value`) | Consistent, unverified | Mbappé and Stretton fall inside the value ranges FM shows. 300,000,000 means "Not For Sale" (José Miguel Rojas). FM shows only ranges. |
| Not for sale | Verified | From the value marker; the contract's own flag bit is never set in FM27. |
| Morale | Unverified | Stored; always 0-20. |
| Personality | Partly | Adaptability verified (James Sharman, 16). The other seven are hidden in the game. |

## Contracts

| Fields | Status | Evidence |
| --- | --- | --- |
| Club, division | Verified | James Sharman (Manchester City); players checked in `fm-cli players`. |
| Weekly wage | Verified | Whole pounds: MacKenzie Stretton 945 shows as £950 (and €1.1k, $1.3k) after switching the game's currency. |
| Expiry | Verified | James Sharman, 30 Jun 2031. Expiry 1900-01-02 is the game's "none" and is stored as empty. |
| Squad number | Consistent | 255 is "none" and is stored as empty. |
| Transfer listed, listed by request, release clause | Consistent | 1,803 / 315 / 8,402 players; spot checks plausible (Doku, Ferran Torres listed). |
| Job type | Consistent | Each code lines up with one preferred job at 90-100% (14 Scout, 12 and 50 Physio, 34 goalkeeping coach, ...). Names are inferred. |

## Staff

| Fields | Status | Evidence |
| --- | --- | --- |
| Every attribute FM shows (coaching, goalkeeping, mental, knowledge, scouting, medical) | Verified | James Sharman's profile, four tabs of screenshots, all match. FM's single "Goalkeeping" rating is `gk_shot_stopping`. |
| CA, PA, reputation | Consistent | Hidden or not shown as numbers. |
| Preferred job | Consistent | Highest entry matches the role (Sharman: Scout); matches contract job types. |
| Hidden attributes: `gk_handling`, `gk_distribution`, `dirtiness_allowance`, `eccentricity`, `versatility`, and the 23 tactical, chairman and non-tactical ones | Unverified | Not shown in the game. Every stored byte is in range across all 121,718 staff. |

## Not decoded yet

- In-game date, so a rewound save is not detected and `scan.game_date` is empty.
- Loan club, second nation, club and competition nation, nation EU membership.
- Staff tactical style, preferred formations, coaching qualification.

## Known gaps in a full scan

- 922 contracts point to a team whose club is not collected; they are stored without a club.
- 107 competitions have no readable name; their teams are stored without a division.
- 482 club-class objects fail the shape check (no teams or no plausible name).
- 99,003 players store a value of 0 (mostly low ability); what FM shows for them is not checked.

## Still to do

- Milestone 1's formal 20-player spot-check of the stored data, in the verification view of the milestone 2 UI.
- Until then, scan history (`person_snapshot`) is provisional. Delete `fm-companion.db` once the check is done.

## After a game patch

1. `fm-cli diagnose`: the layout match, class names and class offsets (a mismatch is reported as a PROBLEM).
2. `fm-cli scan`: watch the counts of unreadable people, unplaced contracts and nameless competitions.
3. `fm-cli players` and `fm-cli staff`: compare a few profiles with the game.
4. `fm-cli probe --uid <n>` to find a field that has moved.
