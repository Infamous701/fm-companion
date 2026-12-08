//! The Squad Overview tab: finances and contracts, injuries, best youth and top performers for the user's club.
//!
//! One select over the club's contracts (and the contracts of its players out on loan) feeds all four lists;
//! the contract buckets and the league benchmark are the same code as Squad Profile's.

use rusqlite::{params, OptionalExtension};
use serde::Serialize;

use crate::squad_analysis::{contract_buckets, months_until, LeagueBenchmark, ProfileBucket};
use crate::{Result, Store};

/// Contracts ending within this many months are listed as expiring.
const EXPIRING_MONTHS: i64 = 12;
/// Wage list length.
const TOP_WAGES: usize = 5;
/// Best Youth list length.
const YOUTH_LIMIT: usize = 10;
/// Best Youth: the club's own players up to this age, in any team (first team included) or out on loan; not players
/// it has on loan from other clubs (the same players as its "See all", contracted to the club).
const YOUTH_MAX_AGE: i64 = 21;
/// Top Performers list length.
const PERFORMERS_LIMIT: usize = 10;
/// A player is ranked by average rating from this share of the most appearances anyone made (and at least
/// `MIN_RATED_APPS`), so two good cameos do not top the list.
const RATED_SHARE: f64 = 0.3;
const MIN_RATED_APPS: i64 = 3;

/// One player's competitive record for the club in a season (league, cups and any other competitive matches).
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Performer {
    pub uid: u32,
    pub name: String,
    pub position: String,
    pub team_type: Option<i64>,
    pub starts: i64,
    pub subs: i64,
    pub goals: i64,
    pub assists: i64,
    pub player_of_match: i64,
    /// Average match rating (two decimals, as the game shows it); `None` without a rated appearance.
    pub rating: Option<f64>,
    pub rated_apps: i64,
    /// Club name when he is out on loan from this club now.
    pub on_loan_at: Option<String>,
}

/// The club's top performers: its players' competitive records for the club in one season.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TopPerformers {
    /// The season's start year (2029 is 2029/30, or the calendar year 2029).
    pub season: i64,
    /// `true` when the club's league plays a calendar year (named "2030", not "2030/31").
    pub calendar: bool,
    /// `true` for the season in progress, `false` for last season (shown until this season's first match).
    pub current: bool,
    /// Appearances needed to be ranked by rating.
    pub min_apps: i64,
    /// Ranked by average rating, best first (players short of `min_apps` after them, by appearances).
    pub players: Vec<Performer>,
}

/// The first team's players in one area of the pitch (by best position), and how many of them are injured.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AreaAvailability {
    /// `GK`, `DEF`, `MID` or `ATT`.
    pub area: String,
    pub players: i64,
    /// Injured: not back in training.
    pub out: i64,
    /// Back in training, not fully fit (available, so not in `out`).
    pub returning: i64,
}

/// The area a best position belongs to, as the Analysis tab's units split them (the goalkeeper on his own).
fn area_of(position: &str) -> Option<&'static str> {
    match position {
        "GK" => Some("GK"),
        "DL" | "DC" | "DR" | "WBL" | "WBR" | "SW" => Some("DEF"),
        "DM" | "ML" | "MC" | "MR" => Some("MID"),
        "AML" | "AMC" | "AMR" | "ST" => Some("ATT"),
        _ => None,
    }
}

/// The pool's players by area, GK first; every area listed, even with none.
fn availability(pool: &[&OverviewPlayer]) -> Vec<AreaAvailability> {
    ["GK", "DEF", "MID", "ATT"]
        .iter()
        .map(|&area| {
            let here: Vec<&&OverviewPlayer> = pool.iter().filter(|p| area_of(&p.position) == Some(area)).collect();
            let count = |stage: &str| here.iter().filter(|p| p.injury.as_deref() == Some(stage)).count() as i64;
            AreaAvailability { area: area.to_string(), players: here.len() as i64, out: count("injured"), returning: count("returning") }
        })
        .collect()
}

