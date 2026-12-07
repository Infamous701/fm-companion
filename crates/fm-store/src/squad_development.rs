//! Squad development & movers over time, driven by `person_snapshot` (CA, PA, value) and
//! `player_attribute_history` (schema version 33) across scans of the current save.

use std::collections::HashMap;

use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::{Result, Store};

/// Timeframe window for squad development deltas.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DevelopmentRange {
    #[serde(rename = "3m")]
    ThreeMonths,
    #[serde(rename = "6m")]
    SixMonths,
    #[serde(rename = "1y")]
    OneYear,
    #[default]
    All,
}

impl DevelopmentRange {
    fn months(self) -> Option<i64> {
        match self {
            Self::ThreeMonths => Some(3),
            Self::SixMonths => Some(6),
            Self::OneYear => Some(12),
            Self::All => None,
        }
    }
}

/// Net change for one player attribute over the selected timeframe.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AttrDelta {
    pub attribute: String,
    pub old_value: i64,
    pub new_value: i64,
    pub delta: i64,
}

/// One player's growth summary over the selected timeframe.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SquadMoverRow {
    pub uid: u32,
    pub name: String,
    pub age: Option<i64>,
    pub position: Option<String>,
    /// `0` first team, `1+` youth/reserve teams; `None` if no team row.
    pub team_type: Option<i64>,
    pub on_loan: bool,
    /// When `on_loan` is true, the borrowing club's name.
    pub loan_club: Option<String>,
    pub ca: i64,
    pub pa: i64,
    pub forecast_ca: Option<i64>,
    pub value: Option<i64>,
    pub ca_delta: i64,
    pub pa_delta: i64,
    pub value_delta: Option<i64>,
    /// Sum of all net attribute deltas in this window.
    pub attr_net: i64,
    /// Up to 4 largest attribute changes (by absolute delta, then positive first).
    pub top_attr_changes: Vec<AttrDelta>,
}

/// Full squad development response for one club and timeframe.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SquadDevelopmentView {
    pub club_uid: u32,
    pub range: DevelopmentRange,
    /// Complete scans recorded for the current save (needs >= 2 for deltas to appear).
    pub scan_count: i64,
    /// Earliest scan date included in the window (in-game date, or scanned_at fallback).
    pub from_date: Option<String>,
    /// Latest scan date in the current save.
    pub to_date: Option<String>,
    pub players: Vec<SquadMoverRow>,
}

