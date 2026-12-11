//! Better options for a slot of the squad: players at other clubs (or free agents) who beat the starter in his role.
//! A lookup in `player_role` (indexed by role, position and score), not a computation per player.

use rusqlite::{params, params_from_iter, types::Value as SqlValue, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::query::{days_until, INJURY_ROW};
use crate::squad::{injury_status, MIN_SQUAD_RATING};
use crate::{Result, Store, StoreError};

/// Most rows one query may ask for.
pub const MAX_OPTIONS: u32 = 200;

/// Sort order for Transfer Targets.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptionOrder {
    /// Highest role rating first (default).
    #[default]
    Score,
    /// Youngest first (unknown age last; ties by role rating).
    Youngest,
    /// Cheapest first (free agents first, then lowest value, unknown value last; ties by role rating).
    Cheapest,
    /// Lowest weekly wage first (unknown/none last; ties by role rating).
    Wage,
    /// Earliest contract expiry first (unknown/none last; ties by role rating).
    Contract,
    /// Highest CA / 3Y Forecast / PA first (ties by role rating).
    Ability,
}

/// What else the targets must be: an age range, a contract that is running out, listed by their club, a wonderkid.
/// Players with no known birth date pass the age limits.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OptionFilters {
    /// Whole years at the latest scan's in-game date.
    pub min_age: Option<i64>,
    pub max_age: Option<i64>,
    /// The contract ends within a year of the in-game date (free agents have none, so they do not pass).
    /// Overridden by `contract_ending_months` when set.
    pub contract_ending: bool,
    /// Optional custom contract-ending window in months (e.g. 6, 12, 24). Free agents do not pass.
    #[serde(default)]
    pub contract_ending_months: Option<u32>,
    /// Legacy combined flag: listed for transfer or for loan.
    #[serde(default)]
    pub listed: bool,
    /// Listed for transfer.
    #[serde(default)]
    pub transfer_listed: bool,
    /// Listed for loan.
    #[serde(default)]
    pub loan_listed: bool,
    /// Age 20 or under with potential ability 150 or more (the Players list's Wonderkids).
    pub wonderkid: bool,
    /// Filter out players whose reputation is above what the user's club can realistically sign
    /// (based on 10-season FM27 transfer willingness floors by contract status and age).
    #[serde(default)]
    pub realistic_rep: bool,
    /// Exclude players currently injured (before their return date; players back in training count as fit).
    #[serde(default)]
    pub fit_only: bool,
}

/// What to look for: players rated 15+ at `position` whose score in `role` is above `above`.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OptionsQuery {
    pub position: String,
    /// The starter's role at the position: candidates are scored in it too. `None`: each candidate is scored in his own
    /// best role at the position (for a position the tactic does not use, where nobody has a role).
    pub role: Option<String>,
    /// Optional list of roles to match (OR: each candidate is scored in his best role among these).
    /// When non-empty, takes precedence over `role`.
    #[serde(default)]
    pub roles: Vec<String>,
    /// The score to beat (the starter's, in the same view); `None` lists everyone rated 15+ there.
    pub above: Option<f64>,
    /// Score at PA (a projection; today's score for a player with nothing to project) instead of today's.
    pub at_pa: bool,
    /// Score at the 3-year forecast (`crate::forecast::predict_in_years` + `crate::potential::project`).
    #[serde(default)]
    pub forecast: bool,
    /// The most a player may be worth, in pounds; players with no known value are kept.
    pub max_value: Option<i64>,
    /// The most a player may earn a week, in pounds; players with no contract or no known wage are kept.
    pub max_wage: Option<i64>,
    /// How many rows, 1 to `MAX_OPTIONS`.
    pub limit: u32,
    /// Sort order (`score`, `youngest`, `cheapest`, `wage`, `contract`, `ability`).
    #[serde(default)]
    pub order: OptionOrder,
    /// Sort direction override (`true` = descending, `false` = ascending; `None` uses the column's natural default).
    #[serde(default)]
    pub order_desc: Option<bool>,
    pub filters: OptionFilters,
}

