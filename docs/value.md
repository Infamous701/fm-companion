# A value for players who are not for sale

The game gives no value to a player whose club has made him not for sale: its value field (`player.guide_value`,
player + 0x234) holds the "Not For Sale" marker, 300,000,000, and FM shows "Not For Sale" instead of a range. Since
schema version 37 (2026-12-10) every scan gives these players a figure in `player.value`, so they show one and count
in value filters, sorting and squad totals: the app's estimate, from `models/fm27-value.json`, corrected by his club
(see "The club correction"). `player.value_is_estimate` is then 1.

Until 2026-12-11 a scan first used the last value the game gave him earlier in the save (no more than a year old,
dated in `player.value_as_of`) and estimated only the rest. That was dropped at the user's request: a not-for-sale
player always gets the estimate, and `value_as_of` (kept in the schema) is only ever cleared.

The history (`person_snapshot`) and the Squad screen's development figures keep only the game's own values. The app
shows the same figure on every screen (`components/PlayerValue.tsx`, `app/src/lib/valueEstimate.ts`): "NFS" and the
estimate after a "~", the figure in italics with a dotted underline, e.g. Lamine Yamal (Man Utd save, December 2026, CA 180, 19) `NFS ~€254.6M` in the Players list,
Squad Depth, transfer targets, Similar players and the Versus ladder, `NFS ~€254.6M estimate` in the profile and
`NFS ~€254.6M` in Compare. Its tooltip gives the range, from the estimate divided by a factor to the estimate times it,
as FM shows its own values: x1.6 below CA 100, x1.5 from 100, where the estimate is a little closer (`rangeFactor`;
"How good it is"): "Not for sale: FM shows no value for him. This is the app's estimate: likely €169.7M – €381.9M."
The lists that do not read `value_is_estimate` with their rows (Squad Depth, transfer targets, Similar players, the
Versus ladder) take it from one lookup of the not-for-sale players (`value::ValueMarks`). The profile no longer marks Value "unverified" (2026-12-11): FM shows only
ranges, and the figure's tooltip already says what it is. Code: `crates/fm-store/src/value.rs`, run by every scan after the club statistics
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
about CA 150 up, so the trees could not tell a CA 155 player from a CA 195 one). Fitted by `research/value/fit.js` on
every player the game gives a value in three saves (not-for-sale players are left out): 116,699 in the Aveley save
(2030-09-01, deep into a career), 36,455 in the Man Utd save (2026-09-13, near the start) and 49,644 in an
unemployed-manager save ten years on (2036-07-20). Inputs (a missing one is
-1):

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
man above CA 165 adds 0.0218 per point to ln(value) (`top` in the model file: x1.55 at CA 185, x1.92 at 195; 0.0227
when fitted on the Aveley save alone, 0.0248 on two saves),
fitted by least squares on those cross-fitted gaps (each half of the clubs predicted by trees fitted on the other half;
the one slope is fitted on all of them, so the held-out figures below are very slightly flattering for men at 165+).
Women show no such gap (the same term put women of CA 170+ x1.3 too high), so it is men only. Held out, three saves:
men of CA 180+ from a median miss of x1.55 to x1.21.

Near the top the estimate is trimmed, with no cap (`top_trim`, 2026-12-11): from half the most the game values
anyone in the scan (`TRIM_KNEE`), the part of an estimate above that knee grows at 70% of the model's rate
(`TRIM_SLOPE`). Below the knee nothing changes; above it the order is kept, and a not-for-sale player the model rates
far above everyone the game values is still shown above them. In the 2036 save (top €324M, knee €162M): Bryan Peiffer
(CA 200, PA 200, 23) €431M -> €350M (€233–525M), Max Dowman (CA 195, 27) €368M -> €306M, Yan Diomandé €292M -> €253M,
Jerri €233M -> €212M; in the Man Utd save (top €315M) Lamine Yamal €298M -> €256M.

The trim was fitted on the men the game does value at clubs held out of the fit, club-corrected, leaving out the five
at the game's ceiling (a value within 5% of the save's top: the game might be holding them down). By the model's
estimate as a share of the save's top value, the game's value over the model's is x0.92-0.97 from 20% to 50% (812
men), x0.96-0.98 from 50% to 75% (73) and x0.81 from 75% to 90% (10): the model runs a little high for good players
and more so near the top. On the 83 men estimated above half the top, knees of 50%, 60%, 75% and 90% and slopes of
0.4-1.2 were tried; only a knee at 50% with a slope of 0.7 leaves no bias (x1.01; untrimmed x0.93), with a median
miss of x1.23 (untrimmed x1.26). Above a knee at 75% there are too few men to fit any slope. Four of the five ceiling
players are valued well above the model (€311M against €197M, €324M against €238M; only Yamal in the 2036 save, €324M
against €347M, is below), so the top value is not used as an anchor and nothing is capped at it.

