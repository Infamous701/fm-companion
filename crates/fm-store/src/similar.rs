//! "Similar Players" finder: locates players with matching position and attribute profile
//! (weighted toward the target player's best role), with optional Younger, Cheaper, and
//! Exclude My Team filters.

use std::collections::{HashMap, HashSet};

use rusqlite::{OptionalExtension, params, params_from_iter, types::Value};
use serde::{Deserialize, Serialize};

use crate::{Result, Store, roles};

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Default, Deserialize)]
pub struct SimilarPlayersQuery {
    #[serde(default)]
    pub younger: bool,
    #[serde(default)]
    pub cheaper: bool,
    #[serde(default)]
    pub exclude_my_club: bool,
    pub limit: Option<u32>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SimilarPlayer {
    pub uid: u32,
    pub name: String,
    pub age: Option<i64>,
    pub nation: Option<String>,
    pub nation_uid: Option<u32>,
    pub club: Option<String>,
    pub club_uid: Option<u32>,
    pub position: Option<String>,
    pub ca: i64,
    pub pa: i64,
    pub value: Option<i64>,
    /// `value` is the app's estimate, not the game's: he is not for sale, so the game gives none (`crate::value`).
    pub value_estimate: bool,
    pub not_for_sale: bool,
    pub weekly_wage: Option<i64>,
    /// 0..=99 similarity match percentage combining profile shape and attribute closeness.
    pub similarity: i64,
    /// Up to 3 shared standout attribute keys (e.g. `"dribbling"`, `"vision"`).
    pub shared_attrs: Vec<String>,
}

const OUTFIELD_ATTRS: &[&str] = &[
    "corners", "crossing", "dribbling", "finishing", "first_touch", "free_kick_taking",
    "heading", "long_shots", "long_throws", "marking", "passing", "penalty_taking",
    "tackling", "technique", "aggression", "anticipation", "bravery", "composure",
    "concentration", "decisions", "determination", "flair", "leadership", "off_the_ball",
    "positioning", "teamwork", "vision", "work_rate", "acceleration", "agility",
    "balance", "jumping_reach", "natural_fitness", "pace", "stamina", "strength",
];

const GK_ATTRS: &[&str] = &[
    "aerial_reach", "command_of_area", "communication", "eccentricity", "first_touch",
    "handling", "kicking", "one_on_ones", "passing", "punching", "reflexes",
    "rushing_out", "throwing", "anticipation", "bravery", "composure",
    "concentration", "decisions", "determination", "leadership", "positioning",
    "teamwork", "acceleration", "agility", "balance", "jumping_reach",
    "natural_fitness", "pace", "stamina", "strength",
];

fn compatible_positions(pos: &str) -> &'static [&'static str] {
    match pos {
        "GK" => &["GK"],
        "DC" => &["DC"],
        "DL" | "WBL" => &["DL", "WBL"],
        "DR" | "WBR" => &["DR", "WBR"],
        "DM" => &["DM", "MC"],
        "MC" => &["MC", "DM", "AMC"],
        "AMC" => &["AMC", "MC", "AML", "AMR"],
        "ML" | "AML" => &["AML", "ML", "AMR", "AMC"],
        "MR" | "AMR" => &["AMR", "MR", "AML", "AMC"],
        "ST" => &["ST", "AML", "AMR", "AMC"],
        _ => &[],
    }
}

struct Candidate {
    uid: u32,
    name: String,
    age: Option<i64>,
    nation: Option<String>,
    nation_uid: Option<u32>,
    club: Option<String>,
    club_uid: Option<u32>,
    position: Option<String>,
    ca: i64,
    pa: i64,
    value: Option<i64>,
    not_for_sale: bool,
    weekly_wage: Option<i64>,
}

