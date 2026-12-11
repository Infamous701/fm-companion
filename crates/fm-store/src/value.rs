//! A value for players who are not for sale. The game gives them none (its value field holds the "Not For Sale"
//! marker), so each scan fills `player.value` for them with, in order:
//! 1. the last value the game gave him earlier in the same save, no more than a year ago in game time, dated in
//!    `player.value_as_of`;
//! 2. else an estimate from `models/fm27-value.json` (gradient-boosted trees on ln(value), fitted on every player who
//!    has a value; `research/value/fit.js`, docs/value.md), corrected by his club: the median, over the club's
//!    first-team players the game does value, of how far the game's value is from the model's (in ln), shrunk by
//!    n / (n + `CLUB_SHRINK`), and trimmed near the top ([`top_trim`]): above half the game's top value in the
//!    scan it grows at 70% of the model's rate, with no cap, so a not-for-sale player the model rates far above
//!    everyone the game values is still shown above them (docs/value.md). Typically within about
//!    x1.4-1.5 of what the game would say, so a rough guide, not a price; the app shows it as a range.
//!
//! Either way `player.value_is_estimate` is 1. The history (`person_snapshot`) keeps only the game's own values.

use std::collections::HashMap;
use std::sync::OnceLock;

use rusqlite::{params, Transaction};
use serde::Deserialize;

use crate::Result;

const MODEL_JSON: &str = include_str!("../../../models/fm27-value.json");

/// The model's inputs, in its order. `FEATURE_SQL` selects them in the same order after the player's id.
const FEATURES: [&str; 33] = [
    "ca", "pa", "age", "wage", "wrep", "crep", "hrep", "trep", "lrep", "yrs", "ttype", "fem", "onloan", "listed",
    "clevel", "cavg", "cbal", "ctb", "cpro", "pos", "caps", "morale", "apps0", "min0", "g0", "a0", "rat0", "apps1",
    "min1", "g1", "a1", "pom1", "rat1",
];

/// How far back (in game days) a value the game gave earlier in the save is still used.
const LAST_VALUE_DAYS: i64 = 365;

/// The club correction's shrinkage: a club with n valued first-team players moves the estimate by n / (n + 2) of
/// their median gap (research/value/fit.js tried 1, 2, 5 and 10; docs/value.md).
const CLUB_SHRINK: f64 = 2.0;

/// The top trim: from `TRIM_KNEE` of the game's top value in the scan, the part of an estimate above that knee grows
/// at `TRIM_SLOPE`. Fitted on game-valued men at held-out clubs estimated above half the top value, the ones at the
/// game's ceiling left out (docs/value.md, "The very best players"): the model runs
/// about 5% high there and up to 20% very near the top; this removes that bias. No cap: the order is kept and a
/// player rated above everyone the game values stays above them.
const TRIM_KNEE: f64 = 0.5;
const TRIM_SLOPE: f64 = 0.7;

/// An estimate with the top trim, `top` being the most the game values anyone in the scan.
fn top_trim(v: f64, top: f64) -> f64 {
    let knee = TRIM_KNEE * top;
    if v <= knee {
        return v;
    }
    knee + (v - knee) * TRIM_SLOPE
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Node {
    Split { f: usize, t: f64, l: Box<Node>, r: Box<Node> },
    Leaf { v: f64 },
}

/// The top correction: trees cannot follow the game's value up the last few dozen points of ability, where there are
/// only a handful of men to learn from, so a man above `from` CA adds `per_ca` per point to ln(value) (fitted in
/// research/value/fit.js; women do not show the gap).
#[derive(Deserialize)]
struct Top {
    from: f64,
    per_ca: f64,
}

#[derive(Deserialize)]
struct Model {
    features: Vec<String>,
    positions: HashMap<String, f64>,
    base: f64,
    top: Top,
    trees: Vec<Node>,
}

/// Columns of current ability and of `is_female` in `FEATURES`.
const CA: usize = 0;
const FEMALE: usize = 11;

fn model() -> &'static Model {
    static MODEL: OnceLock<Model> = OnceLock::new();
    MODEL.get_or_init(|| {
        let m: Model = serde_json::from_str(MODEL_JSON).expect("models/fm27-value.json");
        assert_eq!(m.features, FEATURES, "models/fm27-value.json: features differ from value.rs");
        m
    })
}