What was weighed before: the game's top values level off at €311M (Aveley), €315M (Man Utd, Pau Cubarsí) and €324M (2036),
whatever the CA (CA 192-196 men of 28-30 are valued at €218-264M), and in the 2036 save two quite different players
sit at almost the same top figure (Yamal, CA 195, 29, world reputation 10,000, and Fred Osman, CA 192, 25; €324M each,
the next €272M), which looks like a ceiling. Peiffer and Dowman beat them on ability and age but not on reputation.
The top correction, a straight line in CA fitted on few players, is what carries them past it. Earlier on 2026-12-11
the estimate was capped: first hard at the top value (Peiffer and Dowman tied at €324M), then a soft cap easing it toward
the top value from 75% of it (Peiffer €316M, Dowman €307M). Tested on the game-valued men at held-out clubs (each
save's cap without the player himself), no cap, a hard cap and soft caps with the knee at 50-90% score the same
(median x1.26 for the 88 men estimated above half the cap, x1.20 for the 21 above 70%): only one of some 200,000 valued
players is estimated above the top value (Yamal in the 2036 save, €347M, the game €324M, 7% high). So the cap matters
only for not-for-sale stars, which no game value can check. Then no cap at all, the user's choice (Peiffer €431M,
Dowman €368M), which left the stars far above anything the game shows; the trim replaced it.

## More than one save

Fitted on the Aveley save alone, the model carried that save's habits into others. On the Man Utd save (clubs left out
of the fit, club-corrected) it was off by a typical x1.59 against x1.36 on Aveley, with first-team men 29+ x1.63, and
it put the 19-year-olds there far too low: Pau Cubarsí (CA 167, PA 185) £137M where the game says £271M, Lamine Yamal
£201M (€234M). Fitted on both saves, the Man Utd figures came down to x1.29 overall and x1.24 for first-team players
29+, Aveley stayed at x1.35, and Yamal rose to £236M (€275M; the trees give £285M, and Barcelona's correction, from
team-mates the game values below the model, takes it down).

The third save was first used as a test: the two-save model, on a save it had never seen, ten in-game years later, was
off by a typical x1.37 club-corrected (x1.34 on the clubs held out of the saves it was fitted on), x1.31 for
first-team players 29+, and its x1.5 range held two in three in every band from CA 100 to 174. Only the very top
differed: CA 175+ came out x1.2 too high there, against x1.08 too low in the other two. Fitted on all three, the
overall figures stay (x1.34; x1.36 / x1.29 / x1.35 per save), young stars improve (below), and Yamal rises to £256M
(€298M, shown as €199–447M); not-for-sale estimates move by a typical x1.15.

Young stars stay the weakest point: men of 21 and under with CA 150+ are off by a typical x1.37 on three saves (34
players; x1.53 on two, where the saves disagreed on which way: x1.2 too high for Aveley's, x1.2 too low for Man
Utd's), so no correction for them is applied. A grouped correction per save (sex x age x CA, from the scan's own valued
players, like the club correction) was tried on the Aveley-only model: it helped overall (x1.55 to x1.48 on Man Utd)
but not the young stars, and fitting on more saves did more, so it is not used. More saves are the way to improve
both.

`fit.js --export <rows.json> <scan.db>` keeps a save's rows (with each not-for-sale player's last value from the game
in that save) so they can be fitted on after the database has moved to another save; the files live in
`research/value/rows/` (git-ignored, about 100 MB for a large save). Kept: `aveley-2030-09-01.json`,
`manutd-2026-09-13.json`, `unemployed-2036-07-20.json` (scanned on one date only, so it has no earlier values for its
not-for-sale players).

## The club correction

The model misses by club: the game values one club's players consistently above or below what the inputs suggest.
So the estimate is moved by the club: the median, over the club's first-team players the game does value, of
ln(game value) - ln(model), times n / (n + 2) for n such players (`CLUB_SHRINK`; 1, 2, 5 and 10 were tried, and
all the club's teams, or only players of similar CA, did no better). Typical move x1.27; 1,984 of 2,040 estimates have one.

## How good it is

FM's values are noisy: players alike in everything read can differ many times over (two DMs of CA 171-172 at 33:
£0.35M and £86.6M). Three checks, on the three saves together (held out by club in each):

