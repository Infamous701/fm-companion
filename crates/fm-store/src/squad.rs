//! The user's club as a squad: the best XI in the shape of the user's own tactic (read from the save file by the scan),
//! and depth with a cover verdict per slot. Reads `player_role` (written by the scan), so it is a few queries, not a
//! computation per player. Without a tactic there is no XI: the view says why.

use std::collections::{HashMap, HashSet};

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::{Result, Store};
use crate::query::{days_until, INJURY_ROW};

/// How far behind the starter a backup may be (on the calibrated 1-20 role score scale, ~18 CA) and still count as cover.
const COVER_GAP: f64 = 1.8;

/// The lowest position rating that counts on the Squad screen: the game's "Accomplished" (12-14 is "Competent";
/// checked in the game, docs/verification.md). The profile's role list keeps 12+, the game's own listing threshold.
pub const MIN_SQUAD_RATING: i64 = 15;

/// A shape: the 11 in-possession positions (and optional roles and picked starters) of the user's tactic.
struct Formation {
    positions: Vec<String>,
    roles: Vec<Option<String>>,
    picked_players: Vec<Option<u32>>,
    /// The game said which players are picked (one entry per slot, perhaps none): an empty slot is one FM leaves
    /// empty. Without it (an older read, or a save file whose selection was not found) the XI is not known.
    xi_known: bool,
}

/// Whether a slot has enough first-team players close behind its starter.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Cover {
    /// At least as many first-team backups within the gap of the starter as the shape has slots at the position.
    Covered,
    /// First-team backups, but fewer close ones than the position needs.
    Thin,
    /// No first-team backup at the position.
    None,
}

/// How cover is judged: `backups` are the scores of the first-team players outside the XI at the position, `needed`
/// the number of slots the shape has at it.
pub fn cover(starter: f64, backups: &[f64], needed: usize) -> Cover {
    if backups.is_empty() {
        return Cover::None;
    }
    let close = backups.iter().filter(|b| starter - **b <= COVER_GAP + 1e-9).count();
    if close >= needed.max(1) {
        Cover::Covered
    } else {
        Cover::Thin
    }
}

/// One player in a slot's depth list: his best role at the slot's position and its score.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DepthEntry {
    pub uid: u32,
    pub name: String,
    /// The name for small places (the pitch): the game's common name when it has one ("Vitinha"), else the last name
    /// ("van Dijk"), else the full name.
    pub short_name: String,
    /// Whole years at the latest scan's in-game date; `None` without a birth date.
    pub age: Option<i64>,
    /// When his contract at the club ends (yyyy-mm-dd), if the game says.
    pub contract_expires: Option<String>,
    /// Guide value in whole pounds, if known.
    pub value: Option<i64>,
    /// `value` is the app's estimate, not the game's: he is not for sale, so the game gives none (`crate::value`).
    pub value_estimate: bool,
    /// Weekly wage in whole pounds, if known.
    pub wage: Option<i64>,
    /// Ability for the active view (`CA` in Now, 3-year forecast CA in Forecast, `PA` in PA).
    pub ability: i64,
    pub role: String,
    pub score: f64,
    /// The starter of this slot.
    pub starter: bool,
    /// The slot of the XI he starts in (this one for the starter), when he is in the XI at all.
    pub starts_at: Option<usize>,
    pub nation_uid: Option<u32>,
    /// In the first team: only first-team players count as cover (youth and B-team players are shown dimmed).
    pub first_team: bool,
    /// The player's team type code (`0` = first team, `3` = B team, `10` = U21, `11`/`36` = U19, `12` = U18, ...).
    pub team_type: Option<i64>,
    /// Listed for transfer by his club.
    pub transfer_listed: bool,
    /// Listed for loan by his club.
    pub listed_for_loan: bool,
    /// The same role's score with his attributes at PA, when there is one.
    pub score_at_pa: Option<f64>,
    /// Future cover for this slot: not in the first team or the XI, but within the gap of the starter at PA (or now, for
    /// a player with nothing left to grow).
    pub future: bool,
    /// Out on loan: the club he is at (he is never in the XI or counted as cover).
    pub on_loan_at: Option<String>,
    /// Loaned in from another club: the club he belongs to (he counts like any of the club's players).
    pub loaned_from: Option<String>,
    /// The day his loan ends, either way.
    pub loan_until: Option<String>,
    /// `injured` (before he returns from injury: never in the Best XI or counted as cover) or `returning` (training again,
    /// not yet fully fit: counts like anyone) at the in-game date (schema version 28); `None` when fit.
    pub injury: Option<String>,
    /// His (first) injury's name, and the days he returns from injury and is fully fit.
    pub injury_name: Option<String>,
    pub injury_return: Option<String>,
    pub injury_fit: Option<String>,
    /// Days until he returns from injury, at the in-game date; `None` once back in training, and when fit.
    pub injury_days: Option<i64>,
}

/// `injured` before the return day, `returning` from it, `None` without an injury.
pub(crate) fn injury_status(return_day: &Option<String>, today: &str) -> Option<String> {
    return_day.as_ref().map(|r| if r.as_str() > today { "injured" } else { "returning" }.to_string())
}

/// One of the eleven slots of the formation.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SlotPick {
    pub index: usize,
    pub position: String,
    /// The slot's in-possession role from the saved tactic, if known.
    pub role: Option<String>,
    /// `None` when nobody at the club is rated 15+ at the position (or the only one starts elsewhere).
    pub starter: Option<DepthEntry>,
    pub cover: Cover,
    /// How many slots of the shape are at this position (the backups Covered needs).
    pub needed: usize,
    /// Someone in the depth list is future cover.
    pub future_cover: bool,
    /// The slot's starter, then everyone else at the club rated 15+ at the position who is not in the XI, best score
    /// first (ties by id). A player who starts in another slot is never listed as a backup.
    pub depth: Vec<DepthEntry>,
}

/// A position the tactic does not use: the club's players rated 15+ there, each in his best role.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OtherPosition {
    pub position: String,
    /// Best score first (ties by id); nobody is a starter, and `starts_at` names the slot of anyone in the XI.
    pub depth: Vec<DepthEntry>,
}