/// One player in an Overview list.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OverviewPlayer {
    pub uid: u32,
    pub name: String,
    pub short_name: String,
    /// His best position.
    pub position: String,
    pub age: Option<i64>,
    pub team_type: Option<i64>,
    pub ca: i64,
    pub pa: i64,
    pub forecast_ca: Option<i64>,
    pub weekly_wage: Option<i64>,
    pub expires_on: Option<String>,
    /// Club name when he is out on loan from this club.
    pub on_loan_at: Option<String>,
    pub injury: Option<String>,
    pub injury_name: Option<String>,
    pub injury_return: Option<String>,
    pub injury_fit: Option<String>,
    pub injury_days: Option<i64>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SquadOverview {
    pub club_uid: u32,
    pub game_date: String,
    pub league: Option<LeagueBenchmark>,
    /// The club's transfer budget in pounds and wage budget in pounds per week, as the game's Finances screen shows
    /// them; `None` when not read.
    pub transfer_budget: Option<i64>,
    pub wage_budget: Option<i64>,
    /// The weekly payroll the game counts against the wage budget (bonuses included), pounds; `None` when not read.
    pub wage_payroll: Option<i64>,
    /// What is left of the transfer budget and what was spent on transfers this season, pounds, as the game's Finances
    /// screen shows them (Available Budget, Spent This Season); `None` when not read.
    pub transfer_available: Option<i64>,
    pub transfer_spent: Option<i64>,
    /// Every contract with the club (players and staff, every team, players on loan here), pounds per week: the
    /// payroll without bonuses, for when the game's is not read.
    pub club_wage_bill: i64,
    pub contract_buckets: Vec<ProfileBucket>,
    /// First team, contract ends within 12 months: by expiry, then CA (best first).
    pub expiring: Vec<OverviewPlayer>,
    /// First team, top 5 by weekly wage.
    pub top_wages: Vec<OverviewPlayer>,
    /// Everyone under contract with the club: injured (longest out first), then returning (soonest fit first).
    pub injuries: Vec<OverviewPlayer>,
    /// The first team (or everyone, with no first team) by area: GK, DEF, MID, ATT.
    pub availability: Vec<AreaAvailability>,
    /// The club's players aged 21 or under, in any team or out on loan: top 10 by PA, then CA.
    pub youth: Vec<OverviewPlayer>,
    /// `None` when no season statistics were read (an older scan) or none of the club's players played.
    pub top_performers: Option<TopPerformers>,
}

