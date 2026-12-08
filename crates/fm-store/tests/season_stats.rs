//! Players' season statistics (schema version 30): written with the scan and refilled by the next, the Players list's
//! this-season and last-season fields, and the Squad Overview's Top Performers.

mod common;

use common::{count, player, sample};
use fm_store::{Filter, Op, Query, ScanData, SeasonStats, Sort, Store, Value};

/// A competitive line for the club of team 0x1000 (Manchester City, club 100), in a league whose season in progress is
/// 2030/31: (season, kind, starts, subs, goals, assists, rated apps, rating sum x 10).
fn line(season: u16, kind: u8, v: (u16, u16, u16, u16, u16, u32)) -> SeasonStats {
    SeasonStats {
        season,
        ago: 2030u16.saturating_sub(season) as u8,
        kind,
        team_short_id: 7842,
        club_uid: Some(100),
        starts: v.0,
        subs: v.1,
        goals: v.2,
        assists: v.3,
        player_of_match: 1,
        rated_apps: v.4,
        rating_sum: v.5,
        ..SeasonStats::default()
    }
}

fn give(d: &mut ScanData, uid: u32, stats: Vec<SeasonStats>) {
    d.people.iter_mut().find(|p| p.uid == uid).unwrap().player.as_mut().unwrap().season_stats = stats;
}

/// Five Manchester City first-teamers (1-5) at 2030-07-03: 2029/30 is last season, 2030/31 has not started.
fn data() -> ScanData {
    let mut d = sample();
    d.game_date = Some("2030-07-03".into());
    d.national_teams.clear();
    d.people = (1..=5).map(|u| player(u, &format!("Player {u}"), None, Some(0x1000), 120, 140)).collect();
    // Stuttle's 2029/30: league 26 (21) 17 goals 6.99, cup 7 (3) 8 goals 7.26 -> 33 (24), 25 goals, 7.05
    give(&mut d, 1, vec![line(2029, 1, (26, 21, 17, 4, 38, 2658)), line(2029, 2, (7, 3, 8, 0, 10, 726))]);
    give(&mut d, 2, vec![line(2029, 1, (40, 2, 3, 9, 42, 3150))]); // 7.50
    give(&mut d, 3, vec![line(2029, 1, (1, 1, 0, 0, 2, 170))]); // 8.50 from 2 apps: too few to be ranked
    give(&mut d, 4, vec![line(2028, 1, (30, 0, 10, 2, 30, 2100))]); // the season before: not listed
    d
}

fn store(d: &ScanData) -> Store {
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(d).unwrap();
    s
}

fn query(filters: Vec<Filter>, columns: &[&str]) -> Query {
    Query { filters, columns: columns.iter().map(|c| c.to_string()).collect(), ..Query::default() }
}

#[test]
fn stats_are_written_and_refilled_by_the_next_scan() {
    let mut d = data();
    let mut s = store(&d);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM player_season_stats"), 5);
    give(&mut d, 1, Vec::new());
    s.write_scan(&d).unwrap();
    assert_eq!(count(&s, "SELECT COUNT(*) FROM player_season_stats"), 3);
}

#[test]
fn the_detail_is_written_or_left_null() {
    let mut d = data();
    let mut detail = [0u32; fm_store::SEASON_DETAIL_LEN];
    detail[0] = 2950; // minutes
    detail[1] = 1310; // xg, hundredths
    detail[fm_store::SEASON_DETAIL_LEN - 1] = 7; // xgot_faced
    let mut league = line(2029, 1, (26, 21, 17, 4, 38, 2658));
    league.detail = Some(detail);
    give(&mut d, 1, vec![league]);
    let s = store(&d);
    assert_eq!(count(&s, "SELECT minutes FROM player_season_stats WHERE person_uid = 1"), 2950);
    assert_eq!(count(&s, "SELECT xg FROM player_season_stats WHERE person_uid = 1"), 1310);
    assert_eq!(count(&s, "SELECT xgot_faced FROM player_season_stats WHERE person_uid = 1"), 7);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM player_season_stats WHERE person_uid = 2 AND minutes IS NULL"), 1);

    // the profile carries the lines, newest first, with the club's name and the detail by column
    let p = s.player_profile(1).unwrap().unwrap();
    assert_eq!(p.season_stats.len(), 1);
    let l = &p.season_stats[0];
    assert_eq!((l.season, l.ago, l.calendar, l.kind, l.starts, l.subs, l.club.is_some()), (2029, 1, false, 1, 26, 21, true));
    let d = l.detail.as_ref().unwrap();
    assert_eq!((d["minutes"], d["xg"], d["xgot_faced"], d["sprints"]), (2950, 1310, 7, 0));
    let p2 = s.player_profile(2).unwrap().unwrap();
    assert!(p2.season_stats[0].detail.is_none(), "a line read without the detail");
}

