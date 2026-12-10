# A value for players who are not for sale

The game gives no value to a player whose club has made him not for sale: its value field (`player.guide_value`,
player + 0x234) holds the "Not For Sale" marker, 300,000,000, and FM shows "Not For Sale" instead of a range. Since
schema version 37 (2026-12-10) every scan gives these players a figure in `player.value`, so they show one and count
in value filters, sorting and squad totals:

1. **The last value the game gave him** earlier in the same save (the newest `person_snapshot` row with a value), if
   it is no more than a year old in game time. Its in-game date is stored in `player.value_as_of`. This is the game's
   own number, just older.
2. **Otherwise the app's estimate** (`value_as_of` NULL), from `models/fm27-value.json`, corrected by his club (see
   "The club correction").

Either way `player.value_is_estimate` is 1. The history (`person_snapshot`) and the Squad screen's development
figures keep only the game's own values. In the app an estimate is shown as a range, from the estimate divided by a
factor to the estimate times it, as FM shows its own values. The factor follows ability, since the estimate is closer
for better players (`rangeFactor`; "How good it is"): x1.6 below CA 100, x1.5 from 100 to 174, x1.4 from 175. Lamine
Yamal (Man Utd save, September 2026, CA 180) shows as `NFS €167–327M` in the Players list, "Not for sale €167M – €327M
estimate" in the profile and "Not for sale · €167M – €327M" in Compare; the tooltip names the best guess, €234M (the
middle, which the list sorts by). The last value the game gave stays one figure: "Not for sale £86.6M last, Jul 2030"
(`app/src/lib/valueEstimate.ts`). Code: `crates/fm-store/src/value.rs`, run by every scan after the club statistics
(`write.rs`, phase "value estimates", about 0.5 s).

## Not stored anywhere else (checked 2026-12-10)

Before estimating, the game's memory was searched for a hidden value (FM27 27.2, the Aveley save at 2030-09-01,
read-only `fm-cli probe` dumps): the first 1,536 bytes of every player object (player and person parts, 213,000
players) and every player's `FULL_CONTRACT` (190,000). For 60,000 players with a value, no other 4-byte field tracks
it: the best correlation of log values is 0.46 in the player object and 0.73 in the contract (wage and bonus
figures, + 0x20 is the weekly wage), and none equals the value. For the 1,838 not-for-sale players those fields hold
ordinary wage-sized numbers. So the game most likely works the value out when needed and keeps only the marker while
he is not for sale. An external tool showing a range for such a player (Bonmatí, `docs/verification.md`) must work it
out itself.

FMSuperScout (MIT, github.com/mavarobli/FMSuperScout) does: it reads the same field (+0x234) and, for the marker,
shows its own estimate (`estValueCalc` in `app/app.js`, `docs/value-model.md` there): ln(value) = 10.96 + 0.997 x
world reputation / 1000 (flattened above 7,500) - 0.069 x age - 0.041 x PA headroom (21 and under; half at 22-24) +
0.507 x ln(contract months), x0.7 with four months or less left, shown with a +-35% band (+-50% at 20 and under), fitted
on 43 players. It also reads + 0x238 as an asking price; a dump of every player on 2026-12-10 found it empty for all
2,572 not-for-sale players and set for 1 of 116,700 valued ones. Its formula, applied to the Aveley save's valued
players, is off by a median x5.4 (x3.4 for CA 140+, x26 for women, x9.6 for first-team players 31+; mostly too high),
against x1.58 for this model before the club correction.

## Who is not for sale (Aveley save, 2026-12-10)

Almost all of them (2,553 of 2,556 at a club) are aged 31 or more, in their club's top ten by CA, in the first team,
with at least a year left on their contract, at a club whose first team's reputation is above about 2,000. In that
group 77% are not for sale; at 30 years old it is 0 of 1,921 (the line is the 31st birthday), from 11th best down
about 2%, under a year left none. CA, wage, games and contract length do not separate the rest. Nothing about the
club's chairperson, owner, directors or head coach does either (400 attributes and personality values, the strongest
r = 0.13, and no pattern): 143 clubs make every such player not for sale and 18 none. The three under 30 (Lamine
Yamal, Yan Diomandé, one other) look like the club's own call: FM shows Diomandé's squad status, Star Player, beside
"Not for Sale". Squad status is not read by the app; it may explain the remaining 23%.