impl Store {
    /// Overview of the user's club from the latest scan; `None` without a club.
    pub fn squad_overview(&self) -> Result<Option<SquadOverview>> {
        let club: Option<u32> = self
            .conn
            .query_row("SELECT my_club_uid FROM scan ORDER BY scan_id DESC LIMIT 1", [], |r| r.get(0))
            .optional()?
            .flatten();
        let Some(club_uid) = club else { return Ok(None) };
        let (today, _) = self.reference_date()?;

        let mut st = self.conn.prepare(&format!(
            "SELECT p.person_uid, pe.display_name,
                    COALESCE(NULLIF(pe.common_name, ''), NULLIF(pe.last_name, ''), pe.display_name),
                    COALESCE(p.best_position, ''), {age}, t.team_type,
                    p.current_ability, p.potential_ability, p.forecast_ca,
                    c.weekly_wage, c.expires_on, c.club_uid, cl.name, {INJURY_ROW},
                    c.loan_from_club_uid
             FROM contract c
             JOIN player p ON p.person_uid = c.person_uid
             JOIN person pe ON pe.person_uid = c.person_uid
             LEFT JOIN team t ON t.team_id = c.team_id
             LEFT JOIN club cl ON cl.club_uid = c.club_uid
             WHERE c.club_uid = ?1 OR c.loan_from_club_uid = ?1",
            age = crate::query::age_expr(&today),
            INJURY_ROW = crate::query::INJURY_ROW
        ))?;
        // (player, at the club, i.e. not out on loan), and the players the club has on loan from other clubs
        let mut loaned_in = std::collections::HashSet::new();
        let rows: Vec<(OverviewPlayer, bool)> = st
            .query_map(params![club_uid], |r| {
                // a contract found through its lending club may name no club (NULL): not at the club, no error
                let at_club = r.get::<_, Option<u32>>(11)? == Some(club_uid);
                let injury_return: Option<String> = r.get(14)?;
                let p = OverviewPlayer {
                    uid: r.get(0)?,
                    name: r.get(1)?,
                    short_name: r.get(2)?,
                    position: r.get(3)?,
                    age: r.get(4)?,
                    team_type: r.get(5)?,
                    ca: r.get(6)?,
                    pa: r.get(7)?,
                    forecast_ca: r.get(8)?,
                    weekly_wage: r.get(9)?,
                    expires_on: r.get(10)?,
                    on_loan_at: if at_club { None } else { r.get(12)? },
                    injury: crate::squad::injury_status(&injury_return, &today),
                    injury_name: r.get(13)?,
                    injury_days: crate::query::days_until(injury_return.as_deref(), &today),
                    injury_return,
                    injury_fit: r.get(15)?,
                };
                let from: Option<u32> = r.get(16)?;
                Ok((p, at_club, from.is_some_and(|f| f != club_uid)))
            })?
            .map(|row| {
                row.map(|(p, here, borrowed)| {
                    if borrowed {
                        loaned_in.insert(p.uid);
                    }
                    (p, here)
                })
            })
            .collect::<rusqlite::Result<_>>()?;

        let at_club = || rows.iter().filter(|(_, here)| *here).map(|(p, _)| p);
        // The same pool as Squad Profile: the first team, or everyone if the club has none.
        let mut pool: Vec<&OverviewPlayer> = at_club().filter(|p| p.team_type == Some(0)).collect();
        if pool.is_empty() {
            pool = at_club().collect();
        }

        let expiries: Vec<Option<&str>> = pool.iter().map(|p| p.expires_on.as_deref()).collect();

        let mut expiring: Vec<&OverviewPlayer> = pool
            .iter()
            .copied()
            .filter(|p| {
                p.expires_on.as_deref().and_then(|e| months_until(&today, e)).is_some_and(|m| m <= EXPIRING_MONTHS)
            })
            .collect();
        expiring.sort_by(|a, b| a.expires_on.cmp(&b.expires_on).then(b.ca.cmp(&a.ca)).then(a.uid.cmp(&b.uid)));

        let mut top_wages: Vec<&OverviewPlayer> = pool.iter().copied().filter(|p| p.weekly_wage.is_some()).collect();
        top_wages.sort_by(|a, b| b.weekly_wage.cmp(&a.weekly_wage).then(a.uid.cmp(&b.uid)));
        top_wages.truncate(TOP_WAGES);

        // Injured (longest out first), then returning (soonest fit first; fit date is ISO so it sorts as text; a
        // player with no fit date last).
        let mut injuries: Vec<&OverviewPlayer> = at_club().filter(|p| p.injury.is_some()).collect();
        injuries.sort_by(|a, b| {
            let rank = |p: &OverviewPlayer| (p.injury.as_deref() != Some("injured")) as u8;
            rank(a).cmp(&rank(b)).then_with(|| {
                if rank(a) == 0 {
                    b.injury_days.cmp(&a.injury_days)
                } else {
                    (a.injury_fit.is_none(), &a.injury_fit).cmp(&(b.injury_fit.is_none(), &b.injury_fit))
                }
            })
            .then(a.uid.cmp(&b.uid))
        });

        let mut youth: Vec<&OverviewPlayer> = rows
            .iter()
            .filter(|(p, _)| p.age.is_some_and(|a| a <= YOUTH_MAX_AGE) && !loaned_in.contains(&p.uid))
            .map(|(p, _)| p)
            .collect();
        youth.sort_by(|a, b| b.pa.cmp(&a.pa).then(b.ca.cmp(&a.ca)).then(a.uid.cmp(&b.uid)));
        youth.truncate(YOUTH_LIMIT);

        let own = |v: Vec<&OverviewPlayer>| v.into_iter().cloned().collect::<Vec<_>>();
        type Money = (Option<i64>, Option<i64>, Option<i64>, Option<i64>, Option<i64>);
        let (transfer_budget, wage_budget, wage_payroll, transfer_available, transfer_spent): Money = self
            .conn
            .query_row(
                "SELECT transfer_budget, wage_budget, wage_payroll, transfer_available, transfer_spent FROM club WHERE club_uid = ?1",
                [club_uid],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .optional()?
            .unwrap_or((None, None, None, None, None));
        let club_wage_bill: i64 = self.conn.query_row(
            "SELECT COALESCE(SUM(weekly_wage), 0) FROM contract WHERE club_uid = ?1",
            [club_uid],
            |r| r.get(0),
        )?;
        let top_performers = self.top_performers(club_uid, &rows)?;
        Ok(Some(SquadOverview {
            club_uid,
            transfer_budget,
            wage_budget,
            wage_payroll,
            transfer_available,
            transfer_spent,
            club_wage_bill,
            league: self.league_benchmark(club_uid, &today)?,
            contract_buckets: contract_buckets(&expiries, &today),
            game_date: today.clone(),
            expiring: own(expiring),
            top_wages: own(top_wages),
            injuries: own(injuries),
            availability: availability(&pool),
            youth: own(youth),
            top_performers,
        }))
    }

    /// The club's players' (under contract or out on loan from it now) competitive records for the club: this season
    /// once one of them has played in it, else last season.
    fn top_performers(&self, club_uid: u32, rows: &[(OverviewPlayer, bool)]) -> Result<Option<TopPerformers>> {
        // `ago` is per line (schema version 35): this season and last by the club's own league
        let mut st = self.conn.prepare(
            "SELECT person_uid, SUM(starts), SUM(subs), SUM(goals), SUM(assists), SUM(player_of_match),
                    SUM(rated_apps), SUM(rating_sum), MAX(season), MAX(calendar)
             FROM player_season_stats WHERE club_uid = ?1 AND ago = ?2 GROUP BY person_uid",
        )?;
        for (ago, current) in [(0, true), (1, false)] {
            let mut players: Vec<Performer> = Vec::new();
            let (mut season, mut calendar) = (0i64, false);
            let lines = st.query_map(params![club_uid, ago], |r| {
                Ok((
                    r.get::<_, u32>(0)?,
                    [r.get::<_, i64>(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?],
                    r.get::<_, i64>(8)?,
                    r.get::<_, bool>(9)?,
                ))
            })?;
            for line in lines {
                let (uid, [starts, subs, goals, assists, pom, rated, sum], s, cal) = line?;
                let Some((p, here)) = rows.iter().find(|(p, _)| p.uid == uid) else { continue };
                if starts + subs == 0 {
                    continue;
                }
                if s > season {
                    (season, calendar) = (s, cal);
                }
                players.push(Performer {
                    uid,
                    name: p.name.clone(),
                    position: p.position.clone(),
                    team_type: p.team_type,
                    starts,
                    subs,
                    goals,
                    assists,
                    player_of_match: pom,
                    // the game rounds the average half up to two decimals
                    rating: (rated > 0).then(|| ((sum as f64) * 10.0 / rated as f64).round() / 100.0),
                    rated_apps: rated,
                    on_loan_at: if *here { None } else { p.on_loan_at.clone() },
                });
            }
            if players.is_empty() {
                continue;
            }
            let most = players.iter().map(|p| p.rated_apps).max().unwrap_or(0);
            let min_apps = ((most as f64 * RATED_SHARE).ceil() as i64).max(MIN_RATED_APPS).min(most.max(1));
            let ranked = |p: &Performer| p.rated_apps >= min_apps && p.rating.is_some();
            players.sort_by(|a, b| {
                ranked(b)
                    .cmp(&ranked(a))
                    .then_with(|| {
                        if ranked(a) {
                            b.rating.partial_cmp(&a.rating).unwrap_or(std::cmp::Ordering::Equal)
                        } else {
                            (b.starts + b.subs).cmp(&(a.starts + a.subs))
                        }
                    })
                    .then(b.goals.cmp(&a.goals))
                    .then(a.uid.cmp(&b.uid))
            });
            players.truncate(PERFORMERS_LIMIT);
            return Ok(Some(TopPerformers { season, calendar, current, min_apps, players }));
        }
        Ok(None)
    }
}
