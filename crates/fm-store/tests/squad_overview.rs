//! Tests for `Store::squad_overview`: the lists behind the Squad Overview tab.

mod common;

use common::{player, sample};
use fm_store::{Filter, Injury, Op, OverviewPlayer, Query, ScanData, Store, Team, Value};

const GAME_DATE: &str = "2026-07-15";

/// A first-team player at Manchester City (club 100) with the given contract end, wage, CA and PA.
fn first_team(uid: u32, expires: &str, wage: u32, ca: u16, pa: u16) -> fm_store::Person {
    let mut p = player(uid, &format!("Player {uid}"), None, Some(0x1000), ca, pa);
    p.birth_date = Some("1998-01-01".into());
    let c = p.contract.as_mut().unwrap();
    c.expires_on = Some(expires.into());
    c.weekly_wage = Some(wage);
    p
}

fn at_team(mut p: fm_store::Person, team: u64, birth: &str) -> fm_store::Person {
    p.contract.as_mut().unwrap().team_key = Some(team);
    p.birth_date = Some(birth.into());
    p
}

fn injure(p: &mut fm_store::Person, days_to_return: u16, days_out: u16) {
    p.player.as_mut().unwrap().injuries = vec![Injury {
        name: "hamstring strain".into(),
        start_date: Some("2026-07-01".into()),
        days_to_return,
        days_out,
        treatment: 1,
    }];
}

fn base() -> ScanData {
    let mut d = sample();
    d.game_date = Some(GAME_DATE.into());
    d.national_teams.clear();
    d.people.clear();
    d.teams.push(Team { key: 0x1002, club_uid: 100, team_type: 10, reputation: Some(1000), competition_uid: None, ..Team::default() });
    d
}

fn store_with(d: &ScanData) -> Store {
    let mut store = Store::open_in_memory().unwrap();
    store.write_scan(d).unwrap();
    store
}

fn uids(v: &[OverviewPlayer]) -> Vec<u32> {
    v.iter().map(|p| p.uid).collect()
}

#[test]
fn expiring_lists_first_team_contracts_ending_within_twelve_months() {
    let mut d = base();
    // Game date 2026-07-15: +3 months, +11 months, +14 months.
    d.people = vec![
        first_team(2, "2027-06-20", 1000, 150, 150),
        first_team(1, "2026-10-20", 1000, 140, 150),
        first_team(3, "2027-09-20", 1000, 170, 170),
    ];
    let o = store_with(&d).squad_overview().unwrap().unwrap();
    assert_eq!(o.club_uid, 100);
    assert_eq!(o.game_date, GAME_DATE);
    assert_eq!(uids(&o.expiring), vec![1, 2]);
    assert_eq!(o.expiring[0].expires_on.as_deref(), Some("2026-10-20"));
}

#[test]
fn top_wages_are_the_five_best_paid_in_the_first_team() {
    let mut d = base();
    d.people = (1..=7).map(|i| first_team(i, "2030-06-30", 1000 * i, 150, 150)).collect();
    // The best paid of all is in the reserves: not counted.
    d.people.push(at_team(first_team(8, "2030-06-30", 99_000, 150, 150), 0x1001, "1998-01-01"));
    let o = store_with(&d).squad_overview().unwrap().unwrap();
    assert_eq!(o.top_wages.len(), 5);
    assert_eq!(uids(&o.top_wages), vec![7, 6, 5, 4, 3]);
}

#[test]
fn injuries_cover_every_team_injured_first() {
    let mut d = base();
    let mut long = first_team(1, "2030-06-30", 1000, 150, 150);
    injure(&mut long, 100, 120);
    let mut short = at_team(first_team(2, "2030-06-30", 1000, 150, 150), 0x1002, "2008-01-01");
    injure(&mut short, 20, 30); // returns 2026-07-21, still after the game date
    let mut back = first_team(3, "2030-06-30", 1000, 150, 150);
    injure(&mut back, 5, 30); // back in training since 2026-07-06
    let fit = first_team(4, "2030-06-30", 1000, 150, 150);
    d.people = vec![back, short, fit, long];
    let o = store_with(&d).squad_overview().unwrap().unwrap();
    let stages: Vec<_> = o.injuries.iter().map(|p| p.injury.as_deref().unwrap()).collect();
    assert_eq!(stages, vec!["injured", "injured", "returning"]);
    assert_eq!(uids(&o.injuries), vec![1, 2, 3]);
    assert_eq!(o.injuries[0].injury_days, Some(100 - 14));
    assert!(o.injuries[0].injury_days > o.injuries[1].injury_days);
}