/// The positions the squad screen draws: every one a player can be rated at (a sweeper plays as a centre-back).
pub const SQUAD_POSITIONS: [&str; 14] =
    ["GK", "DL", "DC", "DR", "WBL", "WBR", "DM", "ML", "MC", "MR", "AML", "AMC", "AMR", "ST"];

/// The tactic read from the user's save, as the screen shows it.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TacticInfo {
    pub name: String,
    /// When the save file was written (ISO 8601, UTC), if known: the tactic is as of then. `None` when read from the game.
    pub saved_at: Option<String>,
    /// Read from the running game's memory (live, as at the scan), not from the save file.
    pub from_game: bool,
    /// Team mentality decoded from the save file ("Balanced", "Positive", ...), if known.
    pub mentality: Option<String>,
    /// Active team instructions decoded from the save file ("High Press", "Shorter Passing", ...).
    pub instructions: Vec<String>,
}

/// What the scan found when it looked for the tactic in the save file.
#[derive(Debug, Clone, PartialEq)]
pub enum TacticOutcome {
    /// The tactic: its name, its 11 in-possession positions, optional roles, picked starter `person_uid`s,
    /// mentality, and decoded team instructions. `from_game`: read from the game's memory, not the save file.
    Read {
        from_game: bool,
        name: String,
        positions: Vec<String>,
        roles: Vec<Option<String>>,
        picked_players: Vec<Option<u32>>,
        mentality: Option<String>,
        instructions: Vec<String>,
        saved_at: Option<String>,
    },
    /// It could not be read (and why); the last good tactic, if there is one, stays.
    Unavailable { note: String },
}

/// Whether the pitch shows the user's in-game picked XI or the computed Best XI.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SquadSelection {
    #[default]
    Mine,
    Best,
}

/// Which attribute lens the squad screen judges players by.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SquadMode {
    #[default]
    Now,
    Forecast,
    Pa,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SquadView {
    pub club_uid: u32,
    pub club_name: String,
    /// Whether the club is a women's club.
    pub is_women: bool,
    /// In-game date (yyyy-mm-dd) used for age and contract-ending calculations.
    pub game_date: String,
    /// The user's tactic as last read from the save, when there is a usable one: the XI is built in its shape. Without
    /// one there are no `slots`.
    pub tactic: Option<TacticInfo>,
    /// Why the tactic is not (fully) available: there is none yet, it could not be used, or the latest read failed (and
    /// the one shown is the last good one).
    pub tactic_note: Option<String>,
    /// The XI, depth and cover are judged on every player's score at PA (a projection of what he could be), not on
    /// today's: who starts, the scores shown, and who covers. Youth and B-team players count like anyone else.
    pub at_pa: bool,
    /// Active view mode (`now`, `forecast`, or `pa`).
    pub mode: SquadMode,
    /// Active XI selection (`mine` for the in-game picked XI, `best` for the computed Best XI).
    pub selection: SquadSelection,
    /// Whether the saved tactic includes picked starters for this club.
    pub has_picked_xi: bool,
    /// The highest weekly wage (pounds) at the club: a suggestion for the Realistic limit on wages.
    pub club_top_wage: Option<i64>,
    /// The XI, one slot per position of the tactic, in the order the tactic holds them; empty without a tactic.
    pub slots: Vec<SlotPick>,
    /// The positions of `SQUAD_POSITIONS` that the tactic does not use, each with the club's players there; empty
    /// without a tactic.
    pub other_positions: Vec<OtherPosition>,
    /// The sum of the starters' scores.
    pub total: f64,
    /// The scan holds no role scores at all (a database upgraded without a new scan), so there is nothing to build an XI
    /// from. A club whose players are simply not rated 15+ anywhere is not this: its XI is empty.
    pub needs_rescan: bool,
}

/// Picks one member for each slot, each member at most once, so the sum of the scores is as high as possible.
/// `scores[slot][member]` is `None` when the member cannot play the slot. A slot is left `None` only when no
/// eligible member is left for it: filling a slot always beats leaving it empty. Ties go to the lower member index.
/// The tie-break terms below add at most about 6e-5 over a whole XI, so two XIs whose real totals differ by less than
/// that may be ordered by member index instead of by score; role scores are never that close in practice.
pub fn assign(scores: &[Vec<Option<f64>>]) -> Vec<Option<usize>> {
    let slots = scores.len();
    let members = scores.iter().map(|r| r.len()).max().unwrap_or(0);
    if slots == 0 {
        return Vec::new();
    }
    const EMPTY: f64 = -1_000.0; // an empty slot: worse than any real score
    const NOBODY: f64 = -1_000_000.0; // a pair that cannot play
    // columns: the members, then one "empty" column per slot, so every slot always has a place to go
    let cols = members + slots;
    let profit = |s: usize, c: usize| -> f64 {
        if c >= members {
            return EMPTY;
        }
        match scores[s].get(c).copied().flatten() {
            // the small terms break ties: the lower member index first, then members in slot order
            Some(v) => v - 1e-7 * c as f64 + 1e-9 * (s * c) as f64,
            None => NOBODY,
        }
    };
    // Hungarian method (minimising -profit), rows 1..=slots, columns 1..=cols
    let inf = f64::INFINITY;
    let (mut u, mut v) = (vec![0.0; slots + 1], vec![0.0; cols + 1]);
    let (mut p, mut way) = (vec![0usize; cols + 1], vec![0usize; cols + 1]);
    for i in 1..=slots {
        p[0] = i;
        let mut j0 = 0;
        let (mut minv, mut used) = (vec![inf; cols + 1], vec![false; cols + 1]);
        loop {
            used[j0] = true;
            let (i0, mut delta, mut j1) = (p[j0], inf, 0);
            for j in 1..=cols {
                if used[j] {
                    continue;
                }
                let cur = -profit(i0 - 1, j - 1) - u[i0] - v[j];
                if cur < minv[j] {
                    minv[j] = cur;
                    way[j] = j0;
                }
                if minv[j] < delta {
                    delta = minv[j];
                    j1 = j;
                }
            }
            for j in 0..=cols {
                if used[j] {
                    u[p[j]] += delta;
                    v[j] -= delta;
                } else {
                    minv[j] -= delta;
                }
            }
            j0 = j1;
            if p[j0] == 0 {
                break;
            }
        }
        loop {
            let j1 = way[j0];
            p[j0] = p[j1];
            j0 = j1;
            if j0 == 0 {
                break;
            }
        }
    }
    let mut out = vec![None; slots];
    for (j, &row) in p.iter().enumerate().skip(1) {
        if row != 0 && j - 1 < members && scores[row - 1].get(j - 1).copied().flatten().is_some() {
            out[row - 1] = Some(j - 1);
        }
    }
    out
}