#[test]
fn the_list_sums_last_season_over_competitions() {
    let s = store(&data());
    let page = s.list_players(&query(Vec::new(), &["last_apps", "last_goals", "last_rating", "season_apps"])).unwrap();
    let row = |uid: u32| page.rows.iter().find(|r| r.uid == uid).unwrap().extra.clone();
    let r1 = row(1);
    assert_eq!(r1.get("last_apps"), Some(&Value::Num(57.0)));
    assert_eq!(r1.get("last_goals"), Some(&Value::Num(25.0)));
    assert_eq!(r1.get("last_rating"), Some(&Value::Num(7.05)), "3384 / 480");
    assert_eq!(r1.get("season_apps"), None, "2030/31 has not started");
    assert_eq!(row(4).get("last_apps"), None, "2028/29 is two seasons ago");

    // filter and sort by it
    let f = Filter { field: "last_goals".into(), op: Op::Gte, value: Value::Num(3.0) };
    let mut q = query(vec![f], &[]);
    q.sort = Some(Sort { field: "last_rating".into(), desc: true });
    let uids: Vec<u32> = s.list_players(&q).unwrap().rows.iter().map(|r| r.uid).collect();
    assert_eq!(uids, vec![2, 1]);
}

#[test]
fn top_performers_rank_last_season_by_rating_until_this_season_starts() {
    let s = store(&data());
    let t = s.squad_overview().unwrap().unwrap().top_performers.unwrap();
    assert_eq!((t.season, t.current), (2029, false));
    // most rated appearances 48 -> 30% is 15
    assert_eq!(t.min_apps, 15);
    let order: Vec<u32> = t.players.iter().map(|p| p.uid).collect();
    assert_eq!(order, vec![2, 1, 3], "ranked by rating; the 2-app 8.50 after them");
    let p1 = &t.players[1];
    assert_eq!((p1.starts, p1.subs, p1.goals, p1.assists, p1.player_of_match, p1.rating), (33, 24, 25, 4, 2, Some(7.05)));

    // once this season has a match, it is shown instead
    let mut d = data();
    give(&mut d, 5, vec![line(2030, 1, (1, 0, 1, 0, 1, 72))]);
    let t = store(&d).squad_overview().unwrap().unwrap().top_performers.unwrap();
    assert_eq!((t.season, t.current), (2030, true));
    assert_eq!(t.players.iter().map(|p| p.uid).collect::<Vec<_>>(), vec![5]);
}

/// A calendar-year league is dated by its own season: in March 2031 its 2031 season is "this season" while a European
/// league is still in 2030/31 (schema version 35).
#[test]
fn this_season_is_each_lines_own_leagues() {
    let mut d = data();
    let brazil = |season: u16, ago: u8, apps: u16| SeasonStats { ago, calendar: true, ..line(season, 1, (apps, 0, 1, 0, apps, 70 * u32::from(apps))) };
    // player 1 moved from a Brazilian club: its 2030 season is last season, its 2031 this season
    give(&mut d, 1, vec![brazil(2031, 0, 4), brazil(2030, 1, 30)]);
    let s = store(&d);
    let page = s.list_players(&query(Vec::new(), &["season_apps", "last_apps"])).unwrap();
    let r1 = page.rows.iter().find(|r| r.uid == 1).unwrap();
    assert_eq!((r1.extra.get("season_apps"), r1.extra.get("last_apps")), (Some(&Value::Num(4.0)), Some(&Value::Num(30.0))));
    let p = s.player_profile(1).unwrap().unwrap();
    let lines: Vec<(i64, i64, bool)> = p.season_stats.iter().map(|l| (l.season, l.ago, l.calendar)).collect();
    assert_eq!(lines, vec![(2031, 0, true), (2030, 1, true)], "this season first");
    let t = s.squad_overview().unwrap().unwrap().top_performers.unwrap();
    assert_eq!((t.season, t.calendar, t.current), (2031, true, true));
}

#[test]
fn no_stats_no_top_performers() {
    let mut d = data();
    for u in 1..=5 {
        give(&mut d, u, Vec::new());
    }
    assert!(store(&d).squad_overview().unwrap().unwrap().top_performers.is_none());
}
