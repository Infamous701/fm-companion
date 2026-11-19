//! National teams on the read side (schema version 12): the nation list, a nation's profile, a player's national
//! teams and the International filter fields. The sample scan has Norway's men's senior team (Haaland, its captain,
//! and John Smith) and France's men's under-21s (nobody).

mod common;

use common::sample;
use fm_store::{Filter, Op, Query, Store, Value};

fn store() -> Store {
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&sample()).unwrap();
    s
}

fn q(filters: Vec<Filter>) -> Query {
    Query { filters, sort: None, then_by: Vec::new(), offset: 0, limit: 50, columns: Vec::new() }
}

#[test]
fn the_nation_list_has_every_nation_with_a_national_team() {
    let s = store();
    let n = s.list_nations().unwrap();
    let names: Vec<&str> = n.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, vec!["France", "Norway"]);
    let nor = &n[1];
    assert_eq!((nor.men_reputation, nor.women_reputation, nor.men_players, nor.women_players), (Some(6450), None, 2, 0));
    assert_eq!(nor.men_captain.as_deref(), Some("Erling Haaland"));
    assert_eq!((nor.men_head_coach.as_deref(), nor.women_head_coach.as_deref()), (Some("James Sharman"), None));
    // France's team has no squad: listed, with nobody in it
    assert_eq!((n[0].men_players, n[0].men_reputation, n[0].men_captain.as_deref()), (0, None, None));
}

#[test]
fn a_nations_profile_has_its_teams_and_squads_in_the_games_order() {
    let s = store();
    let p = s.national_profile(786).unwrap().unwrap();
    assert_eq!((p.name.as_str(), p.code.as_deref()), ("Norway", Some("NOR")));
    assert_eq!(p.teams.len(), 1);
    let t = &p.teams[0];
    assert_eq!((t.team_type, t.is_women, t.reputation, t.competition.as_deref(), t.captain_uid, t.players), (0, Some(false), Some(6450), Some("Premier League"), Some(1), 2));
    let order: Vec<(u32, i64)> = p.squads.iter().map(|q| (q.uid, q.position)).collect();
    assert_eq!(order, vec![(1, 0), (3, 1)]);
    // the player rows, best first
    let names: Vec<&str> = p.players.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, vec!["Erling Haaland", "John Smith"]);
    // a nation with no national team, and one that does not exist
    assert!(s.national_profile(769).unwrap().is_some_and(|f| f.players.is_empty() && f.teams[0].team_type == 10));
    assert!(s.national_profile(1).unwrap().is_none());
}

#[test]
fn a_players_profile_names_his_national_teams() {
    let s = store();
    let haaland = s.player_profile(1).unwrap().unwrap();
    assert_eq!(haaland.national_teams.len(), 1);
    let t = &haaland.national_teams[0];
    assert_eq!((t.nation_uid, t.nation.as_str(), t.is_women, t.team_type, t.captain), (786, "Norway", Some(false), 0, true));
    let smith = s.player_profile(3).unwrap().unwrap();
    assert!(!smith.national_teams[0].captain);
    assert!(s.player_profile(2).unwrap().unwrap().national_teams.is_empty(), "Mbappé is in no squad");
}

#[test]
fn players_filter_on_their_national_team() {
    let s = store();
    let f = |field: &str, op: Op, value: Value| Filter { field: field.into(), op, value };
    let norway = s.list_players(&q(vec![f("intl_nation", Op::Eq, Value::Text("Norway".into()))])).unwrap();
    assert_eq!(norway.total, 2);
    let seniors = s.list_players(&q(vec![f("intl_team_type", Op::Eq, Value::Num(0.0))])).unwrap();
    assert_eq!(seniors.total, 2);
    let none = s.list_players(&q(vec![f("intl_nation_uid", Op::Eq, Value::Num(769.0))])).unwrap();
    assert_eq!(none.total, 0);
}

#[test]
fn a_nations_staff_are_its_jobs_staff_and_players_alike() {
    let s = store();
    let p = s.national_profile(786).unwrap().unwrap();
    let jobs: Vec<(u32, i64)> = p.jobs.iter().map(|j| (j.uid, j.job_type)).collect();
    assert_eq!(jobs, vec![(10, 16), (1, 34)]);
    assert!(p.jobs.iter().all(|j| j.national_team_id == p.teams[0].national_team_id));
    // a member of staff in the staff rows, a player who has a job in the player rows
    assert_eq!(p.staff.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["James Sharman"]);
    assert_eq!(p.staff_players.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["Erling Haaland"]);
    // France has no staff
    let f = s.national_profile(769).unwrap().unwrap();
    assert!(f.jobs.is_empty() && f.staff.is_empty() && f.staff_players.is_empty());
}

#[test]
fn a_profile_names_its_national_jobs() {
    let s = store();
    let sharman = s.staff_profile(10).unwrap().unwrap();
    let j = &sharman.national_jobs[0];
    assert_eq!((j.nation.as_str(), j.is_women, j.team_type, j.job_type), ("Norway", Some(false), 0, 16));
    assert_eq!(s.player_profile(1).unwrap().unwrap().national_jobs[0].job_type, 34);
    assert!(s.player_profile(2).unwrap().unwrap().national_jobs.is_empty());
}

#[test]
fn a_nations_squads_and_staff_are_internal_member_fields() {
    let s = store();
    let f = |field: &str| Filter { field: field.into(), op: Op::Eq, value: Value::Bool(true) };
    assert_eq!(s.list_players(&q(vec![f("national.786")])).unwrap().total, 2);
    assert_eq!(s.list_players(&q(vec![f("national.769")])).unwrap().total, 0, "France's team has no squad");
    let not = Filter { field: "national.786".into(), op: Op::Eq, value: Value::Bool(false) };
    assert_eq!(s.list_players(&q(vec![not])).unwrap().total, 3, "everyone else");
    let staff = s.list_staff(&q(vec![f("national_staff.786")])).unwrap();
    assert_eq!(staff.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["James Sharman"]);
    assert_eq!(s.list_players(&q(vec![f("national_staff.786")])).unwrap().total, 1, "Haaland, a player with a job");
    // only a number names a nation, and clubs are in no national team
    for bad in ["national.x", "national.7;1", "national.", "national_staff.-1"] {
        assert!(matches!(s.list_players(&q(vec![f(bad)])), Err(fm_store::StoreError::Invalid(_))), "{bad}");
    }
    assert!(matches!(s.list_clubs(&q(vec![f("national.786")])), Err(fm_store::StoreError::Invalid(_))));
}