/// The positions the squad screen plays: a sweeper plays as a centre-back (players are not rated as sweepers).
fn squad_position(p: &str) -> Option<&'static str> {
    Some(match p {
        "GK" => "GK",
        "DR" => "DR",
        "DL" => "DL",
        "DC" | "SW" => "DC",
        "WBR" => "WBR",
        "WBL" => "WBL",
        "DM" => "DM",
        "MR" => "MR",
        "ML" => "ML",
        "MC" => "MC",
        "AMR" => "AMR",
        "AML" => "AML",
        "AMC" => "AMC",
        "ST" => "ST",
        _ => return None,
    })
}

/// A club player's role score at one position.
#[derive(Clone)]
struct Best {
    name: String,
    short_name: String,
    age: Option<i64>,
    contract_expires: Option<String>,
    value: Option<i64>,
    wage: Option<i64>,
    ability: i64,
    role: String,
    score: f64,
    score_at_pa: Option<f64>,
    nation_uid: Option<u32>,
    first_team: bool,
    team_type: Option<i64>,
    transfer_listed: bool,
    listed_for_loan: bool,
    on_loan_at: Option<String>,
    loan_until: Option<String>,
    loaned_from: Option<String>,
    injury: Option<String>,
    injury_name: Option<String>,
    injury_return: Option<String>,
    injury_fit: Option<String>,
    injury_days: Option<i64>,
}

/// The club's players and its players out on loan (`?1` = the club): the club the player is at when that is not ours,
/// when the loan ends, and the club a player loaned in belongs to. Needs `contract c`.
const LOAN_COLUMNS: &str = "CASE WHEN c.club_uid = ?1 THEN NULL ELSE COALESCE(lc.name, '') END,
                    CASE WHEN c.loan_from_club_uid IS NULL THEN NULL ELSE c.loan_until END,
                    CASE WHEN c.club_uid = ?1 AND c.loan_from_club_uid IS NOT NULL THEN COALESCE(lf.name, '') END";
const LOAN_JOIN: &str = "LEFT JOIN club lc ON lc.club_uid = c.club_uid LEFT JOIN club lf ON lf.club_uid = c.loan_from_club_uid";
const OURS_OR_LENT: &str = "(c.club_uid = ?1 OR c.loan_from_club_uid = ?1)";

impl Store {
    /// The club's players rated 15+ at `position`, each scored in `role` (not his best one), best first (ties by id),
    /// with `starts_at` set for anyone in the XI. Nobody is a starter here. Empty for a role not offered at the position.
    pub fn squad_role(&self, position: &str, role: &str, at_pa: bool) -> Result<Vec<DepthEntry>> {
        self.squad_role_mode(position, role, if at_pa { SquadMode::Pa } else { SquadMode::Now })
    }

    /// Same as `squad_role`, judged under `mode` (`Now`, `Forecast`, or `Pa`).
    pub fn squad_role_mode(&self, position: &str, role: &str, mode: SquadMode) -> Result<Vec<DepthEntry>> {
        self.squad_role_view(position, role, mode, SquadSelection::Mine)
    }

