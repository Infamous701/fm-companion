# FM27 10-Season Growth, Staff Potential & Transfer Research

**Date:** 2026-11-21  
**Target game:** FM27 `27.1` (`game_plugin.dll` `27.1.0.0`, layout `fm27-27.1`, exact match)  
**Save:** `G Infamous - Unemployed` (Local save, unemployed manager on holiday, paused at every checkpoint for atomic reads)  
**Status:** Isolated research under `research/growth/` — zero changes to `crates/`, `app/`, `models/`, or `db/`.

---

## 1. Dataset Collected

12 spotless checkpoints spanning **10 full in-game seasons** (`2026-07-20` → `2036-07-20`), ~4.6 GB total on disk (gitignored):

- `sim-00m.db` (`2026-07-20`: 75,446 players, 41,138 staff, 32,746 clubs) + `raw-00m.csv` (0–100 raw attributes)
- `sim-06m.db` (`2027-01-20`: 75,299 players, 42,224 staff) + `raw-06m.csv`
- `sim-12m.db` → `sim-120m.db` (every July 20 from `2027` to `2036`, ending at 85,328 players / 50,987 staff) + `raw-12m.csv` → `raw-120m.csv`

Total pooled annual transitions: **747,187 player-years** (`597,068` train / `150,119` held-out test, strictly split by `person_uid % 5` so a test person is never seen in any training year).

---

## 2. How FM27 Generates & Locks PA

### Cross-Save Dynamic PA Rolls (`Test G - Liverpool` vs `Test G - PSG` in `fm-companion.db`)
| Group | Matched | Exact Same PA | Diff 1–30 | Diff 31+ | Max Diff |
|---|---:|---:|---:|---:|---:|
| **Players** | 41,196 | 27,424 (66.6%) | 13,659 (33.2%) | 113 (0.3%) | 108 |
| **Staff** | 18,242 | 13,997 (76.7%) | 3,356 (18.4%) | 889 (4.9%) | 151 |

- **Players:** 99.2% of changing PAs stay within a 30-point band (`-10` to `-1` negative PA ranges) with unchanged CA (95%). The 0.3% with 31+ diff almost always had both CA and PA rolled fresh (`CA=0, PA=0` in the pre-game database).
- **Staff:** 23.3% of staff also have dynamic PA at save creation, and 4.9% swing by 31–151 points (81% also had CA rolled).
- **Within a save:** Matching by `(person_uid, birth_date)` (filtering recycled temporary grey-player UIDs), **0 / 66,066 players (0.000%)** ever had their PA change. PA is strictly immutable once rolled.

---

## 3. Player Lifecycle, Growth Factors & Realistic Peak CA

### Observed Multi-Year Curve (players at `t=0`, headroom ≥ 5)
| Start Age | Y1 | Y2 | Y3 | Y4 | Y5 | Y7 | Y10 | Hit ≤ 5 of PA (10y) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **15–17** | `+10.8` | `+18.2` | `+22.5` | `+25.1` | `+26.8` | `+28.8` | `+28.0` | **11.5%** (4.7% ≤ 2) |
| **18–20** | `+4.8` | `+7.2` | `+8.7` | `+9.7` | `+10.1` | `+9.8` | `+8.3` | **9.5%** (4.1% ≤ 2) |
| **21–23** | `+2.2` | `+2.6` | `+3.1` | `+3.0` | `+2.7` | `+1.6` | `-4.4` | 5.6% |
| **24–26** | `-0.2` | `-1.1` | `-1.7` | `-2.3` | `-3.4` | `-8.4` | `-18.8` | 1.0% |
| **30–32** | `-4.8` | `-10.7` | `-16.0` | `-21.4` | `-22.5` | `-29.8` | — | 0.0% |

- **Observed Career Peak Age** (16–19yo at start, headroom ≥ 15, survived 9–10 yrs):
  - **Outfield (`n = 11,389`):** median **24.2** (IQR `21.8–26.3`)
  - **Goalkeepers (`n = 1,403`):** median **25.4** (IQR `23.8–26.7`) — GKs bloom slower early and peak **1.2 years later**.
- **Newgens vs Real Players** (`12m → 48m`, age 15–17, headroom ≥ 20): Year-1 newgens (`n = 7,941`) spawn at lower CA (`46.9` vs `65.3`) and larger headroom (`61.5` vs `42.4`), gaining `+27.89` vs `+19.02 CA` — closing the **exact same fraction of headroom (`45.3%` vs `44.9%`)**. One model covers both.