impl Store {
    /// Finds players with the closest position and attribute profile to `uid`.
    pub fn similar_players(&self, uid: u32, q: &SimilarPlayersQuery) -> Result<Vec<SimilarPlayer>> {
        let limit = q.limit.unwrap_or(12).clamp(1, 30) as usize;

        let target_row: Option<(i64, i64, Option<String>, Option<String>, Option<i64>, Option<i64>, Option<i64>)> =
            self.conn
                .query_row(
                    "SELECT pe.is_female, pl.current_ability, pl.best_position, pe.birth_date,
                            pl.value, co.weekly_wage,
                            (SELECT my_club_uid FROM scan WHERE status = 'complete' ORDER BY scan_id DESC LIMIT 1)
                     FROM person pe
                     JOIN player pl ON pl.person_uid = pe.person_uid
                     LEFT JOIN contract co ON co.person_uid = pe.person_uid
                     WHERE pe.person_uid = ?1",
                    params![uid],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?)),
                )
                .optional()?;
        let Some((is_female, target_ca, best_pos, target_birth, target_value, target_wage, my_club_uid)) = target_row
        else {
            return Ok(Vec::new());
        };

        let ref_date: String = self
            .conn
            .query_row(
                "SELECT COALESCE((SELECT game_date FROM scan WHERE game_date IS NOT NULL AND game_date >= '1990-01-01'
                                  ORDER BY scan_id DESC LIMIT 1), date('now'))",
                [],
                |r| r.get(0),
            )?;

        // Load target player's attributes and positions to determine role-key weighting
        let mut t_attr_st = self.conn.prepare(
            "SELECT a.name, pa.value FROM player_attribute pa
             JOIN attribute a ON a.attribute_id = pa.attribute_id
             WHERE pa.person_uid = ?1",
        )?;
        let target_attrs: HashMap<String, f64> = t_attr_st
            .query_map(params![uid], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as f64)))?
            .collect::<rusqlite::Result<_>>()?;
        if target_attrs.is_empty() {
            return Ok(Vec::new());
        }

        let mut t_pos_st = self
            .conn
            .prepare("SELECT position, rating FROM player_position WHERE person_uid = ?1")?;
        let target_positions: HashMap<String, i64> = t_pos_st
            .query_map(params![uid], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))?
            .collect::<rusqlite::Result<_>>()?;

        let mut key_attrs: HashSet<String> = HashSet::new();
        let mut pref_attrs: HashSet<String> = HashSet::new();
        if let Some(rr) = roles::rate(&target_attrs, &target_positions) {
            if let Some(role) = rr
                .positions
                .iter()
                .find(|p| p.position == rr.best.position)
                .and_then(|p| p.roles.iter().find(|r| r.name == rr.best.name))
            {
                for k in &role.key {
                    key_attrs.insert(k.clone());
                }
                for p in &role.preferable {
                    pref_attrs.insert(p.clone());
                }
            }
        }

        let is_gk = best_pos.as_deref() == Some("GK");
        let attr_list = if is_gk { GK_ATTRS } else { OUTFIELD_ATTRS };
        let weights: Vec<(&str, f64, f64)> = attr_list
            .iter()
            .filter_map(|&k| {
                let v = *target_attrs.get(k)?;
                let w = if key_attrs.contains(k) {
                    2.2
                } else if pref_attrs.contains(k) {
                    1.4
                } else {
                    1.0
                };
                Some((k, v, w))
            })
            .collect();
        if weights.is_empty() {
            return Ok(Vec::new());
        }

        // Pre-filter candidate pool by gender, position compatibility, ability window, and user toggles
        let ca_floor = (target_ca - if q.younger || q.cheaper { 65 } else { 45 }).max(1);
        let compat = best_pos.as_deref().map(compatible_positions).unwrap_or(&[]);

        let mut sql = String::from(
            "SELECT pe.person_uid, pe.display_name,
                    CASE WHEN pe.birth_date IS NOT NULL
                         THEN CAST((julianday(?) - julianday(pe.birth_date)) / 365.2425 AS INTEGER)
                    END AS age,
                    n.name, pe.nation_uid, c.name, co.club_uid,
                    pl.best_position, pl.current_ability, pl.potential_ability,
                    pl.value, IFNULL(co.not_for_sale, 0), co.weekly_wage
             FROM person pe
             JOIN player pl ON pl.person_uid = pe.person_uid
             LEFT JOIN nation n ON n.nation_uid = pe.nation_uid
             LEFT JOIN contract co ON co.person_uid = pe.person_uid
             LEFT JOIN club c ON c.club_uid = co.club_uid
             WHERE pe.person_uid != ?
               AND pe.is_female = ?
               AND pl.current_ability >= ?",
        );

        let mut bind: Vec<Value> = vec![
            Value::Text(ref_date),
            Value::Integer(uid as i64),
            Value::Integer(is_female),
            Value::Integer(ca_floor),
        ];

        if let Some(ref pos) = best_pos {
            if !compat.is_empty() {
                let placeholders = (0..compat.len()).map(|_| "?").collect::<Vec<_>>().join(",");
                for p in compat {
                    bind.push(Value::Text((*p).to_string()));
                }
                bind.push(Value::Text(pos.clone()));
                sql.push_str(&format!(
                    " AND (pl.best_position IN ({placeholders})
                       OR EXISTS (SELECT 1 FROM player_position pp
                                  WHERE pp.person_uid = pe.person_uid AND pp.position = ? AND pp.rating >= 15))"
                ));
            }
        }
        if q.younger {
            if let Some(ref bd) = target_birth {
                bind.push(Value::Text(bd.clone()));
                sql.push_str(" AND pe.birth_date IS NOT NULL AND pe.birth_date >= ?");
            }
        }
        if q.cheaper {
            if let Some(tv) = target_value {
                bind.push(Value::Integer(tv));
                sql.push_str(" AND IFNULL(co.not_for_sale, 0) = 0 AND (pl.value IS NULL OR pl.value < ?)");
            } else if let Some(tw) = target_wage {
                bind.push(Value::Integer(tw));
                sql.push_str(" AND (co.weekly_wage IS NULL OR co.weekly_wage < ?)");
            }
        }
        if q.exclude_my_club {
            if let Some(mc) = my_club_uid {
                bind.push(Value::Integer(mc));
                sql.push_str(" AND (co.club_uid IS NULL OR co.club_uid != ?)");
            }
        }

        // Pull top 450 closest/strongest candidates for exact attribute vector scoring
        if q.younger || q.cheaper {
            sql.push_str(" ORDER BY pl.current_ability DESC, pl.potential_ability DESC LIMIT 450");
        } else {
            bind.push(Value::Integer(target_ca));
            sql.push_str(" ORDER BY ABS(pl.current_ability - ?) ASC, pl.potential_ability DESC LIMIT 450");
        }

        let mut cand_st = self.conn.prepare(&sql)?;
        let candidates: Vec<Candidate> = cand_st
            .query_map(params_from_iter(bind.iter()), |r| {
                Ok(Candidate {
                    uid: r.get(0)?,
                    name: r.get(1)?,
                    age: r.get(2)?,
                    nation: r.get(3)?,
                    nation_uid: r.get(4)?,
                    club: r.get(5)?,
                    club_uid: r.get(6)?,
                    position: r.get(7)?,
                    ca: r.get(8)?,
                    pa: r.get(9)?,
                    value: r.get(10)?,
                    not_for_sale: r.get::<_, i64>(11)? != 0,
                    weekly_wage: r.get(12)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;

        if candidates.is_empty() {
            return Ok(Vec::new());
        }

        // Batch-load attributes for all candidates in one query
        let uid_list = candidates.iter().map(|c| c.uid.to_string()).collect::<Vec<_>>().join(",");
        let attr_sql = format!(
            "SELECT pa.person_uid, a.name, pa.value
             FROM player_attribute pa
             JOIN attribute a ON a.attribute_id = pa.attribute_id
             WHERE pa.person_uid IN ({uid_list})"
        );
        let mut attr_map: HashMap<u32, HashMap<String, f64>> = HashMap::with_capacity(candidates.len());
        let mut a_st = self.conn.prepare(&attr_sql)?;
        let rows = a_st.query_map([], |r| {
            Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)? as f64))
        })?;
        for row in rows {
            let (puid, name, val) = row?;
            attr_map.entry(puid).or_default().insert(name, val);
        }

        // Score every candidate: weighted cosine (shape) + weighted L1 closeness (level)
        let marks = crate::value::ValueMarks::load(&self.conn)?;
        let mut scored: Vec<(f64, SimilarPlayer)> = Vec::with_capacity(candidates.len());
        for cand in candidates {
            let Some(cattrs) = attr_map.get(&cand.uid) else { continue };
            let mut dot = 0.0;
            let mut norm_t = 0.0;
            let mut norm_c = 0.0;
            let mut w_diff = 0.0;
            let mut w_sum = 0.0;
            let mut shared: Vec<(&str, f64)> = Vec::new();

            for &(k, tv, w) in &weights {
                let Some(&cv) = cattrs.get(k) else { continue };
                dot += w * tv * cv;
                norm_t += w * tv * tv;
                norm_c += w * cv * cv;
                w_diff += w * (tv - cv).abs();
                w_sum += w;
                if tv >= 13.0 && cv >= 13.0 && (tv - cv).abs() <= 3.0 {
                    shared.push((k, w * (tv.min(cv))));
                }
            }
            if w_sum == 0.0 || norm_t == 0.0 || norm_c == 0.0 {
                continue;
            }
            let cosine = (dot / (norm_t.sqrt() * norm_c.sqrt())).clamp(0.0, 1.0);
            let closeness = (1.0 - (w_diff / (w_sum * 19.0))).clamp(0.0, 1.0);
            // Shape counts 55%, absolute level 45% (so younger/cheaper clones still score well on shape)
            let raw = 0.55 * cosine + 0.45 * closeness;
            // Stretch realistic FM range (0.72..1.0) slightly for clearer separation, capped at 99%
            let pct = (raw * 100.0).round().clamp(1.0, 99.0) as i64;

            shared.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            let shared_attrs = shared.into_iter().take(3).map(|(k, _)| k.to_string()).collect();

            scored.push((
                raw,
                SimilarPlayer {
                    uid: cand.uid,
                    name: cand.name,
                    age: cand.age,
                    nation: cand.nation,
                    nation_uid: cand.nation_uid,
                    club: cand.club,
                    club_uid: cand.club_uid,
                    position: cand.position,
                    ca: cand.ca,
                    pa: cand.pa,
                    value: cand.value,
                    value_estimate: marks.estimate(cand.uid),
                    not_for_sale: cand.not_for_sale,
                    weekly_wage: cand.weekly_wage,
                    similarity: pct,
                    shared_attrs,
                },
            ));
        }

        scored.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.1.ca.cmp(&a.1.ca))
        });
        Ok(scored.into_iter().take(limit).map(|(_, p)| p).collect())
    }
}