    /// Same as `squad_role_mode`, with explicit XI `selection` (`Mine` or `Best`).
    pub fn squad_role_view(
        &self,
        position: &str,
        role: &str,
        mode: SquadMode,
        selection: SquadSelection,
    ) -> Result<Vec<DepthEntry>> {
        let club: Option<u32> = self
            .conn
            .query_row("SELECT my_club_uid FROM scan ORDER BY scan_id DESC LIMIT 1", [], |r| r.get(0))
            .optional()?
            .flatten();
        let Some(club_uid) = club else { return Ok(Vec::new()) };
        let starts_in: HashMap<u32, usize> = match self.squad_view(mode, selection)? {
            Some(v) => v.slots.iter().filter_map(|s| s.starter.as_ref().map(|e| (e.uid, s.index))).collect(),
            None => HashMap::new(),
        };
        let (today, _) = self.reference_date()?;
        let marks = crate::value::ValueMarks::load(&self.conn)?;
        let mut st = self.conn.prepare(&format!(
            "SELECT r.person_uid, pe.display_name, COALESCE(NULLIF(pe.common_name, ''), NULLIF(pe.last_name, ''), pe.display_name),
                    {age}, c.expires_on, r.score, r.score_at_pa, pe.nation_uid, COALESCE(t.team_type, -1),
                    pl.value, c.weekly_wage, COALESCE(pl.current_ability, 0), COALESCE(pl.potential_ability, 0),
                    IFNULL(c.transfer_listed, 0), IFNULL(c.listed_for_loan, 0), {LOAN_COLUMNS}, {INJURY_ROW}
             FROM contract c
             JOIN player_role r ON r.person_uid = c.person_uid AND r.position = ?2 AND r.role = ?3
             JOIN player_position pp ON pp.person_uid = r.person_uid AND pp.position = r.position AND pp.rating >= ?4
             JOIN person pe ON pe.person_uid = c.person_uid
             LEFT JOIN player pl ON pl.person_uid = c.person_uid
             LEFT JOIN team t ON t.team_id = c.team_id
             {LOAN_JOIN}
             WHERE {OURS_OR_LENT}",
            age = crate::query::age_expr(&today)
        ))?;
        let at_pa = mode == SquadMode::Pa;
        let rows = st.query_map(params![club_uid, position, role, MIN_SQUAD_RATING], |r| {
            let uid: u32 = r.get(0)?;
            let (now, pa): (f64, Option<f64>) = (r.get(5)?, r.get(6)?);
            let (ca_val, pa_val): (i64, i64) = (r.get(11)?, r.get(12)?);
            let raw_tt: i64 = r.get(8)?;
            Ok(DepthEntry {
                uid,
                name: r.get(1)?,
                short_name: r.get(2)?,
                age: r.get(3)?,
                contract_expires: r.get(4)?,
                value: r.get(9)?,
                value_estimate: marks.estimate(uid),
                wage: r.get(10)?,
                ability: if at_pa { pa_val } else { ca_val },
                role: role.to_string(),
                score: if at_pa { pa.unwrap_or(now) } else { now },
                starter: false,
                starts_at: starts_in.get(&uid).copied(),
                nation_uid: r.get(7)?,
                first_team: raw_tt == 0,
                team_type: (raw_tt >= 0).then_some(raw_tt),
                transfer_listed: r.get::<_, i64>(13)? != 0,
                listed_for_loan: r.get::<_, i64>(14)? != 0,
                score_at_pa: pa,
                future: false,
                on_loan_at: r.get(15)?,
                loan_until: r.get(16)?,
                loaned_from: r.get(17)?,
                injury: injury_status(&r.get(19)?, &today),
                injury_name: r.get(18)?,
                injury_return: r.get(19)?,
                injury_fit: r.get(20)?,
                injury_days: days_until(r.get::<_, Option<String>>(19)?.as_deref(), &today),
            })
        })?;
        let mut out: Vec<DepthEntry> = rows.collect::<rusqlite::Result<_>>()?;
        if mode == SquadMode::Forecast && !out.is_empty() {
            let uids: Vec<u32> = out.iter().map(|e| e.uid).collect();
            let forecasts = self.forecast_role_scores_for_players(&uids)?;
            for e in &mut out {
                if let Some((f_ca, r)) = forecasts.get(&e.uid) {
                    e.ability = *f_ca;
                    if let Some(f_score) = forecast_role_score(r, position, role) {
                        e.score = f_score;
                    }
                }
            }
        }
        out.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.uid.cmp(&b.uid)));
        Ok(out)
    }

    /// The user's club as a squad, in the shape of the user's tactic as the scan last read it from the save. `None` when
    /// the latest scan found no club for the manager or the club has no players. Without a usable tactic the view has
    /// no slots and `tactic_note` says why. `at_pa` judges everyone on his score at PA instead of today's.
    pub fn squad(&self, at_pa: bool) -> Result<Option<SquadView>> {
        self.squad_mode(if at_pa { SquadMode::Pa } else { SquadMode::Now })
    }

    /// Same as `squad`, judged under `mode` (`Now`, `Forecast`, or `Pa`).
    pub fn squad_mode(&self, mode: SquadMode) -> Result<Option<SquadView>> {
        self.squad_view(mode, SquadSelection::Mine)
    }

    /// Same as `squad_mode`, with explicit XI `selection` (`Mine` or `Best`).
    pub fn squad_view(&self, mode: SquadMode, selection: SquadSelection) -> Result<Option<SquadView>> {
        let stored = match self.latest_save_id()? {
            Some(save) => self.squad_tactic(save)?,
            None => None,
        };
        let mut note = stored.as_ref().and_then(|t| t.note.clone());
        let usable: Option<(Formation, TacticInfo)> = match &stored {
            Some(StoredTactic {
                name: Some(name),
                positions: Some(list),
                roles,
                picked_players,
                mentality,
                instructions,
                saved_at,
                from_game,
                ..
            }) => match tactic_formation(list, roles.as_deref(), picked_players.as_deref()) {
                Ok(f) => Some((
                    f,
                    TacticInfo {
                        name: name.clone(),
                        saved_at: saved_at.clone(),
                        from_game: *from_game,
                        mentality: mentality.clone(),
                        instructions: instructions.clone(),
                    },
                )),
                Err(why) => {
                    note = Some(why);
                    None
                }
            },
            _ => None,
        };
        if usable.is_none() && note.is_none() {
            note = Some("Your tactic has not been read yet: with your save loaded in FM, press Update.".into());
        }
        self.squad_in(usable, note, mode, selection)
    }

    /// The latest scan's save.
    fn latest_save_id(&self) -> Result<Option<i64>> {
        Ok(self.conn.query_row("SELECT save_id FROM scan ORDER BY scan_id DESC LIMIT 1", [], |r| r.get(0)).optional()?)
    }

    /// Stores what the scan found in the save file: a tactic replaces the stored one; a failed read keeps the last good
    /// tactic and only records why.
    pub fn set_squad_tactic(&self, save_id: i64, outcome: &TacticOutcome) -> Result<()> {
        match outcome {
            TacticOutcome::Read { from_game, name, positions, roles, picked_players, mentality, instructions, saved_at } => {
                let roles_col: Option<String> = if roles.iter().any(|r| r.is_some()) {
                    Some(roles.iter().map(|r| r.as_deref().unwrap_or("")).collect::<Vec<_>>().join(","))
                } else {
                    None
                };
                // one entry per slot means the game said who is picked, even nobody (stored as empty entries, so a
                // cleared XI stays empty); no entries means it is not known (NULL)
                let picked_col: Option<String> = if picked_players.len() == positions.len() && !picked_players.is_empty() {
                    Some(
                        picked_players
                            .iter()
                            .map(|p| p.map(|u| u.to_string()).unwrap_or_default())
                            .collect::<Vec<_>>()
                            .join(","),
                    )
                } else {
                    None
                };
                let instructions_col: Option<String> = (!instructions.is_empty())
                    .then(|| serde_json::to_string(instructions).unwrap_or_default());
                self.conn.execute(
                    "INSERT INTO squad_tactic (save_id, name, positions, roles, picked_players, mentality, instructions, saved_at, source, read_at, note)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, datetime('now'), NULL)
                     ON CONFLICT(save_id) DO UPDATE SET name = ?2, positions = ?3, roles = ?4, picked_players = ?5, mentality = ?6, instructions = ?7, saved_at = ?8, source = ?9, read_at = datetime('now'), note = NULL",
                    params![save_id, name, positions.join(","), roles_col, picked_col, mentality, instructions_col, saved_at, if *from_game { "game" } else { "save" }],
                )?;
            }
            TacticOutcome::Unavailable { note } => {
                self.conn.execute(
                    "INSERT INTO squad_tactic (save_id, note) VALUES (?1, ?2)
                     ON CONFLICT(save_id) DO UPDATE SET note = ?2",
                    params![save_id, note],
                )?;
            }
        }
        Ok(())
    }

    pub(crate) fn squad_tactic(&self, save_id: i64) -> Result<Option<StoredTactic>> {
        Ok(self
            .conn
            .query_row(
                "SELECT name, positions, roles, picked_players, mentality, instructions, saved_at, note, source FROM squad_tactic WHERE save_id = ?1",
                params![save_id],
                |r| {
                    let raw_instr: Option<String> = r.get(5)?;
                    let instructions: Vec<String> = raw_instr
                        .as_deref()
                        .and_then(|s| serde_json::from_str(s).ok())
                        .unwrap_or_default();
                    Ok(StoredTactic {
                        name: r.get(0)?,
                        positions: r.get(1)?,
                        roles: r.get(2)?,
                        picked_players: r.get(3)?,
                        mentality: r.get(4)?,
                        instructions,
                        saved_at: r.get(6)?,
                        note: r.get(7)?,
                        from_game: r.get::<_, Option<String>>(8)?.as_deref() == Some("game"),
                    })
                },
            )
            .optional()?)
    }

    fn squad_in(
        &self,
        tactic: Option<(Formation, TacticInfo)>,
        note: Option<String>,
        mode: SquadMode,
        selection: SquadSelection,
    ) -> Result<Option<SquadView>> {
        let at_pa = mode == SquadMode::Pa;
        let club: Option<u32> = self
            .conn
            .query_row("SELECT my_club_uid FROM scan ORDER BY scan_id DESC LIMIT 1", [], |r| r.get(0))
            .optional()?
            .flatten();
        let Some(club_uid) = club else { return Ok(None) };
        let club_row: Option<(String, bool)> = self
            .conn
            .query_row("SELECT name, COALESCE(is_women, 0) FROM club WHERE club_uid = ?1", params![club_uid], |r| {
                Ok((r.get(0)?, r.get::<_, i64>(1)? != 0))
            })
            .optional()?;
        let players: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM contract c JOIN player pl ON pl.person_uid = c.person_uid WHERE c.club_uid = ?1",
            params![club_uid],
            |r| r.get(0),
        )?;
        let Some((club_name, is_women)) = club_row.filter(|_| players > 0) else { return Ok(None) };

        // No role scores anywhere means a database upgraded without a new scan. (A club whose players are all rated
        // below 15 is not that: it just has an empty XI.) With no usable tactic there is no XI either.
        let (today, _) = self.reference_date()?;
        let marks = crate::value::ValueMarks::load(&self.conn)?;
        let club_top_wage: Option<i64> =
            self.conn.query_row("SELECT MAX(c.weekly_wage) FROM contract c JOIN player p ON p.person_uid = c.person_uid WHERE c.club_uid = ?1", params![club_uid], |r| r.get(0))?;
        let needs_rescan = !self.conn.query_row("SELECT EXISTS (SELECT 1 FROM player_role)", [], |r| r.get::<_, bool>(0))?;
        let Some((shape, info)) = tactic.as_ref().filter(|_| !needs_rescan) else {
            return Ok(Some(SquadView {
                club_uid,
                club_name,
                is_women,
                game_date: today,
                tactic: tactic.map(|(_, info)| info),
                tactic_note: note,
                at_pa,
                mode,
                selection: SquadSelection::Best,
                has_picked_xi: false,
                club_top_wage,
                slots: Vec::new(),
                other_positions: Vec::new(),
                total: 0.0,
                needs_rescan,
            }));
        };

        // every club player's role scores (and best role) at each position he is rated 15+ at
        let mut best: HashMap<(u32, String), Best> = HashMap::new();
        let mut by_role: HashMap<(u32, String, String), Best> = HashMap::new();
        {
            let mut st = self.conn.prepare(&format!(
                "SELECT r.person_uid, pe.display_name, r.position, r.role, r.score, r.score_at_pa, pe.nation_uid,
                        COALESCE(t.team_type, -1),
                        COALESCE(NULLIF(pe.common_name, ''), NULLIF(pe.last_name, ''), pe.display_name),
                        {age}, c.expires_on, pl.value, c.weekly_wage,
                        COALESCE(pl.current_ability, 0), COALESCE(pl.potential_ability, 0),
                        IFNULL(c.transfer_listed, 0), IFNULL(c.listed_for_loan, 0), {LOAN_COLUMNS}, {INJURY_ROW}
                 FROM contract c
                 JOIN player_role r ON r.person_uid = c.person_uid
                 JOIN player_position pp ON pp.person_uid = r.person_uid AND pp.position = r.position AND pp.rating >= ?2
                 JOIN person pe ON pe.person_uid = c.person_uid
                 LEFT JOIN player pl ON pl.person_uid = c.person_uid
                 LEFT JOIN team t ON t.team_id = c.team_id
                 {LOAN_JOIN}
                 WHERE {OURS_OR_LENT}",
                age = crate::query::age_expr(&today)
            ))?;
            let rows = st.query_map(params![club_uid, MIN_SQUAD_RATING], |r| {
                let ca_val: i64 = r.get(13)?;
                let pa_val: i64 = r.get(14)?;
                let raw_tt: i64 = r.get(7)?;
                Ok((
                    r.get::<_, u32>(0)?,
                    Best {
                        name: r.get(1)?,
                        short_name: r.get(8)?,
                        age: r.get(9)?,
                        contract_expires: r.get(10)?,
                        value: r.get(11)?,
                        wage: r.get(12)?,
                        ability: if at_pa { pa_val } else { ca_val },
                        role: r.get(3)?,
                        score: r.get(4)?,
                        score_at_pa: r.get(5)?,
                        nation_uid: r.get(6)?,
                        first_team: raw_tt == 0,
                        team_type: (raw_tt >= 0).then_some(raw_tt),
                        transfer_listed: r.get::<_, i64>(15)? != 0,
                        listed_for_loan: r.get::<_, i64>(16)? != 0,
                        on_loan_at: r.get(17)?,
                        loan_until: r.get(18)?,
                        loaned_from: r.get(19)?,
                        injury: injury_status(&r.get(21)?, &today),
                        injury_name: r.get(20)?,
                        injury_return: r.get(21)?,
                        injury_fit: r.get(22)?,
                        injury_days: days_until(r.get::<_, Option<String>>(21)?.as_deref(), &today),
                    },
                    r.get::<_, String>(2)?,
                ))
            })?;
            let mut raw_rows: Vec<(u32, Best, String)> = Vec::new();
            let mut uid_set: HashSet<u32> = HashSet::new();
            for row in rows {
                let (uid, mut b, position) = row?;
                if at_pa {
                    // judged on his score at PA (his current one where there is nothing to project)
                    b.score = b.score_at_pa.unwrap_or(b.score);
                }
                if mode == SquadMode::Forecast {
                    uid_set.insert(uid);
                }
                raw_rows.push((uid, b, position));
            }
            let forecasts = if mode == SquadMode::Forecast && !uid_set.is_empty() {
                let uids: Vec<u32> = uid_set.into_iter().collect();
                self.forecast_role_scores_for_players(&uids)?
            } else {
                HashMap::new()
            };
            for (uid, mut b, position) in raw_rows {
                if mode == SquadMode::Forecast {
                    if let Some((f_ca, r)) = forecasts.get(&uid) {
                        b.ability = *f_ca;
                        if let Some(f_score) = forecast_role_score(r, &position, &b.role) {
                            b.score = f_score;
                        }
                    }
                }
                by_role.insert((uid, position.clone(), b.role.clone()), b.clone());
                match best.get_mut(&(uid, position.clone())) {
                    // the higher score; equal scores keep the role that sorts first, so the answer does not depend on row order
                    Some(slot) if b.score > slot.score || (b.score == slot.score && b.role < slot.role) => *slot = b,
                    Some(_) => {}
                    None => {
                        best.insert((uid, position), b);
                    }
                }
            }
        }
        // players out on loan: in the depth lists (the screen hides them unless asked), never in the XI or the cover
        let away: HashSet<u32> = best.iter().filter(|(_, b)| b.on_loan_at.is_some()).map(|((u, _), _)| *u).collect();
        let mut away_members: Vec<u32> = away.iter().copied().collect();
        away_members.sort_unstable();
        let mut member_set: HashSet<u32> = best.keys().map(|(u, _)| *u).filter(|u| !away.contains(u)).collect();

        // In My XI mode, keep picked starters even if their familiarity at that slot is < 15
        // (out-of-position picks) so they still appear on the pitch instead of "Nobody rated 15+".
        let mut out_of_pos_picked: HashMap<(usize, u32), Best> = HashMap::new();
        if selection == SquadSelection::Mine {
            for (s, pos) in shape.positions.iter().enumerate() {
                let Some(uid) = shape.picked_players.get(s).copied().flatten() else { continue };
                let role = shape.roles.get(s).and_then(|r| r.as_deref());
                let has_natural = role
                    .and_then(|r| by_role.get(&(uid, pos.clone(), r.to_string())))
                    .or_else(|| best.get(&(uid, pos.clone())))
                    .is_some();
                if has_natural {
                    continue;
                }
                if let Some(b) = self.load_picked_fallback(uid, pos, role, &today, mode)? {
                    member_set.insert(uid);
                    out_of_pos_picked.insert((s, uid), b);
                }
            }
        }

        // injured players (before they return from injury): never in the Best XI, never counted as cover
        let injured: HashSet<u32> =
            best.iter().filter(|(_, b)| b.injury.as_deref() == Some("injured")).map(|((u, _), _)| *u).collect();
        let mut members: Vec<u32> = member_set.into_iter().collect();
        members.sort_unstable();
        let member_index: HashMap<u32, usize> = members.iter().enumerate().map(|(i, &u)| (u, i)).collect();
        let has_picked_xi = shape.picked_players.iter().flatten().any(|uid| member_index.contains_key(uid));
        // My XI is the game's selection whenever the game said what it is, even when nobody is picked (the slots stay
        // empty, as in FM); only an unknown selection falls back to the Best XI
        let effective_selection = if selection == SquadSelection::Mine && (has_picked_xi || shape.xi_known) {
            SquadSelection::Mine
        } else {
            SquadSelection::Best
        };

        // Score a player in a slot: use the tactic's role when present (and valid at the position), else his best role.
        let score_for = |u: u32, pos: &str, role: Option<&str>| -> Option<&Best> {
            role.and_then(|r| by_role.get(&(u, pos.to_string(), r.to_string())))
                .or_else(|| best.get(&(u, pos.to_string())))
        };

        let matrix: Vec<Vec<Option<f64>>> = shape
            .positions
            .iter()
            .enumerate()
            .map(|(s, pos)| {
                let role = shape.roles.get(s).and_then(|r| r.as_deref());
                // a player who is injured is not picked for the Best XI (My XI keeps the game's picks)
                members
                    .iter()
                    .map(|u| score_for(*u, pos, role).filter(|_| effective_selection == SquadSelection::Mine || !injured.contains(u)).map(|b| b.score))
                    .collect()
            })
            .collect();
        let picked = if effective_selection == SquadSelection::Mine {
            shape
                .positions
                .iter()
                .enumerate()
                .map(|(s, pos)| {
                    let role = shape.roles.get(s).and_then(|r| r.as_deref());
                    let uid = shape.picked_players.get(s).copied().flatten()?;
                    let m = *member_index.get(&uid)?;
                    (score_for(uid, pos, role).is_some() || out_of_pos_picked.contains_key(&(s, uid))).then_some(m)
                })
                .collect()
        } else {
            let mut assigned = assign(&matrix);
            // slots with the same position and role score the same for anyone: put the starters in the order of their ids
            let mut by_slot_kind: HashMap<(&str, Option<&str>), Vec<usize>> = HashMap::new();
            for (i, pos) in shape.positions.iter().enumerate() {
                let role = shape.roles.get(i).and_then(|r| r.as_deref());
                by_slot_kind.entry((pos.as_str(), role)).or_default().push(i);
            }
            for slots in by_slot_kind.values() {
                let mut chosen: Vec<Option<usize>> = slots.iter().map(|s| assigned[*s]).collect();
                chosen.sort_by_key(|m| (m.is_none(), *m));
                for (s, m) in slots.iter().zip(chosen) {
                    assigned[*s] = m;
                }
            }
            assigned
        };
        let total: f64 = picked
            .iter()
            .enumerate()
            .filter_map(|(s, m)| {
                let m = (*m)?;
                matrix[s][m].or_else(|| out_of_pos_picked.get(&(s, members[m])).map(|b| b.score))
            })
            .sum();
        let in_xi: HashSet<u32> = picked.iter().flatten().map(|m| members[*m]).collect();
        let starts_in: HashMap<u32, usize> =
            picked.iter().enumerate().filter_map(|(slot, m)| m.map(|m| (members[m], slot))).collect();

        let mut slots = Vec::new();
        for (index, position) in shape.positions.iter().enumerate() {
            let slot_role = shape.roles.get(index).cloned().flatten();
            let starter_uid = picked[index].map(|m| members[m]);
            let mut depth: Vec<DepthEntry> = members
                .iter()
                .chain(&away_members)
                .filter_map(|u| {
                    let b = score_for(*u, position, slot_role.as_deref())
                        .or_else(|| (Some(*u) == starter_uid).then(|| out_of_pos_picked.get(&(index, *u))).flatten())?;
                    Some(DepthEntry {
                        uid: *u,
                        name: b.name.clone(),
                        short_name: b.short_name.clone(),
                        age: b.age,
                        contract_expires: b.contract_expires.clone(),
                        value: b.value,
                        value_estimate: marks.estimate(*u),
                        wage: b.wage,
                        ability: b.ability,
                        role: b.role.clone(),
                        score: b.score,
                        starter: Some(*u) == starter_uid,
                        starts_at: starts_in.get(u).copied(),
                        nation_uid: b.nation_uid,
                        first_team: b.first_team,
                        team_type: b.team_type,
                        transfer_listed: b.transfer_listed,
                        listed_for_loan: b.listed_for_loan,
                        score_at_pa: b.score_at_pa,
                        future: false,
                        on_loan_at: b.on_loan_at.clone(),
                        loan_until: b.loan_until.clone(),
                        loaned_from: b.loaned_from.clone(),
                        injury: b.injury.clone(),
                        injury_name: b.injury_name.clone(),
                        injury_return: b.injury_return.clone(),
                        injury_fit: b.injury_fit.clone(),
                        injury_days: b.injury_days,
                    })
                })
                // a player who starts in another slot is not a backup here
                .filter(|e| e.starter || !in_xi.contains(&e.uid))
                .collect();
            depth.sort_by(|a, b| b.starter.cmp(&a.starter).then(b.score.total_cmp(&a.score)).then(a.uid.cmp(&b.uid)));
            let needed = shape.positions.iter().filter(|p| *p == position).count();
            let starter_score = depth.iter().find(|e| e.starter).map(|e| e.score);
            // only first-team players cover today; judged at PA, everyone outside the XI is a backup like any other
            let mut backups: Vec<f64> =
                depth
                    .iter()
                    .filter(|e| (e.first_team || at_pa) && e.on_loan_at.is_none() && e.injury.as_deref() != Some("injured") && !in_xi.contains(&e.uid))
                    .map(|e| e.score)
                    .collect();
            // a slot FM leaves empty is judged from the best player who could fill it: the others are his cover
            let bar = match starter_score {
                Some(top) => Some(top),
                None if backups.is_empty() => None,
                None => Some(backups.remove(0)),
            };
            if let Some(top) = bar.filter(|_| !at_pa) {
                for e in depth.iter_mut() {
                    e.future = !e.first_team
                        && e.on_loan_at.is_none()
                        && e.injury.as_deref() != Some("injured")
                        && !in_xi.contains(&e.uid)
                        && top - e.score_at_pa.unwrap_or(e.score) <= COVER_GAP + 1e-9;
                }
            }
            let verdict = match bar {
                Some(top) => cover(top, &backups, needed),
                None => Cover::None,
            };
            let future_cover = depth.iter().any(|e| e.future);
            let starter = depth.iter().find(|e| e.starter).cloned();
            slots.push(SlotPick { index, position: position.clone(), role: slot_role, starter, cover: verdict, needed, future_cover, depth });
        }
        let other_positions: Vec<OtherPosition> = SQUAD_POSITIONS
            .iter()
            .filter(|p| !shape.positions.iter().any(|q| q == *p))
            .map(|position| {
                let mut depth: Vec<DepthEntry> = members
                    .iter()
                    .chain(&away_members)
                    .filter_map(|u| {
                        best.get(&(*u, position.to_string())).map(|b| DepthEntry {
                            uid: *u,
                            name: b.name.clone(),
                            short_name: b.short_name.clone(),
                            age: b.age,
                            contract_expires: b.contract_expires.clone(),
                            value: b.value,
                            value_estimate: marks.estimate(*u),
                            wage: b.wage,
                            ability: b.ability,
                            role: b.role.clone(),
                            score: b.score,
                            starter: false,
                            starts_at: starts_in.get(u).copied(),
                            nation_uid: b.nation_uid,
                            first_team: b.first_team,
                            team_type: b.team_type,
                            transfer_listed: b.transfer_listed,
                            listed_for_loan: b.listed_for_loan,
                            score_at_pa: b.score_at_pa,
                            future: false,
                            on_loan_at: b.on_loan_at.clone(),
                            loan_until: b.loan_until.clone(),
                            loaned_from: b.loaned_from.clone(),
                            injury: b.injury.clone(),
                            injury_name: b.injury_name.clone(),
                            injury_return: b.injury_return.clone(),
                            injury_fit: b.injury_fit.clone(),
                            injury_days: b.injury_days,
                        })
                    })
                    .collect();
                depth.sort_by(|a, b| b.score.total_cmp(&a.score).then(a.uid.cmp(&b.uid)));
                OtherPosition { position: position.to_string(), depth }
            })
            .collect();
        Ok(Some(SquadView {
            club_uid,
            club_name,
            is_women,
            game_date: today,
            tactic: Some(info.clone()),
            tactic_note: note,
            at_pa,
            mode,
            selection: effective_selection,
            has_picked_xi,
            club_top_wage,
            slots,
            other_positions,
            total,
            needs_rescan: false,
        }))
    }

    /// Loads a picked starter who is playing out of position (`player_position.rating < 15`) so
    /// My XI still renders them on the pitch with their real role score (or `0.0` if no role row
    /// exists for that position). Also a starter whose contract the scan stores at another club: the game's XI is
    /// the authority, and a loan in is not decoded yet (the parent club holds his contract).
    fn load_picked_fallback(
        &self,
        uid: u32,
        position: &str,
        slot_role: Option<&str>,
        today: &str,
        mode: SquadMode,
    ) -> Result<Option<Best>> {
        let at_pa = mode == SquadMode::Pa;
        let age = crate::query::age_expr(today);
        let mut st = self.conn.prepare(&format!(
            "SELECT pe.display_name,
                    COALESCE(NULLIF(pe.common_name, ''), NULLIF(pe.last_name, ''), pe.display_name),
                    {age}, c.expires_on, pl.value, c.weekly_wage,
                    COALESCE(pl.current_ability, 0), COALESCE(pl.potential_ability, 0),
                    pe.nation_uid, COALESCE(t.team_type, -1),
                    IFNULL(c.transfer_listed, 0), IFNULL(c.listed_for_loan, 0), {INJURY_ROW}
             FROM contract c
             JOIN person pe ON pe.person_uid = c.person_uid
             LEFT JOIN player pl ON pl.person_uid = c.person_uid
             LEFT JOIN team t ON t.team_id = c.team_id
             WHERE c.person_uid = ?1
             LIMIT 1"
        ))?;
        let base = st
            .query_row(params![uid], |r| {
                let ca_val: i64 = r.get(6)?;
                let pa_val: i64 = r.get(7)?;
                let raw_tt: i64 = r.get(9)?;
                Ok(Best {
                    name: r.get(0)?,
                    short_name: r.get(1)?,
                    age: r.get(2)?,
                    contract_expires: r.get(3)?,
                    value: r.get(4)?,
                    wage: r.get(5)?,
                    ability: if at_pa { pa_val } else { ca_val },
                    role: slot_role.unwrap_or_default().to_string(),
                    score: 0.0,
                    score_at_pa: None,
                    nation_uid: r.get(8)?,
                    first_team: raw_tt == 0,
                    team_type: (raw_tt >= 0).then_some(raw_tt),
                    transfer_listed: r.get::<_, i64>(10)? != 0,
                    listed_for_loan: r.get::<_, i64>(11)? != 0,
                    on_loan_at: None,
                    loan_until: None,
                    loaned_from: None,
                    injury: injury_status(&r.get(13)?, today),
                    injury_name: r.get(12)?,
                    injury_return: r.get(13)?,
                    injury_fit: r.get(14)?,
                    injury_days: days_until(r.get::<_, Option<String>>(13)?.as_deref(), today),
                })
            })
            .optional()?;
        let Some(mut b) = base else { return Ok(None) };

        // Prefer the tactic's role at this position, else the player's highest-scoring role there.
        let mut role_st = self.conn.prepare(
            "SELECT role, score, score_at_pa
             FROM player_role
             WHERE person_uid = ?1 AND position = ?2",
        )?;
        let role_rows: Vec<(String, f64, Option<f64>)> = role_st
            .query_map(params![uid, position], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let chosen = slot_role
            .and_then(|sr| role_rows.iter().find(|(r, _, _)| r == sr))
            .or_else(|| {
                role_rows.iter().max_by(|a, b| {
                    let sa = if at_pa { a.2.unwrap_or(a.1) } else { a.1 };
                    let sb = if at_pa { b.2.unwrap_or(b.1) } else { b.1 };
                    sa.total_cmp(&sb).then(b.0.cmp(&a.0))
                })
            });
        if let Some((r, sc, sc_pa)) = chosen {
            b.role = r.clone();
            b.score = if at_pa { sc_pa.unwrap_or(*sc) } else { *sc };
            b.score_at_pa = *sc_pa;
        }
        if mode == SquadMode::Forecast {
            if let Ok(forecasts) = self.forecast_role_scores_for_players(&[uid]) {
                if let Some((f_ca, ratings)) = forecasts.get(&uid) {
                    b.ability = *f_ca;
                    if let Some(f_score) = forecast_role_score(ratings, position, &b.role) {
                        b.score = f_score;
                    }
                }
            }
        }
        Ok(Some(b))
    }
}

