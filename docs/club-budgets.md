# Club budgets: findings (parked 2026-12-08)

What we know about the club budget figures the scan reads, what FM shows of them, and the parked work to put them on
the Clubs screen. Parked by the user on 2026-12-08 ("park this for future").

## What the scan reads

All from the club's finance object (`club.finance` -> `club_finance`, layout `fm27-27.0`), stored on `club`:

| Stored as | Read from | Unit | FM's name |
|---|---|---|---|
| `balance` | `club_finance.balance` | pounds | Overall Balance |
| `transfer_budget` | `club_finance.budgets` -> `club_budget.transfer_budget` (the budget record) | pounds | none found (see below) |
| `transfer_available` | `club_finance.transfer_available` (+0x7C4) | pounds | Available Budget |
| `transfer_spent` | `club_finance.transfer_spent` (+0x4CC) | pounds | Spent This Season |
| `wage_budget` | `club_finance.wage_budget` (+0x808) | pounds a week | Payroll Budget |
| `wage_payroll` | `club_finance.wage_payroll` | pounds a week | Spending Salary (user's club only) |

## Findings

### 1. Most clubs' figures are junk (found 2026-12-08)

A full scan (in-game 2030-09-01, 40,106 clubs) stored a wage budget for every club, but only 895 clubs have a budget
record: those in the leagues the save runs. For the other 39,211 the finance object's wage budget, payroll,
available and spent offsets hold other data. 33,828 clubs read 1,065,353,216 as Available, which is 0x3F800000, the
bytes of the float 1.0. Wage budgets as high as 196,542,829 a week showed for small clubs. Balance is fine for every
club.

The fix is on the parked branch (below). The scan reads those four figures only when the club has a budget record,
and the Clubs list hides values stored by older scans. **Main still stores the junk.** Nothing on main shows it,
because the Squad Overview, the Transfer targets' default limit and everything else that reads the budgets read only
the user's club, which has a budget record.

### 2. FM shows no budgets for other clubs

FM shows budget figures only for the club you manage. Man City's Club Info page says only "Rich" under Finance, and
other clubs' menus have no Finances page. So AI clubs' budgets cannot be checked on screen.

### 3. Aveley's Transfer Budget page (the user's club, 2026-12-08)

| FM's label | FM's figure | What the scan stores |
|---|---|---|
| Available Budget | €302K | `transfer_available` £259,841 = €302K: matches |
| Spent This Season | €91.49K | `transfer_spent` £78,596 = €91.49K: matches |
| Original Budget | €412K (about £353.9K) | not read |
| Available Transfer Revenue | 30% | not read |
| Next Season's Minimum Guaranteed Budget | €608K (about £522.3K) | not read |
| — | — | `transfer_budget` **0**: matches nothing on the page |

### 4. Available is not "transfer budget minus spending"

Available is FM's live figure: the season's Original Budget, less what has been spent, plus the club's share of sale
money (30% for Aveley). For Aveley: €412K − €91K ≈ €320K, against €302K shown. The €18K gap is not explained;
perhaps the board moved budget to wages.

Among the 895 clubs with a budget record, Available is above the stored `transfer_budget` for 433, equal for 119 and
below for 287. Examples, in pounds:

| Club | `transfer_budget` | Available | Spent this season |
|---|---|---|---|
| Man City | £48.9M | £389.8M | £113.7M |
| Real Madrid | £43.0M | £384.5M | £299.7M |
| PSG | £27.5M | £56.3M | £337.2M |
| Arsenal | £152.7M | £42.5M | £75.1M |
| Aveley | £0 | £259,841 | £78,596 |

### 5. What `transfer_budget` is, is unknown

It matched Liverpool's €50.4M budget only at the start of the save (2026), before anything was spent. For Aveley it is
0 against an Original Budget of €412K. It is not the Original Budget, and not Next Season's Minimum Guaranteed Budget.
It is probably an older allocation that does not stay current. The Overview's Transfer budget tile already prefers
Available when it is known (`transferBudget` in `lib/overview.ts`).

### 6. Payroll is wrong for AI clubs (known since 2026-12-05)

An AI club's `wage_payroll` is not its real payroll (Man City's is its wage budget less £500,000;
`docs/verification.md`), so the app uses it for the user's club only.

### 7. Not checked

- Wage budgets of exactly £8,000,000 a week for Man City, Real Madrid, Barcelona and PSG look like a cap.
- Wage budgets of AI clubs are plausible only: they track each English club's wage bill in every division.
- Where FM keeps the Original Budget, the 30% revenue share and next season's guaranteed budget in memory: never searched.

## The parked work

Branch `claude/club-budget-columns` (local, not pushed; commits `6be501d`, `01b18f8`), built and tested 2026-12-08:

- **Clubs screen:** Transfer available, Transfer budget, Wage budget and Payroll as columns and filters after Balance
  in the Finances group, a Finances column set, and search words `avail` / `budget`, `tbud`, `wbud`, `payroll`. Wage
  figures follow the wage period (`isWageField` in `lib/money.ts`). The tooltips say budgets exist only for clubs in
  the leagues the save runs.
- **Scan fix (finding 1):** `fm-scan` `collect.rs` reads the four figures only with a budget record. The store's
  `budgeted!` macro in `query.rs` hides older junk.
- **Tests:** a fake-memory scan test (PSV with float bytes and no budget record) and store tests for the filters,
  sorting and the hidden junk. 494 Rust and 811 front-end tests passed.
- Screenshots were taken from the live app.

The branch also edits `docs/verification.md`, `docs/backlog.md` and `CLAUDE.md`. Main got this file and the same
findings since, so expect conflicts in those docs when it is picked up.

### When it is picked up

Recommended before merging (the user had not decided):

1. **Keep Transfer available** as the transfer figure: it matches FM's Available Budget for the user's club, and it is
   what "can spend" means. Lead with it.
2. **Drop the Transfer budget column** (finding 5): it matches nothing FM shows.
3. **Drop the Payroll column** (finding 6).
4. **Keep Wage budget**, saying it is checked on the user's club only.
5. **Merge the scan fix either way**, even if no columns ship: it stops junk entering the database.
6. Optionally, find FM's Original Budget in memory (about £353.9K for Aveley at 2030-09-01; `fm-cli find-value`
   with FM running) to show it beside Available.

Then fix the tip (`club-budgets` in `lib/tips.ts`, which mentions `avail 20m-`), the `CLAUDE.md` Clubs paragraph and
the search words to match what ships.