/// A better option.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OptionRow {
    pub uid: u32,
    pub name: String,
    /// Whole years at the latest scan's in-game date.
    pub age: Option<i64>,
    pub nation_uid: Option<u32>,
    /// `None` for a free agent.
    pub club_uid: Option<u32>,
    pub club_name: Option<String>,
    /// The score the list is judged on: at PA in the PA view, today's otherwise.
    pub score: f64,
    pub score_now: f64,
    pub score_at_pa: Option<f64>,
    /// Ability for the active view (`CA` in Now, 3-year forecast CA in Forecast, `PA` in PA).
    pub ability: i64,
    /// The role the score is in: the query's, or the candidate's best at the position when the query named none.
    pub role: String,
    /// Pounds.
    pub value: Option<i64>,
    /// `value` is the app's estimate, not the game's: he is not for sale, so the game gives none (`crate::value`).
    pub value_estimate: bool,
    /// Pounds a week.
    pub wage: Option<i64>,
    pub contract_expires: Option<String>,
    /// `injured` or `returning` at the in-game date (schema version 28); `None` when fit.
    pub injury: Option<String>,
    pub injury_name: Option<String>,
    pub injury_return: Option<String>,
    pub injury_fit: Option<String>,
    /// Days until he returns from injury, at the in-game date; `None` once back in training, and when fit.
    pub injury_days: Option<i64>,
}

/// One page of better options with the total matching count before `limit`.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OptionsPage {
    pub rows: Vec<OptionRow>,
    pub total: u32,
}

impl Store {
    /// Players who match or beat `q.above` at `q.position` in `q.role`, best first (ties by id): not at the user's club,
    /// of the club's gender, within the limits. Empty when the latest scan found no club for the manager.
    pub fn squad_options(&self, q: &OptionsQuery) -> Result<Vec<OptionRow>> {
        Ok(self.squad_options_page(q)?.rows)
    }

