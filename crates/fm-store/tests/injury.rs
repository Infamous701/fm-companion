//! Player injuries (schema version 28): written with the scan, read back in the profile with their dates, and gone
//! after a scan in which he is fit again.

mod common;

use common::{count, sample};
use fm_store::{Injury, Store};

fn achilles() -> Injury {
    Injury {
        name: "ruptured Achilles tendon".into(),
        start_date: Some("2026-04-14".into()),
        days_to_return: 210,
        days_out: 240,
        treatment: 2,
    }
}

fn injure(data: &mut fm_store::ScanData, uid: u32, injuries: Vec<Injury>) {
    let p = data.people.iter_mut().find(|p| p.uid == uid).unwrap();
    p.player.as_mut().unwrap().injuries = injuries;
}

#[test]
fn an_injury_is_stored_and_read_back_with_its_dates() {
    let mut data = sample();
    data.game_date = Some("2026-07-18".into());
    let calf = Injury { name: "tight calf".into(), start_date: Some("2026-07-17".into()), days_to_return: 0, days_out: 3, treatment: 1 };
    injure(&mut data, 1, vec![achilles(), calf]);
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&data).unwrap();

    let p = s.player_profile(1).unwrap().unwrap();
    assert_eq!(p.injuries.len(), 2);
    let a = &p.injuries[0];
    assert_eq!(a.name, "ruptured Achilles tendon");
    assert_eq!(
        (a.start_date.as_deref(), a.return_date.as_deref(), a.fit_date.as_deref(), a.treatment),
        (Some("2026-04-14"), Some("2026-11-10"), Some("2026-12-10"), 2)
    );
    assert_eq!(a.stage, "injured");
    // the game's order is kept
    assert_eq!(p.injuries[1].name, "tight calf");
    assert_eq!(p.injuries[1].fit_date.as_deref(), Some("2026-07-20"));
    // everyone else is fit
    assert!(s.player_profile(2).unwrap().unwrap().injuries.is_empty());
}

#[test]
fn a_player_who_is_fit_again_has_no_injury_after_the_next_scan() {
    let mut data = sample();
    injure(&mut data, 1, vec![achilles()]);
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&data).unwrap();
    assert_eq!(count(&s, "SELECT COUNT(*) FROM player_injury"), 1);

    injure(&mut data, 1, Vec::new());
    s.write_scan(&data).unwrap();
    assert_eq!(count(&s, "SELECT COUNT(*) FROM player_injury"), 0);
    assert!(s.player_profile(1).unwrap().unwrap().injuries.is_empty());
}

#[test]
fn an_injury_with_no_date_has_no_dates() {
    let mut data = sample();
    injure(&mut data, 1, vec![Injury { start_date: None, ..achilles() }]);
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&data).unwrap();
    let a = &s.player_profile(1).unwrap().unwrap().injuries[0];
    assert_eq!((a.start_date.as_deref(), a.return_date.as_deref(), a.fit_date.as_deref()), (None, None, None));
    assert_eq!(a.stage, "injured", "a return that is not known has not happened");
}

#[test]
fn a_version_27_database_gains_the_injury_table_on_open() {
    let t = common::TempDb::new("injury-27");
    {
        let mut s = Store::open(&t.0).unwrap();
        s.write_scan(&sample()).unwrap();
    }
    {
        let c = rusqlite::Connection::open(&t.0).unwrap();
        c.execute_batch("DROP TABLE player_injury; DROP TABLE player_season_stats; ALTER TABLE club DROP COLUMN wage_payroll; ALTER TABLE scan DROP COLUMN warnings; ALTER TABLE club DROP COLUMN transfer_available; ALTER TABLE club DROP COLUMN transfer_spent; DROP TABLE IF EXISTS player_season_stats; ALTER TABLE player DROP COLUMN condition; ALTER TABLE player DROP COLUMN match_sharpness; ALTER TABLE player DROP COLUMN value_as_of; UPDATE schema_version SET version = 27;").unwrap();
    }
    let s = Store::open(&t.0).unwrap();
    assert_eq!(count(&s, "SELECT MAX(version) FROM schema_version"), fm_store::SCHEMA_VERSION);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM player_injury"), 0);
    assert!(count(&s, "SELECT COUNT(*) FROM player") > 0, "the players stay");
    assert!(s.player_profile(1).unwrap().unwrap().injuries.is_empty());
}

fn q(filters: Vec<fm_store::Filter>) -> fm_store::Query {
    fm_store::Query { filters, sort: None, then_by: Vec::new(), offset: 0, limit: 50, columns: Vec::new() }
}

