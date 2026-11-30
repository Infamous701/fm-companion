//! Squad analysis: dynamically discovers the best tactically valid formations for the user's club
//! (ranked purely by XI average role score, with optional Back-4/Back-3-5 filter, asymmetric shapes,
//! and "Build around" pinned players), surfaces squad-level areas of concern (tactic & instruction
//! fit, depth/role gaps, lifecycle risks), and flags per-player concerns.

use std::collections::{HashMap, HashSet};

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::squad::{assign, cover, Cover, SquadMode, SquadSelection, TacticInfo, MIN_SQUAD_RATING};
use crate::{Result, Store};

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackLineFilter {
    #[default]
    All,
    Back4,
    Back3Or5,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinnedPlayer {
    pub uid: u32,
    /// Specific position to lock the player into (e.g. "WBR"), or `None` for any eligible position.
    pub position: Option<String>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SquadAnalysisOptions {
    #[serde(default)]
    pub mode: SquadMode,
    #[serde(default)]
    pub back_line: BackLineFilter,
    #[serde(default)]
    pub allow_asymmetric: bool,
    #[serde(default)]
    pub pinned: Vec<PinnedPlayer>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ConcernSeverity {
    High,
    Medium,
    Low,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ConcernCategory {
    TacticFit,
    Depth,
    Lifecycle,
    Profile,
    Player,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PillarStatus {
    Strong,
    Solid,
    Weak,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FormationSlot {
    pub index: usize,
    pub position: String,
    pub uid: Option<u32>,
    pub name: Option<String>,
    pub short_name: Option<String>,
    pub role: Option<String>,
    pub score: Option<f64>,
    pub ability: Option<i64>,
    pub cover: Cover,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FormationFit {
    pub name: String,
    pub positions: Vec<String>,
    pub is_current: bool,
    pub is_asymmetric: bool,
    pub xi_avg: f64,
    pub xi_total: f64,
    pub delta_vs_current: Option<f64>,
    pub fit_score: f64,
    pub filled_slots: usize,
    pub covered_slots: usize,
    pub thin_slots: usize,
    pub uncovered_slots: usize,
    pub top11_fit: usize,
    pub dropped_top_players: Vec<String>,
    pub weakest_position: Option<String>,
    pub weakest_score: Option<f64>,
    pub slots: Vec<FormationSlot>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SquadPlayerOption {
    pub uid: u32,
    pub name: String,
    pub short_name: String,
    pub best_position: String,
    pub positions: Vec<String>,
    pub best_score: f64,
    pub ability: i64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ConcernPlayerRef {
    pub uid: u32,
    pub name: String,
    pub note: String,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SquadConcern {
    pub id: String,
    pub severity: ConcernSeverity,
    pub category: ConcernCategory,
    pub title: String,
    pub detail: String,
    pub players: Vec<ConcernPlayerRef>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlayerConcernItem {
    pub severity: ConcernSeverity,
    pub category: ConcernCategory,
    pub label: String,
    pub detail: String,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlayerConcerns {
    pub uid: u32,
    pub name: String,
    pub short_name: String,
    pub position: String,
    pub age: Option<i64>,
    pub ability: i64,
    pub nation_uid: Option<u32>,
    pub first_team: bool,
    pub starter_slot: Option<usize>,
    pub starter_position: Option<String>,
    pub starter_role: Option<String>,
    pub items: Vec<PlayerConcernItem>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AttributePillar {
    pub key: String,
    pub label: String,
    pub avg: f64,
    pub squad_avg: f64,
    pub status: PillarStatus,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ProfileBucket {
    pub label: String,
    pub count: usize,
    pub tone: String,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AttrAvg {
    pub label: String,
    pub avg: f64,
    pub league_avg: Option<f64>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ValuedPlayer {
    pub uid: u32,
    pub short_name: String,
    pub value: i64,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SquadGrowth {
    pub avg_ca: f64,
    pub avg_pa: f64,
    pub pa_headroom: f64,
    pub net_3y_ca: Option<f64>,
    pub developing: usize,
    pub peaked: usize,
    pub declining: usize,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SquadFinances {
    pub weekly_wage_total: i64,
    pub top3_wage_pct: f64,
    pub age30_wage_pct: f64,
    pub total_value: i64,
    pub top_valued: Vec<ValuedPlayer>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SquadComposition {
    pub domestic_count: usize,
    pub foreign_count: usize,
    pub left_footed: usize,
    pub right_footed: usize,
    pub either_footed: usize,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LeagueBenchmark {
    pub league_name: String,
    pub club_count: usize,
    pub avg_ca: f64,
    pub league_avg_ca: f64,
    pub ca_rank: usize,
    pub avg_pa: f64,
    pub league_avg_pa: f64,
    pub pa_rank: usize,
    pub avg_age: f64,
    pub league_avg_age: f64,
    pub age_rank: usize,
    pub weekly_wage: i64,
    pub league_avg_wage: i64,
    pub wage_rank: usize,
    pub total_value: i64,
    pub league_avg_value: i64,
    pub value_rank: usize,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SquadProfile {
    pub first_team_count: usize,
    pub xi_avg_age: Option<f64>,
    pub age_buckets: Vec<ProfileBucket>,
    pub contract_buckets: Vec<ProfileBucket>,
    pub xi_strengths: Vec<AttrAvg>,
    pub xi_weaknesses: Vec<AttrAvg>,
    pub xi_consistency: Option<f64>,
    pub xi_important_matches: Option<f64>,
    pub xi_professionalism: Option<f64>,
    pub xi_injury_proneness: Option<f64>,
    pub growth: SquadGrowth,
    pub finances: SquadFinances,
    pub composition: SquadComposition,
    pub league: Option<LeagueBenchmark>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SquadAnalysisView {
    pub club_uid: u32,
    pub club_name: String,
    pub game_date: String,
    pub mode: SquadMode,
    pub needs_rescan: bool,
    pub tactic: Option<TacticInfo>,
    pub current_formation: Option<FormationFit>,
    pub current_formation_rank: Option<usize>,
    pub formations: Vec<FormationFit>,
    pub squad_players: Vec<SquadPlayerOption>,
    pub pillars: Vec<AttributePillar>,
    pub profile: Option<SquadProfile>,
    pub concerns: Vec<SquadConcern>,
    pub player_concerns: Vec<PlayerConcerns>,
}

/// Internal per-player record loaded once for the club.
struct ClubPlayer {
    uid: u32,
    name: String,
    short_name: String,
    best_position: String,
    age: Option<i64>,
    contract_expires: Option<String>,
    ca: i64,
    pa: i64,
    forecast_ca: Option<i64>,
    nation_uid: Option<u32>,
    second_nation_uid: Option<u32>,
    weekly_wage: Option<i64>,
    value: Option<i64>,
    left_foot: Option<i64>,
    right_foot: Option<i64>,
    first_team: bool,
    professionalism: Option<i64>,
    temperament: Option<i64>,
    controversy: Option<i64>,
    attrs: HashMap<String, i64>,
    pos_ratings: HashMap<String, i64>,
    /// Best `(role, score)` per position rated 15+ in the active `SquadMode`.
    best_at: HashMap<String, (String, f64)>,
}

impl ClubPlayer {
    fn ability(&self, mode: SquadMode) -> i64 {
        match mode {
            SquadMode::Now => self.ca,
            SquadMode::Forecast => self.forecast_ca.unwrap_or(self.ca),
            SquadMode::Pa => self.pa,
        }
    }

    fn attr(&self, key: &str) -> Option<i64> {
        self.attrs.get(key).copied()
    }
}

struct GeneratedFormation {
    name: String,
    positions: Vec<String>,
    is_asymmetric: bool,
}

/// Generates all tactically valid 11-player FM formations matching `back_line` and `allow_asymmetric`.
fn generate_formations(back_line: BackLineFilter, allow_asymmetric: bool) -> Vec<GeneratedFormation> {
    let mut out = Vec::new();
    let mut seen: HashSet<Vec<String>> = HashSet::new();

    let def_left_opts: &[Option<&str>] = &[None, Some("DL"), Some("WBL")];
    let def_right_opts: &[Option<&str>] = &[None, Some("DR"), Some("WBR")];
    let mid_left_opts: &[Option<&str>] = &[None, Some("ML"), Some("AML")];
    let mid_right_opts: &[Option<&str>] = &[None, Some("MR"), Some("AMR")];

    for dc in 2..=3usize {
        for &dl in def_left_opts {
            for &dr in def_right_opts {
                let def_sym = matches!((dl, dr), (None, None) | (Some("DL"), Some("DR")) | (Some("WBL"), Some("WBR")));
                if !allow_asymmetric && !def_sym {
                    continue;
                }
                let flank_def = usize::from(dl.is_some()) + usize::from(dr.is_some());
                let total_def = dc + flank_def;
                if !(3..=5).contains(&total_def) {
                    continue;
                }
                match back_line {
                    BackLineFilter::All => {}
                    BackLineFilter::Back4 => {
                        if !(dc == 2 && flank_def == 2) {
                            continue;
                        }
                    }
                    BackLineFilter::Back3Or5 => {
                        if dc != 3 {
                            continue;
                        }
                    }
                }

                for &ml in mid_left_opts {
                    for &mr in mid_right_opts {
                        let mid_sym = matches!((ml, mr), (None, None) | (Some("ML"), Some("MR")) | (Some("AML"), Some("AMR")));
                        if !allow_asymmetric && !mid_sym {
                            continue;
                        }
                        // Avoid awkward WBL+ML / WBR+MR overlap on the same flank.
                        if (dl == Some("WBL") && ml == Some("ML")) || (dr == Some("WBR") && mr == Some("MR")) {
                            continue;
                        }
                        // Every valid shape needs width on both flanks (either defensive or attacking/mid flank).
                        if (dl.is_none() && ml.is_none()) || (dr.is_none() && mr.is_none()) {
                            continue;
                        }

                        let flank_mid = usize::from(ml.is_some()) + usize::from(mr.is_some());
                        let used = 1 + total_def + flank_mid;
                        if used >= 11 {
                            continue;
                        }
                        let rem = 11 - used; // split across DM + MC + AMC + ST

                        for st in 1..=3usize {
                            if st > rem {
                                continue;
                            }
                            let mid_rem = rem - st;
                            for dm in 0..=2usize {
                                if dm > mid_rem {
                                    continue;
                                }
                                for mc in 0..=3usize {
                                    if dm + mc > mid_rem {
                                        continue;
                                    }
                                    let amc = mid_rem - dm - mc;
                                    if amc > 2 {
                                        continue;
                                    }
                                    // Need at least 1 central midfielder (DM or MC) and at most 4 central mids total.
                                    if dm + mc == 0 || dm + mc + amc > 4 {
                                        continue;
                                    }
                                    // Don't stack both 2 DM and 2 MC together (leaves no room / unrealistic).
                                    if dm >= 2 && mc >= 2 {
                                        continue;
                                    }

                                    let mut pos = Vec::with_capacity(11);
                                    pos.push("GK".to_string());
                                    if let Some(p) = dr {
                                        pos.push(p.to_string());
                                    }
                                    for _ in 0..dc {
                                        pos.push("DC".to_string());
                                    }
                                    if let Some(p) = dl {
                                        pos.push(p.to_string());
                                    }
                                    for _ in 0..dm {
                                        pos.push("DM".to_string());
                                    }
                                    if mr == Some("MR") {
                                        pos.push("MR".to_string());
                                    }
                                    for _ in 0..mc {
                                        pos.push("MC".to_string());
                                    }
                                    if ml == Some("ML") {
                                        pos.push("ML".to_string());
                                    }
                                    if mr == Some("AMR") {
                                        pos.push("AMR".to_string());
                                    }
                                    for _ in 0..amc {
                                        pos.push("AMC".to_string());
                                    }
                                    if ml == Some("AML") {
                                        pos.push("AML".to_string());
                                    }
                                    for _ in 0..st {
                                        pos.push("ST".to_string());
                                    }

                                    let sig = shape_signature(&pos);
                                    if !seen.insert(sig) {
                                        continue;
                                    }
                                    let is_asymmetric = !def_sym || !mid_sym;
                                    let name = name_formation(dc, dl, dr, dm, mc, ml, mr, amc, st, is_asymmetric);
                                    out.push(GeneratedFormation { name, positions: pos, is_asymmetric });
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn name_formation(
    dc: usize,
    dl: Option<&str>,
    dr: Option<&str>,
    dm: usize,
    mc: usize,
    ml: Option<&str>,
    mr: Option<&str>,
    amc: usize,
    st: usize,
    is_asymmetric: bool,
) -> String {
    let wb = usize::from(dl == Some("WBL")) + usize::from(dr == Some("WBR"));
    let fb = usize::from(dl == Some("DL")) + usize::from(dr == Some("DR"));
    let wm = usize::from(ml == Some("ML")) + usize::from(mr == Some("MR"));
    let wg = usize::from(ml == Some("AML")) + usize::from(mr == Some("AMR"));

    let def_line = dc + fb + wb;
    let mid_line = dm + mc + wm;
    let am_line = amc + wg;

    let front_three = amc == 0 && wg == 2 && st == 1;
    let base = if dm > 0 && mc > 0 {
        // Split DM and MC bands so 1 DM (e.g. 4-1-2-3) and 2 DM (e.g. 4-2-1-3) are always distinct.
        let mc_band = mc + wm;
        if am_line == 0 {
            format!("{def_line}-{dm}-{mc_band}-{st}")
        } else if front_three {
            format!("{def_line}-{dm}-{mc_band}-3")
        } else {
            format!("{def_line}-{dm}-{mc_band}-{am_line}-{st}")
        }
    } else if am_line == 0 {
        format!("{def_line}-{mid_line}-{st}")
    } else if front_three && (mid_line == 3 || mid_line == 2) {
        format!("{def_line}-{mid_line}-3")
    } else if amc == 0 && wg == 2 && st == 2 && mid_line == 2 {
        format!("{def_line}-2-4")
    } else {
        format!("{def_line}-{mid_line}-{am_line}-{st}")
    };

    let mut tags: Vec<String> = Vec::new();
    if dm > 0 {
        tags.push("DM".into());
    }
    if wb > 0 {
        tags.push("WB".into());
    }
    let collapsed_front =
        front_three && (dm > 0 && mc > 0 || mid_line == 3 || mid_line == 2)
        || (!(dm > 0 && mc > 0) && amc == 0 && wg == 2 && st == 2 && mid_line == 2);
    if wg == 2 && collapsed_front {
        tags.push("Wide".into());
    } else if wg == 2 {
        tags.push("AM Wide".into());
    } else if wm == 2 && base != "4-4-2" {
        tags.push("Wide".into());
    } else if wg == 0 && wm == 0 && wb == 0 {
        tags.push("Narrow".into());
    }
    if is_asymmetric {
        let mut asym_parts = Vec::new();
        if !matches!((dl, dr), (None, None) | (Some("DL"), Some("DR")) | (Some("WBL"), Some("WBR"))) {
            asym_parts.push(format!("{}/{}", dl.unwrap_or("–"), dr.unwrap_or("–")));
        }
        if !matches!((ml, mr), (None, None) | (Some("ML"), Some("MR")) | (Some("AML"), Some("AMR"))) {
            asym_parts.push(format!("{}/{}", ml.unwrap_or("–"), mr.unwrap_or("–")));
        }
        if asym_parts.is_empty() {
            tags.push("Asym".into());
        } else {
            tags.push(format!("Asym ({})", asym_parts.join(", ")));
        }
    }

    if tags.is_empty() {
        base
    } else {
        format!("{base} {}", tags.join(" "))
    }
}

fn shape_signature(positions: &[String]) -> Vec<String> {
    let mut s = positions.to_vec();
    s.sort();
    s
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn months_until(from_iso: &str, to_iso: &str) -> Option<i64> {
    let parse = |s: &str| -> Option<(i64, i64, i64)> {
        let mut parts = s.split('-');
        let y: i64 = parts.next()?.parse().ok()?;
        let m: i64 = parts.next()?.parse().ok()?;
        let d: i64 = parts.next()?.get(..2)?.parse().ok()?;
        Some((y, m, d))
    };
    let (y1, m1, d1) = parse(from_iso)?;
    let (y2, m2, d2) = parse(to_iso)?;
    Some((y2 - y1) * 12 + (m2 - m1) + if d2 >= d1 { 0 } else { -1 })
}

/// Identifies the club's top 11 players (1 best GK + top 10 outfielders by best role score).
fn identify_top11(players: &[ClubPlayer], at_pa: bool) -> Vec<usize> {
    let mut gks: Vec<(usize, f64)> = players
        .iter()
        .enumerate()
        .filter(|(_, p)| at_pa || p.first_team)
        .filter_map(|(i, p)| p.best_at.get("GK").map(|(_, s)| (i, *s)))
        .collect();
    gks.sort_by(|a, b| b.1.total_cmp(&a.1));

    let best_gk = gks.first().map(|(i, _)| *i);

    let mut outfield: Vec<(usize, f64)> = players
        .iter()
        .enumerate()
        .filter(|(i, p)| Some(*i) != best_gk && (at_pa || p.first_team))
        .filter_map(|(i, p)| {
            let best = p
                .best_at
                .iter()
                .filter(|(pos, _)| pos.as_str() != "GK")
                .map(|(_, (_, s))| *s)
                .fold(0.0_f64, f64::max);
            (best > 0.0).then_some((i, best))
        })
        .collect();
    outfield.sort_by(|a, b| b.1.total_cmp(&a.1));

    let mut top = Vec::with_capacity(11);
    if let Some(gk) = best_gk {
        top.push(gk);
    }
    for (i, _) in outfield.into_iter().take(10) {
        top.push(i);
    }
    top
}

/// Builds a `FormationFit` directly from the user's in-game picked XI (`squad.slots`) so the
/// "Your Formation" pitch and footer row mirror the exact players and tactic roles from FM.
fn formation_from_picked_squad(
    name: &str,
    squad_slots: &[crate::squad::SlotPick],
    players: &[ClubPlayer],
    top11: &[usize],
) -> FormationFit {
    let mut slots = Vec::with_capacity(squad_slots.len());
    let mut positions = Vec::with_capacity(squad_slots.len());
    let mut picked_uids: HashSet<u32> = HashSet::new();
    let mut xi_total = 0.0_f64;
    let mut filled = 0usize;
    let mut weakest_position: Option<String> = None;
    let mut weakest_score: Option<f64> = None;
    let mut covered_slots = 0usize;
    let mut thin_slots = 0usize;
    let mut empty_cover_slots = 0usize;

    for s in squad_slots {
        positions.push(s.position.clone());
        match s.cover {
            Cover::Covered => covered_slots += 1,
            Cover::Thin => thin_slots += 1,
            Cover::None => empty_cover_slots += 1,
        }
        if let Some(st) = &s.starter {
            picked_uids.insert(st.uid);
            xi_total += st.score;
            filled += 1;
            if weakest_score.is_none_or(|w| st.score < w) {
                weakest_score = Some(st.score);
                weakest_position = Some(s.position.clone());
            }
            slots.push(FormationSlot {
                index: s.index,
                position: s.position.clone(),
                uid: Some(st.uid),
                name: Some(st.name.clone()),
                short_name: Some(st.short_name.clone()),
                role: Some(st.role.clone()),
                score: Some(round2(st.score)),
                ability: Some(st.ability),
                cover: s.cover,
            });
        } else {
            slots.push(FormationSlot {
                index: s.index,
                position: s.position.clone(),
                uid: None,
                name: None,
                short_name: None,
                role: s.role.clone(),
                score: None,
                ability: None,
                cover: s.cover,
            });
        }
    }

    let xi_avg = if filled > 0 { xi_total / filled as f64 } else { 0.0 };
    let mut top11_fit = 0usize;
    let mut dropped_top_players = Vec::new();
    for &pi in top11 {
        let pl = &players[pi];
        if picked_uids.contains(&pl.uid) {
            top11_fit += 1;
        } else {
            dropped_top_players.push(pl.short_name.clone());
        }
    }

    FormationFit {
        name: name.to_string(),
        positions,
        is_current: true,
        is_asymmetric: false,
        xi_avg,
        xi_total,
        fit_score: xi_avg,
        delta_vs_current: Some(0.0),
        top11_fit,
        dropped_top_players,
        weakest_position,
        weakest_score: weakest_score.map(round2),
        filled_slots: filled,
        covered_slots,
        thin_slots,
        uncovered_slots: empty_cover_slots,
        slots,
    }
}

fn score_formation(
    name: &str,
    positions: &[String],
    is_current: bool,
    is_asymmetric: bool,
    players: &[ClubPlayer],
    top11: &[usize],
    pinned: &[PinnedPlayer],
    mode: SquadMode,
) -> Option<FormationFit> {
    let at_pa = mode == SquadMode::Pa;
    let pin_map: HashMap<u32, Option<&str>> = pinned
        .iter()
        .map(|p| (p.uid, p.position.as_deref()))
        .collect();

    // Quick feasibility check for position-locked pins.
    if !pinned.is_empty() {
        let mut pos_counts: HashMap<&str, usize> = HashMap::new();
        for p in positions {
            *pos_counts.entry(p.as_str()).or_default() += 1;
        }
        let mut req_counts: HashMap<&str, usize> = HashMap::new();
        for pin in pinned {
            if let Some(req_pos) = pin.position.as_deref() {
                *req_counts.entry(req_pos).or_default() += 1;
            }
        }
        for (req_pos, req_n) in req_counts {
            if pos_counts.get(req_pos).copied().unwrap_or(0) < req_n {
                return None;
            }
        }
    }

    let mut counts: HashMap<&str, usize> = HashMap::new();
    for p in positions {
        *counts.entry(p.as_str()).or_default() += 1;
    }

    // Score matrix: slots x players. Pinned players get a +500 boost on allowed slots so the
    // Hungarian solver always includes them while optimizing the rest of the XI globally.
    const PIN_BONUS: f64 = 500.0;
    let matrix: Vec<Vec<Option<f64>>> = positions
        .iter()
        .map(|pos| {
            players
                .iter()
                .map(|pl| {
                    let pin_req = pin_map.get(&pl.uid);
                    if let Some(Some(req_pos)) = pin_req {
                        if *req_pos != pos.as_str() {
                            return None;
                        }
                    }
                    pl.best_at.get(pos).map(|(_, sc)| {
                        let base = if !at_pa && !pl.first_team { *sc - 0.15 } else { *sc };
                        if pin_req.is_some() { base + PIN_BONUS } else { base }
                    })
                })
                .collect()
        })
        .collect();

    let picked = assign(&matrix);
    let starters: HashSet<usize> = picked.iter().filter_map(|&x| x).collect();

    // Verify all pinned players actually made the XI (and at their requested position if locked).
    if !pinned.is_empty() {
        for pin in pinned {
            let found = picked.iter().enumerate().any(|(slot_idx, opt_p)| {
                opt_p.is_some_and(|p_idx| {
                    players[p_idx].uid == pin.uid
                        && pin.position.as_deref().is_none_or(|rp| rp == positions[slot_idx].as_str())
                })
            });
            if !found {
                return None;
            }
        }
    }

    let mut slots = Vec::with_capacity(positions.len());
    let mut xi_total = 0.0;
    let mut filled_slots = 0usize;
    let mut covered_slots = 0usize;
    let mut thin_slots = 0usize;
    let mut uncovered_slots = 0usize;
    let mut weakest: Option<(String, f64)> = None;

    for (index, pos) in positions.iter().enumerate() {
        let needed = *counts.get(pos.as_str()).unwrap_or(&1);
        if let Some(p_idx) = picked[index] {
            let pl = &players[p_idx];
            let (role, score) = pl.best_at.get(pos).cloned().unwrap_or_default();
            xi_total += score;
            filled_slots += 1;
            if weakest.as_ref().is_none_or(|(_, ws)| score < *ws) {
                weakest = Some((pos.clone(), score));
            }
            let backups: Vec<f64> = players
                .iter()
                .enumerate()
                .filter(|(i, b)| !starters.contains(i) && (at_pa || b.first_team))
                .filter_map(|(_, b)| b.best_at.get(pos).map(|(_, s)| *s))
                .collect();
            let cov = cover(score, &backups, needed);
            match cov {
                Cover::Covered => covered_slots += 1,
                Cover::Thin => thin_slots += 1,
                Cover::None => uncovered_slots += 1,
            }
            slots.push(FormationSlot {
                index,
                position: pos.clone(),
                uid: Some(pl.uid),
                name: Some(pl.name.clone()),
                short_name: Some(pl.short_name.clone()),
                role: Some(role),
                score: Some(round2(score)),
                ability: Some(pl.ability(mode)),
                cover: cov,
            });
        } else {
            uncovered_slots += 1;
            slots.push(FormationSlot {
                index,
                position: pos.clone(),
                uid: None,
                name: None,
                short_name: None,
                role: None,
                score: None,
                ability: None,
                cover: Cover::None,
            });
        }
    }

    let xi_avg = if filled_slots > 0 { xi_total / 11.0 } else { 0.0 };
    // Pure XI Avg ranking (no depth penalty); unfilled slots still penalized heavily.
    let unfilled = positions.len().saturating_sub(filled_slots) as f64;
    let fit_score = xi_avg - unfilled * 2.0;

    let mut top11_fit = 0usize;
    let mut dropped_top_players = Vec::new();
    for &idx in top11 {
        if starters.contains(&idx) {
            top11_fit += 1;
        } else {
            dropped_top_players.push(players[idx].short_name.clone());
        }
    }

    Some(FormationFit {
        name: name.to_string(),
        positions: positions.to_vec(),
        is_current,
        is_asymmetric,
        xi_avg,
        xi_total,
        delta_vs_current: None,
        fit_score,
        filled_slots,
        covered_slots,
        thin_slots,
        uncovered_slots,
        top11_fit,
        dropped_top_players,
        weakest_position: weakest.as_ref().map(|(p, _)| p.clone()),
        weakest_score: weakest.map(|(_, s)| round2(s)),
        slots,
    })
}

impl Store {
    /// Computes best formations (default options: all back lines, symmetric, no pins), squad-level
    /// areas of concern, and per-player concerns for the user's club.
    pub fn squad_analysis(&self, mode: SquadMode) -> Result<Option<SquadAnalysisView>> {
        self.squad_analysis_with_options(&SquadAnalysisOptions { mode, ..Default::default() })
    }

    /// Full squad analysis with formation-discovery options (back-line filter, asymmetric toggle,
    /// and "Build around" pinned players).
    pub fn squad_analysis_with_options(&self, opts: &SquadAnalysisOptions) -> Result<Option<SquadAnalysisView>> {
        let mode = opts.mode;
        let Some(squad) = self.squad_view(mode, SquadSelection::Mine)? else {
            return Ok(None);
        };
        if squad.needs_rescan {
            return Ok(Some(SquadAnalysisView {
                club_uid: squad.club_uid,
                club_name: squad.club_name,
                game_date: squad.game_date,
                mode,
                needs_rescan: true,
                tactic: squad.tactic,
                current_formation: None,
                current_formation_rank: None,
                formations: Vec::new(),
                squad_players: Vec::new(),
                pillars: Vec::new(),
                profile: None,
                concerns: Vec::new(),
                player_concerns: Vec::new(),
            }));
        }

        let players = self.load_club_players(squad.club_uid, &squad.game_date, mode)?;
        if players.is_empty() {
            return Ok(None);
        }

        let at_pa = mode == SquadMode::Pa;
        let top11 = identify_top11(&players, at_pa);

        // Build selectable player list for "Build around" pin controls (first team + top prospects).
        let mut squad_players: Vec<SquadPlayerOption> = players
            .iter()
            .filter(|p| (at_pa || p.first_team) && !p.best_at.is_empty())
            .map(|p| {
                let mut pos_list: Vec<(String, f64)> = p.best_at.iter().map(|(pos, (_, sc))| (pos.clone(), *sc)).collect();
                pos_list.sort_by(|a, b| b.1.total_cmp(&a.1));
                let best_score = pos_list.first().map(|(_, s)| round2(*s)).unwrap_or(0.0);
                SquadPlayerOption {
                    uid: p.uid,
                    name: p.name.clone(),
                    short_name: p.short_name.clone(),
                    best_position: p.best_position.clone(),
                    positions: pos_list.into_iter().map(|(pos, _)| pos).collect(),
                    best_score,
                    ability: p.ability(mode),
                }
            })
            .collect();
        squad_players.sort_by(|a, b| b.best_score.total_cmp(&a.best_score).then(b.ability.cmp(&a.ability)));

        // 1. Dynamically generate & score all tactically valid formations.
        let current_positions: Option<Vec<String>> =
            (!squad.slots.is_empty()).then(|| squad.slots.iter().map(|s| s.position.clone()).collect());
        let current_sig = current_positions.as_deref().map(shape_signature);

        let generated = generate_formations(opts.back_line, opts.allow_asymmetric);
        let mut matched_current = false;
        let mut formations: Vec<FormationFit> = generated
            .iter()
            .filter_map(|g| {
                let is_cur = current_sig.as_ref().is_some_and(|sig| shape_signature(&g.positions) == *sig);
                if is_cur {
                    matched_current = true;
                }
                score_formation(&g.name, &g.positions, is_cur, g.is_asymmetric, &players, &top11, &opts.pinned, mode)
            })
            .collect();

        // Build the user's "Your Formation" baseline: prefer their actual in-game picked XI & roles
        // when available so it matches the Players tab pitch; otherwise fall back to the optimal XI
        // in their current formation shape.
        let mut current_formation = current_positions.as_ref().and_then(|cur_pos| {
            if cur_pos.len() != 11 {
                return None;
            }
            let cur_name = generated
                .iter()
                .find(|g| current_sig.as_ref().is_some_and(|sig| shape_signature(&g.positions) == *sig))
                .map(|g| g.name.clone())
                .or_else(|| squad.tactic.as_ref().map(|t| t.name.clone()))
                .unwrap_or_else(|| "Current tactic".into());
            if squad.has_picked_xi && squad.slots.len() == 11 {
                Some(formation_from_picked_squad(&cur_name, &squad.slots, &players, &top11))
            } else {
                score_formation(&cur_name, cur_pos, true, false, &players, &top11, &[], mode)
            }
        });
        let current_baseline_avg = current_formation.as_ref().map(|f| f.xi_avg);
        if let Some(cf) = current_formation.as_mut() {
            cf.delta_vs_current = Some(0.0);
            cf.xi_avg = round2(cf.xi_avg);
            cf.xi_total = round2(cf.xi_total);
            cf.fit_score = round2(cf.fit_score);
        }

        if let Some(cur_pos) = current_positions.as_ref() {
            if !matched_current && cur_pos.len() == 11 && opts.back_line == BackLineFilter::All {
                let label = squad
                    .tactic
                    .as_ref()
                    .map(|t| format!("Current ({})", t.name))
                    .unwrap_or_else(|| "Current tactic".into());
                if let Some(f) = score_formation(&label, cur_pos, true, false, &players, &top11, &opts.pinned, mode) {
                    formations.push(f);
                }
            }
        }

        if let Some(cur_avg) = current_baseline_avg {
            for f in &mut formations {
                f.delta_vs_current = Some(round2(f.xi_avg - cur_avg));
            }
        }

        // Pure XI Avg ranking (unrounded fit_score -> xi_total -> top11_fit -> name).
        formations.sort_by(|a, b| {
            b.fit_score
                .total_cmp(&a.fit_score)
                .then(b.xi_total.total_cmp(&a.xi_total))
                .then(b.top11_fit.cmp(&a.top11_fit))
                .then(a.name.cmp(&b.name))
        });

        for f in &mut formations {
            f.xi_avg = round2(f.xi_avg);
            f.xi_total = round2(f.xi_total);
            f.fit_score = round2(f.fit_score);
        }

        // Record the current formation's 1-based rank among all evaluated shapes, then keep top 15.
        let current_formation_rank = formations.iter().position(|f| f.is_current).map(|i| i + 1);
        formations.truncate(15);

        let by_uid: HashMap<u32, &ClubPlayer> = players.iter().map(|p| (p.uid, p)).collect();

        // Active XI: prefer the user's current squad slots, else the #1 best formation's XI.
        let mut starter_info: HashMap<u32, (usize, String, Option<String>, f64)> = HashMap::new();
        if !squad.slots.is_empty() {
            for s in &squad.slots {
                if let Some(st) = &s.starter {
                    starter_info.insert(
                        st.uid,
                        (s.index, s.position.clone(), s.role.clone().or_else(|| Some(st.role.clone())), st.score),
                    );
                }
            }
        } else if let Some(top) = formations.first() {
            for s in &top.slots {
                if let Some(uid) = s.uid {
                    starter_info.insert(uid, (s.index, s.position.clone(), s.role.clone(), s.score.unwrap_or(0.0)));
                }
            }
        }

        let starters: Vec<&ClubPlayer> = starter_info.keys().filter_map(|u| by_uid.get(u).copied()).collect();
        let outfield_starters: Vec<&ClubPlayer> = starters
            .iter()
            .copied()
            .filter(|p| starter_info.get(&p.uid).map(|x| x.1.as_str()) != Some("GK"))
            .collect();

        let pillars: Vec<AttributePillar> = Vec::new();
        let mut concerns: Vec<SquadConcern> = Vec::new();
        let mut per_player: HashMap<u32, Vec<PlayerConcernItem>> = HashMap::new();

        // 2a. Tactic & Instruction Fit concerns.
        let instructions: HashSet<&str> = squad
            .tactic
            .as_ref()
            .map(|t| t.instructions.iter().map(|s| s.as_str()).collect())
            .unwrap_or_default();

        if !instructions.is_empty() && !outfield_starters.is_empty() {
            analyze_tactic_instructions(&instructions, &starters, &outfield_starters, &starter_info, &mut concerns, &mut per_player);
        }

        // 2b. Depth & Role-Fit Gaps.
        if !squad.slots.is_empty() {
            let mut no_cover_slots = Vec::new();
            let mut thin_no_future = Vec::new();
            let starter_scores: Vec<f64> = squad.slots.iter().filter_map(|s| s.starter.as_ref().map(|e| e.score)).collect();
            let xi_mean = if starter_scores.is_empty() {
                0.0
            } else {
                starter_scores.iter().sum::<f64>() / starter_scores.len() as f64
            };
            let mut weak_starters = Vec::new();
            let mut out_of_pos = Vec::new();

            for slot in &squad.slots {
                if slot.cover == Cover::None {
                    no_cover_slots.push(slot.position.clone());
                } else if slot.cover == Cover::Thin && !slot.future_cover {
                    thin_no_future.push(slot.position.clone());
                }
                if let Some(st) = &slot.starter {
                    if xi_mean > 0.0 && xi_mean - st.score >= 1.5 {
                        weak_starters.push(ConcernPlayerRef {
                            uid: st.uid,
                            name: st.name.clone(),
                            note: format!("{} ({:.2} vs {:.2} XI avg)", slot.position, st.score, xi_mean),
                        });
                        per_player.entry(st.uid).or_default().push(PlayerConcernItem {
                            severity: ConcernSeverity::Medium,
                            category: ConcernCategory::Depth,
                            label: "Below XI level".into(),
                            detail: format!("Scores {:.2} at {} (XI avg {:.2})", st.score, slot.position, xi_mean),
                        });
                    }
                    if let Some(pl) = by_uid.get(&st.uid) {
                        let pos_rat = pl.pos_ratings.get(&slot.position).copied().unwrap_or(0);
                        if pos_rat < MIN_SQUAD_RATING {
                            out_of_pos.push(ConcernPlayerRef {
                                uid: st.uid,
                                name: st.name.clone(),
                                note: format!("{} (rating {})", slot.position, pos_rat),
                            });
                            per_player.entry(st.uid).or_default().push(PlayerConcernItem {
                                severity: ConcernSeverity::High,
                                category: ConcernCategory::TacticFit,
                                label: format!("Out of position ({})", slot.position),
                                detail: format!("Position familiarity is {pos_rat}/20 (Accomplished is 15+)"),
                            });
                        }
                    }
                }
            }

            if !no_cover_slots.is_empty() {
                no_cover_slots.sort();
                no_cover_slots.dedup();
                concerns.push(SquadConcern {
                    id: "depth-no-cover".into(),
                    severity: ConcernSeverity::High,
                    category: ConcernCategory::Depth,
                    title: format!("No first-team cover at {}", no_cover_slots.join(", ")),
                    detail: "An injury or suspension here leaves you without a natural first-team replacement.".into(),
                    players: Vec::new(),
                });
            }
            if !thin_no_future.is_empty() {
                thin_no_future.sort();
                thin_no_future.dedup();
                concerns.push(SquadConcern {
                    id: "depth-thin-no-future".into(),
                    severity: ConcernSeverity::Medium,
                    category: ConcernCategory::Depth,
                    title: format!("Thin cover with no youth successor at {}", thin_no_future.join(", ")),
                    detail: "Backup quality drops noticeably behind the starter and no youth player projects to bridge the gap.".into(),
                    players: Vec::new(),
                });
            }
            if !weak_starters.is_empty() {
                concerns.push(SquadConcern {
                    id: "depth-weak-starters".into(),
                    severity: ConcernSeverity::Medium,
                    category: ConcernCategory::Depth,
                    title: format!("{} starter{} noticeably below XI average", weak_starters.len(), if weak_starters.len() == 1 { "" } else { "s" }),
                    detail: format!("These starting slots trail the XI average ({:.2}) by 1.5+ role rating points.", xi_mean),
                    players: weak_starters,
                });
            }
            if !out_of_pos.is_empty() {
                concerns.push(SquadConcern {
                    id: "tactic-out-of-position".into(),
                    severity: ConcernSeverity::High,
                    category: ConcernCategory::TacticFit,
                    title: format!("{} picked starter{} playing out of position", out_of_pos.len(), if out_of_pos.len() == 1 { "" } else { "s" }),
                    detail: "Players below 15 (Accomplished) position rating suffer decision and positioning penalties.".into(),
                    players: out_of_pos,
                });
            }
        }

        if let (Some(best), Some(cur_avg)) = (formations.first(), current_baseline_avg) {
            let cur_r = round2(cur_avg);
            if !best.is_current && best.xi_avg - cur_r >= 0.3 {
                concerns.push(SquadConcern {
                    id: "tactic-better-shape".into(),
                    severity: ConcernSeverity::Low,
                    category: ConcernCategory::TacticFit,
                    title: format!("{} fits your squad better (+{:.2} XI avg)", best.name, best.xi_avg - cur_r),
                    detail: format!(
                        "{} averages {:.2} across the XI ({}/11 of your top players), vs {:.2} in your current shape.",
                        best.name, best.xi_avg, best.top11_fit, cur_r
                    ),
                    players: Vec::new(),
                });
            }
        }

        // 2c. Squad Lifecycle Risks & Per-Player Red Flags.
        let mut expiring_refs = Vec::new();
        let mut declining_starters = Vec::new();
        let mut aging_no_future = Vec::new();

        let slot_future: HashMap<u32, bool> = squad
            .slots
            .iter()
            .filter_map(|s| s.starter.as_ref().map(|e| (e.uid, s.future_cover)))
            .collect();

        let league_pos = self.load_league_position_baselines(squad.club_uid, mode)?;

        for pl in &players {
            let is_starter = starter_info.contains_key(&pl.uid);
            if !pl.first_team && !is_starter {
                continue;
            }
            if let Some(lp) = &league_pos {
                let st_entry = starter_info.get(&pl.uid);
                let pos = st_entry.map(|x| x.1.as_str()).unwrap_or(pl.best_position.as_str());
                let pos_rat = pl.pos_ratings.get(pos).copied().unwrap_or(0);
                // Only benchmark against league peers at this position when the player is actually
                // familiar there (>= 15); out-of-position starters are already flagged separately.
                if pos_rat >= MIN_SQUAD_RATING {
                    let role_score = st_entry
                        .map(|x| x.3)
                        .or_else(|| pl.best_at.get(pos).map(|(_, sc)| *sc));
                    if let (Some(sc), Some(&lg_avg)) = (role_score, lp.role_avg.get(pos)) {
                        let gap = lg_avg - sc;
                        if gap >= 1.0 {
                            let sev = if is_starter && gap >= 2.0 {
                                ConcernSeverity::High
                            } else if is_starter {
                                ConcernSeverity::Medium
                            } else {
                                ConcernSeverity::Low
                            };
                            per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                                severity: sev,
                                category: ConcernCategory::Player,
                                label: format!("Below league {pos} avg (-{gap:.1})"),
                                detail: format!(
                                    "Scores {sc:.2} at {pos} vs {lg_avg:.2} {} {pos} average.",
                                    lp.league_name
                                ),
                            });
                        }
                    }

                    let mut worst_attr: Option<(&str, i64, f64, f64)> = None;
                    for &(attr_key, attr_label) in position_key_attrs(pos) {
                        if let (Some(val), Some(&lg_val)) = (
                            pl.attr(attr_key),
                            lp.attr_avg.get(&(pos.to_string(), attr_key.to_string())),
                        ) {
                            let gap = lg_val - val as f64;
                            if gap >= 3.0 && worst_attr.is_none_or(|w| gap > w.3) {
                                worst_attr = Some((attr_label, val, lg_val, gap));
                            }
                        }
                    }
                    if let Some((attr_label, val, lg_val, gap)) = worst_attr {
                        let sev = if is_starter && gap >= 4.0 {
                            ConcernSeverity::High
                        } else if is_starter {
                            ConcernSeverity::Medium
                        } else {
                            ConcernSeverity::Low
                        };
                        per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                            severity: sev,
                            category: ConcernCategory::Player,
                            label: format!("Low {attr_label} for {pos} ({val})"),
                            detail: format!(
                                "{attr_label} is {val} vs {lg_val:.1} {} {pos} average (-{gap:.1}).",
                                lp.league_name
                            ),
                        });
                    }
                }
            }
            if let Some(exp) = &pl.contract_expires {
                if let Some(months) = months_until(&squad.game_date, exp) {
                    if months <= 12 {
                        let sev = if is_starter && months <= 6 {
                            ConcernSeverity::High
                        } else if is_starter || months <= 6 {
                            ConcernSeverity::Medium
                        } else {
                            ConcernSeverity::Low
                        };
                        let note = if months <= 0 {
                            "Expired".into()
                        } else {
                            format!("{months}m left ({exp})")
                        };
                        expiring_refs.push(ConcernPlayerRef {
                            uid: pl.uid,
                            name: pl.name.clone(),
                            note: note.clone(),
                        });
                        per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                            severity: sev,
                            category: ConcernCategory::Lifecycle,
                            label: "Contract expiring".into(),
                            detail: format!("Contract expires {exp} ({note})"),
                        });
                    }
                }
            }
            if let Some(f_ca) = pl.forecast_ca {
                let drop = pl.ca - f_ca;
                if drop >= 8 {
                    let sev = if is_starter && drop >= 14 {
                        ConcernSeverity::High
                    } else if is_starter {
                        ConcernSeverity::Medium
                    } else {
                        ConcernSeverity::Low
                    };
                    if is_starter {
                        declining_starters.push(ConcernPlayerRef {
                            uid: pl.uid,
                            name: pl.name.clone(),
                            note: format!("CA {} → {} in 3Y", pl.ca, f_ca),
                        });
                    }
                    per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                        severity: sev,
                        category: ConcernCategory::Lifecycle,
                        label: format!("Declining (-{drop} CA)"),
                        detail: format!("3-year forecast projects CA dropping from {} to {}", pl.ca, f_ca),
                    });
                }
            }
            if let Some(age) = pl.age {
                if is_starter && age >= 30 && !slot_future.get(&pl.uid).copied().unwrap_or(false) {
                    aging_no_future.push(ConcernPlayerRef {
                        uid: pl.uid,
                        name: pl.name.clone(),
                        note: format!("Age {age}, no youth cover"),
                    });
                }
            }

            if let Some(ip) = pl.attr("injury_proneness") {
                if ip >= 14 {
                    per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                        severity: if ip >= 16 { ConcernSeverity::High } else { ConcernSeverity::Medium },
                        category: ConcernCategory::Player,
                        label: format!("Injury prone ({ip})"),
                        detail: format!("Hidden Injury Proneness is {ip}/20 — high risk of recurring absences."),
                    });
                }
            }
            if let Some(con) = pl.attr("consistency") {
                if con <= 8 {
                    per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                        severity: if con <= 6 { ConcernSeverity::High } else { ConcernSeverity::Medium },
                        category: ConcernCategory::Player,
                        label: format!("Inconsistent ({con})"),
                        detail: format!("Hidden Consistency is {con}/20 — form will fluctuate significantly."),
                    });
                }
            }
            if let Some(imp) = pl.attr("important_matches") {
                if imp <= 8 {
                    per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                        severity: if imp <= 6 { ConcernSeverity::High } else { ConcernSeverity::Medium },
                        category: ConcernCategory::Player,
                        label: format!("Shy in big matches ({imp})"),
                        detail: format!("Hidden Important Matches is {imp}/20 — underperforms in finals and big games."),
                    });
                }
            }
            if let Some(prof) = pl.professionalism {
                if prof <= 8 {
                    per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                        severity: if prof <= 6 { ConcernSeverity::Medium } else { ConcernSeverity::Low },
                        category: ConcernCategory::Player,
                        label: format!("Low professionalism ({prof})"),
                        detail: format!("Hidden Professionalism is {prof}/20 — slower training growth and attitude risk."),
                    });
                }
            }
            if let Some(temp) = pl.temperament {
                if temp <= 7 {
                    per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                        severity: ConcernSeverity::Low,
                        category: ConcernCategory::Player,
                        label: format!("Volatile temperament ({temp})"),
                        detail: format!("Hidden Temperament is {temp}/20 — prone to frustration and disciplinary issues."),
                    });
                }
            }
            if let Some(dirt) = pl.attr("dirtiness") {
                if dirt >= 15 {
                    per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                        severity: if instructions.contains("Get Stuck In") { ConcernSeverity::High } else { ConcernSeverity::Low },
                        category: ConcernCategory::Player,
                        label: format!("Dirty ({dirt})"),
                        detail: format!("Hidden Dirtiness is {dirt}/20 — elevated yellow/red card risk."),
                    });
                }
            }
            if let Some(cont) = pl.controversy {
                if cont >= 15 {
                    per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                        severity: ConcernSeverity::Low,
                        category: ConcernCategory::Player,
                        label: format!("Controversial ({cont})"),
                        detail: format!("Hidden Controversy is {cont}/20 — more likely to cause dressing-room friction."),
                    });
                }
            }
        }

        if !expiring_refs.is_empty() {
            let has_starter = expiring_refs.iter().any(|r| starter_info.contains_key(&r.uid));
            concerns.push(SquadConcern {
                id: "lifecycle-contracts".into(),
                severity: if has_starter { ConcernSeverity::High } else { ConcernSeverity::Medium },
                category: ConcernCategory::Lifecycle,
                title: format!(
                    "{} first-team contract{} expiring within 12 months",
                    expiring_refs.len(),
                    if expiring_refs.len() == 1 { "" } else { "s" }
                ),
                detail: "Renew key players early before Bosman/pre-contract windows open.".into(),
                players: expiring_refs,
            });
        }
        if !declining_starters.is_empty() {
            concerns.push(SquadConcern {
                id: "lifecycle-declining".into(),
                severity: if declining_starters.len() >= 3 { ConcernSeverity::High } else { ConcernSeverity::Medium },
                category: ConcernCategory::Lifecycle,
                title: format!(
                    "{} starter{} projected to decline over 3 years",
                    declining_starters.len(),
                    if declining_starters.len() == 1 { "" } else { "s" }
                ),
                detail: "Plan succession before physical attributes fall off sharply.".into(),
                players: declining_starters,
            });
        }
        if !aging_no_future.is_empty() {
            concerns.push(SquadConcern {
                id: "lifecycle-aging-core".into(),
                severity: ConcernSeverity::Medium,
                category: ConcernCategory::Lifecycle,
                title: format!(
                    "{} starter{} aged 30+ with no youth successor",
                    aging_no_future.len(),
                    if aging_no_future.len() == 1 { "" } else { "s" }
                ),
                detail: "No academy or reserve player currently projects to replace these veterans.".into(),
                players: aging_no_future,
            });
        }

        concerns.sort_by(|a, b| a.severity.cmp(&b.severity).then(a.title.cmp(&b.title)));

        let mut player_concerns: Vec<PlayerConcerns> = per_player
            .into_iter()
            .filter_map(|(uid, mut items)| {
                let pl = by_uid.get(&uid)?;
                items.sort_by(|a, b| a.severity.cmp(&b.severity).then(a.label.cmp(&b.label)));
                let st = starter_info.get(&uid);
                Some(PlayerConcerns {
                    uid: pl.uid,
                    name: pl.name.clone(),
                    short_name: pl.short_name.clone(),
                    position: pl.best_position.clone(),
                    age: pl.age,
                    ability: pl.ability(mode),
                    nation_uid: pl.nation_uid,
                    first_team: pl.first_team,
                    starter_slot: st.map(|x| x.0),
                    starter_position: st.map(|x| x.1.clone()),
                    starter_role: st.and_then(|x| x.2.clone()),
                    items,
                })
            })
            .collect();

        player_concerns.sort_by(|a, b| {
            b.starter_slot
                .is_some()
                .cmp(&a.starter_slot.is_some())
                .then_with(|| {
                    let top_a = a.items.first().map(|i| i.severity).unwrap_or(ConcernSeverity::Low);
                    let top_b = b.items.first().map(|i| i.severity).unwrap_or(ConcernSeverity::Low);
                    top_a.cmp(&top_b)
                })
                .then(b.items.len().cmp(&a.items.len()))
                .then(b.ability.cmp(&a.ability))
                .then(a.name.cmp(&b.name))
        });

        let profile = Some(self.build_squad_profile(
            squad.club_uid,
            &players,
            &starters,
            &outfield_starters,
            &squad.game_date,
        )?);

        Ok(Some(SquadAnalysisView {
            club_uid: squad.club_uid,
            club_name: squad.club_name,
            game_date: squad.game_date,
            mode,
            needs_rescan: false,
            tactic: squad.tactic,
            current_formation,
            current_formation_rank,
            formations,
            squad_players,
            pillars,
            profile,
            concerns,
            player_concerns,
        }))
    }

    fn load_club_players(&self, club_uid: u32, today: &str, mode: SquadMode) -> Result<Vec<ClubPlayer>> {
        let mut st = self.conn.prepare(&format!(
            "SELECT p.person_uid, pe.display_name,
                    COALESCE(NULLIF(pe.common_name, ''), NULLIF(pe.last_name, ''), pe.display_name),
                    COALESCE(p.best_position, ''),
                    {age}, c.expires_on,
                    p.current_ability, p.potential_ability, p.forecast_ca,
                    pe.nation_uid, COALESCE(t.team_type, -1),
                    pe.professionalism, pe.temperament, pe.controversy,
                    pe.second_nation_uid, c.weekly_wage, p.value, p.left_foot, p.right_foot
             FROM contract c
             JOIN player p ON p.person_uid = c.person_uid
             JOIN person pe ON pe.person_uid = c.person_uid
             LEFT JOIN team t ON t.team_id = c.team_id
             WHERE c.club_uid = ?1
             ORDER BY p.current_ability DESC, p.person_uid ASC",
            age = crate::query::age_expr(today)
        ))?;

        let mut players: Vec<ClubPlayer> = st
            .query_map(params![club_uid], |r| {
                let raw_tt: i64 = r.get(10)?;
                Ok(ClubPlayer {
                    uid: r.get(0)?,
                    name: r.get(1)?,
                    short_name: r.get(2)?,
                    best_position: r.get(3)?,
                    age: r.get(4)?,
                    contract_expires: r.get(5)?,
                    ca: r.get(6)?,
                    pa: r.get(7)?,
                    forecast_ca: r.get(8)?,
                    nation_uid: r.get(9)?,
                    second_nation_uid: r.get(14)?,
                    weekly_wage: r.get(15)?,
                    value: r.get(16)?,
                    left_foot: r.get(17)?,
                    right_foot: r.get(18)?,
                    first_team: raw_tt == 0,
                    professionalism: r.get(11)?,
                    temperament: r.get(12)?,
                    controversy: r.get(13)?,
                    attrs: HashMap::new(),
                    pos_ratings: HashMap::new(),
                    best_at: HashMap::new(),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;

        if players.is_empty() {
            return Ok(players);
        }

        let idx_by_uid: HashMap<u32, usize> = players.iter().enumerate().map(|(i, p)| (p.uid, i)).collect();

        let mut attr_st = self.conn.prepare(
            "SELECT pa.person_uid, a.name, pa.value
             FROM contract c
             JOIN player_attribute pa ON pa.person_uid = c.person_uid
             JOIN attribute a ON a.attribute_id = pa.attribute_id
             WHERE c.club_uid = ?1",
        )?;
        let attr_rows = attr_st.query_map(params![club_uid], |r| {
            Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))
        })?;
        for row in attr_rows {
            let (uid, name, val) = row?;
            if let Some(&i) = idx_by_uid.get(&uid) {
                players[i].attrs.insert(name, val);
            }
        }

        let mut pos_st = self.conn.prepare(
            "SELECT pp.person_uid, pp.position, pp.rating
             FROM contract c
             JOIN player_position pp ON pp.person_uid = c.person_uid
             WHERE c.club_uid = ?1",
        )?;
        let pos_rows = pos_st.query_map(params![club_uid], |r| {
            Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?))
        })?;
        for row in pos_rows {
            let (uid, pos, rat) = row?;
            if let Some(&i) = idx_by_uid.get(&uid) {
                players[i].pos_ratings.insert(pos, rat);
            }
        }

        let score_col = match mode {
            SquadMode::Now => "r.score",
            SquadMode::Forecast => "COALESCE(r.score_forecast, r.score)",
            SquadMode::Pa => "COALESCE(r.score_at_pa, r.score)",
        };
        let mut role_st = self.conn.prepare(&format!(
            "SELECT r.person_uid, r.position, r.role, {score_col} AS sc
             FROM contract c
             JOIN player_role r ON r.person_uid = c.person_uid
             JOIN player_position pp ON pp.person_uid = r.person_uid AND pp.position = r.position AND pp.rating >= ?2
             WHERE c.club_uid = ?1"
        ))?;
        let role_rows = role_st.query_map(params![club_uid, MIN_SQUAD_RATING], |r| {
            Ok((r.get::<_, u32>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, f64>(3)?))
        })?;
        for row in role_rows {
            let (uid, pos, role, sc) = row?;
            if let Some(&i) = idx_by_uid.get(&uid) {
                let entry = players[i].best_at.entry(pos).or_insert_with(|| (role.clone(), sc));
                if sc > entry.1 {
                    *entry = (role, sc);
                }
            }
        }

        Ok(players)
    }
}

fn analyze_tactic_instructions(
    instructions: &HashSet<&str>,
    starters: &[&ClubPlayer],
    outfield: &[&ClubPlayer],
    starter_info: &HashMap<u32, (usize, String, Option<String>, f64)>,
    concerns: &mut Vec<SquadConcern>,
    per_player: &mut HashMap<u32, Vec<PlayerConcernItem>>,
) {
    let pressing_labels: Vec<&str> = ["High Press", "Counter-Press", "Trigger Press Much More Often", "Trigger Press More Often"]
        .into_iter()
        .filter(|i| instructions.contains(i))
        .collect();
    if !pressing_labels.is_empty() {
        let mut low_press = Vec::new();
        for &pl in outfield {
            let wr = pl.attr("work_rate").unwrap_or(12);
            let sta = pl.attr("stamina").unwrap_or(12);
            if wr <= 10 || sta <= 10 {
                low_press.push(ConcernPlayerRef {
                    uid: pl.uid,
                    name: pl.name.clone(),
                    note: format!("WR {wr}, Sta {sta}"),
                });
                per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                    severity: if wr <= 9 || sta <= 9 { ConcernSeverity::High } else { ConcernSeverity::Medium },
                    category: ConcernCategory::TacticFit,
                    label: "Low press stamina/work rate".into(),
                    detail: format!("Work Rate {wr} / Stamina {sta} struggles under {}.", pressing_labels.join(" + ")),
                });
            }
        }
        if !low_press.is_empty() {
            concerns.push(SquadConcern {
                id: "tactic-press-fitness".into(),
                severity: if low_press.len() >= 3 { ConcernSeverity::High } else { ConcernSeverity::Medium },
                category: ConcernCategory::TacticFit,
                title: format!("Pressing intensity risk ({})", pressing_labels.join(", ")),
                detail: "Starters with low Work Rate or Stamina (≤10) will fatigue early and leave gaps in the press.".into(),
                players: low_press,
            });
        }
    }

    if instructions.contains("Higher Defensive Line") || instructions.contains("Much Higher Defensive Line") {
        let mut slow_cbs = Vec::new();
        for &pl in starters {
            if starter_info.get(&pl.uid).map(|x| x.1.as_str()) == Some("DC") {
                let pace = pl.attr("pace").unwrap_or(12);
                let acc = pl.attr("acceleration").unwrap_or(12);
                if pace <= 11 || acc <= 11 {
                    slow_cbs.push(ConcernPlayerRef {
                        uid: pl.uid,
                        name: pl.name.clone(),
                        note: format!("Pac {pace}, Acc {acc}"),
                    });
                    per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                        severity: if pace <= 10 || acc <= 10 { ConcernSeverity::High } else { ConcernSeverity::Medium },
                        category: ConcernCategory::TacticFit,
                        label: "Slow for high defensive line".into(),
                        detail: format!("Pace {pace} / Acceleration {acc} at DC leaves space behind a Higher Defensive Line."),
                    });
                }
            }
        }
        if !slow_cbs.is_empty() {
            concerns.push(SquadConcern {
                id: "tactic-high-line-pace".into(),
                severity: ConcernSeverity::High,
                category: ConcernCategory::TacticFit,
                title: "Slow centre-backs in a Higher Defensive Line".into(),
                detail: "Playing a high line with DCs at ≤11 Pace or Acceleration invites balls in behind.".into(),
                players: slow_cbs,
            });
        }
    }

    if instructions.contains("Shorter Passing") || instructions.contains("Play Through Press") {
        let mut poor_passers = Vec::new();
        for &pl in outfield {
            let pas = pl.attr("passing").unwrap_or(12);
            let ft = pl.attr("first_touch").unwrap_or(12);
            let comp = pl.attr("composure").unwrap_or(12);
            if (pas + ft + comp) as f64 / 3.0 < 11.0 {
                poor_passers.push(ConcernPlayerRef {
                    uid: pl.uid,
                    name: pl.name.clone(),
                    note: format!("Pas {pas}, FT {ft}, Cmp {comp}"),
                });
                per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                    severity: ConcernSeverity::Medium,
                    category: ConcernCategory::TacticFit,
                    label: "Weak on the ball for short buildup".into(),
                    detail: format!("Passing {pas} / First Touch {ft} / Composure {comp} risks turnovers in buildup."),
                });
            }
        }
        if !poor_passers.is_empty() {
            let trigger = if instructions.contains("Shorter Passing") && instructions.contains("Play Through Press") {
                "Shorter Passing & Play Through Press"
            } else if instructions.contains("Play Through Press") {
                "Play Through Press"
            } else {
                "Shorter Passing"
            };
            concerns.push(SquadConcern {
                id: "tactic-short-passing".into(),
                severity: if poor_passers.len() >= 3 { ConcernSeverity::High } else { ConcernSeverity::Medium },
                category: ConcernCategory::TacticFit,
                title: format!("Technical buildup risk for {trigger}"),
                detail: "Starters averaging under 11 in Passing/First Touch/Composure may struggle under pressure.".into(),
                players: poor_passers,
            });
        }
    }

    if instructions.contains("Higher Tempo") || instructions.contains("Much Higher Tempo") {
        let mut tempo_risk = Vec::new();
        for &pl in outfield {
            let dec = pl.attr("decisions").unwrap_or(12);
            let ft = pl.attr("first_touch").unwrap_or(12);
            if dec <= 10 && ft <= 11 {
                tempo_risk.push(ConcernPlayerRef {
                    uid: pl.uid,
                    name: pl.name.clone(),
                    note: format!("Dec {dec}, FT {ft}"),
                });
                per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                    severity: ConcernSeverity::Medium,
                    category: ConcernCategory::TacticFit,
                    label: "Rushed under Higher Tempo".into(),
                    detail: format!("Decisions {dec} / First Touch {ft} leads to rushed passes at Higher Tempo."),
                });
            }
        }
        if !tempo_risk.is_empty() {
            concerns.push(SquadConcern {
                id: "tactic-higher-tempo".into(),
                severity: ConcernSeverity::Medium,
                category: ConcernCategory::TacticFit,
                title: "Decision-making strain under Higher Tempo".into(),
                detail: "Higher Tempo punishes starters with low Decisions and First Touch.".into(),
                players: tempo_risk,
            });
        }
    }

    if instructions.contains("More Direct Passing") || instructions.contains("Much More Direct Passing") {
        let strikers: Vec<&ClubPlayer> = starters
            .iter()
            .copied()
            .filter(|p| starter_info.get(&p.uid).map(|x| x.1.as_str()) == Some("ST"))
            .collect();
        let weak_aerial_st: Vec<ConcernPlayerRef> = strikers
            .iter()
            .filter(|p| p.attr("jumping_reach").unwrap_or(12) <= 10)
            .map(|p| ConcernPlayerRef {
                uid: p.uid,
                name: p.name.clone(),
                note: format!("Jump {}", p.attr("jumping_reach").unwrap_or(0)),
            })
            .collect();
        if !strikers.is_empty() && weak_aerial_st.len() == strikers.len() {
            concerns.push(SquadConcern {
                id: "tactic-direct-aerial".into(),
                severity: ConcernSeverity::Medium,
                category: ConcernCategory::TacticFit,
                title: "No aerial target for More Direct Passing".into(),
                detail: "Your starting striker(s) have ≤10 Jumping Reach, limiting direct long-ball retention.".into(),
                players: weak_aerial_st,
            });
        }
    }

    if instructions.contains("Wider") {
        let mut weak_wide = Vec::new();
        for &pl in starters {
            let pos = starter_info.get(&pl.uid).map(|x| x.1.as_str()).unwrap_or("");
            if matches!(pos, "AML" | "AMR" | "ML" | "MR" | "WBL" | "WBR") {
                let cro = pl.attr("crossing").unwrap_or(12);
                let pac = pl.attr("pace").unwrap_or(12);
                if cro <= 10 && pac <= 12 {
                    weak_wide.push(ConcernPlayerRef {
                        uid: pl.uid,
                        name: pl.name.clone(),
                        note: format!("{pos}: Cro {cro}, Pac {pac}"),
                    });
                }
            }
        }
        if !weak_wide.is_empty() {
            concerns.push(SquadConcern {
                id: "tactic-wider-flanks".into(),
                severity: ConcernSeverity::Low,
                category: ConcernCategory::TacticFit,
                title: "Limited flank threat for Wider shape".into(),
                detail: "Wide starters with low Crossing and Pace reduce the payoff of stretching play wide.".into(),
                players: weak_wide,
            });
        }
    }

    if instructions.contains("Counter") {
        let mut slow_attack = Vec::new();
        for &pl in starters {
            let pos = starter_info.get(&pl.uid).map(|x| x.1.as_str()).unwrap_or("");
            if matches!(pos, "ST" | "AML" | "AMR" | "AMC") {
                let pac = pl.attr("pace").unwrap_or(12);
                let acc = pl.attr("acceleration").unwrap_or(12);
                if pac <= 11 && acc <= 11 {
                    slow_attack.push(ConcernPlayerRef {
                        uid: pl.uid,
                        name: pl.name.clone(),
                        note: format!("{pos}: Pac {pac}, Acc {acc}"),
                    });
                }
            }
        }
        if !slow_attack.is_empty() {
            concerns.push(SquadConcern {
                id: "tactic-counter-pace".into(),
                severity: ConcernSeverity::Medium,
                category: ConcernCategory::TacticFit,
                title: "Slow attackers for Counter transitions".into(),
                detail: "Counter-attacking relies on quick forwards (Pace/Acceleration > 11) to exploit space.".into(),
                players: slow_attack,
            });
        }
    }

    if instructions.contains("Get Stuck In") {
        let mut card_risk = Vec::new();
        for &pl in outfield {
            let dirt = pl.attr("dirtiness").unwrap_or(10);
            let agg = pl.attr("aggression").unwrap_or(10);
            let tack = pl.attr("tackling").unwrap_or(12);
            if dirt >= 14 || (agg >= 15 && tack <= 10) {
                card_risk.push(ConcernPlayerRef {
                    uid: pl.uid,
                    name: pl.name.clone(),
                    note: format!("Dirt {dirt}, Agg {agg}, Tck {tack}"),
                });
                per_player.entry(pl.uid).or_default().push(PlayerConcernItem {
                    severity: ConcernSeverity::High,
                    category: ConcernCategory::TacticFit,
                    label: "Card risk (Get Stuck In)".into(),
                    detail: format!("Dirtiness {dirt} / Aggression {agg} / Tackling {tack} risks bookings and sendings-off."),
                });
            }
        }
        if !card_risk.is_empty() {
            concerns.push(SquadConcern {
                id: "tactic-get-stuck-in".into(),
                severity: ConcernSeverity::High,
                category: ConcernCategory::TacticFit,
                title: "Disciplinary risk with Get Stuck In".into(),
                detail: "Aggressive or high-dirtiness starters are likely to accumulate cards and suspensions.".into(),
                players: card_risk,
            });
        }
    }
}

const OUTFIELD_VISIBLE_ATTRS: &[(&str, &str)] = &[
    ("passing", "Passing"),
    ("first_touch", "First Touch"),
    ("technique", "Technique"),
    ("dribbling", "Dribbling"),
    ("finishing", "Finishing"),
    ("crossing", "Crossing"),
    ("tackling", "Tackling"),
    ("marking", "Marking"),
    ("heading", "Heading"),
    ("long_shots", "Long Shots"),
    ("decisions", "Decisions"),
    ("anticipation", "Anticipation"),
    ("composure", "Composure"),
    ("concentration", "Concentration"),
    ("positioning", "Positioning"),
    ("off_the_ball", "Off the Ball"),
    ("vision", "Vision"),
    ("work_rate", "Work Rate"),
    ("teamwork", "Teamwork"),
    ("determination", "Determination"),
    ("bravery", "Bravery"),
    ("aggression", "Aggression"),
    ("pace", "Pace"),
    ("acceleration", "Acceleration"),
    ("stamina", "Stamina"),
    ("strength", "Strength"),
    ("jumping_reach", "Jumping"),
    ("agility", "Agility"),
    ("balance", "Balance"),
    ("natural_fitness", "Nat. Fitness"),
];

impl Store {
    fn build_squad_profile(
        &self,
        club_uid: u32,
        players: &[ClubPlayer],
        starters: &[&ClubPlayer],
        outfield_starters: &[&ClubPlayer],
        game_date: &str,
    ) -> Result<SquadProfile> {
        let first_team: Vec<&ClubPlayer> = players.iter().filter(|p| p.first_team).collect();
        let pool: Vec<&ClubPlayer> = if first_team.is_empty() { players.iter().collect() } else { first_team };

        let club_nation: Option<u32> = self
            .conn
            .query_row("SELECT nation_uid FROM club WHERE club_uid = ?1", params![club_uid], |r| r.get(0))
            .optional()?
            .flatten();

        let mut u21 = 0usize;
        let mut a22_26 = 0usize;
        let mut a27_29 = 0usize;
        let mut a30p = 0usize;
        let mut c_6m = 0usize;
        let mut c_6_12m = 0usize;
        let mut c_1_2y = 0usize;
        let mut c_2_3y = 0usize;
        let mut c_3yp = 0usize;

        let mut ca_sum = 0.0_f64;
        let mut pa_sum = 0.0_f64;
        let mut net_3y_sum = 0.0_f64;
        let mut net_3y_n = 0usize;
        let mut developing = 0usize;
        let mut peaked = 0usize;
        let mut declining = 0usize;

        let mut wages: Vec<i64> = Vec::new();
        let mut wage_30p = 0i64;
        let mut total_value = 0i64;
        let mut valued: Vec<ValuedPlayer> = Vec::new();

        let mut domestic_count = 0usize;
        let mut foreign_count = 0usize;
        let mut left_footed = 0usize;
        let mut right_footed = 0usize;
        let mut either_footed = 0usize;

        for p in &pool {
            if let Some(age) = p.age {
                match age {
                    ..=21 => u21 += 1,
                    22..=26 => a22_26 += 1,
                    27..=29 => a27_29 += 1,
                    _ => a30p += 1,
                }
            }
            if let Some(exp) = &p.contract_expires {
                if let Some(m) = months_until(game_date, exp) {
                    match m {
                        ..=6 => c_6m += 1,
                        7..=12 => c_6_12m += 1,
                        13..=24 => c_1_2y += 1,
                        25..=36 => c_2_3y += 1,
                        _ => c_3yp += 1,
                    }
                }
            }
            ca_sum += p.ca as f64;
            pa_sum += p.pa as f64;
            if let Some(f_ca) = p.forecast_ca {
                let diff = f_ca - p.ca;
                net_3y_sum += diff as f64;
                net_3y_n += 1;
                if diff >= 5 {
                    developing += 1;
                } else if diff <= -5 {
                    declining += 1;
                } else {
                    peaked += 1;
                }
            }
            if let Some(w) = p.weekly_wage.filter(|&w| w > 0) {
                wages.push(w);
                if p.age.is_some_and(|a| a >= 30) {
                    wage_30p += w;
                }
            }
            if let Some(v) = p.value.filter(|&v| v > 0) {
                total_value += v;
                valued.push(ValuedPlayer { uid: p.uid, short_name: p.short_name.clone(), value: v });
            }
            if let Some(cn) = club_nation {
                if p.nation_uid == Some(cn) || p.second_nation_uid == Some(cn) {
                    domestic_count += 1;
                } else if p.nation_uid.is_some() {
                    foreign_count += 1;
                }
            }
            if let (Some(lf), Some(rf)) = (p.left_foot, p.right_foot) {
                if lf >= 15 && rf >= 15 {
                    either_footed += 1;
                } else if lf > rf {
                    left_footed += 1;
                } else {
                    right_footed += 1;
                }
            }
        }

        let n_pool = pool.len().max(1) as f64;
        let avg_ca = round2(ca_sum / n_pool);
        let avg_pa = round2(pa_sum / n_pool);
        let growth = SquadGrowth {
            avg_ca,
            avg_pa,
            pa_headroom: round2(avg_pa - avg_ca),
            net_3y_ca: (net_3y_n > 0).then(|| round2(net_3y_sum / net_3y_n as f64)),
            developing,
            peaked,
            declining,
        };

        wages.sort_unstable_by(|a, b| b.cmp(a));
        let weekly_wage_total: i64 = wages.iter().sum();
        let top3_wage: i64 = wages.iter().take(3).sum();
        let top3_wage_pct = if weekly_wage_total > 0 {
            round2(top3_wage as f64 * 100.0 / weekly_wage_total as f64)
        } else {
            0.0
        };
        let age30_wage_pct = if weekly_wage_total > 0 {
            round2(wage_30p as f64 * 100.0 / weekly_wage_total as f64)
        } else {
            0.0
        };
        valued.sort_by(|a, b| b.value.cmp(&a.value).then(a.uid.cmp(&b.uid)));
        valued.truncate(3);
        let finances = SquadFinances {
            weekly_wage_total,
            top3_wage_pct,
            age30_wage_pct,
            total_value,
            top_valued: valued,
        };

        let composition = SquadComposition {
            domestic_count,
            foreign_count,
            left_footed,
            right_footed,
            either_footed,
        };

        let age_vals: Vec<f64> = starters.iter().filter_map(|p| p.age.map(|a| a as f64)).collect();
        let xi_avg_age = (!age_vals.is_empty()).then(|| round2(age_vals.iter().sum::<f64>() / age_vals.len() as f64));

        let mut keyed_avgs: Vec<(&str, &str, f64)> = OUTFIELD_VISIBLE_ATTRS
            .iter()
            .filter_map(|&(key, label)| {
                let vals: Vec<f64> = outfield_starters.iter().filter_map(|p| p.attr(key).map(|v| v as f64)).collect();
                if vals.is_empty() {
                    return None;
                }
                Some((key, label, round2(vals.iter().sum::<f64>() / vals.len() as f64)))
            })
            .collect();
        keyed_avgs.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.1.cmp(b.1)));

        let top5: Vec<(&str, &str, f64)> = keyed_avgs.iter().take(5).copied().collect();
        let bot5: Vec<(&str, &str, f64)> = keyed_avgs.iter().rev().take(5).copied().collect();
        let attr_keys: Vec<&str> = top5.iter().chain(bot5.iter()).map(|x| x.0).collect();

        let (league, league_attrs) = self.load_league_benchmark(club_uid, game_date, &attr_keys)?;

        let xi_strengths: Vec<AttrAvg> = top5
            .into_iter()
            .map(|(k, label, avg)| AttrAvg { label: label.into(), avg, league_avg: league_attrs.get(k).copied() })
            .collect();
        let xi_weaknesses: Vec<AttrAvg> = bot5
            .into_iter()
            .map(|(k, label, avg)| AttrAvg { label: label.into(), avg, league_avg: league_attrs.get(k).copied() })
            .collect();

        let avg_attr = |key: &str| -> Option<f64> {
            let vals: Vec<f64> = starters.iter().filter_map(|p| p.attr(key).map(|v| v as f64)).collect();
            (!vals.is_empty()).then(|| round2(vals.iter().sum::<f64>() / vals.len() as f64))
        };
        let prof_vals: Vec<f64> = starters.iter().filter_map(|p| p.professionalism.map(|v| v as f64)).collect();
        let xi_professionalism = (!prof_vals.is_empty()).then(|| round2(prof_vals.iter().sum::<f64>() / prof_vals.len() as f64));

        Ok(SquadProfile {
            first_team_count: pool.len(),
            xi_avg_age,
            age_buckets: vec![
                ProfileBucket { label: "≤ 21".into(), count: u21, tone: "info".into() },
                ProfileBucket { label: "22 – 26".into(), count: a22_26, tone: "ok".into() },
                ProfileBucket { label: "27 – 29".into(), count: a27_29, tone: "ok".into() },
                ProfileBucket { label: "30+".into(), count: a30p, tone: "warn".into() },
            ],
            contract_buckets: vec![
                ProfileBucket { label: "≤ 6m".into(), count: c_6m, tone: "bad".into() },
                ProfileBucket { label: "6 – 12m".into(), count: c_6_12m, tone: "warn".into() },
                ProfileBucket { label: "1 – 2 yr".into(), count: c_1_2y, tone: "warn".into() },
                ProfileBucket { label: "2 – 3 yr".into(), count: c_2_3y, tone: "info".into() },
                ProfileBucket { label: "3+ yr".into(), count: c_3yp, tone: "ok".into() },
            ],
            xi_strengths,
            xi_weaknesses,
            xi_consistency: avg_attr("consistency"),
            xi_important_matches: avg_attr("important_matches"),
            xi_professionalism,
            xi_injury_proneness: avg_attr("injury_proneness"),
            growth,
            finances,
            composition,
            league,
        })
    }

    fn load_league_benchmark(
        &self,
        club_uid: u32,
        today: &str,
        attr_keys: &[&str],
    ) -> Result<(Option<LeagueBenchmark>, HashMap<String, f64>)> {
        let comp: Option<(u32, String)> = self
            .conn
            .query_row(
                "SELECT t.competition_uid, comp.name
                 FROM team t
                 JOIN competition comp ON comp.competition_uid = t.competition_uid
                 WHERE t.club_uid = ?1 AND t.team_type = 0 AND t.competition_uid IS NOT NULL
                 LIMIT 1",
                params![club_uid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((comp_uid, league_name)) = comp else {
            return Ok((None, HashMap::new()));
        };

        let age = crate::query::age_expr(today);
        let mut st = self.conn.prepare(&format!(
            "SELECT t.club_uid,
                    AVG(p.current_ability),
                    AVG(p.potential_ability),
                    AVG({age}),
                    SUM(COALESCE(c.weekly_wage, 0)),
                    SUM(COALESCE(p.value, 0))
             FROM team t
             JOIN contract c ON c.team_id = t.team_id
             JOIN player p ON p.person_uid = c.person_uid
             JOIN person pe ON pe.person_uid = c.person_uid
             WHERE t.competition_uid = ?1 AND t.team_type = 0
             GROUP BY t.club_uid"
        ))?;
        struct ClubRow {
            club_uid: u32,
            avg_ca: f64,
            avg_pa: f64,
            avg_age: f64,
            wage: i64,
            value: i64,
        }
        let rows: Vec<ClubRow> = st
            .query_map(params![comp_uid], |r| {
                Ok(ClubRow {
                    club_uid: r.get(0)?,
                    avg_ca: r.get::<_, Option<f64>>(1)?.unwrap_or(0.0),
                    avg_pa: r.get::<_, Option<f64>>(2)?.unwrap_or(0.0),
                    avg_age: r.get::<_, Option<f64>>(3)?.unwrap_or(0.0),
                    wage: r.get::<_, Option<i64>>(4)?.unwrap_or(0),
                    value: r.get::<_, Option<i64>>(5)?.unwrap_or(0),
                })
            })?
            .collect::<rusqlite::Result<_>>()?;

        let Some(mine) = rows.iter().find(|r| r.club_uid == club_uid) else {
            return Ok((None, HashMap::new()));
        };
        let n = rows.len().max(1) as f64;
        let league_avg_ca = round2(rows.iter().map(|r| r.avg_ca).sum::<f64>() / n);
        let league_avg_pa = round2(rows.iter().map(|r| r.avg_pa).sum::<f64>() / n);
        let league_avg_age = round2(rows.iter().map(|r| r.avg_age).sum::<f64>() / n);
        let league_avg_wage = (rows.iter().map(|r| r.wage).sum::<i64>() as f64 / n).round() as i64;
        let league_avg_value = (rows.iter().map(|r| r.value).sum::<i64>() as f64 / n).round() as i64;

        let ca_rank = rows.iter().filter(|r| r.avg_ca > mine.avg_ca).count() + 1;
        let pa_rank = rows.iter().filter(|r| r.avg_pa > mine.avg_pa).count() + 1;
        let age_rank = rows.iter().filter(|r| r.avg_age < mine.avg_age).count() + 1;
        let wage_rank = rows.iter().filter(|r| r.wage > mine.wage).count() + 1;
        let value_rank = rows.iter().filter(|r| r.value > mine.value).count() + 1;

        let mut league_attrs: HashMap<String, f64> = HashMap::new();
        if !attr_keys.is_empty() {
            let placeholders = vec!["?"; attr_keys.len()].join(",");
            let sql = format!(
                "SELECT a.name, AVG(pa.value)
                 FROM team t
                 JOIN contract c ON c.team_id = t.team_id
                 JOIN player_attribute pa ON pa.person_uid = c.person_uid
                 JOIN attribute a ON a.attribute_id = pa.attribute_id
                 WHERE t.competition_uid = ?1 AND t.team_type = 0 AND a.name IN ({placeholders})
                 GROUP BY a.name"
            );
            let mut ast = self.conn.prepare(&sql)?;
            let mut dyn_params: Vec<rusqlite::types::Value> = Vec::with_capacity(1 + attr_keys.len());
            dyn_params.push(rusqlite::types::Value::Integer(comp_uid as i64));
            for &k in attr_keys {
                dyn_params.push(rusqlite::types::Value::Text(k.to_string()));
            }
            let arows = ast.query_map(rusqlite::params_from_iter(dyn_params), |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?))
            })?;
            for row in arows {
                let (k, avg) = row?;
                league_attrs.insert(k, round2(avg));
            }
        }

        Ok((
            Some(LeagueBenchmark {
                league_name,
                club_count: rows.len(),
                avg_ca: round2(mine.avg_ca),
                league_avg_ca,
                ca_rank,
                avg_pa: round2(mine.avg_pa),
                league_avg_pa,
                pa_rank,
                avg_age: round2(mine.avg_age),
                league_avg_age,
                age_rank,
                weekly_wage: mine.wage,
                league_avg_wage,
                wage_rank,
                total_value: mine.value,
                league_avg_value,
                value_rank,
            }),
            league_attrs,
        ))
    }

    fn load_league_position_baselines(
        &self,
        club_uid: u32,
        mode: SquadMode,
    ) -> Result<Option<LeaguePositionBaselines>> {
        let comp: Option<(u32, String)> = self
            .conn
            .query_row(
                "SELECT t.competition_uid, comp.name
                 FROM team t
                 JOIN competition comp ON comp.competition_uid = t.competition_uid
                 WHERE t.club_uid = ?1 AND t.team_type = 0 AND t.competition_uid IS NOT NULL
                 LIMIT 1",
                params![club_uid],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((comp_uid, league_name)) = comp else {
            return Ok(None);
        };

        let score_col = match mode {
            SquadMode::Now => "r.score",
            SquadMode::Forecast => "COALESCE(r.score_forecast, r.score)",
            SquadMode::Pa => "COALESCE(r.score_at_pa, r.score)",
        };
        let mut role_avg: HashMap<String, f64> = HashMap::new();
        let mut rst = self.conn.prepare(&format!(
            "SELECT position, AVG(best_sc)
             FROM (
                 SELECT r.person_uid, r.position, MAX({score_col}) AS best_sc
                 FROM team t
                 JOIN contract c ON c.team_id = t.team_id
                 JOIN player_role r ON r.person_uid = c.person_uid
                 JOIN player_position pp ON pp.person_uid = r.person_uid AND pp.position = r.position AND pp.rating >= ?2
                 WHERE t.competition_uid = ?1 AND t.team_type = 0
                 GROUP BY r.person_uid, r.position
             )
             GROUP BY position"
        ))?;
        let rrows = rst.query_map(params![comp_uid, MIN_SQUAD_RATING], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, f64>(1)?))
        })?;
        for row in rrows {
            let (pos, avg) = row?;
            role_avg.insert(pos, avg);
        }

        let mut all_keys: Vec<&str> = Vec::new();
        for pos in ["GK", "DC", "DR", "DL", "WBR", "WBL", "DM", "MC", "MR", "ML", "AMR", "AML", "AMC", "ST"] {
            for &(k, _) in position_key_attrs(pos) {
                if !all_keys.contains(&k) {
                    all_keys.push(k);
                }
            }
        }
        let mut attr_avg: HashMap<(String, String), f64> = HashMap::new();
        if !all_keys.is_empty() {
            let placeholders = vec!["?"; all_keys.len()].join(",");
            let sql = format!(
                "SELECT pp.position, a.name, AVG(pa.value)
                 FROM team t
                 JOIN contract c ON c.team_id = t.team_id
                 JOIN player_position pp ON pp.person_uid = c.person_uid AND pp.rating >= ?2
                 JOIN player_attribute pa ON pa.person_uid = c.person_uid
                 JOIN attribute a ON a.attribute_id = pa.attribute_id
                 WHERE t.competition_uid = ?1 AND t.team_type = 0 AND a.name IN ({placeholders})
                 GROUP BY pp.position, a.name"
            );
            let mut ast = self.conn.prepare(&sql)?;
            let mut dyn_params: Vec<rusqlite::types::Value> = Vec::with_capacity(2 + all_keys.len());
            dyn_params.push(rusqlite::types::Value::Integer(comp_uid as i64));
            dyn_params.push(rusqlite::types::Value::Integer(MIN_SQUAD_RATING));
            for &k in &all_keys {
                dyn_params.push(rusqlite::types::Value::Text(k.to_string()));
            }
            let arows = ast.query_map(rusqlite::params_from_iter(dyn_params), |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, f64>(2)?))
            })?;
            for row in arows {
                let (pos, k, avg) = row?;
                attr_avg.insert((pos, k), avg);
            }
        }

        Ok(Some(LeaguePositionBaselines { league_name, role_avg, attr_avg }))
    }
}