### What Actually Drives Maximum Player Growth (`growth_factors.rs`, 2-yr standardized regression, `n = 20,669`, `R² = 0.597`)
Controlling for all 24 variables simultaneously (contracted players aged 15–21, headroom ≥ 20):

1. **Structural:** Headroom (`+4.97 CA/SD`), Age (`-2.36`), Starting CA (`-2.08`), GK (`-1.23`).
2. **Big 3 Mentals + Work Rate:**
   - **Professionalism:** **`+3.86 CA` per +5 pts** (`+1.36/SD`) — #1 per-point driver in FM27.
   - **Ambition:** **`+2.56 CA` per +5 pts** (`+1.14/SD`).
   - **Determination:** **`+1.81 CA` per +5 pts** (`+1.52/SD`).
   - **Work Rate:** **`+0.94 CA` per +5 pts** (`+0.54/SD`) — real independent boost even after controlling for Prof/Amb/Det.
3. **Environment & Playing Time:**
   - **Training Facilities (`+1.10 CA/+5`) + Youth Facilities (`+0.98 CA/+5`)** = **`+2.08 CA` per +5 pts combined**.
   - **Playing-time readiness (`CA - club_avg_CA`: `+0.60/SD`, `in_first_team`: `+0.28/SD`)**.
   - **Club Reputation itself drops to `+0.10/SD`** once facilities and playing time are controlled.
4. **Lower League vs Top League (`league_vs_mentals.rs`, 5-yr `00m → 60m`, `n = 10,981`):**
   - An **Elite-Mental** kid (`Prof ≥ 14, Amb ≥ 12, Det ≥ 12`) in a **lower league** (`comp_rep < 4500`, avg facilities `8.2`) gains **`+36.7 CA` (62.8% of headroom)** — even those who *stay* in lower leagues all 5 years gain `+33.7 CA` (`60.8%`), outgrowing Average-Mental kids at Top-5 clubs (`+24.2 CA`, `52.0%`).
   - **Mid-tier leagues (`4500–6499`, facilities ~14)** beat Top-tier leagues (`6500+`, facilities ~17) for Elite-Mental youngsters (**73.3% vs 68.0%** headroom closed; **17.1% vs 11.7%** hitting ≤ 5 of PA) because of first-team minutes.
5. **No direct growth effect (`±0.02–0.25 CA/+5`):** Loyalty, Temperament, Consistency, Important Matches, Controversy, Adaptability, Sportsmanship, Pressure, Natural Fitness. Versatility has a tiny drag (`-0.30 CA/+5`), matching the **6.3% raw attribute drain** measured for players who learn a new `15+` position (`7.17` vs `7.65` raw pts/CA).

### Attribute, Role, Position & Hidden Personality Dynamics (`00m → 12m` & `00m → 36m`)
- **Age shift in attribute growth:**
  - **15–19:** Physicals dominate (`strength`, `stamina`, `balance`, `agility`, `pace`), even when not highlighted by the role.
  - **20–23:** Mentals (`anticipation`, `concentration`, `decisions`, `vision`) overtake physicals; role `Key` overtakes `Preferable`.
  - **24–28:** Pure mental & positional IQ (`Key` `+2.63` vs `Pref` `+2.03` vs `Other` `+1.40`); zero physicals in top 8.
  - **29–31:** Mild physical dip (`-2.7 CA/yr`). **32–34:** Sharp cliff (`-9.1 CA/yr`, physicals + `dribbling`). **35+:** `-12.0 CA/yr`, `dribbling` collapses `-2.3` displayed/yr while `teamwork`/`leadership` still tick up. GKs decline slowest (`-7.0 CA/yr` at 32+ vs `-10.8` for wingers).
- **Position ratings:** Strictly one-way (**9,598** increases, **0** decreases over 1 year). Most commonly newly-learned `15+` position: `DM` (842), `MC` (360), `AMR` (342), `AML` (339).
- **Best role turnover:** Lowest in prime (`5.5%/yr` at 24–28), spikes to **21%/yr at 32+** as fading physicals push veterans into playmaking/mental roles.
- **Hidden attributes over 1–3 years:**
  - Frozen: `aggression` (0.0%), `dirtiness` (0.0%), `left_foot`/`right_foot` (0.01–0.02%), `pressure` (0.0%), `sportsmanship` (0.0%), `controversy` (0.0%), `adaptability` (0.1%), `temperament` (0.3%).
  - Malleable (almost only before age 22): **`professionalism` (36.4% changed in 3y, avg `+0.70`, max ±10)**, `ambition` (10.7%), `loyalty` (7.9%). Also `consistency` (~59%/yr), `versatility` (~60%/yr), and `leadership` (~50%/yr) climb steadily with experience.
  - **Staff hidden personalities:** 100% frozen over 3 years (`n = 27,870`).