/// Looks up a single `(position, role)` score inside a player's `PlayerRoles`.
pub(crate) fn forecast_role_score(ratings: &crate::roles::PlayerRoles, position: &str, role: &str) -> Option<f64> {
    ratings
        .positions
        .iter()
        .find(|p| p.position == position)
        .and_then(|p| p.roles.iter().find(|r| r.name == role))
        .map(|r| r.score)
}

/// A row of `squad_tactic`.
pub(crate) struct StoredTactic {
    pub(crate) name: Option<String>,
    pub(crate) positions: Option<String>,
    pub(crate) roles: Option<String>,
    pub(crate) picked_players: Option<String>,
    pub(crate) mentality: Option<String>,
    pub(crate) instructions: Vec<String>,
    pub(crate) saved_at: Option<String>,
    pub(crate) note: Option<String>,
    pub(crate) from_game: bool,
}

/// The tactic's shape as a formation the squad can be built in: 11 positions the squad plays (a sweeper as a
/// centre-back), optional per-slot roles, and optional picked starter `person_uid`s, or why not.
fn tactic_formation(positions: &str, roles: Option<&str>, picked_players: Option<&str>) -> std::result::Result<Formation, String> {
    let list: Vec<&str> = positions.split(',').collect();
    if list.len() != 11 {
        return Err(format!("The saved tactic has {} positions, not 11, so it is not used.", list.len()));
    }
    let mut out = Vec::new();
    for p in list {
        match squad_position(p) {
            Some(q) => out.push(q.to_string()),
            None => return Err(format!("The saved tactic has a position the squad screen does not know ({p}), so it is not used.")),
        }
    }
    let parsed_roles = match roles {
        Some(r) => {
            let parts: Vec<&str> = r.split(',').collect();
            if parts.len() == 11 {
                parts.into_iter().map(|s| (!s.is_empty()).then(|| s.to_string())).collect()
            } else {
                vec![None; 11]
            }
        }
        None => vec![None; 11],
    };
    let (parsed_picked, xi_known) = match picked_players {
        Some(p) => {
            let parts: Vec<&str> = p.split(',').collect();
            if parts.len() == 11 {
                (parts.into_iter().map(|s| s.parse::<u32>().ok()).collect(), true)
            } else {
                (vec![None; 11], false)
            }
        }
        None => (vec![None; 11], false),
    };
    Ok(Formation { positions: out, roles: parsed_roles, picked_players: parsed_picked, xi_known })
}