## FM's value ranges (checked 2026-12-10)

FM shows a range, not the value. For 28 players read in the game the same in-game day as a scan, the stored value
lay inside the range every time, often at one end (Haaland EUR 264M-287M, value EUR 263.7M; Musiala EUR 126M-164M,
value EUR 163.5M). Transfer-listed players show one figure, exactly the stored value (Beifus EUR 90K, Chema Andrés EUR
7.6M), and players the club has not scouted show "Unknown". The width follows how well the user's club knows the
player: 1.1-1.4 (top over bottom) for well-known players, about 10 where FM says "Scouting Required", 6-14 for the
user's own Aveley players. How well the club knows him is not read, and where the value sits in the range looks
arbitrary, so FM's range cannot be reproduced; the app shows the value itself. The readings (stored value at the
game's rate 1.1641, and the range FM showed) are in `research/value/fm-ranges-2026-12-10.csv`.

## The model

Gradient-boosted regression trees on ln(value in pounds): 300 trees of depth 5, learning rate 0.1, at least 40
players a leaf, split points from 256 quantile bins (with 64, the top bin of CA and of reputation held everyone from
about CA 150 up, so the trees could not tell a CA 155 player from a CA 195 one). Fitted by `research/value/fit.js` on every player the game gives a
value (116,699 in the Aveley save; not-for-sale players are left out). Inputs (a missing one is -1):

- ability: CA, PA;
- the person: age, women's football, international caps, morale, best position (in eight groups);
- reputation: world, current, home;
- contract: weekly wage, years left, transfer listed, on loan, team type (first team, reserves, youth);
- club and league: team reputation, league reputation, the club's reputation level, professional status, first-team
  average CA, balance and transfer budget (both known only for the ~900 clubs in the leagues the save runs);
- recent games: this season's and last season's appearances, minutes, goals, assists and average rating, and last
  season's player-of-the-match awards.

The strongest inputs (splits used): league reputation, age, the club's first-team average CA, club balance, PA,
team reputation and wage. Performance (added after the first fit) helps most for the best players.

## The very best players

Even with finer bins the trees fall short at the very top, where there are only a handful of men to learn from:
predicted for clubs left out of the fit, men of CA 170-179 came out x1.16 below the game, 180-189 x1.48 and 190+
x1.81 (a CA 195 Lamine Yamal at 23 was estimated at €188M while the game valued CA 185-194 players at €230-310M). So a
man above CA 165 adds 0.0227 per point to ln(value) (`top` in the model file: x1.57 at CA 185, x1.98 at 195),
fitted by least squares on those cross-fitted gaps (each half of the clubs predicted by trees fitted on the other half;
the one slope is fitted on all of them, so the held-out figures below are very slightly flattering for men at 165+).
Women show no such gap (the same term put women of CA 170+ x1.3 too high), so it is men only. Held out: men of CA 180+
from a median miss of x1.54 to x1.17, 170-179 from x1.18 (all too low) to x1.26 (centred).

An estimate is also never above the most the game values anyone in the scan (£267M in the Aveley save): beyond that the
model would be guessing. In the Aveley save that caps Lamine Yamal (CA 195, 23) at £267M, about €311M; without the cap
he would be about €367M.

## The club correction

The model misses by club: the game values one club's players consistently above or below what the inputs suggest.
So the estimate is moved by the club: the median, over the club's first-team players the game does value, of
ln(game value) - ln(model), times n / (n + 2) for n such players (`CLUB_SHRINK`; 1, 2, 5 and 10 were tried, and
all the club's teams, or only players of similar CA, did no better). Typical move x1.27; 1,984 of 2,040 estimates have one.

## How good it is

FM's values are noisy: players alike in everything read can differ many times over (two DMs of CA 171-172 at 33:
£0.35M and £86.6M). Three checks, all on the Aveley save:

| Check | Players | Median error | Within ×1.5 | Within ×2 |
| --- | --- | --- | --- | --- |
| Players at clubs left out of the fit (fit on half the clubs) | 58,201 | ×1.55 | 47% | 69% |
| ... CA 110-139 | 7,005 | ×1.42 | 56% | 79% |
| ... CA 140-169 | 704 | ×1.31 | 68% | 86% |
| ... CA 170-200 | 56 | ×1.23 | 80% | 96% |
| ... club-corrected (each player left out of his own club's figure) | 58,201 | ×1.36 | 61% | 82% |
| First-team players 29+ at held-out clubs (like the not-for-sale ones) | 8,503 | ×1.52 | 49% | 72% |
| ... club-corrected | 8,503 | ×1.28 | 70% | 89% |
| Not for sale now, against the last value the game gave earlier in the save | 532 | ×1.66 | 43% | 64% |
| ... club-corrected, as the app does it | 532 | ×1.48 | 52% | 71% |

(Before the finer bins and the top correction: ×1.58, ×1.48, ×1.35, ×1.43, ×1.37, ×1.58, ×1.31, ×1.71, ×1.47.)

The not-for-sale rows are the honest ones for the players the estimate is for, but those values are up to a year old
and have moved since, so they overstate the error. The range the app shows is the factor that holds two in three
club-corrected first-team players at held-out clubs, by ability (`fit.js`, "range width by ability"):

| CA | Players | Median bias | Two in three within |
| --- | --- | --- | --- |
| 0-99 | 29,729 | ×1.00 | ×1.57 |
| 100-129 | 10,862 | ×1.00 | ×1.50 |
| 130-149 | 1,344 | ×0.99 | ×1.53 |
| 150-164 | 245 | ×0.96 | ×1.47 |
| 165-174 | 52 | ×1.01 | ×1.52 |
| 175-200 | 33 | ×1.01 | ×1.40 |

So x1.6 below CA 100, x1.5 to 174 and x1.4 from 175 ("about two in three", as the tooltip says). The first version
used x1.6 for everyone, which made the best players' ranges wider than their estimates need. Not-for-sale players as a group are worth about 25% less than the model says, but a
correction fitted on half of them did not help the other half (median ×1.78 before, ×1.79 after), so none is applied.
Deeper or more trees (depth 7, 500 trees) reached ×1.54 on the held-out clubs at six times the file size; not used.

Women's football: the game values even the best women players at £1-2M (Olivia Smith, CA 194, £2.15M), and the
estimate follows (Bonmatí, CA 188: £1.5M).

## Checks in the code

- `crates/fm-store/tests/value.rs`: the Rust trees give the research script's numbers for twelve players
  (`tests/data/value-golden.json`); a scan fills the estimate, prefers the last value the game gave (no older than a
  year), leaves everyone else unmarked and the history clean; one club-mate valued 64 times higher moves the estimate
  4 times (64^(1/3)); an estimate is never above the game's top value in the scan; a version 36 database gains the
  column. `value::tests::the_club_correction_is_the_shrunk_median_gap` checks the club correction itself and
  `value::tests::the_top_correction_lifts_only_the_best_men` the top correction.
- `value::tests::split_points_parse_exactly`: serde_json's `float_roundtrip` is on in `fm-store`, so split points
  parse exactly as written. Without it 19 players whose contract length lay exactly on a split point took the other
  branch (a 2-4% difference).
- End to end (2026-12-10): `fm-cli scan` of the running game into a copy, then the research script's model and club
  correction on the same database: 2,572 not-for-sale players, 532 given their last value, 2,040 estimated (1,984
  corrected by their club), every estimate equal to the script's to the pound, no other player marked. After the top
  correction (2026-12-10, the Man Utd save at 2026-09-13): 1,207 not-for-sale players, every one with a figure, the
  highest estimate £200.8M (under the game's top value).

## Refitting

After a game version changes how values work, or to use more saves:

```
node --experimental-sqlite --no-warnings --max-old-space-size=8192 research/value/fit.js <scan.db> models/fm27-value.json crates/fm-store/tests/data/value-golden.json
cargo test -p fm-store --test value
```

The input list is in both `research/value/fit.js` (`FEATS`, `SQL`) and `crates/fm-store/src/value.rs` (`FEATURES`,
`FEATURE_SQL`); change them together.