#[test]
fn youth_includes_players_out_on_loan_and_names_the_club() {
    let mut d = base();
    d.people = vec![first_team(1, "2030-06-30", 1000, 150, 150)];
    d.people.push(at_team(first_team(2, "2030-06-30", 100, 80, 160), 0x1002, "2008-03-01"));
    // A 19-year-old of Manchester City playing at Real Madrid on loan, and a 25-year-old out on loan (not youth).
    let mut loaned = at_team(first_team(3, "2030-06-30", 100, 90, 150), 0x2000, "2007-03-01");
    loaned.contract.as_mut().unwrap().loan_from_club_uid = Some(100);
    let mut old = at_team(first_team(4, "2030-06-30", 100, 90, 150), 0x2000, "2001-03-01");
    old.contract.as_mut().unwrap().loan_from_club_uid = Some(100);
    d.people.push(loaned);
    d.people.push(old);
    // A 20-year-old in the first team counts too, and a 25-year-old in the youth team does not.
    d.people.push(at_team(first_team(5, "2030-06-30", 100, 120, 155), 0x1000, "2006-03-01"));
    d.people.push(at_team(first_team(6, "2030-06-30", 100, 90, 170), 0x1002, "2001-03-01"));
    // An 18-year-old of Real Madrid on loan at Manchester City is not one of its own: not on the card.
    let mut borrowed = at_team(first_team(7, "2030-06-30", 100, 90, 190), 0x1000, "2012-03-01");
    borrowed.contract.as_mut().unwrap().loan_from_club_uid = Some(101);
    d.people.push(borrowed);
    let o = store_with(&d).squad_overview().unwrap().unwrap();
    assert_eq!(uids(&o.youth), vec![2, 5, 3]); // PA 160, 155, then 150
    assert!(o.youth[0].on_loan_at.is_none());
    assert_eq!(o.youth[2].on_loan_at.as_deref(), Some("Real Madrid C.F."));
    // He is not in the first-team lists or the injuries of a club he is only on loan from.
    assert!(!uids(&o.top_wages).contains(&3));
    // The card's "See all" (contracted to the club, 21 or under) lists the same players, the loanee included,
    // and names the club that holds his contract.
    let s = store_with(&d);
    let filters = vec![
        Filter { field: "contracted_to_uid".into(), op: Op::Eq, value: Value::Num(100.0) },
        Filter { field: "age".into(), op: Op::Lte, value: Value::Num(21.0) },
    ];
    let q = Query { filters, columns: vec!["contracted_to".into()], ..Query::default() };
    let page = s.list_players(&q).unwrap();
    let mut listed: Vec<u32> = page.rows.iter().map(|r| r.uid).collect();
    listed.sort();
    assert_eq!(listed, vec![2, 3, 5]);
    let loanee = page.rows.iter().find(|r| r.uid == 3).unwrap();
    assert_eq!(loanee.club.as_deref(), Some("Real Madrid C.F."));
    assert_eq!(loanee.extra.get("contracted_to"), Some(&Value::Text("Manchester City".into())));
    // by name too, and "Club" alone still finds only those playing there
    let by_name = Query { filters: vec![Filter { field: "contracted_to".into(), op: Op::Eq, value: Value::Text("manchester city".into()) }], ..Query::default() };
    assert!(s.list_players(&by_name).unwrap().rows.iter().any(|r| r.uid == 3));
    let at_club = Query { filters: vec![Filter { field: "club_uid".into(), op: Op::Eq, value: Value::Num(100.0) }], ..Query::default() };
    assert!(!s.list_players(&at_club).unwrap().rows.iter().any(|r| r.uid == 3));
}