| Check | Players | Median error | Within ×1.5 | Within ×2 |
| --- | --- | --- | --- | --- |
| Players at clubs left out of the fit (fit on half the clubs) | 100,647 | ×1.48 | 51% | 73% |
| ... CA 110-139 | 16,187 | ×1.39 | 59% | 81% |
| ... CA 140-169 | 2,045 | ×1.27 | 74% | 92% |
| ... CA 170-200 | 143 | ×1.29 | 77% | 97% |
| ... club-corrected (each player left out of his own club's figure) | 100,647 | ×1.34 | 63% | 83% |
| ... Aveley / Man Utd / 2036 | 58,201 / 17,893 / 24,553 | ×1.36 / ×1.29 / ×1.35 | 62% / 68% / 62% | 82% / 86% / 83% |
| First-team players 29+ at held-out clubs (like the not-for-sale ones) | 16,172 | ×1.42 | 56% | 77% |
| ... club-corrected | 16,172 | ×1.28 | 71% | 90% |
| Not for sale now, against the last value the game gave earlier in the save (Aveley) | 534 | ×1.62 | 44% | 63% |
| ... club-corrected, as the app does it | 534 | ×1.42 | 56% | 72% |

(The first version, Aveley only, 64 bins, no top correction: ×1.58, ×1.48, ×1.35, ×1.43, ×1.37, -, ×1.58, ×1.31,
×1.71, ×1.47. Two saves: ×1.51, ×1.41, ×1.27, ×1.30, ×1.34, ×1.35 / ×1.29, ×1.45, ×1.27, ×1.63, ×1.42.)

The not-for-sale rows are the honest ones for the players the estimate is for, but those values are up to a year old
and have moved since, so they overstate the error. The range the app shows is the factor that holds two in three
club-corrected first-team players at held-out clubs, by ability (`fit.js`, "range width by ability"):

| CA | Players | Median bias | Two in three within |
| --- | --- | --- | --- |
| 0-99 | 44,934 | ×1.00 | ×1.56 |
| 100-129 | 22,172 | ×1.00 | ×1.50 |
| 130-149 | 3,725 | ×0.99 | ×1.46 |
| 150-164 | 715 | ×1.01 | ×1.39 |
| 165-174 | 145 | ×1.03 | ×1.38 |
| 175-200 | 83 | ×1.06 | ×1.46 |

So x1.6 below CA 100 and x1.5 from 100 (about two in three; the Players tooltip calls it "Likely worth"). The first version used x1.6 for
everyone. Not-for-sale players as a group are worth about 25% less than the model says, but a
correction fitted on half of them did not help the other half (median ×1.78 before, ×1.79 after), so none is applied.
Deeper or more trees (depth 7, 500 trees) reached ×1.54 on the held-out clubs at six times the file size; not used.

Women's football: the game values even the best women players at £1-2M (Olivia Smith, CA 194, £2.15M), and the
estimate follows (Bonmatí, CA 188: £1.5M).

## Checks in the code

- `crates/fm-store/tests/value.rs`: the Rust trees give the research script's numbers for twelve players
  (`tests/data/value-golden.json`); a scan fills the estimate, ignores a value the game gave earlier in the save,
  leaves everyone else unmarked and the history clean; one club-mate valued 64 times higher moves the estimate
  4 times (64^(1/3)); an estimate can pass the game's top value in the scan; a version 36 database gains the column.
  `value::tests::the_club_correction_is_the_shrunk_median_gap` checks the club correction itself,
  `value::tests::the_top_correction_lifts_only_the_best_men` the top correction and
  `value::tests::the_top_trim_slows_the_top_without_a_cap` the top trim.
- `value::tests::split_points_parse_exactly`: serde_json's `float_roundtrip` is on in `fm-store`, so split points
  parse exactly as written. Without it 19 players whose contract length lay exactly on a split point took the other
  branch (a 2-4% difference).
- End to end (2026-12-10): `fm-cli scan` of the running game into a copy, then the research script's model and club
  correction on the same database: 2,572 not-for-sale players, 532 given their last value, 2,040 estimated (1,984
  corrected by their club), every estimate equal to the script's to the pound, no other player marked. After the top
  correction (2026-12-10, the Man Utd save at 2026-09-13): 1,207 not-for-sale players, every one with a figure, the
  highest estimate £200.8M (under the game's top value). Fitted on both saves (same day, same save): Yamal £236M, the
highest estimate, the cap not reached. Fitted on three saves (research script, same rows): Yamal £256M (€298M), £220M (€256M) after the top trim.

## Refitting

After a game version changes how values work, or to add a save: scan the save into a copy of the database, keep its
rows, then fit on every kept save.

```
node --experimental-sqlite --no-warnings research/value/fit.js --export research/value/rows/<save>-<date>.json <scan.db>
node --experimental-sqlite --no-warnings --max-old-space-size=12288 research/value/fit.js --model models/fm27-value.json --golden crates/fm-store/tests/data/value-golden.json research/value/rows/*.json
cargo test -p fm-store --test value
```

A rows file from before a game update should be dropped if the update changed how values work.

The input list is in both `research/value/fit.js` (`FEATS`, `SQL`) and `crates/fm-store/src/value.rs` (`FEATURES`,
`FEATURE_SQL`); change them together.
