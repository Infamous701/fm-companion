# Attributes at potential

How the app estimates a player's attributes once his current ability (CA) reaches his potential ability (PA).
Researched 2026-11-13; the model is `models/fm27-potential.json`, used by `fm-store::potential` for the PA view of profiles, Compare, and Squad (updated with the 10-position FM27 CA formula and role-focused PA projection). Role PA scores (`role_pa.*`) are in the Players list; per-attribute "at PA" columns remain deferred.

## What it is, and what it is not

- **A ceiling, not a forecast.** Few players reach their PA: within four in-game years only 1-6% of each age group
  got within 2 of it. The projection answers "if he reaches his PA, what would he look like", not "what will he
  look like".
- **An estimate with a range.** Typical error is about 1.3-1.5 per attribute (1-20 scale) for young players
  who grow a lot, so show 17 as "about 16-18".
- **For young players, PA is one roll.** Only 6-16% of players aged 20 or under have the same PA in two saves
  started from the same database (82-99% from 21 up). The scan stores this save's PA, which is what the user
  wants; the same player has another PA in another save.

## Data

Two FM27 scans, matched by player uid and birth date: 59,905 players.

| Save | In-game date | Players |
|---|---|---|
| Liverpool | 2026-07-13 (start) | 111,202 |
| Aveley | 2030-06-21 (3.94 years later) | 217,617 |

Both saves start from the same database, so a real player starts both with the same attributes. They then develop
independently, so the pairs give growth patterns, not one player's actual future. Attributes are stored on the
displayed 1-20 scale (the game keeps 0-100), which adds about 1 CA of noise to step 1.

## Step 1: CA from attributes

CA is close to a linear, per-position weighted sum of the attributes: least squares per best position, tested on a
held-out fifth of the players.

- Typical error 3.9-4.5 CA (Liverpool), 77% of players within 5 CA; 2.3-3.5 in the later Aveley save.
- The weights are the game's, not the save's: weights fitted on each save correlate r 0.99+ per position, and
  Liverpool weights predict Aveley's CA almost as well as Aveley's own fit.
- Linear: making high values cost more (powers, exponentials) fits worse.
- What costs CA: the position's key attributes, decisions everywhere, the weaker foot, and competence at extra
  positions (players rated 15+ at 4+ positions carry about 5 CA more than their attributes explain).
- What costs nothing (weight about 0): consistency, important matches, injury proneness, aggression, determination,
  flair, natural fitness.

### With the raw 0-100 values

`fm-cli raw-attributes --out file.csv` writes every player's attributes as the game stores them (0-100, before
it divides by five for display), with CA, PA and the position ratings. Read from the running game; it writes no
database. Exported 2026-11-13 from both saves (Liverpool 2026-07-13: 110,762 players; Aveley 2030-07-02: 216,794).
Held-out fifth, CA minus the formula (sd):

| Formula | Liverpool | Aveley | Within 2 CA |
|---|---|---|---|
| Displayed 1-20, best position | 4.3 | 3.2 | 39-54% |
| Raw 0-100, best position | 2.8 | 2.8 | 62% |
| Raw, **max** over the position groups rated 15+ | 2.2 | 2.2 | 71% |
| Raw, max + a cost for each other group (rating - 10, if above) | **2.1** | **2.15** | 72% |

- Raw values roughly halve the error of the displayed ones.
- CA behaves like the formula at the player's most expensive position (max), not his best-rated one and not a
  blend of his positions (a blend fits no better than the best position; min is clearly worse).
- Extra positions cost CA on top. Players with one position rated 15+ fit to about 1.7; with 5 or more, about 5.
- Still not exact: about 1.7 CA remains even for one-position players, in both saves. A later save is not tighter
  than the start of one, so the remaining gap is not leftover inconsistency in the starting database: the game's
  formula is not exactly a weighted sum per position, or CA and attributes are linked with some slack.
- Not used by the projection yet: `models/fm27-potential.json` is fitted on the displayed values the database
  stores. Storing raw values would need a schema change.

## Step 2: how the game spends growth

Mean change per 10 CA gained, players under 24 who gained 10+ CA:

- Every position: strength, stamina, balance, concentration, anticipation, determination, leadership (+0.8 to +1.3).
- By position: marking for defenders and DMs, crossing for wingers, composure and off the ball for AMCs and
  strikers, concentration for defenders.