#[test]
fn players_filter_and_list_by_injury_at_the_game_date() {
    use fm_store::{Filter, Op, Value};
    let mut data = sample();
    data.game_date = Some("2026-07-18".into());
    // 1 is injured (returns 2026-11-10); 2 is returning (returned 2026-07-10, fit 2026-07-31)
    injure(&mut data, 1, vec![achilles()]);
    let ankle = Injury { name: "twisted ankle".into(), start_date: Some("2026-07-01".into()), days_to_return: 9, days_out: 30, treatment: 1 };
    injure(&mut data, 2, vec![ankle]);
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&data).unwrap();

    let by = |v: &str| {
        let f = Filter { field: "injury".into(), op: Op::Eq, value: Value::Text(v.into()) };
        let mut u: Vec<u32> = s.list_players(&q(vec![f])).unwrap().rows.iter().map(|r| r.uid).collect();
        u.sort_unstable();
        u
    };
    assert_eq!(by("injured"), vec![1]);
    assert_eq!(by("returning"), vec![2]);
    let everyone = s.list_players(&q(Vec::new())).unwrap();
    assert_eq!(by("fit").len() as i64, everyone.total - 2);

    // every row says so, with the name and the dates
    let row = |uid: u32| everyone.rows.iter().find(|r| r.uid == uid).unwrap().clone();
    let r1 = row(1);
    assert_eq!(
        (r1.injury.as_deref(), r1.injury_name.as_deref(), r1.injury_return.as_deref(), r1.injury_fit.as_deref()),
        (Some("injured"), Some("ruptured Achilles tendon"), Some("2026-11-10"), Some("2026-12-10"))
    );
    assert_eq!(row(2).injury.as_deref(), Some("returning"));
    assert_eq!(s.player_profile(2).unwrap().unwrap().injuries[0].stage, "returning", "the profile agrees with the list");
    assert!(everyone.rows.iter().filter(|r| r.uid > 2).all(|r| r.injury.is_none()));

    // the return date filters as a date
    let f = Filter { field: "injury_return".into(), op: Op::Gte, value: Value::Text("2026-08-01".into()) };
    assert_eq!(s.list_players(&q(vec![f])).unwrap().rows.iter().map(|r| r.uid).collect::<Vec<_>>(), vec![1]);
}

#[test]
fn players_filter_by_how_long_they_are_out() {
    use fm_store::{Filter, Op, Value};
    let mut data = sample();
    data.game_date = Some("2026-07-18".into());
    let hurt = |start: &str, back: u16| Injury { name: "knock".into(), start_date: Some(start.into()), days_to_return: back, days_out: back + 5, treatment: 1 };
    injure(&mut data, 1, vec![achilles()]); // back 2026-11-10: 115 days
    injure(&mut data, 2, vec![hurt("2026-07-01", 9)]); // back 2026-07-10: in training, so not out
    injure(&mut data, 3, vec![hurt("2026-07-15", 6)]); // back 2026-07-21: 3 days
    injure(&mut data, 4, vec![hurt("2026-07-18", 30)]); // back 2026-08-17: 30 days
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&data).unwrap();
    let uids = |filters: Vec<Filter>| {
        let mut u: Vec<u32> = s.list_players(&q(filters)).unwrap().rows.iter().map(|r| r.uid).collect();
        u.sort_unstable();
        u
    };
    let out = |op: Op, n: f64| uids(vec![Filter { field: "injury_out".into(), op, value: Value::Num(n) }]);
    assert_eq!(out(Op::Lte, 14.0), vec![3], "back within two weeks; the one in training is not out");
    assert_eq!(out(Op::Lte, 30.0), vec![3, 4], "a month is 30 days");
    assert_eq!(out(Op::Gte, 30.0), vec![1, 4]);
    assert_eq!(out(Op::Eq, 3.0), vec![3]);
}

#[test]
fn rows_squads_and_the_profile_say_how_many_days_are_left() {
    let mut data = sample();
    data.game_date = Some("2026-07-18".into());
    injure(&mut data, 1, vec![achilles()]); // back 2026-11-10: 115 days
    let ankle = Injury { name: "twisted ankle".into(), start_date: Some("2026-07-01".into()), days_to_return: 9, days_out: 30, treatment: 1 };
    injure(&mut data, 2, vec![ankle]); // back in training
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&data).unwrap();
    let rows = s.list_players(&q(Vec::new())).unwrap().rows;
    let days = |uid: u32| rows.iter().find(|r| r.uid == uid).unwrap().injury_days;
    assert_eq!((days(1), days(2), days(3)), (Some(115), None, None));
    assert_eq!(s.player_profile(1).unwrap().unwrap().injuries[0].days_left, Some(115));
    assert_eq!(s.player_profile(2).unwrap().unwrap().injuries[0].days_left, None);
}
