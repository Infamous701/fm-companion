# Potential research scripts

Scripts behind `docs/potential.md`. Node 22+ (`node:sqlite`); every database is opened read-only.

Inputs: two `fm-cli scan` databases of FM27 saves started from the same game database, years apart in game
time. By default the scripts look for `fm-liverpool.db` (the earlier save) and `fm-companion-aveley.db` (the later
one) in the current folder; set `DB_START` and `DB_LATER` to use other files. The step 1 scripts take one database
as an argument.

```
cargo run --release -p fm-cli -- scan --db fm-liverpool.db      # with each save loaded in turn
node --experimental-sqlite --no-warnings ca-fit.js fm-liverpool.db             # step 1: CA from attributes
node --experimental-sqlite --no-warnings ca-fit2.js fm-liverpool.db            #   plus extra positions
node --experimental-sqlite --no-warnings ca-cross.js fm-liverpool.db fm-companion-aveley.db   # weights across saves
node --experimental-sqlite --no-warnings --max-old-space-size=8192 growth-1.js     # step 2: matching, CA change by age
node --experimental-sqlite --no-warnings --max-old-space-size=8192 growth-2.js     #   change per attribute
node --experimental-sqlite --no-warnings --max-old-space-size=8192 project.js      # step 3: models A-E (writes project-model.json)
node --experimental-sqlite --no-warnings --max-old-space-size=8192 project-extrap.js   # fitted on small gains, tested on large
node --experimental-sqlite --no-warnings --max-old-space-size=8192 project-check.js    # goalkeepers, players who reached PA
node --experimental-sqlite --no-warnings --max-old-space-size=8192 from-json.js    # checks models/fm27-potential.json on its own
```

`models/fm27-potential.json` was written from `project.js`'s `project-model.json` (the 4/5 fit), with the feet fixed.
Loading both databases takes about 2.5 minutes.

Raw 0-100 attributes (the "With the raw 0-100 values" section): export a CSV per save with the game running, then

```
cargo run --release -p fm-cli -- raw-attributes --out raw.csv
node --max-old-space-size=8192 ca-raw.js raw.csv      # displayed vs raw, best position
node --max-old-space-size=12288 ca-blend.js raw.csv   # blends of positions, max and min
node --max-old-space-size=12288 ca-max.js raw.csv     # max plus a cost for the other positions
```