### Validated Multi-Year Stepped Player Forecast Model (`player_peak_model.rs` → `player-forecast-model.json`)
Per-integer-age (`15..=36`) 1-year ridge regression stepped forward across years, with empirical residual calibration per `(age_band, headroom_band)`. Evaluated on **20% held-out players** (`uid % 5 == 0`):

- **1-Year step (`n = 150,119`, ages 15–36):** Baseline `MAE 2.85, R² 0.551` → **Full `MAE 2.58, R² 0.644`**.
- **True Career Peak CA (`n = 4,874`, start age 15–22, hr ≥ 10, observed 7–10 years):**
  - Baseline (`age + headroom + CA + GK`): `MAE 7.29 CA`, `RMSE 9.61`, `R² = 0.818`
  - **Full stepped model:** **`MAE 5.90 CA`**, **`RMSE 7.75`**, **`R² = 0.881`**
  - **Calibrated `[p10, p90]` coverage:** **`80.9%`** (target `80.0%`)
  - **Hit within 5 of PA:** predicted **`11.3%`** vs actual **`11.5%`** *(note: high-probability tail `60–80%` is slightly optimistic under normal approx due to PA upper-bound skew; use empirical residual CDF if deployed in app)*.

---

## 4. Staff CA Formula, Growth Forecast & Staff Attributes at PA

### Staff CA Formula (`staff_ca.rs`, 23,276 staff, 80/20 split)
- Driven exclusively by the **19 visible coaching/scouting/medical/mental attributes** (`working_with_youngsters`, `authority`, and all 28 tactical tendencies/hidden traits have `r ≈ 0` with CA).
- Global linear model: `MAE 9.47 CA` (`34.6%` within 5 CA).
- **Per-`preferred_job` linear model:** cuts error in half to **`MAE 4.64 CA` (`68.5%` within 5 CA)** — specialist roles are tight (`Physio 3.09`, `Fitness Coach 3.30`, `General Manager 3.66`, `Perf Analyst 4.03`, `Scout 4.08`, `Head Coach 4.09`).

### Staff Growth Drivers & 10-Year Curve (`staff_and_loans.rs`, `staff_models.rs`)
- **96.5% of staff start with `PA > CA`** (avg gap `+23.0`), and **staff actually reach PA far more reliably than players**, with zero age decline:
  - `<35`: **97.8% grew** over 10y (`+27.3 CA` avg, **48.9% hit PA ≤ 2**)
  - `35–44`: **92.0% grew** (`+16.0 CA`, **57.1% hit PA ≤ 2**)
  - `45–54`: **81.0% grew** (`+9.2 CA`, **40.3% hit PA ≤ 2**)
  - `55–64`: 42.0% grew (`+2.1 CA`) | `65+`: flat.
- **Primary drivers:** **`club_reputation` (`+2.80 CA/SD`)**, lower `start_CA` (`-3.41`), younger `age` (`-2.12`), `headroom` (`+1.41`). Employed staff grow **~3× faster** than unemployed staff. Staff personality barely matters (`Prof +0.45`, `Amb +0.28`).
- **Stepped Staff CA Forecast (`n = 3,564` held-out over 10 years):** `MAE 6.00 CA`, `R² = 0.562`, `Bias +0.40`.

### Staff Attributes at PA (`staff_models.rs` → `staff-potential-model.json`)
Staff channel CA growth tightly into 3–5 job-specific core attributes (e.g., Fitness Coach → `motivating`, `coaching_fitness`, `people_management`; Analyst → `analysing_data`, `judging_player_ability`, `tactical_knowledge`; Physio → `physiotherapy`, `sports_science`, `motivating`).

Evaluated on **held-out 20% staff over true 10-year outcomes (`00m → 120m`)**:

| Held-out Cohort | n | No-Change MAE | **Per-Job Regression MAE** | Exact% | Within ±1 |
|---|---:|---:|---:|---:|---:|
| **All 10-yr staff** | 3,644 | 0.73 | **`0.40`** | 72.8% | **91.6%** |
| **Gained ≥ 15 CA** | 1,990 | 1.03 | **`0.49`** | 68.3% | **88.8%** |
| **Gained ≥ 25 CA** | 1,005 | 1.33 | **`0.55`** | 67.2% | **86.5%** |
| **Gained ≥ 40 CA** | 343 | 1.78 | **`0.62`** | 67.0% | **84.1%** |
| **Extrapolation** (fit `< 20`, test `≥ 25`) | 1,005 | 1.33 | **`0.59`** | 66.8% | **85.5%** |
| **Extrapolation** (fit `< 20`, test `≥ 40`) | 343 | 1.78 | **`0.76`** | 65.5% | **80.6%** |