fn eval(mut n: &Node, x: &[f64]) -> f64 {
    loop {
        match n {
            Node::Split { f, t, l, r } => n = if x[*f] <= *t { l } else { r },
            Node::Leaf { v } => return *v,
        }
    }
}

/// The estimated value in pounds from the model's inputs (in `FEATURES` order; a missing input is -1), before the
/// club correction.
pub fn estimate(features: &[f64]) -> f64 {
    let m = model();
    let top = if features[FEMALE] > 0.0 { 0.0 } else { m.top.per_ca * (features[CA] - m.top.from).max(0.0) };
    (m.base + m.trees.iter().map(|t| eval(t, features)).sum::<f64>() + top).exp()
}

/// The inputs of the players `{who}` picks, for `?1` = the in-game date: the player's id, the model's inputs in
/// `FEATURES` order, then his club and his value. Must match the query in `research/value/fit.js` (column for
/// column after `uid`). `{who}` is a condition on `co` (contract), `pl` (player) and `t` (team).
const FEATURE_SQL: &str = "
WITH ss AS (
  SELECT person_uid,
    SUM(CASE WHEN ago = 0 THEN starts + subs END) apps0, SUM(CASE WHEN ago = 0 THEN minutes END) min0,
    SUM(CASE WHEN ago = 0 THEN goals END) g0, SUM(CASE WHEN ago = 0 THEN assists END) a0,
    SUM(CASE WHEN ago = 0 THEN rating_sum END) * 1.0 / NULLIF(SUM(CASE WHEN ago = 0 THEN rated_apps END) * 10, 0) rat0,
    SUM(CASE WHEN ago = 1 THEN starts + subs END) apps1, SUM(CASE WHEN ago = 1 THEN minutes END) min1,
    SUM(CASE WHEN ago = 1 THEN goals END) g1, SUM(CASE WHEN ago = 1 THEN assists END) a1,
    SUM(CASE WHEN ago = 1 THEN player_of_match END) pom1,
    SUM(CASE WHEN ago = 1 THEN rating_sum END) * 1.0 / NULLIF(SUM(CASE WHEN ago = 1 THEN rated_apps END) * 10, 0) rat1
  FROM player_season_stats
  WHERE person_uid IN (SELECT co.person_uid FROM contract co JOIN player pl ON pl.person_uid = co.person_uid
                       LEFT JOIN team t ON t.team_id = co.team_id WHERE {who})
  GROUP BY person_uid)
SELECT pl.person_uid,
  pl.current_ability, pl.potential_ability,
  CASE WHEN pe.birth_date IS NOT NULL AND pe.birth_date <> '1900-01-01'
       THEN (julianday(?1) - julianday(pe.birth_date)) / 365.25 END,
  co.weekly_wage, pl.world_reputation, pl.current_reputation, pl.home_reputation,
  t.reputation, comp.reputation,
  (julianday(co.expires_on) - julianday(?1)) / 365.25,
  t.team_type, pe.is_female, co.loan_from_club_uid IS NOT NULL, co.transfer_listed,
  cl.reputation_level, cl.first_team_avg_ca, cl.balance, cl.transfer_budget,
  cl.professional_status, pl.best_position, pe.intl_caps, pl.morale,
  ss.apps0, ss.min0, ss.g0, ss.a0, ss.rat0, ss.apps1, ss.min1, ss.g1, ss.a1, ss.pom1, ss.rat1,
  co.club_uid, pl.value
FROM contract co
JOIN player pl ON pl.person_uid = co.person_uid
JOIN person pe ON pe.person_uid = pl.person_uid
LEFT JOIN team t ON t.team_id = co.team_id
LEFT JOIN competition comp ON comp.competition_uid = t.competition_uid
LEFT JOIN club cl ON cl.club_uid = co.club_uid
LEFT JOIN ss ON ss.person_uid = pl.person_uid
WHERE {who}";

/// The players to estimate: not for sale, and no value from step 1.
const TARGETS: &str = "co.not_for_sale = 1 AND pl.value IS NULL";

