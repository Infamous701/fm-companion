# A value for players who are not for sale

The game gives no value to a player whose club has made him not for sale: its value field (`player.guide_value`,
player + 0x234) holds the "Not For Sale" marker, 300,000,000, and FM shows "Not For Sale" instead of a range. Since
schema version 37 (2026-12-10) every scan gives these players a figure in `player.value`, so they show one and count
in value filters, sorting and squad totals:

1. **The last value the game gave him** earlier in the same save (the newest `person_snapshot` row with a value), if
   it is no more than a year old in game time. Its in-game date is stored in `player.value_as_of`. This is the game's
   own number, just older.
2. **Otherwise the app's estimate** (`value_as_of` NULL), from `models/fm27-value.json`.

Either way `player.value_is_estimate` is 1. The history (`person_snapshot`) and the Squad screen's development
figures keep only the game's own values. In the app: the Players list shows `NFS ~£49M` (the `~` marks an estimate),
the profile "Not for sale ~£49M estimate" or "Not for sale £86.6M last, Jul 2030", Compare "Not for sale · ~£49M";
the tooltip says which it is (`app/src/lib/valueEstimate.ts`). Code: `crates/fm-store/src/value.rs`, run by every
scan after the club statistics (`write.rs`, phase "value estimates", about 0.2 s).

## Not stored anywhere else (checked 2026-12-10)

Before estimating, the game's memory was searched for a hidden value (FM27 27.2, the Aveley save at 2030-09-01,
read-only `fm-cli probe` dumps): the first 1,536 bytes of every player object (player and person parts, 213,000
players) and every player's `FULL_CONTRACT` (190,000). For 60,000 players with a value, no other 4-byte field tracks
it: the best correlation of log values is 0.46 in the player object and 0.73 in the contract (wage and bonus
figures, + 0x20 is the weekly wage), and none equals the value. For the 1,838 not-for-sale players those fields hold
ordinary wage-sized numbers. So the game most likely works the value out when needed and keeps only the marker while
he is not for sale. An external tool showing a range for such a player (Bonmatí, `docs/verification.md`) must work it
out itself.

## The model

Gradient-boosted regression trees on ln(value in pounds): 300 trees of depth 5, learning rate 0.1, at least 40
players a leaf, split points from 64 quantile bins. Fitted by `research/value/fit.js` on every player the game gives a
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

## How good it is

FM's values are noisy: players alike in everything read can differ many times over (two DMs of CA 171-172 at 33:
£0.35M and £86.6M). Three checks, all on the Aveley save:

| Check | Players | Median error | Within ×1.5 | Within ×2 |
| --- | --- | --- | --- | --- |
| Players at clubs left out of the fit (fit on half the clubs) | 58,201 | ×1.58 | 45% | 67% |
| ... CA 110-139 | 7,005 | ×1.48 | 52% | 76% |
| ... CA 140-169 | 704 | ×1.35 | 61% | 82% |
| ... CA 170-200 | 56 | ×1.43 | 55% | 79% |
| Not for sale now, against the last value the game gave earlier in the save | 532 | ×1.71 | 40% | 61% |

The last row is the honest one for the players the estimate is for, and it is generous to the model only in that those
values are up to two months old. Not-for-sale players as a group are worth about 25% less than the model says, but a
correction fitted on half of them did not help the other half (median ×1.78 before, ×1.79 after), so none is applied.
Deeper or more trees (depth 7, 500 trees) reached ×1.54 on the held-out clubs at six times the file size; not used.

Women's football: the game values even the best women players at £1-2M (Olivia Smith, CA 194, £2.15M), and the
estimate follows (Bonmatí, CA 188: £1.5M).

## Checks in the code

- `crates/fm-store/tests/value.rs`: the Rust trees give the research script's numbers for twelve players
  (`tests/data/value-golden.json`); a scan fills the estimate, prefers the last value the game gave (no older than a
  year), leaves everyone else unmarked and the history clean; a version 36 database gains the column.
- `value::tests::split_points_parse_exactly`: serde_json's `float_roundtrip` is on in `fm-store`, so split points
  parse exactly as written. Without it 19 players whose contract length lay exactly on a split point took the other
  branch (a 2-4% difference).
- End to end (2026-12-10): `fm-cli scan` of the running game into a copy, then the research script's model on the same
  database: 2,572 not-for-sale players, 532 given their last value, 2,040 estimated, every estimate equal to the
  script's to the pound, no other player marked.

## Refitting

After a game version changes how values work, or to use more saves:

```
node --experimental-sqlite --no-warnings --max-old-space-size=8192 research/value/fit.js <scan.db> models/fm27-value.json crates/fm-store/tests/data/value-golden.json
cargo test -p fm-store --test value
```

The input list is in both `research/value/fit.js` (`FEATS`, `SQL`) and `crates/fm-store/src/value.rs` (`FEATURES`,
`FEATURE_SQL`); change them together.