#[test]
fn no_league_competition_gives_no_benchmark() {
    let mut d = base();
    d.people = vec![first_team(1, "2030-06-30", 1000, 150, 150)];
    d.teams.iter_mut().for_each(|t| t.competition_uid = None);
    let o = store_with(&d).squad_overview().unwrap().unwrap();
    assert!(o.league.is_none());
}

#[test]
fn no_club_gives_none() {
    let mut d = base();
    d.my_club_uid = None;
    assert!(store_with(&d).squad_overview().unwrap().is_none());
}

#[test]
fn budgets_come_from_the_club_and_the_wage_bill_counts_every_contract() {
    let mut d = base();
    let city = d.clubs.iter_mut().find(|c| c.uid == 100).unwrap();
    city.transfer_budget = Some(43_300_000);
    city.wage_budget = Some(5_636_397);
    city.wage_payroll = Some(5_278_110);
    city.transfer_available = Some(259_841);
    city.transfer_spent = Some(78_596);
    let mut coach = common::staff(50, "Coach", Some(0x1000), 120);
    coach.contract.as_mut().unwrap().weekly_wage = Some(30_000);
    d.people = vec![
        first_team(1, "2030-06-30", 200_000, 150, 150),
        // a youth-team player counts towards the budget, though not towards the first team's bill
        at_team(first_team(2, "2030-06-30", 5_000, 100, 150), 0x1002, "2008-01-01"),
        coach,
    ];
    let o = store_with(&d).squad_overview().unwrap().unwrap();
    assert_eq!((o.transfer_budget, o.wage_budget, o.wage_payroll), (Some(43_300_000), Some(5_636_397), Some(5_278_110)));
    assert_eq!((o.transfer_available, o.transfer_spent), (Some(259_841), Some(78_596)));
    assert_eq!(o.club_wage_bill, 235_000);
}

#[test]
fn budgets_not_read_are_none() {
    let mut d = base();
    d.people = vec![first_team(1, "2030-06-30", 1000, 150, 150)];
    let o = store_with(&d).squad_overview().unwrap().unwrap();
    assert_eq!((o.transfer_budget, o.wage_budget, o.wage_payroll, o.club_wage_bill), (None, None, None, 1000));
    assert_eq!((o.transfer_available, o.transfer_spent), (None, None));
}

#[test]
fn availability_counts_the_first_team_by_area() {
    let mut d = base();
    let at = |uid: u32, pos: &str| {
        let mut p = first_team(uid, "2030-06-30", 1000, 150, 150);
        p.player.as_mut().unwrap().best_position = Some(pos.into());
        p
    };
    let mut hurt_dc = at(2, "DC");
    injure(&mut hurt_dc, 100, 120);
    let mut back_st = at(5, "ST");
    injure(&mut back_st, 5, 30); // back in training: available, so not out
    // An injured centre-back in the reserves is not in the first team's count.
    let mut reserve = at_team(at(7, "DC"), 0x1001, "1998-01-01");
    injure(&mut reserve, 100, 120);
    d.people = vec![at(1, "GK"), hurt_dc, at(3, "WBL"), at(4, "DM"), back_st, at(6, "AMC"), reserve];
    let o = store_with(&d).squad_overview().unwrap().unwrap();
    let got: Vec<_> = o.availability.iter().map(|a| (a.area.as_str(), a.players, a.out, a.returning)).collect();
    assert_eq!(got, vec![("GK", 1, 0, 0), ("DEF", 2, 1, 0), ("MID", 1, 0, 0), ("ATT", 2, 0, 1)]);
}

#[test]
fn a_loan_contract_naming_no_club_is_left_out_without_an_error() {
    let mut d = base();
    let mut away = first_team(2, "2030-06-30", 1000, 150, 150);
    let c = away.contract.as_mut().unwrap();
    c.club_uid = None; // and no team to take the club from
    c.team_key = None;
    c.loan_from_club_uid = Some(100);
    d.people = vec![first_team(1, "2030-06-30", 1000, 150, 150), away];
    let o = store_with(&d).squad_overview().unwrap().unwrap();
    assert_eq!(uids(&o.top_wages), vec![1]);
}