- Hardly at all: finishing (+0.4 even for strikers), the feet (0.0), teamwork, work rate; set pieces drop slightly.
- Age: 15-17 mostly physical; by 21-23 mostly mental, physical growth halves.
- Decline (29+): almost all physical (pace, acceleration, agility, stamina, strength about -1.5 per 10 CA lost),
  plus dribbling; mental attributes hold.
- Weak attributes grow most: a young player's pace grows about +5 from 5 or below, +1.7 from 9-11, about 0 from 14.

## Step 3: the projection

Per position group and attribute, a regression predicts the new value from the current value, the player's mean
attribute, age and the CA change (gain and loss separately, with interactions); then every attribute that costs CA
is shifted so the step 1 formula lands on the target. The feet stay fixed. Formula: `models/fm27-potential.json`.

Tested by predicting each held-out player's 2030 attributes from his 2026 attributes and his real 2030 CA
(mean absolute error per attribute, after rounding):

| Players | No change | Uniform growth | Average by age/position | **Model** |
|---|---|---|---|---|
| All held out (11,885) | 1.37 | 1.33 | 1.24 | **1.13** (73% within 1) |
| Under 21, gained 15+ CA, outfield (1,516) | 1.97 | 1.79 | 1.69 | **1.34** (66%) |
| Under 21, gained 15+ CA, goalkeepers (142) | 2.14 | 2.08 | 1.90 | **1.46** (62%) |
| Over 28, lost 10+ CA (933) | 1.26 | 1.48 | 0.90 | **0.92** (81%) |
| Gained 30+ CA, model fitted only on gains under 25 (344) | 2.29 | 1.87 | 2.07 | **1.44** |
| Reached PA, 15+ CA to grow, target = the 2026 PA (45) | 1.01 | 0.87 | 0.96 | **0.73** (88%) |

The row fitted only on smaller gains is the evidence that the model extrapolates to the large gains a PA
projection needs. The players who reached their PA needed a median of 18 CA; no test covers a 50-100 CA climb
directly.

### Beyond the data: the regression's range (2026-11-14)

The regression's age and gain terms are linear. Far outside the data they run away: Messi in the 2030 save
(43, CA 97, PA 200) came out with marking 3 -> 20 and positioning 3 -> 20, and flair 18 -> 10. The cause was
step 1 (the age-times-gain term alone added 18.7 to his marking), not the CA fit. So the regression is used
only inside the range it was fitted and tested on (`projection.limits` in the model file):

- at most 40 CA of change; any further change is spread by the CA fit alone, in proportion to what each
  attribute costs at his position;
- for a gain, age held to 15-24 (growth was learned from young players); a loss keeps the real age, since
  decline was learned from all ages.

Held-out accuracy is unchanged (1.13 all players, 1.34 young growers, 1.35 players who gained 30+, 0.92 older
decliners, 0.73 players who reached PA). Messi now: stamina 4 -> 15, acceleration 5 -> 15, pace 2 -> 12,
dribbling 10 -> 17, marking 3 -> 11. Spreading everything by CA cost alone (no regression) was tested too:
fine for Messi, but worse for real players (1.82 against 1.35 for young growers), since it pushes pace and
acceleration to 20 for everyone. No age gate in the app: the projection answers "his attributes if his CA
equals his PA" for any player, however unlikely that is.

### Which position the projection uses

The projection needs one position group (growth patterns and CA costs differ by position). The app uses the group of the
position of his best in-possession role (`roles/fm27.json`), falling back to his best position when no role qualifies: for
Messi that is AMC (Free Role), not AMR, where he is rated highest. Players who can play several positions price differently
at each (the game charges CA at the most expensive one); with a lot of CA to find the choice matters (Messi at 43, CA 97 to
200: as an AMC more of the CA goes into passing, first touch, finishing and decisions, as a winger into crossing and dribbling;
acceleration 17 against 15), with little to find it barely does (1-2 points).

## Limits

- **Uncertain attributes:** determination, leadership, aggression and jumping reach are off by 2-3 for young
  players who grow; they change through personality, mentoring and events. Show them as uncertain.
- **Positions are held fixed.** Learning a new position costs CA; a player who does ends a little lower than shown.
- **One pair of saves.** Rescanning the same save over time would test the model within one save.
- **The 1-20 scale** limits step 1; raw 0-100 values would need a scanner change.

## Reproducing

The scripts are in `research/potential/` (see its README). They read the two scan databases read-only.
