# Role ratings research

Scripts and data behind `roles/fm27.json`'s `scoring` block and `fm-store::roles`. The method and results are in
`docs/research.md`; what is open is in `docs/backlog.md`. Moved here from a session scratch folder on 2026-11-14.

Run the Node scripts with `node --experimental-sqlite --no-warnings <script>`. They open scan databases read-only.
The two scans the in-possession fit used are not in the repo (343 MB and 666 MB): point `DB_LIVERPOOL` and
`DB_AVELEY` at them. Role orders only make sense against a scan taken from the same save at the same time.

## Data

| File | What |
|---|---|
| `role-orders-liverpool.json`, `-2`, `-3`, `-gk` | Role lists in the game's order (with stars) per player and position, transcribed from FM27 screenshots of the Liverpool save, 2026-11-13. 181 lists. |
| `ip-highlights.txt`, `pos-highlights.txt` | `read-highlights.ps1` output for the in-possession role screenshots (37 outfield roles) and the per-position shots. |
| `oop-orders.txt`, `role-orders-oop.json` | Out-of-possession role lists in the game's order, 80 lists from 33 Liverpool players (2026-11-14); the JSON is written by `oop-fit.js`. Scan: `fm-oop.db`, taken at the same moment, outside the repo. |
| `oop-orders-arsenal.txt` | 84 out-of-possession role lists from 21 Arsenal players, same save and moment (2026-11-15, in-game 2026-07-14), captured by Claude Code driving the game window. Never used for fitting: the held-out check. Scan: `fm-oop2.db`; raw attributes: `raw-2026-07-14.csv` (both outside the repo). |
| `oop-highlights.txt` | `read-highlights.ps1` output for the 39 out-of-possession roles (FM27, 2026-11-14). `apply-oop.js` turns it into the roles file. |
| `genie-scout-default-weights.json` | Genie Scout's default rating coefficients, per position (eleven tabs, Winger included), transcribed by hand from screenshots of its "Edit Player Rating Coefficients" dialog, 2026-11-13. Reference only: nothing uses it, and how Genie Scout combines the numbers is not confirmed. Moved here from the unmerged branch `ccr-cd1bc86e-rzieq3` on 2026-11-18. |
| `sio.json` | The sortitoutsi "FM26: Important Attributes for Every Role" page, parsed by `parse-sio.js`. The source of the 28 out-of-possession roles' key attributes. |

## Scripts

| Script | What |
|---|---|
| `read-highlights.ps1` | Reads key and preferable attributes from a 2560x1392 FM27 profile screenshot by the colour of each attribute row's bar. `-Gk` for the goalkeeper grid. Reads the out-of-possession pink and violet too (checked on 39 real screenshots, 2026-11-14). The goalkeeper grid is searched 18 px either side because the profile's columns sit about 13 px further left than in the earlier shots. |
| `capture-role.ps1` | One call per role: saves the game monitor at full size and prints the highlighted attributes. Used with the profile open on the Out of Possession tab, one click per role. `capture-screen.ps1` and `capture-watch.ps1` are its building blocks. |
| `oop-fit.js` | Tests out-of-possession scoring rules against `oop-orders.txt` (`DB_OOP` = the scan): the in-possession formula, key only, weights, `moves_to` with half-and-half checks. Results in `docs/roles-oop.md`. |
| `oop-prior.js` | Leave-one-player-out tests on the Liverpool lists: a fixed role order, offsets per role and per role type. |
| `oop-unnecessary.js` | Searches "unnecessary" penalties for the DC and GK roles, held out (`POS`, `W` set the positions and weight). |
| `oop-arsenal-test.js` | Fits each rule on Liverpool (`DB_OOP`) and scores it on Arsenal (`DB_OOP2`); `RAW` = a raw-attribute CSV repeats it on 0-100 values. The result that parked out-of-possession roles. |
| `apply-oop.js` | Replaces the out-of-possession roles in `roles/fm27.json` with `oop-highlights.txt`, with the role lists seen at each position. |
| `merge-roles.js` | Merges screenshot readings into `roles/fm27.json`. |
| `score-from-file.js` | Scores every collected list using only `roles/fm27.json` and reports Kendall tau. The check to run after changing the roles file (expect 0.834 Liverpool, 0.800 Aveley). |
| `order-test.js` | Earlier formula tests; holds the 35 Aveley cases as `CASES` (held out, never fitted). |
| `fit5.js`, `dest-fit.js`, `gk-fit.js`, `score-boost.js`, `foot-test.js` | The fitting experiments: per-role offsets, `moves_to`, goalkeeper unnecessary attributes, pace boost, foot. Their outcomes are in `docs/backlog.md` (decided against). |
| `apply-scoring.js` | Writes a fitted scoring block into `roles/fm27.json`. |
| `make-roles-golden.js` | Regenerates `crates/fm-store/tests/fixtures/roles_golden.json`. |
| `orders2.js`, `liverpool-test.js`, `role-fit.js` | Print a list file against a scan; score every player for every role. |