    /// Same as `squad_options`, also returning the total number of matching players before `limit`.
    pub fn squad_options_page(&self, q: &OptionsQuery) -> Result<OptionsPage> {
        if q.limit == 0 || q.limit > MAX_OPTIONS {
            return Err(StoreError::Invalid(format!("limit must be 1 to {MAX_OPTIONS}")));
        }
        let me: Option<(Option<u32>, bool)> = self
            .conn
            .query_row(
                "SELECT s.my_club_uid, COALESCE(c.is_women, 0) FROM scan s LEFT JOIN club c ON c.club_uid = s.my_club_uid
                 ORDER BY s.scan_id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get::<_, i64>(1)? != 0)),
            )
            .optional()?;
        let Some((Some(my_club), women)) = me else { return Ok(OptionsPage { rows: Vec::new(), total: 0 }) };
        let (today, _) = self.reference_date()?;
        let my_rep: Option<i64> = if q.filters.realistic_rep {
            self.conn
                .query_row(
                    "SELECT MAX(t.reputation) FROM team t WHERE t.club_uid = ?1 AND t.team_type = 0",
                    params![my_club],
                    |r| r.get(0),
                )
                .optional()?
                .flatten()
                .filter(|&r| r > 0)
        } else {
            None
        };
        let eff = if q.forecast {
            "COALESCE(r.score_forecast, r.score)"
        } else if q.at_pa {
            "COALESCE(r.score_at_pa, r.score)"
        } else {
            "r.score"
        };
        let above_param = q.above;
        let sql_limit = q.limit as i64;
        // Deduplicated list of roles to match: `q.roles` takes precedence over `q.role`.
        let mut effective_roles: Vec<&str> = Vec::new();
        for r in &q.roles {
            if !r.is_empty() && !effective_roles.contains(&r.as_str()) {
                effective_roles.push(r.as_str());
            }
        }
        if effective_roles.is_empty() {
            if let Some(r) = q.role.as_deref().filter(|s| !s.is_empty()) {
                effective_roles.push(r);
            }
        }
        // The candidates: with one role, every player's row in it; with 2+ roles or none, each player's best role
        // among the allowed set (the first by effective score, then by role name).
        let (source, role_clause, role_param, extra_roles): (String, &str, Option<&str>, &[&str]) = match effective_roles.as_slice() {
            [single] => (
                "player_role r JOIN player_position pp ON pp.person_uid = r.person_uid AND pp.position = r.position AND pp.rating >= ?1".to_string(),
                "AND r.role = ?3",
                Some(*single),
                &[],
            ),
            [] => (
                format!(
                    "(SELECT x.person_uid, x.position, x.role, x.score, x.score_at_pa, x.score_forecast FROM
                        (SELECT r.person_uid, r.position, r.role, r.score, r.score_at_pa, r.score_forecast,
                                ROW_NUMBER() OVER (PARTITION BY r.person_uid ORDER BY {eff} DESC, r.role) AS rn
                         FROM player_role r
                         JOIN player_position q ON q.person_uid = r.person_uid AND q.position = r.position AND q.rating >= ?1
                         WHERE r.position = ?2 AND ?3 IS NULL) x WHERE x.rn = 1) r"
                ),
                "",
                None,
                &[],
            ),
            many => {
                let placeholders = (0..many.len())
                    .map(|i| format!("?{}", 18 + i))
                    .collect::<Vec<_>>()
                    .join(", ");
                (
                    format!(
                        "(SELECT x.person_uid, x.position, x.role, x.score, x.score_at_pa, x.score_forecast FROM
                            (SELECT r.person_uid, r.position, r.role, r.score, r.score_at_pa, r.score_forecast,
                                    ROW_NUMBER() OVER (PARTITION BY r.person_uid ORDER BY {eff} DESC, r.role) AS rn
                             FROM player_role r
                             JOIN player_position q ON q.person_uid = r.person_uid AND q.position = r.position AND q.rating >= ?1
                             WHERE r.position = ?2 AND ?3 IS NULL AND r.role IN ({placeholders})) x WHERE x.rn = 1) r"
                    ),
                    "",
                    None,
                    many,
                )
            }
        };
        let age = crate::query::age_expr(&today);
        let ability_col = if q.forecast {
            "COALESCE(pl.forecast_ca, pl.current_ability)"
        } else if q.at_pa {
            "pl.potential_ability"
        } else {
            "pl.current_ability"
        };
        let desc = q.order_desc.unwrap_or(matches!(q.order, OptionOrder::Score | OptionOrder::Ability));
        let dir = if desc { "DESC" } else { "ASC" };
        let order_sql = match q.order {
            OptionOrder::Score => format!("{eff} {dir}, r.person_uid"),
            OptionOrder::Youngest => format!("({age}) IS NULL, ({age}) {dir}, {eff} DESC, r.person_uid"),
            OptionOrder::Cheapest => if desc {
                format!("pl.value IS NULL, pl.value DESC, {eff} DESC, r.person_uid")
            } else {
                format!(
                    "CASE WHEN c.club_uid IS NULL THEN 0 WHEN pl.value IS NULL THEN 2 ELSE 1 END, pl.value ASC, {eff} DESC, r.person_uid"
                )
            },
            OptionOrder::Wage => format!("c.weekly_wage IS NULL, c.weekly_wage {dir}, {eff} DESC, r.person_uid"),
            OptionOrder::Contract => format!("c.expires_on IS NULL, c.expires_on {dir}, {eff} DESC, r.person_uid"),
            OptionOrder::Ability => format!("{ability_col} {dir}, {eff} DESC, r.person_uid"),
        };
        let contract_window: Option<String> = q
            .filters
            .contract_ending_months
            .filter(|&m| m > 0)
            .map(|m| m.min(60))
            .or(if q.filters.contract_ending { Some(12) } else { None })
            .map(|m| format!("+{m} months"));
        let want_transfer = q.filters.transfer_listed || q.filters.listed;
        let want_loan = q.filters.loan_listed || q.filters.listed;
        let listing_mode: i64 = match (want_transfer, want_loan) {
            (false, false) => 0,
            (true, false) => 1,
            (false, true) => 2,
            (true, true) => 3,
        };
        let from_where = format!(
            "FROM {source}
             JOIN player pl ON pl.person_uid = r.person_uid
             JOIN person pe ON pe.person_uid = r.person_uid
             LEFT JOIN contract c ON c.person_uid = r.person_uid
             LEFT JOIN club cl ON cl.club_uid = c.club_uid
             WHERE r.position = ?2 {role_clause}
               AND (?4 IS NULL OR {eff} >= ?4)
               AND (c.club_uid IS NULL OR c.club_uid <> ?5)
               AND (c.loan_from_club_uid IS NULL OR c.loan_from_club_uid <> ?5)
               AND pe.is_female = ?6
               AND (?7 IS NULL OR pl.value IS NULL OR pl.value <= ?7)
               AND (?8 IS NULL OR c.weekly_wage IS NULL OR c.weekly_wage <= ?8)
               AND (?10 IS NULL OR {age} IS NULL OR {age} >= ?10)
               AND (?11 IS NULL OR {age} IS NULL OR {age} <= ?11)
               AND (?12 IS NULL OR (c.expires_on IS NOT NULL AND c.expires_on >= ?15 AND c.expires_on <= date(?15, ?12)))
               AND (?13 = 0 OR (?13 IN (1, 3) AND IFNULL(c.transfer_listed, 0) = 1) OR (?13 IN (2, 3) AND IFNULL(c.listed_for_loan, 0) = 1))
               AND (?14 = 0 OR (({age}) <= 20 AND pl.potential_ability >= 150))
               AND (?16 IS NULL OR pl.current_reputation IS NULL OR pl.current_reputation <= ?16 + CASE
                    WHEN c.club_uid IS NULL THEN 1200
                    WHEN IFNULL(c.transfer_listed, 0) = 1 OR IFNULL(c.listed_for_loan, 0) = 1 THEN 750
                    WHEN c.expires_on IS NOT NULL AND c.expires_on <= date(?15, '+1 year') THEN 650
                    WHEN ({age}) <= 21 THEN 0
                    ELSE 450
               END)
               AND (?17 = 0 OR NOT EXISTS (
                    SELECT 1 FROM player_injury pi
                    WHERE pi.person_uid = r.person_uid
                      AND date(pi.start_date, '+' || pi.days_to_return || ' days') > ?15
               ))"
        );
        let sql = format!(
            "SELECT r.person_uid, pe.display_name, {age}, pe.nation_uid, c.club_uid, cl.name,
                    r.score, r.score_at_pa, {eff}, pl.value, c.weekly_wage, c.expires_on, r.role,
                    pl.current_ability, pl.potential_ability, {INJURY_ROW}
             {from_where}
             ORDER BY {order_sql}
             LIMIT ?9",
        );
        let mut bind_params: Vec<SqlValue> = vec![
            SqlValue::Integer(MIN_SQUAD_RATING as i64),
            SqlValue::Text(q.position.clone()),
            role_param.map(|s| SqlValue::Text(s.to_string())).unwrap_or(SqlValue::Null),
            above_param.map(SqlValue::Real).unwrap_or(SqlValue::Null),
            SqlValue::Integer(my_club as i64),
            SqlValue::Integer(i64::from(women)),
            q.max_value.map(SqlValue::Integer).unwrap_or(SqlValue::Null),
            q.max_wage.map(SqlValue::Integer).unwrap_or(SqlValue::Null),
            SqlValue::Integer(sql_limit),
            q.filters.min_age.map(SqlValue::Integer).unwrap_or(SqlValue::Null),
            q.filters.max_age.map(SqlValue::Integer).unwrap_or(SqlValue::Null),
            contract_window.map(SqlValue::Text).unwrap_or(SqlValue::Null),
            SqlValue::Integer(listing_mode),
            SqlValue::Integer(i64::from(q.filters.wonderkid)),
            SqlValue::Text(today.clone()),
            my_rep.map(SqlValue::Integer).unwrap_or(SqlValue::Null),
            SqlValue::Integer(i64::from(q.filters.fit_only)),
        ];
        for r in extra_roles {
            bind_params.push(SqlValue::Text((*r).to_string()));
        }
        let mut st = self.conn.prepare(&sql)?;
        let marks = crate::value::ValueMarks::load(&self.conn)?;
        let rows = st.query_map(
            params_from_iter(bind_params.iter()),
            |r| {
                let shown: f64 = r.get(8)?;
                let (ca_val, pa_val): (i64, i64) = (r.get(13)?, r.get(14)?);
                let inj_name: Option<String> = r.get(15)?;
                let inj_return: Option<String> = r.get(16)?;
                let inj_fit: Option<String> = r.get(17)?;
                let uid: u32 = r.get(0)?;
                Ok(OptionRow {
                    uid,
                    name: r.get(1)?,
                    age: r.get(2)?,
                    nation_uid: r.get(3)?,
                    club_uid: r.get(4)?,
                    club_name: r.get(5)?,
                    score: shown,
                    score_now: r.get(6)?,
                    score_at_pa: r.get(7)?,
                    ability: if q.at_pa { pa_val } else { ca_val },
                    role: r.get(12)?,
                    value: r.get(9)?,
                    value_estimate: marks.estimate(uid),
                    wage: r.get(10)?,
                    contract_expires: r.get(11)?,
                    injury: injury_status(&inj_return, &today),
                    injury_name: inj_name,
                    injury_days: days_until(inj_return.as_deref(), &today),
                    injury_return: inj_return,
                    injury_fit: inj_fit,
                })
            },
        )?;
        let mut out: Vec<OptionRow> = Vec::new();
        for item in rows {
            out.push(item?);
        }
        // Cap the total count at 1,001 so massive databases don't scan 30k+ rows just for the
        // "See all in Players (1,000+)" badge.
        let total = if out.len() < q.limit as usize {
            out.len() as u32
        } else {
            const COUNT_CAP: i64 = 1001;
            bind_params[8] = SqlValue::Integer(COUNT_CAP);
            let count_sql = format!("SELECT COUNT(*) FROM (SELECT 1 {from_where} LIMIT ?9)");
            let cnt: i64 = self.conn.query_row(&count_sql, params_from_iter(bind_params.iter()), |r| r.get(0))?;
            cnt.max(0) as u32
        };
        if q.forecast && !out.is_empty() {
            let uids: Vec<u32> = out.iter().map(|r| r.uid).collect();
            let forecasts = self.forecast_role_scores_for_players(&uids)?;
            for row in &mut out {
                if let Some((f_ca, _)) = forecasts.get(&row.uid) {
                    row.ability = *f_ca;
                }
            }
        }
        Ok(OptionsPage { rows: out, total })
    }
}