struct LeaguePositionBaselines {
    league_name: String,
    role_avg: HashMap<String, f64>,
    attr_avg: HashMap<(String, String), f64>,
}

fn position_key_attrs(pos: &str) -> &'static [(&'static str, &'static str)] {
    match pos {
        "GK" => &[
            ("reflexes", "Reflexes"),
            ("handling", "Handling"),
            ("one_on_ones", "One on Ones"),
            ("positioning", "Positioning"),
            ("agility", "Agility"),
        ],
        "DC" => &[
            ("marking", "Marking"),
            ("tackling", "Tackling"),
            ("positioning", "Positioning"),
            ("jumping_reach", "Jumping"),
            ("pace", "Pace"),
        ],
        "DR" | "DL" | "WBR" | "WBL" => &[
            ("pace", "Pace"),
            ("tackling", "Tackling"),
            ("positioning", "Positioning"),
            ("crossing", "Crossing"),
            ("stamina", "Stamina"),
        ],
        "DM" => &[
            ("tackling", "Tackling"),
            ("positioning", "Positioning"),
            ("passing", "Passing"),
            ("decisions", "Decisions"),
            ("work_rate", "Work Rate"),
        ],
        "MC" => &[
            ("passing", "Passing"),
            ("decisions", "Decisions"),
            ("work_rate", "Work Rate"),
            ("first_touch", "First Touch"),
            ("vision", "Vision"),
        ],
        "MR" | "ML" | "AMR" | "AML" => &[
            ("pace", "Pace"),
            ("dribbling", "Dribbling"),
            ("crossing", "Crossing"),
            ("off_the_ball", "Off the Ball"),
            ("first_touch", "First Touch"),
        ],
        "AMC" => &[
            ("passing", "Passing"),
            ("vision", "Vision"),
            ("decisions", "Decisions"),
            ("first_touch", "First Touch"),
            ("off_the_ball", "Off the Ball"),
        ],
        "ST" => &[
            ("finishing", "Finishing"),
            ("off_the_ball", "Off the Ball"),
            ("composure", "Composure"),
            ("pace", "Pace"),
            ("first_touch", "First Touch"),
        ],
        _ => &[],
    }
}