/// The club-mates the correction learns from: first-team players at the same clubs with a value from the game.
const CLUB_MATES: &str = "co.not_for_sale = 0 AND pl.value > 0 AND pl.value_is_estimate = 0 AND t.team_type = 0
  AND co.club_uid IN (SELECT co2.club_uid FROM contract co2 JOIN player p2 ON p2.person_uid = co2.person_uid
                      WHERE co2.not_for_sale = 1 AND p2.value IS NULL)";

/// Column of `best_position` in `FEATURE_SQL` (after `uid`), the one text input.
const POS_COLUMN: usize = 19;

/// One player's row of `FEATURE_SQL`.
struct Row {
    uid: u32,
    x: Vec<f64>,
    club: Option<u32>,
    value: Option<f64>,
}

fn rows(tx: &Transaction, today: &str, who: &str) -> Result<Vec<Row>> {
    let m = model();
    let n = FEATURES.len();
    let mut st = tx.prepare(&FEATURE_SQL.replace("{who}", who))?;
    let rows = st.query_map(params![today], |r| {
        let mut x = Vec::with_capacity(n);
        for i in 0..n {
            let v = if i == POS_COLUMN {
                r.get::<_, Option<String>>(i + 1)?.and_then(|p| m.positions.get(&p).copied())
            } else {
                r.get::<_, Option<f64>>(i + 1)?
            };
            x.push(v.unwrap_or(-1.0));
        }
        Ok(Row { uid: r.get(0)?, x, club: r.get(n + 1)?, value: r.get(n + 2)? })
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}

/// The median of `v` (sorted in place); 0 when empty.
fn median(v: &mut [f64]) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
}

/// Each club's correction, in ln: the median of ln(game value) - ln(model) over `mates`, times n / (n + `CLUB_SHRINK`).
fn club_corrections(mates: &[Row]) -> HashMap<u32, f64> {
    let mut gaps: HashMap<u32, Vec<f64>> = HashMap::new();
    for r in mates {
        if let (Some(c), Some(v)) = (r.club, r.value) {
            gaps.entry(c).or_default().push(v.ln() - estimate(&r.x).ln());
        }
    }
    gaps.into_iter()
        .map(|(c, mut g)| {
            let n = g.len() as f64;
            (c, median(&mut g) * n / (n + CLUB_SHRINK))
        })
        .collect()
}

/// How many players got a value: (the last one the game gave, an estimate).
pub(crate) fn fill(tx: &Transaction, save_id: i64, today: &str) -> Result<(usize, usize)> {
    // 1. the last value the game gave him in this save, if recent enough
    let last = tx.execute(
        "UPDATE player SET value = lv.value, value_is_estimate = 1, value_as_of = lv.game_date
         FROM (
           SELECT ps.person_uid, ps.value, s.game_date,
                  ROW_NUMBER() OVER (PARTITION BY ps.person_uid ORDER BY s.scan_id DESC) n
           FROM person_snapshot ps JOIN scan s ON s.scan_id = ps.scan_id
           WHERE s.save_id = ?1 AND ps.value > 0 AND s.game_date IS NOT NULL
             AND julianday(?2) - julianday(s.game_date) <= ?3
             AND ps.person_uid IN (SELECT person_uid FROM contract WHERE not_for_sale = 1)
         ) lv
         WHERE lv.n = 1 AND player.person_uid = lv.person_uid AND player.value IS NULL
           AND player.person_uid IN (SELECT person_uid FROM contract WHERE not_for_sale = 1)",
        params![save_id, today, LAST_VALUE_DAYS],
    )?;

    // 2. an estimate for the rest, corrected by the club, trimmed near the top
    let targets = rows(tx, today, TARGETS)?;
    let clubs = if targets.is_empty() { HashMap::new() } else { club_corrections(&rows(tx, today, CLUB_MATES)?) };
    let top: Option<f64> =
        tx.query_row("SELECT MAX(value) FROM player WHERE value > 0 AND value_is_estimate = 0", [], |r| r.get(0))?;
    let top = top.unwrap_or(f64::INFINITY);
    let mut upd = tx.prepare("UPDATE player SET value = ?2, value_is_estimate = 1, value_as_of = NULL WHERE person_uid = ?1")?;
    for r in &targets {
        let shift = r.club.and_then(|c| clubs.get(&c)).copied().unwrap_or(0.0);
        upd.execute(params![r.uid, top_trim(estimate(&r.x) * shift.exp(), top).round() as i64])?;
    }
    Ok((last, targets.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every split point as parsed equals the number written in the model file (std's parser is exact). A value
    /// lying exactly on a split point (a contract length shared by many players) must take the same branch as in
    /// the research script.
    #[test]
    fn split_points_parse_exactly() {
        fn walk(n: &Node, out: &mut Vec<f64>) {
            if let Node::Split { t, l, r, .. } = n {
                out.push(*t);
                walk(l, out);
                walk(r, out);
            }
        }
        let mut parsed = Vec::new();
        for t in &model().trees {
            walk(t, &mut parsed);
        }
        let written: Vec<f64> = MODEL_JSON
            .split("\"t\":")
            .skip(1)
            .map(|s| s.split([',', '}']).next().unwrap().parse().unwrap())
            .collect();
        assert_eq!(parsed.len(), written.len());
        for (p, w) in parsed.iter().zip(&written) {
            assert_eq!(p.to_bits(), w.to_bits(), "{p} vs {w}");
        }
    }

    /// Up to half the game's top value nothing changes; above, the excess grows at 70%, with no cap and the order
    /// kept. The 2036 save's figures (top €324M): €431M -> €350M, €368M -> €306M, €100M unchanged.
    #[test]
    fn the_top_trim_slows_the_top_without_a_cap() {
        let top = 324.0;
        assert_eq!(top_trim(100.0, top), 100.0);
        assert_eq!(top_trim(162.0, top), 162.0);
        assert_eq!((top_trim(431.0, top).round(), top_trim(368.0, top).round()), (350.0, 306.0));
        assert!(top_trim(1000.0, top) > top, "no cap");
        let mut last = 0.0;
        for v in (0..2000).map(|i| i as f64) {
            let t = top_trim(v, top);
            assert!(t >= last && t <= v, "{v} -> {t}");
            last = t;
        }
        // no game value in the scan: nothing to trim against
        assert_eq!(top_trim(500.0, f64::INFINITY), 500.0);
    }

    #[test]
    fn the_club_correction_is_the_shrunk_median_gap() {
        let x = vec![-1.0; FEATURES.len()];
        let base = estimate(&x);
        let mate = |club, factor: f64| Row { uid: 0, x: x.clone(), club: Some(club), value: Some(base * factor) };
        // club 1: three players the game values at 2x, 2x and 8x the model -> median ln 2, times 3 / 5
        // club 2: none above the model -> no correction
        let c = club_corrections(&[mate(1, 2.0), mate(1, 8.0), mate(1, 2.0), mate(2, 1.0)]);
        assert!((c[&1] - 2f64.ln() * 3.0 / 5.0).abs() < 1e-9, "{}", c[&1]);
        assert!(c[&2].abs() < 1e-9);
        assert_eq!(median(&mut [3.0, 1.0, 2.0, 10.0]), 2.5);
        assert_eq!(median(&mut []), 0.0);
    }

    /// Above `top.from` CA a man's estimate climbs by `per_ca` per point on top of the trees; a woman's does not.
    #[test]
    fn the_top_correction_lifts_only_the_best_men() {
        let m = model();
        let at = |ca: f64, female: f64| {
            let mut x = vec![-1.0; FEATURES.len()];
            x[CA] = ca;
            x[FEMALE] = female;
            let trees = (m.base + m.trees.iter().map(|t| eval(t, &x)).sum::<f64>()).exp();
            estimate(&x) / trees
        };
        assert!((at(m.top.from, 0.0) - 1.0).abs() < 1e-12);
        assert!((at(m.top.from + 20.0, 0.0) - (20.0 * m.top.per_ca).exp()).abs() < 1e-9);
        assert!((at(m.top.from + 20.0, 1.0) - 1.0).abs() < 1e-12);
        assert!(m.top.per_ca > 0.0);
    }
}