/// Subtract `months` calendar months from an ISO date `YYYY-MM-DD`, returning `YYYY-MM-DD`.
fn subtract_months(iso: &str, months: i64) -> Option<String> {
    let mut parts = iso.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: i64 = parts.next()?.parse().ok()?;
    let d: i64 = parts.next()?.get(..2)?.parse().ok()?;
    let total = y * 12 + (m - 1) - months;
    let ny = total.div_euclid(12);
    let nm = total.rem_euclid(12) + 1;
    let max_d = match nm {
        2 => {
            if (ny % 4 == 0 && ny % 100 != 0) || ny % 400 == 0 {
                29
            } else {
                28
            }
        }
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    let nd = d.min(max_d);
    Some(format!("{ny:04}-{nm:02}-{nd:02}"))
}

impl Store {
    /// Squad development & movers for `club_uid` (defaults to the latest scan's managed club).
    /// Includes all players contracted to `club_uid` (first team + youth) as well as players out on loan
    /// from `club_uid` (`loan_from_club_uid = club_uid`).
    pub fn squad_development(
        &self,
        club_uid: Option<u32>,
        range: DevelopmentRange,
    ) -> Result<Option<SquadDevelopmentView>> {
        let Some((latest_scan_id, save_id, latest_club, latest_date)) = self
            .conn
            .query_row(
                "SELECT scan_id, save_id, my_club_uid, COALESCE(game_date, substr(scanned_at, 1, 10))
                 FROM scan WHERE status = 'complete' ORDER BY scan_id DESC LIMIT 1",
                [],
                |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, Option<u32>>(2)?, r.get::<_, Option<String>>(3)?)),
            )
            .ok()
        else {
            return Ok(None);
        };

        let Some(club_uid) = club_uid.or(latest_club) else {
            return Ok(None);
        };

        // Load all complete scans in this save, oldest first.
        let scans: Vec<(i64, String)> = {
            let mut st = self.conn.prepare(
                "SELECT scan_id, COALESCE(game_date, substr(scanned_at, 1, 10))
                 FROM scan
                 WHERE save_id = ?1 AND status = 'complete'
                 ORDER BY scan_id ASC",
            )?;
            let rows = st.query_map(params![save_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };

        let scan_count = scans.len() as i64;
        let to_date = latest_date.or_else(|| scans.last().map(|(_, d)| d.clone()));
        let cutoff_date = range.months().and_then(|m| to_date.as_deref().and_then(|d| subtract_months(d, m)));

        // Baseline scan: the last scan at or before `cutoff_date` (or the first scan in the window / save).
        let (baseline_scan_id, from_date, attr_min_scan_id) = if scans.is_empty() {
            (latest_scan_id, None, latest_scan_id)
        } else if let Some(ref cutoff) = cutoff_date {
            // Find the latest scan <= cutoff as the baseline snapshot; if none, use the first scan.
            let base_idx = scans
                .iter()
                .rposition(|(_, d)| d.as_str() <= cutoff.as_str())
                .unwrap_or(0);
            let (base_id, ref base_date) = scans[base_idx];
            // Attribute changes strictly after base_id happened within the window (base_id -> latest).
            let min_attr_id = scans.get(base_idx + 1).map(|(id, _)| *id).unwrap_or(latest_scan_id + 1);
            (base_id, Some(base_date.clone()), min_attr_id)
        } else {
            let (first_id, ref first_date) = scans[0];
            (first_id, Some(first_date.clone()), first_id)
        };

        let (today, _) = self.reference_date()?;

        // Fetch all players belonging to this club (home or out on loan).
        let mut raw_players = Vec::new();
        {
            let mut st = self.conn.prepare(
                "SELECT pe.person_uid, pe.display_name,
                        CAST((julianday(?1) - julianday(pe.birth_date)) / 365.25 AS INTEGER) AS age,
                        pl.best_position, t.team_type,
                        COALESCE(co.loan_from_club_uid = ?2, 0) AS on_loan,
                        CASE WHEN co.loan_from_club_uid = ?2 THEN cl.name ELSE NULL END AS loan_club,
                        pl.current_ability, pl.potential_ability, pl.forecast_ca, pl.value
                 FROM contract co
                 JOIN player pl ON pl.person_uid = co.person_uid
                 JOIN person pe ON pe.person_uid = co.person_uid
                 LEFT JOIN team t ON t.team_id = co.team_id
                 LEFT JOIN club cl ON cl.club_uid = co.club_uid
                 WHERE co.club_uid = ?2 OR co.loan_from_club_uid = ?2
                 ORDER BY pl.current_ability DESC, pe.display_name COLLATE NOCASE ASC",
            )?;
            let rows = st.query_map(params![today, club_uid], |r| {
                Ok((
                    r.get::<_, u32>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, Option<String>>(3)?,
                    r.get::<_, Option<i64>>(4)?,
                    r.get::<_, bool>(5)?,
                    r.get::<_, Option<String>>(6)?,
                    r.get::<_, i64>(7)?,
                    r.get::<_, i64>(8)?,
                    r.get::<_, Option<i64>>(9)?,
                    r.get::<_, Option<i64>>(10)?,
                ))
            })?;
            for r in rows {
                raw_players.push(r?);
            }
        }

        if raw_players.is_empty() {
            return Ok(Some(SquadDevelopmentView {
                club_uid,
                range,
                scan_count,
                from_date,
                to_date,
                players: Vec::new(),
            }));
        }

        // For each player, find their baseline snapshot: the latest person_snapshot at or before
        // `baseline_scan_id` (since snapshots are diff-only!), falling back to their earliest snapshot
        // in this save if they joined/spawned after `baseline_scan_id`.
        let mut base_snap_st = self.conn.prepare(
            "SELECT current_ability, potential_ability, value
             FROM person_snapshot ps
             JOIN scan s ON s.scan_id = ps.scan_id
             WHERE ps.person_uid = ?1 AND s.save_id = ?2 AND s.status = 'complete'
               AND ps.scan_id <= ?3
             ORDER BY ps.scan_id DESC
             LIMIT 1",
        )?;
        let mut first_snap_st = self.conn.prepare(
            "SELECT current_ability, potential_ability, value
             FROM person_snapshot ps
             JOIN scan s ON s.scan_id = ps.scan_id
             WHERE ps.person_uid = ?1 AND s.save_id = ?2 AND s.status = 'complete'
             ORDER BY ps.scan_id ASC
             LIMIT 1",
        )?;
        let mut attr_hist_st = self.conn.prepare(
            "SELECT a.name, h.old_value, h.new_value
             FROM player_attribute_history h
             JOIN attribute a ON a.attribute_id = h.attribute_id
             JOIN scan s ON s.scan_id = h.scan_id
             WHERE h.person_uid = ?1
               AND s.save_id = ?2
               AND s.status = 'complete'
               AND h.scan_id >= ?3
             ORDER BY h.scan_id ASC",
        )?;

        let mut players = Vec::with_capacity(raw_players.len());
        for (uid, name, age, position, team_type, on_loan, loan_club, ca, pa, forecast_ca, value) in raw_players {
            let base: Option<(i64, i64, Option<i64>)> = base_snap_st
                .query_row(params![uid, save_id, baseline_scan_id], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .ok()
                .or_else(|| {
                    first_snap_st
                        .query_row(params![uid, save_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                        .ok()
                });

            let (ca_delta, pa_delta, value_delta) = match base {
                Some((b_ca, b_pa, b_val)) => (
                    ca - b_ca,
                    pa - b_pa,
                    match (value, b_val) {
                        (Some(v), Some(bv)) => Some(v - bv),
                        _ => None,
                    },
                ),
                None => (0, 0, None),
            };

            // Aggregate per-attribute changes in [attr_min_scan_id .. latest].
            let mut by_attr: HashMap<String, (i64, i64)> = HashMap::new();
            let attr_rows = attr_hist_st.query_map(params![uid, save_id, attr_min_scan_id], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
            })?;
            for r in attr_rows {
                let (attr_name, old_v, new_v) = r?;
                by_attr
                    .entry(attr_name)
                    .and_modify(|e| e.1 = new_v)
                    .or_insert((old_v, new_v));
            }

            let mut deltas: Vec<AttrDelta> = by_attr
                .into_iter()
                .filter_map(|(attribute, (old_value, new_value))| {
                    let delta = new_value - old_value;
                    if delta == 0 {
                        None
                    } else {
                        Some(AttrDelta { attribute, old_value, new_value, delta })
                    }
                })
                .collect();
            let attr_net: i64 = deltas.iter().map(|d| d.delta).sum();
            deltas.sort_by(|a, b| {
                b.delta
                    .abs()
                    .cmp(&a.delta.abs())
                    .then_with(|| b.delta.cmp(&a.delta))
                    .then_with(|| a.attribute.cmp(&b.attribute))
            });
            deltas.truncate(4);

            players.push(SquadMoverRow {
                uid,
                name,
                age,
                position,
                team_type,
                on_loan,
                loan_club,
                ca,
                pa,
                forecast_ca,
                value,
                ca_delta,
                pa_delta,
                value_delta,
                attr_net,
                top_attr_changes: deltas,
            });
        }

        Ok(Some(SquadDevelopmentView {
            club_uid,
            range,
            scan_count,
            from_date,
            to_date,
            players,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::subtract_months;

    #[test]
    fn subtracts_months_across_years_and_leap_days() {
        assert_eq!(subtract_months("2027-01-15", 3).as_deref(), Some("2026-10-15"));
        assert_eq!(subtract_months("2027-05-31", 3).as_deref(), Some("2027-02-28"));
        assert_eq!(subtract_months("2028-05-31", 3).as_deref(), Some("2028-02-29"));
        assert_eq!(subtract_months("2027-08-01", 12).as_deref(), Some("2026-08-01"));
    }
}