- **3× more accurate than Player Attributes at PA** (`0.49–0.55` MAE vs `1.34`), and **pure per-job regression beats adding Step-1 CA-fit shifting** (simpler + higher exact-hit rate).

---

## 5. 10-Season Transfer Willingness & Valuation (`transfers_10yr.rs`, `value_factors.rs`)

Pooled across **114,758 permanent player signings** and **15,849 staff signings** (`2026–2036`):

### Player Willingness Floor: `dest_club_rep - player_current_rep` (`CA ≥ 120`)
| Cohort | n | p05 (floor) | p10 | p25 | Median | `≥ 0` | `< -1,000` |
|---|---:|---:|---:|---:|---:|---:|---:|
| **Under contract (>1yr, not listed)** | 5,153 | **`-421`** | `-165` | `+218` | `+741` | **84.1%** | 1.1% |
| **Expiring contract (≤1yr)** | 4,488 | **`-650`** | `-380` | `+13` | `+448` | 75.8% | 2.5% |
| **Transfer listed** | 1,241 | **`-751`** | `-423` | `-47` | `+335` | 72.2% | 3.6% |
| **Free agents** | 1,237 | **`-1,189`** | `-703` | `-171` | `+265` | 64.3% | 5.9% |
| *Contracted Young (≤ 21)* | 579 | **`+405`** | `+634` | `+1,216` | `+1,886` | **98.3%** | 0.2% |
| *Contracted Prime (22–28)* | 3,300 | `-390` | `-146` | `+228` | `+727` | 85.2% | 0.8% |
| *Contracted Veteran (29+)* | 1,929 | `-621` | `-361` | `+5` | `+423` | 75.2% | 2.2% |

- **Staff are ~2.5× more flexible than contracted players:** Poached contracted staff (`CA ≥ 120`, `n = 2,657`) accept drops down to `p05 = -1,119` (`p10 = -743`, `p25 = -276`).
- **Valuation (`guide_value`, `R² = 0.802`):** Each remaining contract year adds **`+23.4%`** (1 yr vs 4 yrs = **47% discount**); transfer listing adds **`-20.5%`**.

---

## 6. Candidate Future App Features (When Ready — Not Built Yet)

1. **Realistic Peak CA Forecast on Player Profiles & Lists** (`player-forecast-model.json`): Show `"Likely peak: 158 (148–167) · 22% to reach PA"` alongside the `CA | PA` ceiling, with an option to simulate at **your club's facilities**!
2. **Staff Attributes at PA (`CA | PA` toggle on Staff Profiles & Milestone 4 Step 5 Squad Staff)** (`staff-potential-model.json`): Very high accuracy (`0.40–0.55` MAE, ~88–92% within ±1), and young/mid-career staff actually reach PA 40–57% of the time.
3. **Reputation-Based Willingness Filter in Squad → Transfer Targets ("Realistic")**: Use `my_club_rep - player_cur_rep` (e.g. `≥ -400` contracted, `≥ -700` expiring/listed, `≥ -1,100` free agents; stricter for ≤21yo wonderkids) alongside budget/wage limits.
4. **Future memory probes (for a next-wave research pass):** Match appearances/minutes/average rating, actual paid transfer fees (`TRANSFER_HISTORY`), Player Traits (Preferred Moves), and Staff coaching badges.

---

## 7. Isolated Research Artifacts

- Scripts (`research/growth/tools/src/bin/`): `staff_ca.rs`, `growth_analyze.rs`, `growth_details.rs`, `raw_and_staff.rs`, `role_growth_check.rs`, `pos_role_growth.rs`, `growth_factors.rs`, `transfer_rep.rs`, `staff_and_loans.rs`, `personality_drift.rs`, `value_factors.rs`, `league_vs_mentals.rs`, `player_peak_model.rs`, `staff_models.rs`, `transfers_10yr.rs`
- Capture helper: `research/growth/capture.ps1`
- Prototype models (JSON): `research/growth/player-forecast-model.json`, `research/growth/staff-potential-model.json`
- Archived 10-season checkpoints (gitignored): `research/growth/sim-{00m..120m}.db`, `research/growth/raw-{00m..120m}.csv`
