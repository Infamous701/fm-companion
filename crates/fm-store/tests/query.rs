mod common;

use common::{count, player, sample, staff, TempDb};
use fm_store::{
    Contract, Filter, Op, PersonKind, PresetDef, Query, ScanData, Sort, Store, StoreError, Subject, Value,
};

// ---- helpers

fn num(n: i64) -> Value {
    Value::Num(n as f64)
}
fn txt(s: &str) -> Value {
    Value::Text(s.into())
}
fn list(v: Vec<Value>) -> Value {
    Value::List(v)
}
fn f(field: &str, op: Op, value: Value) -> Filter {
    Filter { field: field.into(), op, value }
}
fn q(filters: Vec<Filter>) -> Query {
    Query { filters, ..Query::default() }
}
fn sorted(filters: Vec<Filter>, field: &str, desc: bool) -> Query {
    Query { filters, sort: Some(Sort { field: field.into(), desc }), ..Query::default() }
}

/// Hand-checkable data. In-game date 2030-06-21.
///
/// | uid | name            | born       | age | nation  | club (team)             | CA  | pace | ST  | wage |
/// | 1   | Erling Haaland  | 2000-07-21 | 29  | Norway  | Manchester City (1st)   | 194 | 19   | 20  | 5000 |
/// | 2   | Kylian Mbappé   | 1998-12-20 | 31  | France  | Real Madrid C.F. (1st)  | 196 | 20   | 20  | 9000 |
/// | 3   | John Smith      | 2012-06-21 | 18  | France  | none                    | 60  | 10   | 5   | -    |
/// | 4   | john smith      | 2012-06-22 | 17  | Norway  | Manchester City (res.)  | 50  | 12   | 3   | 300  |
/// | 5   | Olivia Smith    | 2004-08-05 | 25  | Norway  | Manchester City (1st)   | 120 | 15   | 16  | 700  |
/// | 20  | Player Coach    | 2000-07-21 | 29  | none    | none (player_staff)     | 90  | 19   | 20  | -    |
///
/// Staff: 10 James Sharman (34, Manchester City 1st, job type 14, CA 180, coaching 10),
///        11 Francesco Mazzocchetti (48, Real Madrid 1st, job type 16, CA 47, coaching 3).
/// Manchester City's first team plays in the Premier League; no other team has a division.
fn data() -> ScanData {
    let mut d = sample();
    d.game_date = Some("2030-06-21".into());

    let mut haaland = player(1, "Erling Haaland", Some(786), Some(0x1000), 194, 195);
    haaland.birth_date = Some("2000-07-21".into());
    {
        let p = haaland.player.as_mut().unwrap();
        p.attributes = vec![19, 20];
        p.positions = vec![0, 20];
    }
    haaland.contract = Some(Contract {
        team_key: Some(0x1000),
        weekly_wage: Some(5000),
        expires_on: Some("2031-06-30".into()),
        transfer_listed: true,
        ..Contract::default()
    });

    let mut mbappe = player(2, "Kylian Mbappé", Some(769), Some(0x2000), 196, 197);
    mbappe.birth_date = Some("1998-12-20".into());
    {
        let p = mbappe.player.as_mut().unwrap();
        p.attributes = vec![20, 19];
        p.positions = vec![0, 20];
        p.value = Some(2_000_000);
    }
    mbappe.contract.as_mut().unwrap().weekly_wage = Some(9000);
    mbappe.contract.as_mut().unwrap().expires_on = Some("2032-06-30".into());

    let mut john = player(3, "John Smith", Some(769), None, 60, 80);
    john.birth_date = Some("2012-06-21".into());
    {
        let p = john.player.as_mut().unwrap();
        p.attributes = vec![10, 8];
        p.world_reputation = Some(9000);
        p.positions = vec![0, 5];
        p.best_position = Some("MC".into());
    }

    let mut little = player(4, "john smith", Some(786), Some(0x1001), 50, 70);
    little.birth_date = Some("2012-06-22".into());
    little.is_female = true;
    {
        let p = little.player.as_mut().unwrap();
        p.attributes = vec![12, 9];
        p.positions = vec![0, 3];
    }
    little.contract.as_mut().unwrap().weekly_wage = Some(300);

    let mut olivia = player(5, "Olivia Smith", Some(786), Some(0x1000), 120, 130);
    olivia.birth_date = Some("2004-08-05".into());
    olivia.is_female = true;
    {
        let p = olivia.player.as_mut().unwrap();
        p.attributes = vec![15, 15];
        p.positions = vec![0, 16];
        p.value = None;
    }
    olivia.contract.as_mut().unwrap().weekly_wage = Some(700);
    olivia.contract.as_mut().unwrap().not_for_sale = true;

    let mut coach = player(20, "Player Coach", None, None, 90, 100);
    coach.kind = PersonKind::PlayerStaff;
    coach.birth_date = Some("2000-07-21".into());
    coach.player.as_mut().unwrap().attributes = vec![19, 14];
    coach.player.as_mut().unwrap().positions = vec![0, 20];

    let sharman = staff(10, "James Sharman", Some(0x1000), 180);
    let mut mazz = staff(11, "Francesco Mazzocchetti", Some(0x2000), 47);
    mazz.birth_date = Some("1982-04-24".into());
    mazz.staff.as_mut().unwrap().attributes = vec![3];
    mazz.contract.as_mut().unwrap().job_type = Some(16);

    d.people = vec![haaland, mbappe, john, little, olivia, coach, sharman, mazz];
    d
}

fn store() -> Store {
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&data()).unwrap();
    s
}

fn names(p: &fm_store::Page<fm_store::PlayerRow>) -> Vec<&str> {
    p.rows.iter().map(|r| r.name.as_str()).collect()
}

fn invalid(r: Result<impl std::fmt::Debug, StoreError>) -> String {
    match r {
        Err(StoreError::Invalid(m)) => m,
        other => panic!("expected a rejected query, got {other:?}"),
    }
}

// ---- migrations

/// Takes a database back from version 9 to 8: the single shortlist table instead of the lists and notes.
const UNDO_9: &str = "
    DROP TABLE IF EXISTS squad_tactic;
    ALTER TABLE person DROP COLUMN short_id;
    DROP TABLE shortlist_entry; DROP TABLE shortlist_list; DROP TABLE person_note;
    CREATE TABLE shortlist (save_id INTEGER NOT NULL REFERENCES save(save_id) ON DELETE CASCADE,
        person_uid INTEGER NOT NULL, note TEXT, added_at TEXT NOT NULL DEFAULT (datetime('now')),
        PRIMARY KEY (save_id, person_uid)) WITHOUT ROWID;
    ALTER TABLE contract DROP COLUMN loan_until; ALTER TABLE club DROP COLUMN wage_payroll; ALTER TABLE scan DROP COLUMN warnings; ALTER TABLE club DROP COLUMN transfer_available; ALTER TABLE club DROP COLUMN transfer_spent; DROP TABLE IF EXISTS player_season_stats; ALTER TABLE player DROP COLUMN condition; ALTER TABLE player DROP COLUMN match_sharpness; ALTER TABLE player DROP COLUMN value_as_of; UPDATE schema_version SET version = 8;";

#[test]
fn a_version_1_database_is_upgraded_in_place() {
    let db = TempDb::new("migrate");
    {
        // A database exactly as milestone 1 left it: schema.sql only, with some user data.
        let c = rusqlite::Connection::open(&db.0).unwrap();
        c.execute_batch(fm_store::SCHEMA_SQL).unwrap();
        c.execute_batch(
            "INSERT INTO save (manager_name) VALUES ('G Infamous');
             INSERT INTO setting (key, value) VALUES ('currency', 'EUR');",
        )
        .unwrap();
        let v: i64 = c.query_row("SELECT version FROM schema_version", [], |r| r.get(0)).unwrap();
        assert_eq!(v, 1);
    }
    let s = Store::open(&db.0).unwrap();
    assert_eq!(count(&s, "SELECT version FROM schema_version"), fm_store::SCHEMA_VERSION);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM schema_version"), 1);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM sqlite_master WHERE name = 'verification'"), 1);
    // nothing that was there is gone
    assert_eq!(count(&s, "SELECT COUNT(*) FROM save"), 1);
    assert_eq!(s.setting_get("currency").unwrap().as_deref(), Some("EUR"));
    // opening again does not migrate twice
    drop(s);
    let s = Store::open(&db.0).unwrap();
    assert_eq!(count(&s, "SELECT version FROM schema_version"), fm_store::SCHEMA_VERSION);
}

/// A club's derived first-team columns, for comparing a scan with an upgrade.
type ClubStats = (String, i64, Option<f64>, Option<f64>, Option<f64>, Option<u32>);
fn stats(c: fm_store::ClubRow) -> ClubStats {
    (c.name, c.first_team_players, c.first_team_avg_ca, c.first_team_avg_pa, c.first_team_avg_age, c.head_coach_uid)
}

#[test]
fn a_scan_computes_the_first_teams_average_pa_and_age_and_its_head_coach() {
    let mut d = data();
    // James Sharman (10) is a scout at Manchester City's first team; make him its head coach
    d.people.iter_mut().find(|p| p.uid == 10).unwrap().contract.as_mut().unwrap().job_type = Some(16);
    let db = TempDb::new("club-stats");
    let mut s = Store::open(&db.0).unwrap();
    s.write_scan(&d).unwrap();
    let city = s.list_clubs(&Query::default()).unwrap().rows.into_iter().find(|c| c.uid == 100).unwrap();
    // first team: Haaland (PA 195, born 2000-07-21) and Olivia Smith (PA 130, born 2004-08-05), at 2030-06-21
    assert_eq!(city.first_team_avg_pa, Some(162.5));
    let age = city.first_team_avg_age.unwrap();
    assert!((age - 27.90).abs() < 0.01, "{age}");
    assert_eq!((city.head_coach_uid, city.head_coach.as_deref()), (Some(10), Some("James Sharman")));
    // the columns sort and filter like the others
    let one = |f: Filter| s.list_clubs(&q(vec![f])).unwrap().total;
    let both = |a: Filter, b: Filter| s.list_clubs(&q(vec![a, b])).unwrap().total;
    assert_eq!(both(f("first_team_avg_pa", Op::Gte, num(160)), f("first_team_avg_pa", Op::Lte, num(170))), 1, "City 162.5, not Madrid 197");
    assert_eq!(one(f("head_coach", Op::Contains, txt("sharman"))), 1);
    let total_clubs = s.list_clubs(&Query::default()).unwrap().total;
    assert_eq!(one(f("has_head_coach", Op::Eq, Value::Bool(true))), 2);
    assert_eq!(one(f("has_head_coach", Op::Eq, Value::Bool(false))), total_clubs - 2);
    // no head coach: nothing, not a scout
    let mut s2 = Store::open(&TempDb::new("club-stats-2").0).unwrap();
    s2.write_scan(&data()).unwrap();
    let city = s2.list_clubs(&Query::default()).unwrap().rows.into_iter().find(|c| c.uid == 100).unwrap();
    assert_eq!((city.head_coach_uid, city.head_coach), (None, None));
    assert_eq!(s2.list_clubs(&q(vec![f("has_head_coach", Op::Eq, Value::Bool(true))])).unwrap().total, 1);
    assert_eq!(s2.list_clubs(&q(vec![f("has_head_coach", Op::Eq, Value::Bool(false))])).unwrap().total, total_clubs - 1);
}

#[test]
fn the_reputation_level_is_fixed_at_the_top_and_relative_to_the_leagues_country_below() {
    // City (Premier League, 7322) plays in country 769; its first team's reputation decides its level
    let level = |city_rep: u16| {
        let mut d = data();
        d.clubs.iter_mut().find(|c| c.uid == 100).unwrap().league_nation_uid = Some(769);
        d.teams.iter_mut().find(|t| t.key == 0x1000).unwrap().reputation = Some(city_rep);
        let db = TempDb::new(&format!("rep-level-{city_rep}"));
        let mut s = Store::open(&db.0).unwrap();
        s.write_scan(&d).unwrap();
        let clubs = s.list_clubs(&Query::default()).unwrap().rows;
        let get = |uid: u32| clubs.iter().find(|c| c.uid == uid).unwrap().reputation_level;
        (get(100), get(101))
    };
    // fixed: Worldwide from 8200, Continental from 7325, whatever the country
    assert_eq!(level(8250).0, Some(5));
    assert_eq!(level(7350).0, Some(4));
    // relative to the country's best league (7322): National from 0.642, Regional 0.406, Local 0.188
    assert_eq!(level(7300).0, Some(3));
    assert_eq!(level(4750).0, Some(3)); // 0.649, Bristol Rovers in the game
    assert_eq!(level(4650).0, Some(2)); // 0.635, Cambridge United
    assert_eq!(level(2900).0, Some(1)); // 0.396, Hornchurch
    assert_eq!(level(1200).0, Some(0)); // 0.164, Leighton Town
    // Real Madrid (9900, no league country read) still gets the fixed level
    assert_eq!(level(5000).1, Some(5));
}

#[test]
fn a_scan_stores_the_clubs_details_and_the_list_shows_them() {
    let mut d = data();
    {
        let city = d.clubs.iter_mut().find(|c| c.uid == 100).unwrap();
        city.nation_uid = Some(786);
        city.league_nation_uid = Some(769);
        city.professional_status = Some(1);
        city.training_facilities = Some(20);
        city.youth_facilities = Some(19);
        city.academy_coaching = Some(17);
        city.youth_recruitment = Some(0);
        city.balance = Some(-2_500_000);
    }
    {
        let first = d.teams.iter_mut().find(|t| t.key == 0x1000).unwrap();
        first.captain_uid = Some(1); // Haaland
        first.vice_captain_uid = Some(5); // Olivia Smith
    }
    let db = TempDb::new("club-details");
    let mut s = Store::open(&db.0).unwrap();
    s.write_scan(&d).unwrap();
    let clubs = s.list_clubs(&Query::default()).unwrap().rows;
    let city = clubs.iter().find(|c| c.uid == 100).unwrap();
    assert_eq!((city.nation.as_deref(), city.nation_code.as_deref()), (Some("Norway"), Some("NOR")));
    assert_eq!(city.professional_status, Some(1));
    assert_eq!((city.training_facilities, city.youth_facilities, city.academy_coaching, city.youth_recruitment), (Some(20), Some(19), Some(17), Some(0)));
    assert_eq!(city.balance, Some(-2_500_000));
    assert_eq!(count(&s, "SELECT league_nation_uid FROM club WHERE club_uid = 100"), 769);
    assert_eq!((city.captain_uid, city.captain.as_deref()), (Some(1), Some("Erling Haaland")));
    assert_eq!((city.vice_captain_uid, city.vice_captain.as_deref()), (Some(5), Some("Olivia Smith")));
    // a club the scan read nothing for has nothing
    let madrid = clubs.iter().find(|c| c.uid == 101).unwrap();
    assert_eq!((madrid.nation.clone(), madrid.training_facilities, madrid.balance), (None, None, None));
    // the fields filter and sort like the others
    let one = |f: Filter| s.list_clubs(&q(vec![f])).unwrap().total;
    assert_eq!(one(f("nation", Op::Contains, txt("norw"))), 1);
    assert_eq!(one(f("training_facilities", Op::Gte, num(18))), 1);
    assert_eq!(one(f("balance", Op::Lte, num(0))), 1);
    assert_eq!(one(f("captain", Op::Contains, txt("haaland"))), 1);
    assert_eq!((madrid.captain.clone(), madrid.vice_captain.clone()), (None, None));
}

#[test]
fn upgrading_a_database_that_holds_a_scan_fills_the_club_first_team_columns() {
    let db = TempDb::new("migrate-clubs");
    let before: Vec<ClubStats>;
    {
        let mut s = Store::open(&db.0).unwrap();
        s.write_scan(&data()).unwrap();
        before = s
            .list_clubs(&Query::default())
            .unwrap()
            .rows
            .into_iter()
            .map(stats)
            .collect();
        assert_eq!((before[0].0.as_str(), before[0].1, before[0].2), ("Manchester City", 2, Some(157.0)));
        // the gender the scan read is stored; a club the scan could not read stays NULL
        assert_eq!(count(&s, "SELECT is_women FROM club WHERE club_uid = 100"), 0);
        assert_eq!(count(&s, "SELECT COUNT(*) FROM club WHERE is_women IS NULL"), 1);
        // Put the file back as version 3 left it: no such columns (and none of versions 5-7's).
        let c = s.connection();
        c.execute_batch(UNDO_9).unwrap();
        c.execute_batch(
            "ALTER TABLE club DROP COLUMN first_team_players;
             ALTER TABLE club DROP COLUMN first_team_avg_ca;
             ALTER TABLE club DROP COLUMN first_team_avg_pa;
             ALTER TABLE club DROP COLUMN first_team_avg_age;
             ALTER TABLE club DROP COLUMN head_coach_uid;
             ALTER TABLE club DROP COLUMN league_nation_uid;
             ALTER TABLE club DROP COLUMN professional_status;
             ALTER TABLE club DROP COLUMN academy_coaching;
             ALTER TABLE club DROP COLUMN youth_recruitment;
             ALTER TABLE team DROP COLUMN captain_uid;
             ALTER TABLE team DROP COLUMN vice_captain_uid;
             ALTER TABLE club DROP COLUMN reputation_level;
             ALTER TABLE competition DROP COLUMN reputation;
             ALTER TABLE club DROP COLUMN is_women;
             ALTER TABLE contract DROP COLUMN listed_for_loan;
             DROP TABLE IF EXISTS player_season_stats; UPDATE schema_version SET version = 3;",
        )
        .unwrap();
    }
    let s = Store::open(&db.0).unwrap();
    assert_eq!(count(&s, "SELECT version FROM schema_version"), fm_store::SCHEMA_VERSION);
    let after: Vec<ClubStats> = s
        .list_clubs(&Query::default())
        .unwrap()
        .rows
        .into_iter()
        .map(stats)
        .collect();
    assert_eq!(after, before, "the upgrade computed what a scan computes");
}

// ---- player lists

#[test]
fn an_unfiltered_list_is_best_first_with_a_total() {
    let s = store();
    let p = s.list_players(&Query::default()).unwrap();
    assert_eq!(p.total, 6);
    assert_eq!(
        names(&p),
        vec!["Kylian Mbappé", "Erling Haaland", "Olivia Smith", "Player Coach", "John Smith", "john smith"]
    );
    let h = &p.rows[1];
    assert_eq!((h.uid, h.age, h.ca, h.pa), (1, Some(29), 194, 195));
    assert_eq!(h.nation.as_deref(), Some("Norway"));
    assert_eq!(h.nation_code.as_deref(), Some("NOR"));
    assert_eq!((h.club.as_deref(), h.club_uid, h.division.as_deref()), (Some("Manchester City"), Some(100), Some("Premier League")));
    assert_eq!((h.team_type, h.wage, h.expires.as_deref()), (Some(0), Some(5000), Some("2031-06-30")));
    assert!(!h.is_female && !h.not_for_sale);
    // a player with no contract and no nation has nothing from either
    let c = p.rows.iter().find(|r| r.uid == 20).unwrap();
    assert_eq!((c.kind.as_str(), c.club.as_deref(), c.nation.as_deref(), c.wage), ("player_staff", None, None, None));
}

#[test]
fn ages_are_exact_around_a_birthday() {
    let s = store();
    let age = |uid: u32| s.list_players(&q(vec![f("name", Op::Eq, txt("x"))])).map(|_| ()).ok().and(
        s.list_players(&Query::default()).unwrap().rows.iter().find(|r| r.uid == uid).unwrap().age,
    );
    assert_eq!(age(3), Some(18), "turns 18 today");
    assert_eq!(age(4), Some(17), "turns 18 tomorrow");
    assert_eq!(age(2), Some(31));
    assert_eq!(age(5), Some(25));
    let got = s.list_players(&q(vec![f("age", Op::Between, list(vec![num(18), num(29)]))])).unwrap();
    assert_eq!(names(&got), vec!["Erling Haaland", "Olivia Smith", "Player Coach", "John Smith"]);
    assert_eq!(s.list_players(&q(vec![f("age", Op::Lte, num(17))])).unwrap().total, 1);
}

#[test]
fn number_filters() {
    let s = store();
    let t = |fl: Filter| s.list_players(&q(vec![fl])).unwrap().total;
    assert_eq!(t(f("ca", Op::Gte, num(120))), 3);
    assert_eq!(t(f("ca", Op::Lte, num(60))), 2);
    assert_eq!(t(f("ca", Op::Eq, num(194))), 1);
    assert_eq!(t(f("ca", Op::Ne, num(194))), 5);
    assert_eq!(t(f("ca", Op::Between, list(vec![num(60), num(120)]))), 3);
    assert_eq!(t(f("ca", Op::In, list(vec![num(50), num(196), num(1)]))), 2);
    // a fractional bound compares as a real number
    assert_eq!(t(f("ca", Op::Gte, Value::Num(194.5))), 1);
    // a column that is NULL for some rows: players without a contract have no wage
    assert_eq!(t(f("wage", Op::Gte, num(0))), 4);
    assert_eq!(t(f("wage", Op::Lte, num(700))), 2);
}

#[test]
fn text_filters_ignore_case_and_null_never_matches() {
    let s = store();
    let t = |fl: Filter| s.list_players(&q(vec![fl])).unwrap();
    assert_eq!(names(&t(f("club", Op::Eq, txt("manchester city")))), vec!["Erling Haaland", "Olivia Smith", "john smith"]);
    assert_eq!(names(&t(f("club", Op::Contains, txt("MADRID")))), vec!["Kylian Mbappé"]);
    // several pieces of text: any of them may appear (so partial names work in a list too)
    assert_eq!(names(&t(f("club", Op::Contains, list(vec![txt("madrid"), txt("manchester")])))), vec!["Kylian Mbappé", "Erling Haaland", "Olivia Smith", "john smith"]);
    assert_eq!(names(&t(f("name", Op::Contains, list(vec![txt("haal"), txt("mbapp")])))), vec!["Kylian Mbappé", "Erling Haaland"]);
    assert!(s.list_players(&q(vec![f("club", Op::Contains, list(vec![]))])).is_err(), "an empty list is rejected");
    // five players are French or Norwegian; the one with no nation matches neither
    assert_eq!(t(f("nation", Op::In, list(vec![txt("france"), txt("NORWAY")]))).total, 5);
    assert_eq!(names(&t(f("division", Op::Eq, txt("Premier League")))), vec!["Erling Haaland", "Olivia Smith"]);
    // != does not match rows where the value is NULL (no contract)
    assert_eq!(names(&t(f("club", Op::Ne, txt("Real Madrid C.F.")))), vec!["Erling Haaland", "Olivia Smith", "john smith"]);
    assert_eq!(names(&t(f("name", Op::Contains, txt("smith")))), vec!["Olivia Smith", "John Smith", "john smith"]);
    assert_eq!(t(f("kind", Op::Eq, txt("player_staff"))).total, 1);
}

#[test]
fn boolean_and_date_filters() {
    let s = store();
    let t = |fl: Filter| s.list_players(&q(vec![fl])).unwrap();
    assert_eq!(names(&t(f("female", Op::Eq, Value::Bool(true)))), vec!["Olivia Smith", "john smith"]);
    assert_eq!(t(f("female", Op::Eq, num(0))).total, 4);
    // "has a contract" is exact: no contract is false, not NULL
    assert_eq!(t(f("has_contract", Op::Eq, Value::Bool(false))).total, 2);
    assert_eq!(names(&t(f("not_for_sale", Op::Eq, Value::Bool(true)))), vec!["Olivia Smith"]);
    assert_eq!(t(f("not_for_sale", Op::Eq, Value::Bool(false))).total, 5);
    assert_eq!(names(&t(f("transfer_listed", Op::Eq, Value::Bool(true)))), vec!["Erling Haaland"]);
    // dates compare as ISO text
    assert_eq!(names(&t(f("expires", Op::Lte, txt("2031-12-31")))), vec!["Erling Haaland", "Olivia Smith", "john smith"]);
    assert_eq!(names(&t(f("expires", Op::Gte, txt("2032-01-01")))), vec!["Kylian Mbappé"]);
    assert_eq!(t(f("expires", Op::Between, list(vec![txt("2031-01-01"), txt("2032-12-31")]))).total, 4);
}

#[test]
fn attribute_position_and_personality_filters() {
    let s = store();
    let t = |fs: Vec<Filter>| s.list_players(&q(fs)).unwrap();
    assert_eq!(names(&t(vec![f("attr.pace", Op::Gte, num(15))])), vec!["Kylian Mbappé", "Erling Haaland", "Olivia Smith", "Player Coach"]);
    // stacked: each filter narrows
    assert_eq!(
        names(&t(vec![f("attr.pace", Op::Gte, num(15)), f("attr.finishing", Op::Gte, num(16))])),
        vec!["Kylian Mbappé", "Erling Haaland"]
    );
    assert_eq!(names(&t(vec![f("attr.pace", Op::Gte, num(15)), f("attr.pace", Op::Lte, num(19))])).len(), 3);
    assert_eq!(names(&t(vec![f("pos.ST", Op::Gte, num(16))])), vec!["Kylian Mbappé", "Erling Haaland", "Olivia Smith", "Player Coach"]);
    assert_eq!(t(vec![f("pos.GK", Op::Gte, num(1))]).total, 0);
    // a mix of a column, an attribute and a position
    let mixed = t(vec![f("ca", Op::Gte, num(100)), f("attr.pace", Op::Gte, num(15)), f("pos.ST", Op::Eq, num(16))]);
    assert_eq!(names(&mixed), vec!["Olivia Smith"]);
    // personality: everyone in the data has adaptability 16
    assert_eq!(t(vec![f("personality.adaptability", Op::Eq, num(16))]).total, 6);
    assert_eq!(t(vec![f("personality.adaptability", Op::Gte, num(17))]).total, 0);
}

#[test]
fn sorting_and_paging() {
    let s = store();
    let by = |field: &str, desc: bool| s.list_players(&sorted(vec![], field, desc)).unwrap();
    // Haaland and Player Coach tie at pace 19; ties break by id in the direction of the sort
    assert_eq!(names(&by("attr.pace", true))[..3], ["Kylian Mbappé", "Player Coach", "Erling Haaland"]);
    assert_eq!(by("name", false).rows[0].name, "Erling Haaland");
    assert_eq!(by("age", false).rows[0].name, "john smith");
    // three players tie at ST 20; ties are broken by id (here descending), so the sort is stable
    assert_eq!(by("pos.ST", true).rows.iter().map(|r| r.uid).collect::<Vec<_>>()[..3], [20, 2, 1]);
    assert_eq!(by("pos.ST", false).rows.iter().map(|r| r.uid).collect::<Vec<_>>()[3..], [1, 2, 20]);
    // NULLs sort last whichever way the sort goes: two players have no wage
    let wage_desc = by("wage", true);
    assert_eq!(&names(&wage_desc)[..4], ["Kylian Mbappé", "Erling Haaland", "Olivia Smith", "john smith"]);
    assert_eq!(wage_desc.rows[4].wage, None);
    let wage_asc = by("wage", false);
    assert_eq!(&names(&wage_asc)[..4], ["john smith", "Olivia Smith", "Erling Haaland", "Kylian Mbappé"]);
    assert_eq!(wage_asc.rows[5].wage, None);
    // sorting by an attribute does not drop rows that lack it
    assert_eq!(s.list_players(&sorted(vec![f("ca", Op::Gte, num(0))], "personality.ambition", false)).unwrap().total, 6);

    // paging: total ignores offset and limit
    let page = |offset, limit| s.list_players(&Query { offset, limit, ..Query::default() }).unwrap();
    let p2 = page(2, 2);
    assert_eq!((p2.total, names(&p2)), (6, vec!["Olivia Smith", "Player Coach"]));
    assert_eq!(page(5, 10).rows.len(), 1);
    assert_eq!(page(6, 10).rows.len(), 0);
}

#[test]
fn bad_queries_are_rejected_before_any_sql_runs() {
    let s = store();
    let bad = |fl: Filter| invalid(s.list_players(&q(vec![fl])));
    assert!(bad(f("nope", Op::Eq, num(1))).contains("unknown field"));
    assert!(bad(f("attr.nope", Op::Gte, num(1))).contains("unknown attribute"));
    assert!(bad(f("pos.XX", Op::Gte, num(1))).contains("unknown position"));
    assert!(bad(f("personality.nope", Op::Gte, num(1))).contains("unknown personality"));
    assert!(bad(f("ca", Op::Contains, txt("1"))).contains("not supported"));
    assert!(bad(f("club", Op::Gte, txt("A"))).contains("not supported"));
    assert!(bad(f("female", Op::Gte, num(1))).contains("not supported"));
    assert!(bad(f("ca", Op::Gte, txt("high"))).contains("needs a number"));
    assert!(bad(f("club", Op::Eq, num(5))).contains("needs text"));
    assert!(bad(f("female", Op::Eq, num(2))).contains("true or false"));
    assert!(bad(f("expires", Op::Gte, txt("soon"))).contains("date"));
    assert!(bad(f("expires", Op::Gte, txt("2030-06-21'; DROP TABLE person; --"))).contains("date"));
    // impossible calendar dates (month/day bounds and non-leap years) are rejected
    for bogus in [
        "0000-01-01",
        "2030-00-10",
        "2030-13-01",
        "2030-06-00",
        "2030-04-31",
        "2030-02-29",
        "1900-02-29",
        "2030-99-99",
    ] {
        assert!(bad(f("expires", Op::Gte, txt(bogus))).contains("date"), "expected {bogus} to fail");
    }
    // valid leap-year dates are accepted
    assert!(s.list_players(&q(vec![f("expires", Op::Lte, txt("2028-02-29"))])).is_ok());
    assert!(s.list_players(&q(vec![f("expires", Op::Lte, txt("2000-02-29"))])).is_ok());
    // inverted date ranges are rejected
    assert!(bad(f("expires", Op::Between, list(vec![txt("2032-01-01"), txt("2031-01-01")]))).contains("start date"));
    assert!(bad(f("ca", Op::Between, list(vec![num(1), num(2), num(3)]))).contains("exactly two"));
    assert!(bad(f("ca", Op::Between, num(5))).contains("list"));
    assert!(bad(f("ca", Op::In, list(vec![]))).contains("1 to"));
    assert!(bad(f("ca", Op::In, list((0..101).map(num).collect()))).contains("1 to"));
    assert!(bad(f("ca", Op::Eq, list(vec![num(1)]))).contains("list is not allowed"));
    assert!(bad(f("ca", Op::Gte, Value::Num(f64::NAN))).contains("finite"));
    // a field name is never SQL
    assert!(bad(f("ca; DROP TABLE person", Op::Eq, num(1))).contains("unknown field"));
    assert!(bad(f("attr.pace' OR '1'='1", Op::Eq, num(1))).contains("unknown attribute"));
    // sort fields go through the same whitelist
    assert!(invalid(s.list_players(&sorted(vec![], "ca; DROP TABLE person", false))).contains("unknown field"));
    // limits
    assert!(invalid(s.list_players(&Query { limit: 0, ..Query::default() })).contains("limit"));
    assert!(invalid(s.list_players(&Query { limit: 501, ..Query::default() })).contains("limit"));
    // lists without attributes or positions say so
    assert!(invalid(s.list_clubs(&q(vec![f("attr.pace", Op::Gte, num(1))]))).contains("no attributes"));
    assert!(invalid(s.list_staff(&q(vec![f("pos.ST", Op::Gte, num(1))]))).contains("no positions"));
    // nothing was damaged by any of it
    assert_eq!(count(&s, "SELECT COUNT(*) FROM person"), 8);
}

#[test]
fn values_are_bound_not_pasted_and_like_is_escaped() {
    let s = store();
    // SQL-looking text in a value is just text: it matches nothing and breaks nothing
    let none = s.list_players(&q(vec![f("club", Op::Eq, txt("x' OR '1'='1"))])).unwrap();
    assert_eq!(none.total, 0);
    let none = s.list_players(&q(vec![f("name", Op::Contains, txt("'; DROP TABLE person; --"))])).unwrap();
    assert_eq!(none.total, 0);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM person"), 8);
    // % and _ are literal inside contains, not wildcards
    assert_eq!(s.list_players(&q(vec![f("name", Op::Contains, txt("%"))])).unwrap().total, 0);
    assert_eq!(s.list_players(&q(vec![f("name", Op::Contains, txt("_"))])).unwrap().total, 0);
    assert_eq!(s.list_players(&q(vec![f("name", Op::Contains, txt("Smith"))])).unwrap().total, 3);
}

// ---- staff and club lists

#[test]
fn staff_lists() {
    let s = store();
    let t = |fs: Vec<Filter>| s.list_staff(&q(fs)).unwrap();
    let all = t(vec![]);
    assert_eq!(all.total, 2);
    assert_eq!(all.rows.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["James Sharman", "Francesco Mazzocchetti"]);
    let sh = &all.rows[0];
    assert_eq!((sh.uid, sh.age, sh.ca, sh.job_type, sh.preferred_job), (10, Some(34), 180, Some(14), Some(4)));
    assert_eq!((sh.club.as_deref(), sh.division.as_deref()), (Some("Manchester City"), Some("Premier League")));
    assert_eq!(t(vec![f("job_type", Op::Eq, num(14))]).total, 1);
    assert_eq!(t(vec![f("attr.coaching_attacking", Op::Gte, num(5))]).rows[0].name, "James Sharman");
    assert_eq!(t(vec![f("attr.coaching_attacking", Op::Lte, num(5))]).rows[0].name, "Francesco Mazzocchetti");
    assert_eq!(t(vec![f("age", Op::Gte, num(40))]).rows[0].name, "Francesco Mazzocchetti");
    assert_eq!(t(vec![f("club", Op::Contains, txt("real"))]).total, 1);
    assert_eq!(t(vec![f("preferred_job", Op::Eq, num(4)), f("ca", Op::Gte, num(100))]).total, 1);
    assert!(invalid(s.list_staff(&q(vec![f("attr.pace", Op::Gte, num(1))]))).contains("unknown attribute"));
    assert!(invalid(s.list_staff(&q(vec![f("value", Op::Gte, num(1))]))).contains("unknown field"));
}

#[test]
fn club_lists() {
    let s = store();
    let all = s.list_clubs(&Query::default()).unwrap();
    assert_eq!(all.total, 2);
    let c = &all.rows[0]; // by name
    assert_eq!((c.name.as_str(), c.uid, c.short_name.as_deref()), ("Manchester City", 100, Some("Man City")));
    assert_eq!((c.division.as_deref(), c.reputation), (Some("Premier League"), Some(9277)));
    // first-team players: Haaland and Olivia (the reserve player and staff are not counted)
    assert_eq!((c.first_team_players, c.first_team_avg_ca), (2, Some(157.0)));
    let r = &all.rows[1];
    assert_eq!((r.name.as_str(), r.first_team_players, r.first_team_avg_ca, r.division.as_deref()), ("Real Madrid C.F.", 1, Some(196.0), None));

    let one = |fl: Filter| s.list_clubs(&q(vec![fl])).unwrap();
    assert_eq!(one(f("division", Op::Eq, txt("premier league"))).rows[0].uid, 100);
    assert_eq!(one(f("first_team_players", Op::Gte, num(2))).total, 1);
    assert_eq!(one(f("first_team_avg_ca", Op::Gte, num(190))).rows[0].uid, 101);
    assert_eq!(one(f("name", Op::Contains, txt("madrid"))).total, 1);
    assert_eq!(s.list_clubs(&sorted(vec![], "reputation", true)).unwrap().rows[0].uid, 101);
}

#[test]
fn clubs_filter_by_the_games_women_flag() {
    let mut d = data();
    d.clubs[0].is_women = Some(false);
    d.clubs[1].is_women = Some(true);
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();
    let uids = |s: &Store, v: bool| -> Vec<u32> {
        s.list_clubs(&q(vec![f("female", Op::Eq, Value::Bool(v))])).unwrap().rows.iter().map(|c| c.uid).collect()
    };
    assert_eq!((uids(&s, true), uids(&s, false)), (vec![101], vec![100]));
    // a club the scan could not read counts as a men's club (an older database before its rescan)
    d.clubs[1].is_women = None;
    s.write_scan(&d).unwrap();
    assert_eq!((uids(&s, true), uids(&s, false)), (vec![], vec![100, 101]));
}

#[test]
fn a_club_with_two_first_teams_is_listed_once() {
    let mut d = data();
    d.teams.push(fm_store::Team { key: 0x1002, club_uid: 100, team_type: 0, reputation: Some(1), competition_uid: None, ..fm_store::Team::default() });
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();
    assert_eq!(s.list_clubs(&Query::default()).unwrap().total, 2);
}

// ---- catalogue and pickers

#[test]
fn the_catalogue_lists_every_usable_field() {
    let s = store();
    let keys = |subject| -> Vec<String> { s.field_catalogue(subject).unwrap().into_iter().map(|d| d.key).collect() };
    let players = keys(Subject::Player);
    for k in ["ca", "age", "club", "attr.pace", "attr.finishing", "pos.GK", "pos.ST", "personality.ambition"] {
        assert!(players.contains(&k.to_string()), "{k}");
    }
    // attributes come in the order the layout lists them
    let pace = players.iter().position(|k| k == "attr.pace").unwrap();
    assert_eq!(players[pace + 1], "attr.finishing");
    let staff = keys(Subject::Staff);
    assert!(staff.contains(&"attr.coaching_attacking".to_string()));
    assert!(!staff.contains(&"attr.pace".to_string()) && !staff.iter().any(|k| k.starts_with("pos.")));
    let clubs = keys(Subject::Club);
    assert!(clubs.contains(&"first_team_avg_ca".to_string()) && !clubs.iter().any(|k| k.starts_with("attr.")));

    // every key the catalogue lists is accepted by the query builder
    for subject in [Subject::Player, Subject::Staff, Subject::Club] {
        for def in s.field_catalogue(subject).unwrap() {
            let fl = match def.kind {
                fm_store::FieldKind::Number => f(&def.key, Op::Gte, num(0)),
                fm_store::FieldKind::Text => f(&def.key, Op::Contains, txt("a")),
                fm_store::FieldKind::Bool => f(&def.key, Op::Eq, Value::Bool(true)),
                fm_store::FieldKind::Date => f(&def.key, Op::Gte, txt("2000-01-01")),
            };
            let r = match subject {
                Subject::Player => s.list_players(&q(vec![fl])).map(|_| ()),
                Subject::Staff => s.list_staff(&q(vec![fl])).map(|_| ()),
                Subject::Club => s.list_clubs(&q(vec![fl])).map(|_| ()),
            };
            assert!(r.is_ok(), "{} {:?}: {r:?}", def.key, subject);
            // and sorting by it works
            let sort = Query { sort: Some(Sort { field: def.key.clone(), desc: false }), ..Query::default() };
            let r = match subject {
                Subject::Player => s.list_players(&sort).map(|_| ()),
                Subject::Staff => s.list_staff(&sort).map(|_| ()),
                Subject::Club => s.list_clubs(&sort).map(|_| ()),
            };
            assert!(r.is_ok(), "sort by {}: {r:?}", def.key);
        }
    }
}

#[test]
fn suggestions_for_pickers() {
    let s = store();
    assert_eq!(s.suggest(Subject::Player, "club", "man", 10).unwrap(), vec!["Manchester City"]);
    assert_eq!(s.suggest(Subject::Player, "nation", "", 10).unwrap(), vec!["France", "Norway"]);
    assert_eq!(s.suggest(Subject::Player, "nation", "n", 10).unwrap(), vec!["Norway"]);
    // a later word counts too
    assert_eq!(s.suggest(Subject::Player, "club", "city", 10).unwrap(), vec!["Manchester City"]);
    assert_eq!(s.suggest(Subject::Player, "name", "smith", 10).unwrap().len(), 3);
    assert_eq!(s.suggest(Subject::Player, "name", "ha", 10).unwrap(), vec!["Erling Haaland"], "a later word starts with ha");
    // a name box offers only people in its own list: a player is not suggested in Staff, nor a staff member in Players
    assert_eq!(s.suggest(Subject::Staff, "name", "sharman", 10).unwrap(), vec!["James Sharman"]);
    assert!(s.suggest(Subject::Staff, "name", "haaland", 10).unwrap().is_empty());
    assert!(s.suggest(Subject::Player, "name", "sharman", 10).unwrap().is_empty());
    // a list that was cut short says how many matched in all
    let cut = s.suggest_page(Subject::Player, "name", "smith", 2).unwrap();
    assert_eq!((cut.values.len(), cut.total), (2, 3));
    let whole = s.suggest_page(Subject::Player, "name", "smith", 10).unwrap();
    assert_eq!((whole.values.len(), whole.total), (3, 3));
    // both match the whole text; the better known (world reputation 9000) comes first
    assert_eq!(s.suggest(Subject::Player, "name", "john smith", 10).unwrap(), vec!["John Smith", "john smith"]);
    assert_eq!(s.suggest(Subject::Club, "division", "p", 10).unwrap(), vec!["Premier League"]);
    assert_eq!(s.suggest(Subject::Player, "club", "%", 10).unwrap(), Vec::<String>::new(), "% is literal");
    assert!(invalid(s.suggest(Subject::Player, "ca", "1", 10)).contains("not a text field"));
    assert!(invalid(s.suggest(Subject::Player, "name; DROP TABLE person", "", 10)).contains("not a text field"));
}

/// Names match word by word, in any order, and the better known come first whichever word matched.
#[test]
fn names_match_every_word_in_any_order() {
    let mut d = data();
    let mut osmar = player(30, "Osmar", Some(769), None, 100, 110);
    osmar.player.as_mut().unwrap().world_reputation = Some(2000);
    let mut fred = player(31, "Fred Osman", Some(769), None, 190, 190);
    fred.player.as_mut().unwrap().world_reputation = Some(9700);
    d.people.extend([osmar, fred]);
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();
    // suggestions: every word typed starts a word of the name; the better known first
    assert_eq!(s.suggest(Subject::Player, "name", "osma", 10).unwrap(), vec!["Fred Osman", "Osmar"]);
    assert_eq!(s.suggest(Subject::Player, "name", "osman fred", 10).unwrap(), vec!["Fred Osman"]);
    assert_eq!(s.suggest(Subject::Player, "name", "os fr", 10).unwrap(), vec!["Fred Osman"]);
    assert!(s.suggest(Subject::Player, "name", "osman olivia", 10).unwrap().is_empty());
    // the whole name typed still comes first
    assert_eq!(s.suggest(Subject::Player, "name", "osmar", 10).unwrap(), vec!["Osmar"]);
    // the filter: every word appears, in any order
    let found = |text: &str| {
        let p = s.list_players(&q(vec![f("name", Op::Contains, txt(text))])).unwrap();
        p.rows.iter().map(|r| r.name.clone()).collect::<Vec<_>>()
    };
    assert_eq!(found("Osman Fred"), vec!["Fred Osman"]);
    assert_eq!(found("  fred   osm "), vec!["Fred Osman"]);
    assert_eq!(found("Osman Olivia"), Vec::<String>::new());
    // the search box: the same words in any order
    let hits = |text: &str| s.search_players(text, 50).unwrap().into_iter().map(|h| h.name).collect::<Vec<_>>();
    assert_eq!(hits("osman fred"), vec!["Fred Osman"]);
    assert_eq!(hits("osm fr"), vec!["Fred Osman"]);
    assert!(hits("osman olivia").is_empty());
    assert_eq!(hits("fred osman"), vec!["Fred Osman"]);
}

// ---- reference date

#[test]
fn ages_use_the_in_game_date_or_say_they_are_approximate() {
    let mut s = Store::open_in_memory().unwrap();
    let (today, approx) = s.reference_date().unwrap();
    assert!(approx && today.len() == 10, "no scan yet: today's date, approximate");

    s.write_scan(&data()).unwrap();
    assert_eq!(s.reference_date().unwrap(), ("2030-06-21".to_string(), false));
    assert!(!s.summary().unwrap().age_is_approximate);

    let mut no_date = data();
    no_date.game_date = None;
    s.write_scan(&no_date).unwrap();
    let (date, approx) = s.reference_date().unwrap();
    assert!(approx);
    let real_today: String = s.connection().query_row("SELECT date('now')", [], |r| r.get(0)).unwrap();
    assert_eq!(date, real_today);
    assert!(s.summary().unwrap().age_is_approximate);

    // FM's uninitialized 1900-01-01 sentinel date must be ignored instead of yielding negative ages.
    let mut sentinel = data();
    sentinel.game_date = Some("1900-01-01".to_string());
    s.write_scan(&sentinel).unwrap();
    let (date, approx) = s.reference_date().unwrap();
    assert!(approx);
    assert_eq!(date, real_today);
}

// ---- profiles and summary

#[test]
fn profiles() {
    let s = store();
    let p = s.player_profile(1).unwrap().unwrap();
    assert_eq!((p.person.name.as_str(), p.person.age, p.person.kind.as_str()), ("Erling Haaland", Some(29), "player"));
    assert_eq!(p.person.birth_date.as_deref(), Some("2000-07-21"));
    assert_eq!((p.person.nation.as_deref(), p.person.nation_code.as_deref()), (Some("Norway"), Some("NOR")));
    assert!(p.person.name_is_unique && !p.person.is_female);
    assert_eq!((p.ca, p.pa, p.height_cm, p.best_position.as_deref()), (194, 195, Some(185), Some("ST")));
    assert_eq!(p.value, Some(1_000_000));
    // international record and traits (schema version 24)
    assert_eq!((p.person.intl_caps, p.person.intl_goals), (Some(12), Some(4)));
    assert_eq!((p.person.youth_caps, p.person.youth_goals), (Some(9), Some(2)));
    assert_eq!(p.traits, vec!["comes_deep_to_get_ball".to_string()]);
    let c = p.person.contract.as_ref().unwrap();
    assert_eq!((c.club.as_deref(), c.division.as_deref(), c.wage, c.transfer_listed), (Some("Manchester City"), Some("Premier League"), Some(5000), true));
    // attributes in the layout's order; positions best first
    assert_eq!(p.attributes.iter().map(|a| (a.name.as_str(), a.value)).collect::<Vec<_>>(), vec![("pace", 19), ("finishing", 20)]);
    assert_eq!(p.positions.iter().map(|a| (a.name.as_str(), a.value)).collect::<Vec<_>>(), vec![("ST", 20), ("GK", 0)]);
    assert_eq!(p.person.personality.len(), 8);
    assert_eq!((p.person.personality[0].name.as_str(), p.person.personality[0].value), ("adaptability", 16));
    assert_eq!(p.person.personality[7].name, "controversy");

    // names shared by two people are flagged
    assert!(!s.player_profile(3).unwrap().unwrap().person.name_is_unique);
    // a person with no contract
    assert_eq!(s.player_profile(3).unwrap().unwrap().person.contract, None);

    let st = s.staff_profile(10).unwrap().unwrap();
    assert_eq!((st.person.name.as_str(), st.person.age, st.ca, st.preferred_job), ("James Sharman", Some(34), 180, Some(4)));
    assert_eq!(st.attributes.iter().map(|a| (a.name.as_str(), a.value)).collect::<Vec<_>>(), vec![("coaching_attacking", 10)]);
    assert_eq!(st.person.contract.unwrap().job_type, Some(14));
    assert_eq!(st.person.personality.len(), 0, "staff in this data have no personality");

    // the wrong kind, and nobody
    assert!(s.player_profile(10).unwrap().is_none());
    assert!(s.staff_profile(1).unwrap().is_none());
    assert!(s.player_profile(999).unwrap().is_none());
    assert!(s.staff_profile(999).unwrap().is_none());
}

#[test]
fn club_profiles() {
    let s = store();
    let c = s.club_profile(100).unwrap().unwrap();
    assert_eq!((c.club.name.as_str(), c.club.first_team_players), ("Manchester City", 2));
    assert_eq!(c.teams.iter().map(|t| (t.team_type, t.division.as_deref())).collect::<Vec<_>>(), vec![(0, Some("Premier League")), (3, None)]);
    // everyone with a contract at the club, best first (first team and reserves)
    assert_eq!((c.players_total, c.players.iter().map(|p| p.name.as_str()).collect::<Vec<_>>()), (3, vec!["Erling Haaland", "Olivia Smith", "john smith"]));
    // each team's player count, and each player's team, agree: 2 in the first team, 1 in the reserves
    assert_eq!(c.teams.iter().map(|t| t.players).collect::<Vec<_>>(), vec![2, 1]);
    let placed = |uid: u32| c.squads.iter().any(|s| s.uid == uid);
    assert!(c.players.iter().all(|p| placed(p.uid)), "every player's team is given");
    assert!(c.staff.iter().all(|s| placed(s.uid)), "and every staff member's");
    assert_eq!(c.squads.len(), c.players.len() + c.staff.len());
    let team_of = |name: &str| {
        let uid = c.players.iter().find(|p| p.name == name).unwrap().uid;
        let id = c.squads.iter().find(|s| s.uid == uid).unwrap().team_id;
        c.teams.iter().find(|t| t.team_id == id).unwrap().team_type
    };
    assert_eq!(c.teams.iter().map(|t| t.players).sum::<i64>(), c.players_total);
    assert_eq!(team_of("Erling Haaland"), 0);
    assert_eq!((c.staff_total, c.staff[0].name.as_str()), (1, "James Sharman"));
    assert!(s.club_profile(999).unwrap().is_none());
}

#[test]
fn searching_for_people() {
    let s = store();
    let hits = |text: &str| s.search_people(text, 50).unwrap();
    let names = |h: &[fm_store::PersonHit]| h.iter().map(|p| p.name.clone()).collect::<Vec<_>>();

    // by name: players and staff, the best known (world reputation) first, then by potential ability
    assert_eq!(names(&hits("smith")), vec!["John Smith", "Olivia Smith", "john smith"]);
    assert_eq!(names(&hits("SHARMAN")), vec!["James Sharman"]);
    // "an" is in Kylian, Haaland, Sharman and Francesco; best ability first, players and staff mixed
    assert_eq!(names(&hits("an")), vec!["Kylian Mbappé", "Erling Haaland", "James Sharman", "Francesco Mazzocchetti"]);

    // a closer name beats a better player: "ma" starts a word in "Mazzocchetti" but is only inside "Sharman"; a surname counts as much as a first name
    assert_eq!(names(&hits("ma")), vec!["Francesco Mazzocchetti", "James Sharman"]);
    // players only leaves staff out before the limit applies
    assert!(s.search_players("sharman", 50).unwrap().is_empty());
    assert!(s.search_players("ma", 50).unwrap().iter().all(|p| p.name != "James Sharman"));
    assert_eq!(s.search_players("smith", 50).unwrap().len(), 3);
    // staff only leaves players out, and carries the job
    let staff = s.search_staff("sharman", 50).unwrap();
    assert_eq!(names(&staff), vec!["James Sharman"]);
    assert!(staff[0].job_type.is_some());
    assert!(s.search_staff("haaland", 50).unwrap().is_empty());

    // by the id FM shows on a profile; an id match comes first
    let by_id = hits("10");
    assert_eq!((by_id[0].uid, by_id[0].name.as_str(), by_id[0].kind.as_str()), (10, "James Sharman", "staff"));
    assert_eq!(hits("2")[0].uid, 2, "the id match is first even though 2 is also a short name text");
    assert_eq!(hits("999").len(), 0);

    // what a result row carries
    let h = &hits("haaland")[0];
    assert_eq!((h.uid, h.age, h.club.as_deref(), h.ca, h.is_female), (1, Some(29), Some("Manchester City"), 194, false));
    let w = hits("olivia");
    assert!(w[0].is_female);

    // too short, empty, and wildcard characters are literal
    assert!(hits("").is_empty() && hits("a").is_empty() && hits("  ").is_empty());
    assert!(hits("%%").is_empty() && hits("__").is_empty());
    assert_eq!(s.search_people("smith", 2).unwrap().len(), 2, "the limit applies");
}

#[test]
fn searching_for_clubs_and_nations() {
    let s = store();
    let places = |t: &str| s.search_places(t, 3, 3).unwrap().into_iter().map(|p| format!("{}:{}", p.kind, p.name)).collect::<Vec<_>>();
    assert_eq!(places("manchester"), vec!["club:Manchester City"]);
    assert_eq!(places("CITY"), vec!["club:Manchester City"], "a later word counts, and case is ignored");
    assert_eq!(places("nor"), vec!["nation:Norway"]);
    assert_eq!(places("real"), vec!["club:Real Madrid C.F."]);
    assert!(places("m").is_empty(), "two characters at least");
    assert_eq!(places("drid"), vec!["club:Real Madrid C.F."], "a club's name is matched anywhere");
    assert_eq!(places("100"), vec!["club:Manchester City"], "a club's id finds it, and no nation");
    assert!(places("zzz").is_empty());
    assert!(places("%%").is_empty(), "wildcards are literal");
    // a club carries its id (to open its profile) and whether it is a women's club; a nation has no gender
    let city = &s.search_places("manchester", 3, 3).unwrap()[0];
    assert_eq!((city.uid, city.is_female), (100, Some(false)));
    assert_eq!(s.search_places("nor", 3, 3).unwrap()[0].is_female, None);
    // what a club row carries besides its name
    assert!(city.division.is_some(), "the first team's division");
}

#[test]
fn the_summary() {
    let s = store();
    let m = s.summary().unwrap();
    assert_eq!(m.schema_version, fm_store::SCHEMA_VERSION);
    assert_eq!((m.people, m.players, m.staff, m.clubs, m.teams, m.scans), (8, 6, 2, 2, 3, 1));
    assert_eq!(m.history_rows, 8);
    let scan = m.latest_scan.unwrap();
    assert_eq!((scan.manager_name.as_str(), scan.game.as_str(), scan.layout_id.as_str()), ("G Infamous", "FM27", "fm27-27.0"));
    assert_eq!((scan.game_date.as_deref(), scan.my_club.as_deref(), scan.layout_verified), (Some("2030-06-21"), Some("Manchester City"), true));
    assert_eq!((m.reference_date.as_str(), m.age_is_approximate), ("2030-06-21", false));
    assert_eq!(scan.my_club_uid, Some(100));
    // the club's first-team league, for the top bar's club chip, and the same scan without the counts
    assert!(scan.my_club_league.is_some(), "Manchester City's first team plays in a league");
    assert_eq!(s.latest_scan().unwrap(), Some(scan.clone()));

    // the "My team" filter: everyone under contract at the manager’s club, every team of it (john smith is in the reserves)
    let mine = s.list_players(&q(vec![f("club_uid", Op::Eq, num(i64::from(scan.my_club_uid.unwrap())))])).unwrap();
    assert_eq!(names(&mine), vec!["Erling Haaland", "Olivia Smith", "john smith"]);

    let empty = Store::open_in_memory().unwrap().summary().unwrap();
    assert_eq!((empty.latest_scan, empty.players, empty.scans), (None, 0, 0));
    assert_eq!(Store::open_in_memory().unwrap().latest_scan().unwrap(), None);
}

// ---- user data

/// (id, name, players, staff, gone) of each shortlist: the default first, then oldest first.
fn lists(s: &Store) -> Vec<(i64, String, i64, i64, i64)> {
    s.shortlists().unwrap().into_iter().map(|l| (l.id, l.name, l.players, l.staff, l.gone)).collect()
}

/// The id of the save's default list.
fn default_id(s: &Store) -> i64 {
    let d: Vec<i64> = s.shortlists().unwrap().into_iter().filter(|l| l.is_default).map(|l| l.id).collect();
    assert_eq!(d.len(), 1, "exactly one default list");
    d[0]
}

#[test]
fn shortlists_are_named_per_save_and_survive_rescans() {
    let mut s = Store::open_in_memory().unwrap();
    assert!(invalid(s.shortlist_set(1, None, true)).contains("no scan"), "nothing to attach it to yet");
    assert!(s.shortlists().unwrap().is_empty());
    s.write_scan(&data()).unwrap();

    // every save has a default list from its first scan, called "Shortlist"; the star with no list named adds to it
    let default = default_id(&s);
    assert_eq!(lists(&s), vec![(default, "Shortlist".into(), 0, 0, 0)]);
    assert_eq!(s.shortlist_set(2, None, true).unwrap(), default);
    assert_eq!(s.shortlist_set(2, None, true).unwrap(), default, "adding again changes nothing");
    assert_eq!(lists(&s)[0].2, 1);
    // a rescan does not make another
    s.write_scan(&data()).unwrap();
    assert_eq!(lists(&s), vec![(default, "Shortlist".into(), 1, 0, 0)]);

    // named lists: trimmed, unique per save ignoring case, at most 60 characters
    let jan = s.shortlist_create("  January targets ").unwrap();
    assert!(invalid(s.shortlist_create("january TARGETS")).contains("already"));
    assert!(invalid(s.shortlist_create("   ")).contains("name"));
    assert!(invalid(s.shortlist_create(&"x".repeat(61))).contains("60"));
    s.shortlist_set(2, Some(jan), true).unwrap();
    s.shortlist_set(5, Some(jan), true).unwrap();
    s.shortlist_set(10, Some(jan), true).unwrap(); // staff too
    s.shortlist_set(20, Some(jan), true).unwrap(); // a player-coach counts as a player
    assert!(invalid(s.shortlist_set(999, Some(jan), true)).contains("nobody"));
    assert!(invalid(s.shortlist_set(1, Some(9999), true)).contains("no list"));
    assert_eq!(lists(&s), vec![(default, "Shortlist".into(), 1, 0, 0), (jan, "January targets".into(), 3, 1, 0)]);

    // the star keeps adding to the default list
    assert_eq!(s.shortlist_set(1, None, true).unwrap(), default);
    assert_eq!(s.person_lists(2).unwrap().lists, vec![default, jan]);
    assert_eq!(s.person_lists(3).unwrap(), fm_store::PersonLists::default());

    // rename: the same rules; to its own name in another case is fine
    s.shortlist_rename(jan, "Winter window").unwrap();
    s.shortlist_rename(jan, "WINTER window").unwrap();
    assert!(invalid(s.shortlist_rename(jan, "shortlist")).contains("already"));
    assert!(invalid(s.shortlist_rename(9999, "x")).contains("no list"));
    assert_eq!(lists(&s)[1].1, "WINTER window");

    // off one list, off every list
    s.shortlist_set(2, Some(jan), false).unwrap();
    s.shortlist_set(2, Some(jan), false).unwrap(); // already off: no error
    assert_eq!(s.person_lists(2).unwrap().lists, vec![default]);
    assert_eq!(s.shortlist_clear(5).unwrap(), 1);
    assert_eq!(s.shortlist_clear(5).unwrap(), 0);

    // notes: one per person, whichever lists; trailing space dropped; empty removes it
    s.note_set(2, "Left foot weak  \n").unwrap();
    assert_eq!(s.person_lists(2).unwrap().note.as_deref(), Some("Left foot weak"));
    s.note_set(3, "not on a list, still fine").unwrap();
    assert_eq!(s.person_lists(3).unwrap().note.as_deref(), Some("not on a list, still fine"));
    s.note_set(3, "  ").unwrap();
    assert_eq!(s.person_lists(3).unwrap().note, None);
    assert!(invalid(s.note_set(2, &"x".repeat(2001))).contains("2000"));
    assert!(invalid(s.note_set(999, "who?")).contains("nobody"));

    // a rescan replaces people but not lists or notes; someone who left the game counts as gone
    let mut next = data();
    next.people.retain(|p| p.uid != 1);
    for t in &mut next.national_teams { t.squad.retain(|&u| u != 1); t.staff.retain(|s| s.person_uid != 1) } // he left every squad and job too
    s.write_scan(&next).unwrap();
    assert_eq!(lists(&s), vec![(default, "Shortlist".into(), 1, 0, 1), (jan, "WINTER window".into(), 1, 1, 0)]);
    assert_eq!(s.person_lists(2).unwrap().note.as_deref(), Some("Left foot weak"));

    // the default list cannot be deleted, but it can be renamed
    assert!(invalid(s.shortlist_delete(default)).contains("default"));
    s.shortlist_rename(default, "Targets").unwrap();
    assert_eq!(lists(&s)[0].1, "Targets");

    // another list can become the default: the star then adds to it, and the old default is an ordinary list
    s.shortlist_set_default(jan).unwrap();
    s.shortlist_set_default(jan).unwrap(); // again: nothing changes
    assert_eq!(default_id(&s), jan);
    assert_eq!(lists(&s).iter().map(|l| l.0).collect::<Vec<_>>(), vec![jan, default], "the default is listed first");
    assert_eq!(s.shortlist_set(3, None, true).unwrap(), jan);
    assert_eq!(s.shortlist_set(3, None, false).unwrap(), jan, "and takes people off the default");
    assert!(invalid(s.shortlist_set_default(9999)).contains("no list"));
    assert!(invalid(s.shortlist_delete(jan)).contains("default"));

    // deleting a list deletes its entries, not the notes
    assert!(s.shortlist_delete(default).unwrap());
    assert!(!s.shortlist_delete(default).unwrap());
    assert_eq!(s.person_lists(2).unwrap(), fm_store::PersonLists { lists: vec![], note: Some("Left foot weak".into()) });
    assert_eq!(lists(&s), vec![(jan, "WINTER window".into(), 1, 1, 0)]);

    // another save has its own default list, lists and notes, and cannot touch this one's
    let mut other = data();
    other.manager_name = "Someone Else".into();
    s.write_scan(&other).unwrap();
    let theirs = default_id(&s);
    assert_ne!(theirs, jan);
    assert_eq!(lists(&s), vec![(theirs, "Shortlist".into(), 0, 0, 0)]);
    assert_eq!(s.person_lists(2).unwrap(), fm_store::PersonLists::default());
    assert!(invalid(s.shortlist_set(2, Some(jan), true)).contains("no list"));
    assert!(invalid(s.shortlist_rename(jan, "mine")).contains("no list"));
    assert!(invalid(s.shortlist_set_default(jan)).contains("no list"));
    assert!(!s.shortlist_delete(jan).unwrap());
    assert!(s.shortlist_create("January").is_ok(), "the name is free in this save");
}

#[test]
fn lists_filter_sort_and_show_shortlists_and_notes() {
    let s = store();
    let jan = s.shortlist_create("January").unwrap();
    let gk = s.shortlist_create("Goalkeepers").unwrap();
    for uid in [2, 5, 10] {
        s.shortlist_set(uid, Some(jan), true).unwrap();
    }
    s.shortlist_set(4, Some(gk), true).unwrap();
    s.note_set(5, "Ask about a loan").unwrap();
    s.note_set(1, "Too expensive").unwrap();
    let entries: Vec<(u32, i64)> = s.shortlist_entries().unwrap().into_iter().map(|e| (e.uid, e.list)).collect();
    assert_eq!(entries, vec![(2, jan), (5, jan), (10, jan), (4, gk)]);
    let yes = Value::Bool(true);
    let no = Value::Bool(false);

    // on any list, on one list, not on a list; the count agrees
    let any = s.list_players(&q(vec![f("shortlisted", Op::Eq, yes.clone())])).unwrap();
    assert_eq!((names(&any), any.total), (vec!["Kylian Mbappé", "Olivia Smith", "john smith"], 3));
    let one = s.list_players(&q(vec![f(&format!("list.{jan}"), Op::Eq, yes.clone())])).unwrap();
    assert_eq!((names(&one), one.total), (vec!["Kylian Mbappé", "Olivia Smith"], 2));
    let not = s.list_players(&q(vec![f(&format!("list.{jan}"), Op::Ne, yes.clone())])).unwrap();
    assert_eq!(not.total, 4);
    assert_eq!(s.list_players(&q(vec![f("shortlisted", Op::Eq, no)])).unwrap().total, 3);
    let staff = s.list_staff(&q(vec![f(&format!("list.{jan}"), Op::Eq, yes.clone())])).unwrap();
    assert_eq!((staff.rows.len(), staff.rows[0].name.as_str()), (1, "James Sharman"));
    // a list that no longer exists has nobody on it (a saved view can outlive its list)
    assert_eq!(s.list_players(&q(vec![f("list.9999", Op::Eq, yes.clone())])).unwrap().total, 0);
    // with other filters
    let young = s.list_players(&q(vec![f("shortlisted", Op::Eq, yes.clone()), f("age", Op::Lte, num(21))])).unwrap();
    assert_eq!(names(&young), vec!["john smith"]);

    // notes: a filter, and a sort (no note last)
    let note = s.list_players(&q(vec![f("note", Op::Contains, txt("loan"))])).unwrap();
    assert_eq!(names(&note), vec!["Olivia Smith"]);
    let by_note = s.list_players(&sorted(vec![], "note", false)).unwrap();
    assert_eq!(names(&by_note)[..2], ["Olivia Smith", "Erling Haaland"]);

    // columns: the list flags and the note come back in `extra`; a sort by a list puts its people first
    let cols = Query {
        columns: vec!["shortlisted".into(), format!("list.{gk}"), "note".into()],
        ..sorted(vec![], &format!("list.{gk}"), true)
    };
    let page = s.list_players(&cols).unwrap();
    assert_eq!(page.rows[0].name, "john smith");
    let row = |uid: u32| page.rows.iter().find(|r| r.uid == uid).unwrap();
    assert_eq!(row(5).extra.get("shortlisted"), Some(&yes));
    assert_eq!(row(5).extra.get(&format!("list.{gk}")), Some(&Value::Bool(false)));
    assert_eq!(row(5).extra.get("note"), Some(&txt("Ask about a loan")));
    assert_eq!(row(3).extra.get("shortlisted"), Some(&Value::Bool(false)));
    assert_eq!(row(3).extra.get("note"), None);

    // the catalogue offers them for players and staff, named, not for clubs
    let cat = s.field_catalogue(Subject::Player).unwrap();
    let lists: Vec<(&str, &str)> =
        cat.iter().filter(|d| d.group.starts_with("Shortlist")).map(|d| (d.key.as_str(), d.label.as_str())).collect();
    let def = default_id(&s);
    assert_eq!(
        lists,
        vec![
            ("note", "Note"),
            ("shortlisted", "On a shortlist"),
            ("added", "Added"),
            (format!("list.{def}").as_str(), "Shortlist"),
            (format!("list.{jan}").as_str(), "January"),
            (format!("list.{gk}").as_str(), "Goalkeepers"),
        ]
    );
    assert!(s.field_catalogue(Subject::Club).unwrap().iter().all(|d| !d.group.starts_with("Shortlist")));

    // refused: clubs, a bad list name, an operator a yes/no field does not take, a value that is not yes/no
    assert!(invalid(s.list_clubs(&q(vec![f("shortlisted", Op::Eq, yes.clone())]))).contains("clubs"));
    for bad in ["list.x", "list.-1", "list.0", "list.1; DROP TABLE player", "list.+1", "list."] {
        assert!(invalid(s.list_players(&q(vec![f(bad, Op::Eq, yes.clone())]))).contains("number"), "{bad}");
    }
    assert!(invalid(s.list_players(&q(vec![f("shortlisted", Op::Gte, yes.clone())]))).contains("not supported"));
    assert!(invalid(s.list_players(&q(vec![f("shortlisted", Op::Eq, num(1))]))).contains("true or false"));
}

#[test]
fn a_version_8_shortlist_moves_into_a_list_called_shortlist() {
    let db = TempDb::new("migrate-shortlist");
    {
        let mut s = Store::open(&db.0).unwrap();
        s.write_scan(&data()).unwrap();
        // back to version 8, with the old single shortlist holding two people, one with a note
        s.connection().execute_batch(UNDO_9).unwrap();
        s.connection()
            .execute_batch(
                "INSERT INTO shortlist (save_id, person_uid, note) SELECT save_id, 2, 'watch' FROM save;
                 INSERT INTO shortlist (save_id, person_uid, note) SELECT save_id, 5, NULL FROM save;",
            )
            .unwrap();
    }
    let s = Store::open(&db.0).unwrap();
    assert_eq!(count(&s, "SELECT version FROM schema_version"), fm_store::SCHEMA_VERSION);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM sqlite_master WHERE name = 'shortlist'"), 0);
    let l = s.shortlists().unwrap();
    assert_eq!((l.len(), l[0].name.as_str(), l[0].players, l[0].is_default), (1, "Shortlist", 2, true));
    assert_eq!(s.person_lists(2).unwrap().note.as_deref(), Some("watch"));
    assert_eq!(s.person_lists(5).unwrap().note, None);
}

#[test]
fn presets_round_trip_and_must_be_runnable() {
    let s = store();
    let def = PresetDef {
        filters: vec![f("attr.pace", Op::Gte, num(15)), f("club", Op::Eq, txt("Manchester City"))],
        sort: Some(Sort { field: "ca".into(), desc: true }),
        columns: vec![],
        then_by: vec![],
    };
    let id = s.preset_save("Fast City players", Subject::Player, &def).unwrap();
    s.preset_save("Cheap staff", Subject::Staff, &PresetDef { filters: vec![f("wage", Op::Lte, num(100))], sort: None, columns: vec![], then_by: vec![] }).unwrap();
    assert_eq!(s.presets(None).unwrap().len(), 2);
    let players = s.presets(Some(Subject::Player)).unwrap();
    assert_eq!(players.len(), 1);
    assert_eq!((players[0].id, players[0].name.as_str(), &players[0].def), (id, "Fast City players", &def));

    // a loaded preset runs as the query it was saved from
    let q = Query { filters: players[0].def.filters.clone(), sort: players[0].def.sort.clone(), ..Query::default() };
    assert_eq!(names(&s.list_players(&q).unwrap()), vec!["Erling Haaland", "Olivia Smith"]);

    // saving under the same name replaces it
    let id2 = s.preset_save("fast city players", Subject::Player, &PresetDef { filters: vec![], sort: None, columns: vec![], then_by: vec![] }).unwrap();
    assert_eq!(s.presets(None).unwrap().len(), 3, "names are case-sensitive keys; this is a new preset");
    s.preset_save("Fast City players", Subject::Player, &PresetDef { filters: vec![], sort: None, columns: vec![], then_by: vec![] }).unwrap();
    assert_eq!(s.presets(Some(Subject::Player)).unwrap().iter().find(|p| p.id == id).unwrap().def.filters.len(), 0);

    // an unrunnable definition is refused and not saved
    let before = s.presets(None).unwrap().len();
    let bad = PresetDef { filters: vec![f("nope", Op::Eq, num(1))], sort: None, columns: vec![], then_by: vec![] };
    assert!(invalid(s.preset_save("Broken", Subject::Player, &bad)).contains("unknown field"));
    assert!(invalid(s.preset_save("  ", Subject::Player, &def)).contains("name"));
    // a name another list uses is refused (it would replace that list's view)
    assert!(invalid(s.preset_save("Cheap staff", Subject::Player, &def)).contains("Staff list already has"));
    assert_eq!(s.presets(None).unwrap().len(), before);

    assert!(s.preset_delete(id2).unwrap());
    assert!(!s.preset_delete(id2).unwrap());
}

#[test]
fn a_club_view_saves_with_every_club_column() {
    let s = store();
    // the Clubs table's standard columns (app/src/lib/clubColumns.ts) and the two other fields it can show
    let columns: Vec<String> = [
        "name", "nation", "division", "reputation", "reputation_level", "first_team_players", "first_team_avg_ca",
        "first_team_avg_pa", "first_team_avg_age", "head_coach", "captain", "professional_status", "balance",
        "training_facilities", "youth_facilities", "academy_coaching", "youth_recruitment", "short_name", "female",
    ]
    .map(String::from)
    .to_vec();
    let def = PresetDef { filters: vec![], sort: Some(Sort { field: "reputation".into(), desc: true }), columns: columns.clone(), then_by: vec![] };
    s.preset_save("Every club column", Subject::Club, &def).unwrap();
    assert_eq!(s.presets(Some(Subject::Club)).unwrap()[0].def.columns, columns);

    // a field outside the standard columns comes back in the row's extra values
    let q = Query { columns: vec!["short_name".into()], ..Query::default() };
    let rows = s.list_clubs(&q).unwrap().rows;
    assert!(rows.iter().any(|r| r.short_name.is_some()), "the test data has a club with a short name");
    for r in &rows {
        assert_eq!(r.extra.get("short_name").is_some(), r.short_name.is_some(), "{}", r.name);
    }
}

#[test]
fn settings() {
    let s = store();
    assert_eq!(s.setting_get("currency").unwrap(), None);
    s.setting_set("currency", "EUR").unwrap();
    s.setting_set("rate.EUR", "1.13").unwrap();
    s.setting_set("currency", "USD").unwrap();
    assert_eq!(s.setting_get("currency").unwrap().as_deref(), Some("USD"));
    assert_eq!(s.setting_get("rate.EUR").unwrap().as_deref(), Some("1.13"));
    assert!(invalid(s.setting_set(" ", "x")).contains("key"));
}

#[test]
fn listed_for_loan_is_stored_filtered_and_shown() {
    let mut d = data();
    // Mbappé (uid 2) is listed for loan; nobody else is
    let mbappe = d.people.iter_mut().find(|p| p.uid == 2).unwrap();
    mbappe.contract.as_mut().unwrap().listed_for_loan = true;
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();

    let t = |fl: Filter| s.list_players(&q(vec![fl])).unwrap();
    assert_eq!(names(&t(f("listed_for_loan", Op::Eq, Value::Bool(true)))), vec!["Kylian Mbappé"]);
    // false includes people with no contract (not NULL)
    assert_eq!(t(f("listed_for_loan", Op::Eq, Value::Bool(false))).total, 5);
    // it is a separate flag from transfer listing
    let listed = t(f("transfer_listed", Op::Eq, Value::Bool(true)));
    assert!(!names(&listed).contains(&"Kylian Mbappé"));

    let profile = s.player_profile(2).unwrap().unwrap();
    assert!(profile.person.contract.unwrap().listed_for_loan);
    assert!(!s.player_profile(1).unwrap().unwrap().person.contract.unwrap().listed_for_loan);

    let catalogue = s.field_catalogue(fm_store::Subject::Player).unwrap();
    let field = catalogue.iter().find(|c| c.key == "listed_for_loan").expect("in the catalogue");
    assert_eq!((field.group.as_str(), field.kind), ("Contract", fm_store::FieldKind::Bool));
}

#[test]
fn upgrading_a_version_4_database_adds_the_loan_column_as_false() {
    let db = TempDb::new("migrate-loan");
    {
        let mut s = Store::open(&db.0).unwrap();
        s.write_scan(&data()).unwrap();
        s.connection().execute_batch(UNDO_9).unwrap();
        // the file as version 4 left it: no such column
        s.connection()
            .execute_batch(
                "ALTER TABLE club DROP COLUMN is_women; ALTER TABLE contract DROP COLUMN listed_for_loan;
                 ALTER TABLE club DROP COLUMN first_team_avg_pa; ALTER TABLE club DROP COLUMN first_team_avg_age;
                 ALTER TABLE club DROP COLUMN head_coach_uid; ALTER TABLE club DROP COLUMN league_nation_uid;
                 ALTER TABLE club DROP COLUMN professional_status; ALTER TABLE club DROP COLUMN academy_coaching;
                 ALTER TABLE club DROP COLUMN youth_recruitment; ALTER TABLE team DROP COLUMN captain_uid;
                 ALTER TABLE team DROP COLUMN vice_captain_uid; ALTER TABLE club DROP COLUMN reputation_level;
                 ALTER TABLE competition DROP COLUMN reputation; DROP TABLE IF EXISTS player_season_stats; UPDATE schema_version SET version = 4;",
            )
            .unwrap();
    }
    let s = Store::open(&db.0).unwrap();
    assert_eq!(count(&s, "SELECT version FROM schema_version"), fm_store::SCHEMA_VERSION);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM contract WHERE listed_for_loan = 0"), count(&s, "SELECT COUNT(*) FROM contract"));
    assert_eq!(s.list_players(&q(vec![f("listed_for_loan", Op::Eq, Value::Bool(true))])).unwrap().total, 0);
}

#[test]
fn listing_combines_the_transfer_and_loan_flags_into_one_field() {
    let mut d = data();
    // Haaland (1) is transfer listed in the test data. Make Mbappé (2) loan listed, Olivia Smith (5) both.
    d.people.iter_mut().find(|p| p.uid == 2).unwrap().contract.as_mut().unwrap().listed_for_loan = true;
    {
        let c = d.people.iter_mut().find(|p| p.uid == 5).unwrap().contract.as_mut().unwrap();
        c.listed_for_loan = true;
        c.transfer_listed = true;
    }
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();
    let list = |vals: &[&str]| {
        let v = Value::List(vals.iter().map(|x| txt(x)).collect());
        names(&s.list_players(&q(vec![f("listing", Op::In, v)])).unwrap()).into_iter().map(String::from).collect::<Vec<_>>()
    };
    let transfer = |p: &str| s.list_players(&q(vec![f("transfer_listed", Op::Eq, Value::Bool(true))])).unwrap().rows.iter().any(|r| r.name == p);
    assert!(transfer("Erling Haaland") && transfer("Olivia Smith"));

    assert_eq!(list(&["transfer"]), vec!["Erling Haaland"]);
    assert_eq!(list(&["loan"]), vec!["Kylian Mbappé"]);
    assert_eq!(list(&["both"]), vec!["Olivia Smith"]);
    // "listed for transfer" is the transfer flag whether or not the loan flag is also set
    assert_eq!(list(&["transfer", "both"]), vec!["Erling Haaland", "Olivia Smith"]);
    assert_eq!(list(&["loan", "both"]), vec!["Kylian Mbappé", "Olivia Smith"]);
    assert_eq!(list(&["transfer", "loan", "both"]).len(), 3);
    // not listed: everyone else, including people with no contract at all
    assert_eq!(list(&["none"]).len(), 3);
    assert_eq!(list(&["none", "transfer", "loan", "both"]).len(), 6);
    // values are case-insensitive like other text fields
    assert_eq!(list(&["LOAN"]), vec!["Kylian Mbappé"]);

    let cat = s.field_catalogue(fm_store::Subject::Player).unwrap();
    let field = cat.iter().find(|c| c.key == "listing").expect("in the catalogue");
    assert_eq!((field.label.as_str(), field.kind), ("Listed for", fm_store::FieldKind::Text));
}

#[test]
fn extra_columns_come_back_with_each_row() {
    let s = store();
    let cols = |keys: &[&str]| keys.iter().map(|k| k.to_string()).collect::<Vec<_>>();
    let page = s
        .list_players(&Query {
            columns: cols(&["attr.pace", "attr.finishing", "pos.ST", "personality.adaptability", "height", "transfer_listed", "club", "age", "expires"]),
            ..Query::default()
        })
        .unwrap();
    let row = |name: &str| page.rows.iter().find(|r| r.name == name).unwrap();
    let h = &row("Erling Haaland").extra;
    assert_eq!(h["attr.pace"], num(19));
    assert_eq!(h["attr.finishing"], num(20));
    assert_eq!(h["pos.ST"], num(20));
    assert_eq!(h["personality.adaptability"], num(16));
    assert_eq!(h["transfer_listed"], Value::Bool(true));
    assert_eq!(h["club"], txt("Manchester City"));
    assert_eq!(h["age"], num(29));
    assert_eq!(h["expires"], txt("2031-06-30"));
    // NULL is left out: John Smith (3) has no contract
    let j = &row("John Smith").extra;
    assert!(!j.contains_key("club") && !j.contains_key("expires"));
    assert_eq!(j["transfer_listed"], Value::Bool(false));
    // every row gets the attributes, whatever page it is on
    assert!(page.rows.iter().all(|r| r.extra.contains_key("attr.pace") && r.extra.contains_key("pos.ST")));

    // no columns asked for: no extras; the fixed fields are unchanged
    let plain = s.list_players(&Query::default()).unwrap();
    assert!(plain.rows.iter().all(|r| r.extra.is_empty()));
    assert_eq!(names(&plain), names(&page));

    // filters, sort and paging pick the rows; the extras follow them
    let one = s
        .list_players(&Query { columns: cols(&["attr.pace"]), sort: Some(Sort { field: "attr.pace".into(), desc: false }), limit: 1, ..Query::default() })
        .unwrap();
    assert_eq!((one.rows[0].name.as_str(), &one.rows[0].extra["attr.pace"]), ("John Smith", &num(10)));

    // repeats are dropped; staff and clubs take their own fields
    let st = s.list_staff(&Query { columns: cols(&["attr.coaching_attacking", "attr.coaching_attacking", "world_reputation"]), ..Query::default() }).unwrap();
    assert_eq!(st.rows[0].extra["attr.coaching_attacking"], num(10));
    let cl = s.list_clubs(&Query { columns: cols(&["short_name", "reputation"]), ..Query::default() }).unwrap();
    assert_eq!(cl.rows[0].extra["short_name"], txt("Man City"));
    assert_eq!(cl.rows[0].extra["reputation"], num(9277));
}

#[test]
fn unknown_extra_columns_are_refused() {
    let s = store();
    let with = |keys: Vec<&str>| Query { columns: keys.into_iter().map(String::from).collect(), ..Query::default() };
    assert!(invalid(s.list_players(&with(vec!["attr.nope"]))).contains("unknown attribute"));
    assert!(invalid(s.list_players(&with(vec!["pos.XX"]))).contains("unknown position"));
    assert!(invalid(s.list_players(&with(vec!["pe.display_name; DROP TABLE person"]))).contains("unknown field"));
    assert!(invalid(s.list_clubs(&with(vec!["attr.pace"]))).contains("no attributes"));
    assert!(invalid(s.list_staff(&with(vec!["pos.ST"]))).contains("no positions"));
    let many: Vec<String> = (0..=fm_store::MAX_COLUMNS).map(|_| "ca".to_string()).collect();
    assert!(invalid(s.list_players(&Query { columns: many, ..Query::default() })).contains("columns"));
}

#[test]
fn a_saved_view_keeps_its_columns_in_order() {
    let s = store();
    let cols: Vec<String> = ["name", "club", "attr.pace", "pos.ST", "ca"].iter().map(|k| k.to_string()).collect();
    let def = PresetDef { filters: vec![f("ca", Op::Gte, num(100))], sort: Some(Sort { field: "attr.pace".into(), desc: true }), columns: cols.clone(), then_by: vec![] };
    let id = s.preset_save("Fast strikers", Subject::Player, &def).unwrap();
    let loaded = s.presets(Some(Subject::Player)).unwrap();
    assert_eq!((loaded[0].id, &loaded[0].def.columns), (id, &cols));

    // the columns must be ones a list can return: an unknown one is refused and nothing is saved
    let bad = PresetDef { filters: vec![], sort: None, columns: vec!["attr.nope".into()], then_by: vec![] };
    assert!(invalid(s.preset_save("Broken", Subject::Player, &bad)).contains("unknown attribute"));
    assert_eq!(s.presets(None).unwrap().len(), 1);
    // and a list has no attributes for clubs
    let for_clubs = PresetDef { filters: vec![], sort: None, columns: vec!["attr.pace".into()], then_by: vec![] };
    assert!(invalid(s.preset_save("Clubs", Subject::Club, &for_clubs)).contains("no attributes"));
}

#[test]
fn a_preset_saved_before_views_had_columns_still_loads() {
    let s = store();
    // the JSON an older version wrote: filters and sort only
    s.preset_save("Old", Subject::Player, &PresetDef { filters: vec![], sort: None, columns: vec![], then_by: vec![] }).unwrap();
    let old = r#"{"filters":[{"field":"ca","op":"gte","value":100}],"sort":null}"#;
    s.connection().execute("UPDATE filter_preset SET definition = ?1 WHERE name = 'Old'", [old]).unwrap();
    let loaded = s.presets(Some(Subject::Player)).unwrap();
    assert_eq!(loaded[0].def.filters.len(), 1);
    assert!(loaded[0].def.columns.is_empty());
}

// ---- sorting by several columns

fn multi(sort: (&str, bool), then: &[(&str, bool)]) -> Query {
    Query {
        sort: Some(Sort { field: sort.0.into(), desc: sort.1 }),
        then_by: then.iter().map(|(f, d)| Sort { field: (*f).into(), desc: *d }).collect(),
        ..Query::default()
    }
}

#[test]
fn a_second_sort_orders_the_rows_the_first_leaves_tied() {
    let s = store();
    // pace: Mbappé 20; Haaland and the coach 19; Olivia 15; john smith 12; John Smith 10
    let by_pace = s.list_players(&multi(("attr.pace", true), &[])).unwrap();
    assert_eq!(names(&by_pace)[0], "Kylian Mbappé");
    // the tied pair, by CA: lowest first, then highest first
    assert_eq!(
        names(&s.list_players(&multi(("attr.pace", true), &[("ca", false)])).unwrap()),
        vec!["Kylian Mbappé", "Player Coach", "Erling Haaland", "Olivia Smith", "john smith", "John Smith"]
    );
    assert_eq!(
        names(&s.list_players(&multi(("attr.pace", true), &[("ca", true)])).unwrap()),
        vec!["Kylian Mbappé", "Erling Haaland", "Player Coach", "Olivia Smith", "john smith", "John Smith"]
    );
}

#[test]
fn three_sorts_apply_in_order_with_nulls_last() {
    let s = store();
    // nation A-Z (the coach has none: last), then CA high to low, then name
    let q = multi(("nation", false), &[("ca", true), ("name", false)]);
    assert_eq!(
        names(&s.list_players(&q).unwrap()),
        vec!["Kylian Mbappé", "John Smith", "Erling Haaland", "Olivia Smith", "john smith", "Player Coach"]
    );
}

#[test]
fn several_sorts_page_and_filter_like_one() {
    let s = store();
    let mut q = multi(("nation", false), &[("ca", true)]);
    q.filters = vec![f("ca", Op::Gte, num(100))];
    let all = names(&s.list_players(&q).unwrap()).into_iter().map(String::from).collect::<Vec<_>>();
    assert_eq!(all, vec!["Kylian Mbappé", "Erling Haaland", "Olivia Smith"]);
    q.offset = 1;
    q.limit = 1;
    let page = s.list_players(&q).unwrap();
    assert_eq!((page.total, names(&page)), (3, vec!["Erling Haaland"]));
}

#[test]
fn bad_sorts_are_refused() {
    let s = store();
    let try_it = |q: Query| invalid(s.list_players(&q));
    assert!(try_it(multi(("ca", true), &[("pa", true), ("age", true), ("name", false)])).contains("at most 3"));
    assert!(try_it(multi(("ca", true), &[("ca", false)])).contains("used twice"));
    assert!(try_it(multi(("ca", true), &[("attr.pace", true), ("attr.pace", false)])).contains("used twice"));
    assert!(try_it(multi(("ca", true), &[("nope", true)])).contains("unknown field"));
    assert!(try_it(Query { then_by: vec![Sort { field: "ca".into(), desc: true }], ..Query::default() }).contains("needs a sort"));
    // three is fine
    assert!(s.list_players(&multi(("ca", true), &[("pa", true), ("age", true)])).is_ok());
}

#[test]
fn a_view_keeps_its_further_sorts() {
    let s = store();
    let def = PresetDef {
        filters: vec![],
        sort: Some(Sort { field: "attr.pace".into(), desc: true }),
        then_by: vec![Sort { field: "ca".into(), desc: false }],
        columns: vec![],
    };
    s.preset_save("Pace then CA", Subject::Player, &def).unwrap();
    assert_eq!(s.presets(Some(Subject::Player)).unwrap()[0].def, def);
    // a view that could not run is refused
    let bad = PresetDef { then_by: vec![Sort { field: "nope".into(), desc: true }], ..def.clone() };
    assert!(invalid(s.preset_save("Bad", Subject::Player, &bad)).contains("unknown field"));
}

#[test]
fn every_page_of_a_multi_column_sort_matches_the_full_list() {
    let s = store();
    // first sorts an index answers (ca, pa, an attribute, a position), with ties among the six players
    let specs: Vec<Query> = vec![
        multi(("attr.pace", true), &[("ca", false)]),
        multi(("attr.pace", false), &[("ca", true), ("name", false)]),
        multi(("ca", true), &[("attr.pace", true)]),
        multi(("pa", false), &[("ca", true)]),
        multi(("pos.ST", true), &[("attr.pace", true), ("ca", false)]),
        multi(("attr.finishing", true), &[("attr.pace", false)]),
    ];
    for spec in specs {
        // the full list is asked for in one page larger than the data, so nothing is cut off
        let full = s.list_players(&Query { limit: 500, ..spec.clone() }).unwrap();
        let all: Vec<&str> = names(&full);
        for limit in 1..=4 {
            for offset in 0..6 {
                let page = s.list_players(&Query { offset, limit, ..spec.clone() }).unwrap();
                let want: Vec<&str> = all.iter().skip(offset as usize).take(limit as usize).copied().collect();
                assert_eq!(names(&page), want, "sort {:?} then {:?}, offset {offset}, limit {limit}", spec.sort, spec.then_by);
                assert_eq!(page.total, full.total);
            }
        }
        // and with a filter that leaves some of them out
        let filtered = Query { filters: vec![f("ca", Op::Gte, num(80))], limit: 500, ..spec.clone() };
        let all: Vec<String> = names(&s.list_players(&filtered).unwrap()).into_iter().map(String::from).collect();
        for offset in 0..all.len() as u32 {
            let page = s.list_players(&Query { offset, limit: 2, ..filtered.clone() }).unwrap();
            let want: Vec<String> = all.iter().skip(offset as usize).take(2).cloned().collect();
            assert_eq!(names(&page).into_iter().map(String::from).collect::<Vec<_>>(), want);
        }
    }
}

#[test]
fn a_record_with_the_placeholder_birth_date_is_in_no_list() {
    // the game keeps the platform profile (an Xbox profile name) as a person born 1900-01-01
    let s = store();
    let before = s.list_staff(&q(vec![])).unwrap().total;
    s.connection().execute("UPDATE person SET birth_date = '1900-01-01' WHERE person_uid = 11", []).unwrap();
    let staff = s.list_staff(&q(vec![])).unwrap();
    assert_eq!(staff.total, before - 1);
    assert!(staff.rows.iter().all(|r| r.uid != 11));
    assert!(s.suggest(Subject::Staff, "name", "mazz", 10).unwrap().is_empty());
    assert!(s.search_people("Mazzocchetti", 10).unwrap().is_empty());
    assert_eq!(s.suggest(Subject::Staff, "name", "sharman", 10).unwrap(), vec!["James Sharman"]);
}

#[test]
fn a_version_9_database_gets_a_default_list_in_every_save() {
    let db = TempDb::new("migrate-default");
    let (first, second);
    {
        let mut s = Store::open(&db.0).unwrap();
        s.write_scan(&data()).unwrap();
        first = s.current_save_id().unwrap().unwrap();
        // back to version 9: no default flag, a save with several lists, and a save with none
        s.connection()
            .execute_batch(
                "DROP TABLE IF EXISTS squad_tactic;
                 ALTER TABLE person DROP COLUMN short_id;
                 DROP INDEX shortlist_list_default; ALTER TABLE shortlist_list DROP COLUMN is_default;
                 DELETE FROM shortlist_list;
                 INSERT INTO shortlist_list (list_id, save_id, name) VALUES (7, 1, 'Goalkeepers'), (9, 1, 'Wonderkids');
                 INSERT INTO shortlist_entry (list_id, person_uid) VALUES (9, 2);
                 INSERT INTO save (manager_name) VALUES ('A save with no list');
                 ALTER TABLE contract DROP COLUMN loan_until; ALTER TABLE club DROP COLUMN wage_payroll; ALTER TABLE scan DROP COLUMN warnings; ALTER TABLE club DROP COLUMN transfer_available; ALTER TABLE club DROP COLUMN transfer_spent; DROP TABLE IF EXISTS player_season_stats; ALTER TABLE player DROP COLUMN condition; ALTER TABLE player DROP COLUMN match_sharpness; ALTER TABLE player DROP COLUMN value_as_of; UPDATE schema_version SET version = 9;",
            )
            .unwrap();
        second = count(&s, "SELECT save_id FROM save WHERE manager_name = 'A save with no list'");
    }
    let s = Store::open(&db.0).unwrap();
    assert_eq!(count(&s, "SELECT version FROM schema_version"), fm_store::SCHEMA_VERSION);
    // the save's oldest list became its default; nothing on any list moved
    let defaults = |save: i64| -> Vec<String> {
        let mut st = s.connection().prepare("SELECT name FROM shortlist_list WHERE save_id = ?1 AND is_default = 1").unwrap();
        st.query_map([save], |r| r.get(0)).unwrap().map(|n| n.unwrap()).collect()
    };
    assert_eq!(defaults(first), vec!["Goalkeepers".to_string()]);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM shortlist_entry WHERE list_id = 9 AND person_uid = 2"), 1);
    // a save with no list got one, called Shortlist
    assert_eq!(defaults(second), vec!["Shortlist".to_string()]);
    assert_eq!(count(&s, &format!("SELECT COUNT(*) FROM shortlist_list WHERE save_id = {second}")), 1);
    // and never two defaults in one save
    assert!(s.connection().execute("UPDATE shortlist_list SET is_default = 1 WHERE list_id = 9", []).is_err());
}

#[test]
fn several_people_can_be_added_moved_and_removed_in_one_step() {
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&data()).unwrap();
    let default = default_id(&s);
    let jan = s.shortlist_create("January").unwrap();
    let on = |s: &Store, list: i64| -> Vec<u32> { s.shortlist_entries().unwrap().into_iter().filter(|e| e.list == list).map(|e| e.uid).collect() };

    // add: only new people are counted; a person who is not in the database is skipped; staff too
    assert_eq!(s.shortlist_add_many(&[1, 2, 10, 999], jan).unwrap(), 3);
    assert_eq!(s.shortlist_add_many(&[2, 5], jan).unwrap(), 1, "2 was already on it");
    assert_eq!(on(&s, jan), vec![1, 2, 5, 10]);
    assert!(invalid(s.shortlist_add_many(&[], jan)).contains("nobody"));
    assert!(invalid(s.shortlist_add_many(&vec![1; fm_store::MAX_BULK + 1], jan)).contains("at most"));
    assert!(invalid(s.shortlist_add_many(&[1], 9999)).contains("no list"));

    // move: only people who are on the source list; they come off it and go on the target
    s.shortlist_add_many(&[3], default).unwrap();
    assert_eq!(s.shortlist_move(&[1, 3, 5], jan, default).unwrap(), 2, "3 was not on January");
    assert_eq!(on(&s, jan), vec![2, 10]);
    assert_eq!(on(&s, default), vec![1, 3, 5]);
    assert!(invalid(s.shortlist_move(&[1], jan, jan)).contains("different"));
    assert!(invalid(s.shortlist_move(&[1], jan, 9999)).contains("no list"));
    // a move onto a list the person is already on does not duplicate or fail
    s.shortlist_add_many(&[2], default).unwrap();
    assert_eq!(s.shortlist_move(&[2], jan, default).unwrap(), 1);
    assert_eq!(on(&s, jan), vec![10]);
    assert_eq!(on(&s, default), vec![1, 2, 3, 5]);

    // remove: from one list, or from every list
    s.shortlist_add_many(&[1, 10], jan).unwrap();
    assert_eq!(s.shortlist_remove_many(&[1, 2, 77], Some(default)).unwrap(), 2);
    assert_eq!(on(&s, default), vec![3, 5]);
    assert_eq!(s.shortlist_remove_many(&[1, 10, 3], None).unwrap(), 3, "1 and 10 on January, 3 on the default");
    assert_eq!(on(&s, jan), Vec::<u32>::new());
    assert_eq!(on(&s, default), vec![5]);

    // restore: puts removed entries back with their original added_at timestamps
    s.shortlist_add_many(&[1, 2], jan).unwrap();
    s.connection()
        .execute("UPDATE shortlist_entry SET added_at = '2026-01-05 12:00:00' WHERE list_id = ?1 AND person_uid = 1", [jan])
        .unwrap();
    let saved: Vec<_> = s.shortlist_entries().unwrap().into_iter().filter(|e| e.list == jan).collect();
    assert_eq!(saved.len(), 2);
    assert_eq!(saved.iter().find(|e| e.uid == 1).unwrap().added_at, "2026-01-05 12:00:00");
    assert_eq!(s.shortlist_remove_many(&[1, 2], Some(jan)).unwrap(), 2);
    assert_eq!(on(&s, jan), Vec::<u32>::new());
    assert_eq!(s.shortlist_restore(&saved).unwrap(), 2);
    assert_eq!(s.shortlist_restore(&saved).unwrap(), 0, "idempotent on duplicates");
    let after: Vec<_> = s.shortlist_entries().unwrap().into_iter().filter(|e| e.list == jan).collect();
    assert_eq!(after.iter().find(|e| e.uid == 1).unwrap().added_at, "2026-01-05 12:00:00");

    // another save cannot touch this one's lists
    let mut other = data();
    other.manager_name = "Someone Else".into();
    s.write_scan(&other).unwrap();
    assert!(invalid(s.shortlist_add_many(&[1], jan)).contains("no list"));
    assert!(invalid(s.shortlist_move(&[1], jan, default)).contains("no list"));
    assert!(invalid(s.shortlist_remove_many(&[5], Some(default))).contains("no list"));
    assert!(invalid(s.shortlist_restore(&saved)).contains("no list"));
}

#[test]
fn the_date_someone_was_added_is_a_field_for_one_list_or_for_any() {
    let s = store();
    let jan = s.shortlist_create("January").unwrap();
    let gk = s.shortlist_create("Goalkeepers").unwrap();
    for (uid, list) in [(2, jan), (5, jan), (2, gk), (10, jan)] {
        s.shortlist_set(uid, Some(list), true).unwrap();
    }
    // known dates: 2 went on January on the 3rd and on Goalkeepers on the 1st; 5 on the 10th; 10 (staff) on the 7th
    s.connection()
        .execute_batch(&format!(
            "UPDATE shortlist_entry SET added_at = '2030-06-03 09:00:00' WHERE list_id = {jan} AND person_uid = 2;
             UPDATE shortlist_entry SET added_at = '2030-06-01 18:30:00' WHERE list_id = {gk} AND person_uid = 2;
             UPDATE shortlist_entry SET added_at = '2030-06-10 12:00:00' WHERE list_id = {jan} AND person_uid = 5;
             UPDATE shortlist_entry SET added_at = '2030-06-07 08:00:00' WHERE list_id = {jan} AND person_uid = 10;"
        ))
        .unwrap();
    let yes = Value::Bool(true);
    let added = |p: &fm_store::Page<fm_store::PlayerRow>, uid: u32| p.rows.iter().find(|r| r.uid == uid).and_then(|r| r.extra.get("added").cloned());
    let with_added = |filters: Vec<Filter>, sort: Option<Sort>| Query { filters, sort, columns: vec!["added".into()], ..Query::default() };

    // on one list (named by a list filter): the date on that list
    let on_jan = s.list_players(&with_added(vec![f(&format!("list.{jan}"), Op::Eq, yes.clone())], None)).unwrap();
    assert_eq!((added(&on_jan, 2), added(&on_jan, 5)), (Some(txt("2030-06-03")), Some(txt("2030-06-10"))));
    let on_gk = s.list_players(&with_added(vec![f(&format!("list.{gk}"), Op::Eq, yes.clone())], None)).unwrap();
    assert_eq!(added(&on_gk, 2), Some(txt("2030-06-01")), "the same person, the other list");
    // on any list (or none named): the earliest
    let any = s.list_players(&with_added(vec![f("shortlisted", Op::Eq, yes.clone())], None)).unwrap();
    assert_eq!((added(&any, 2), added(&any, 5)), (Some(txt("2030-06-01")), Some(txt("2030-06-10"))));
    let all = s.list_players(&with_added(vec![], None)).unwrap();
    assert_eq!(added(&all, 1), None, "never shortlisted");
    assert_eq!(added(&all, 2), Some(txt("2030-06-01")));

    // sort: newest first on one list; oldest first overall, people with no date last
    let newest = s
        .list_players(&with_added(vec![f(&format!("list.{jan}"), Op::Eq, yes.clone())], Some(Sort { field: "added".into(), desc: true })))
        .unwrap();
    assert_eq!(newest.rows.iter().map(|r| r.uid).collect::<Vec<_>>(), vec![5, 2]);
    let oldest = s.list_players(&with_added(vec![], Some(Sort { field: "added".into(), desc: false }))).unwrap();
    assert_eq!(oldest.rows.iter().map(|r| r.uid).take(2).collect::<Vec<_>>(), vec![2, 5]);
    assert!(oldest.rows.iter().skip(2).all(|r| added(&oldest, r.uid).is_none()), "undated people come last");

    // filter by date (on the list shown), and for staff
    let since = s.list_players(&q(vec![f(&format!("list.{jan}"), Op::Eq, yes.clone()), f("added", Op::Gte, txt("2030-06-05"))])).unwrap();
    assert_eq!(names(&since), vec!["Olivia Smith"]);
    let staff = s
        .list_staff(&Query { filters: vec![f(&format!("list.{jan}"), Op::Eq, yes.clone())], columns: vec!["added".into()], ..Query::default() })
        .unwrap();
    assert_eq!((staff.rows.len(), staff.rows[0].extra.get("added")), (1, Some(&txt("2030-06-07"))));
    assert!(invalid(s.list_players(&q(vec![f("added", Op::Gte, txt("soon"))]))).contains("date"));
    assert!(invalid(s.list_clubs(&q(vec![f("added", Op::Gte, txt("2030-06-05"))]))).contains("clubs"));
}

#[test]
fn excluding_a_club_keeps_free_agents() {
    let s = store();
    let rows = s
        .list_players(&q(vec![f("club_uid", Op::Ne, Value::Num(10.0))]))
        .unwrap()
        .rows;
    assert!(!rows.iter().any(|r| r.club.as_deref() == Some("Club Ten")));
    assert!(rows.iter().any(|r| r.club.is_none()), "free agents have no contract row and stay included");
}

#[test]
fn target_limit_and_realistic_filters_keep_nulls_and_cap_reputation() {
    let mut d = data();
    d.people.iter_mut().find(|p| p.uid == 3).unwrap().player.as_mut().unwrap().value = None;
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();
    let rows = s
        .list_players(&q(vec![
            f("value_max_or_null", Op::Lte, num(10_000_000)),
            f("wage_max_or_null", Op::Lte, num(700)),
        ]))
        .unwrap()
        .rows;
    assert!(rows.iter().any(|r| r.uid == 3), "unknown value is kept");
    assert!(rows.iter().any(|r| r.wage.is_none()), "unknown/free-agent wage is kept");
}

#[test]
fn forecast_growth_and_pa_gap_filter_sort_and_return_columns() {
    let s = store();
    let page = s
        .list_players(&Query {
            columns: vec!["forecast_growth".into(), "pa_gap".into()],
            sort: Some(Sort { field: "pa_gap".into(), desc: true }),
            ..Query::default()
        })
        .unwrap();
    assert!(!page.rows.is_empty());
    // Every row has non-negative forecast_growth and pa_gap = max(0, pa - ca)
    for row in &page.rows {
        let gap = match row.extra.get("pa_gap") {
            Some(Value::Num(n)) => *n as i64,
            other => panic!("expected numeric pa_gap, got {other:?}"),
        };
        assert_eq!(gap, (row.pa as i64 - row.ca as i64).max(0));
        let growth = match row.extra.get("forecast_growth") {
            Some(Value::Num(n)) => *n as i64,
            other => panic!("expected numeric forecast_growth, got {other:?}"),
        };
        assert!(growth >= 0);
    }
    // Filtering by pa_gap >= 20 keeps only players with at least 20 PA headroom
    let high_gap = s
        .list_players(&q(vec![f("pa_gap", Op::Gte, num(20))]))
        .unwrap();
    assert!(!high_gap.rows.is_empty());
    assert!(high_gap.rows.iter().all(|r| r.pa as i64 - r.ca as i64 >= 20));

    // Staff also exposes pa_gap = max(0, pa - ca)
    let staff_page = s
        .list_staff(&Query {
            columns: vec!["pa_gap".into()],
            sort: Some(Sort { field: "pa_gap".into(), desc: true }),
            ..Query::default()
        })
        .unwrap();
    assert!(!staff_page.rows.is_empty());
    for row in &staff_page.rows {
        let gap = match row.extra.get("pa_gap") {
            Some(Value::Num(n)) => *n as i64,
            other => panic!("expected numeric staff pa_gap, got {other:?}"),
        };
        assert_eq!(gap, (row.pa as i64 - row.ca as i64).max(0));
    }
}

#[test]
fn player_profile_includes_chronological_history_for_current_save() {
    let mut s = Store::open_in_memory().unwrap();
    let mut d1 = data();
    d1.game_date = Some("2026-07-01".into());
    s.write_scan(&d1).unwrap();

    let mut d2 = data();
    d2.game_date = Some("2027-01-15".into());
    let p = d2.people.iter_mut().find(|p| p.uid == 1).unwrap();
    p.player.as_mut().unwrap().current_ability += 6;
    p.player.as_mut().unwrap().value = Some(42_000_000);
    s.write_scan(&d2).unwrap();

    let prof = s.player_profile(1).unwrap().unwrap();
    assert_eq!(prof.history.len(), 2);
    assert_eq!(prof.history[0].game_date.as_deref(), Some("2026-07-01"));
    assert_eq!(prof.history[1].game_date.as_deref(), Some("2027-01-15"));
    assert_eq!(prof.history[1].ca - prof.history[0].ca, 6);
    assert_eq!(prof.history[1].value, Some(42_000_000));
}

#[test]
fn player_vs_league_benchmarks_against_league_peers() {
    let s = store();
    let vs = s.player_vs_league(1, None, false, None, None).unwrap().expect("player 1 has a club and league");
    assert!(vs.sample_size >= 1);
    assert!(!vs.leagues.is_empty());
    assert!(vs.summary.iter().any(|m| m.key == "ca"));
    assert!(vs.summary.iter().any(|m| m.key == "pa"));
    for m in &vs.summary {
        assert!((1..=100).contains(&m.top_pct));
    }
    // The ladder ranks the active role: best first, the player in it once, ranks never falling back.
    if vs.role_name.is_some() && !vs.ladder.is_empty() {
        assert_eq!(vs.ladder.iter().filter(|e| e.is_player).count(), 1);
        assert_eq!(vs.ladder[0].rank, 1);
        assert!(vs.ladder.windows(2).all(|w| w[0].place < w[1].place && w[0].rank <= w[1].rank && w[0].score >= w[1].score));
        assert!(vs.ladder.iter().all(|e| !e.name.is_empty()));
        assert!(vs.ladder.iter().all(|e| e.age.map_or(true, |a| (10..50).contains(&a))));
    }
    if let Some(wr) = vs.summary.iter().find(|m| m.key == "world_rep") {
        assert!((0.0..=10000.0).contains(&wr.value), "{}", wr.value);
    }
    if let Some(age) = vs.summary.iter().find(|m| m.key == "age") {
        assert!(age.value > 10.0 && age.value < 50.0, "{}", age.value);
    }
    if let Some(alt) = vs.available_roles.get(1) {
        let switched = s
            .player_vs_league(1, None, false, Some((&alt.role, &alt.position)), Some("pa"))
            .unwrap()
            .expect("role switch succeeds");
        assert_eq!(switched.role_name.as_deref(), Some(alt.role.as_str()));
        assert_eq!(switched.role_position.as_deref(), Some(alt.position.as_str()));
    }
    // My Squad mode (if a manager club exists in test data)
    if vs.leagues.iter().any(|l| l.is_my_squad) {
        let sq = s.player_vs_league(1, None, true, None, None).unwrap().expect("my squad succeeds");
        assert!(sq.is_my_squad);
    }
}

#[test]
fn similar_players_returns_matching_profiles() {
    let s = store();
    let matches = s.similar_players(1, &fm_store::SimilarPlayersQuery::default()).unwrap();
    assert!(!matches.is_empty());
    assert!(matches.iter().all(|m| m.uid != 1));
    assert!(matches.iter().all(|m| (1..=99).contains(&m.similarity)));
}

// ---- the international record and traits

/// Haaland with 55 caps and two traits, Mbappé with 106 caps and one, John Smith uncapped with a youth record.
fn store_with_caps_and_traits() -> Store {
    let mut d = data();
    for p in d.people.iter_mut() {
        // the sample gives everyone a youth record and a trait; start from none
        (p.intl_caps, p.intl_goals, p.youth_caps, p.youth_goals) = (None, None, None, None);
        if let Some(pl) = p.player.as_mut() {
            pl.traits.clear();
        }
        match p.uid {
            1 => {
                (p.intl_caps, p.intl_goals, p.youth_caps, p.youth_goals) = (Some(55), Some(62), Some(3), Some(0));
                p.player.as_mut().unwrap().traits =
                    vec![(3, "shoots_with_power".into()), (9, "gets_into_opposition_area".into())];
            }
            2 => {
                (p.intl_caps, p.intl_goals) = (Some(106), Some(66));
                p.player.as_mut().unwrap().traits = vec![(3, "shoots_with_power".into())];
            }
            3 => (p.intl_caps, p.intl_goals, p.youth_caps, p.youth_goals) = (Some(0), Some(0), Some(18), Some(14)),
            _ => {}
        }
    }
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();
    s
}

fn player_uids(s: &Store, filters: Vec<Filter>) -> Vec<u32> {
    let mut v: Vec<u32> = s.list_players(&q(filters)).unwrap().rows.iter().map(|r| r.uid).collect();
    v.sort();
    v
}

#[test]
fn players_filter_and_sort_by_caps_and_goals() {
    let s = store_with_caps_and_traits();
    assert_eq!(player_uids(&s, vec![f("caps", Op::Gte, num(50))]), vec![1, 2]);
    assert_eq!(player_uids(&s, vec![f("caps", Op::Gte, num(100))]), vec![2]);
    assert_eq!(player_uids(&s, vec![f("intl_goals", Op::Between, list(vec![num(60), num(65)]))]), vec![1]);
    assert_eq!(player_uids(&s, vec![f("youth_caps", Op::Gte, num(10)), f("caps", Op::Lte, num(0))]), vec![3]);
    assert_eq!(player_uids(&s, vec![f("youth_goals", Op::Gte, num(1))]), vec![3]);
    let by_caps = s.list_players(&sorted(vec![f("caps", Op::Gte, num(1))], "caps", true)).unwrap();
    assert_eq!(by_caps.rows.iter().map(|r| r.uid).collect::<Vec<_>>(), vec![2, 1]);
}

#[test]
fn players_filter_by_trait() {
    let s = store_with_caps_and_traits();
    let keys = |ks: &[&str]| Value::List(ks.iter().map(|k| Value::Text((*k).into())).collect());
    let any = |ks: &[&str]| f("traits", Op::In, keys(ks));
    let all = |ks: &[&str]| f("traits", Op::Contains, keys(ks));
    assert_eq!(player_uids(&s, vec![any(&["shoots_with_power"])]), vec![1, 2]);
    assert_eq!(player_uids(&s, vec![f("traits", Op::In, Value::Text("shoots_with_power".into()))]), vec![1, 2]);
    // all: players with every one; any: with at least one
    assert_eq!(player_uids(&s, vec![all(&["shoots_with_power", "gets_into_opposition_area"])]), vec![1]);
    assert_eq!(player_uids(&s, vec![any(&["shoots_with_power", "gets_into_opposition_area"])]), vec![1, 2]);
    // "!key" rules a trait out, with or without wanted ones
    assert_eq!(player_uids(&s, vec![all(&["shoots_with_power", "!gets_into_opposition_area"])]), vec![2]);
    let without = player_uids(&s, vec![any(&["!shoots_with_power"])]);
    assert!(!without.contains(&1) && !without.contains(&2) && without.contains(&3));
    // the same key twice counts once for "all"
    assert_eq!(player_uids(&s, vec![all(&["shoots_with_power", "shoots_with_power"])]), vec![1, 2]);
    // a well-formed key nobody has matches nobody
    assert!(player_uids(&s, vec![any(&["tries_tricks"])]).is_empty());
    // only snake_case keys reach the SQL (and as parameters), only players have traits, and only any/all
    for bad in ["", "!", "Shoots", "x' OR 1=1 --", "a b"] {
        assert!(invalid(s.list_players(&q(vec![any(&[bad])]))).contains("trait"), "{bad}");
    }
    assert!(invalid(s.list_players(&q(vec![any(&[])]))).contains("at least one"));
    assert!(invalid(s.list_players(&q(vec![f("traits", Op::Eq, keys(&["shoots_with_power"]))]))).contains("traits"));
    assert!(invalid(s.list_staff(&q(vec![any(&["shoots_with_power"])]))).contains("only players"));
    // a column of the keys he has; sorted by how many
    let page = s.list_players(&Query { columns: vec!["traits".into()], ..sorted(vec![], "traits", true) }).unwrap();
    assert_eq!(page.rows[0].uid, 1);
    let mut haaland: Vec<String> = match page.rows[0].extra.get("traits") {
        Some(Value::Text(t)) => t.split(',').map(String::from).collect(),
        other => panic!("{other:?}"),
    };
    haaland.sort();
    assert_eq!(haaland, ["gets_into_opposition_area", "shoots_with_power"]);
    // one trait as a yes/no column (the column a picked trait adds), sortable and filterable
    let page = s.list_players(&Query { columns: vec!["trait.gets_into_opposition_area".into()], ..sorted(vec![], "trait.gets_into_opposition_area", true) }).unwrap();
    assert_eq!(page.rows[0].uid, 1);
    assert_eq!(page.rows[0].extra.get("trait.gets_into_opposition_area"), Some(&Value::Bool(true)));
    assert_eq!(player_uids(&s, vec![f("trait.shoots_with_power", Op::Eq, Value::Bool(true))]), vec![1, 2]);
    for bad in ["trait.", "trait.Shoots", "trait.x' OR 1=1 --"] {
        assert!(invalid(s.list_players(&q(vec![f(bad, Op::Eq, Value::Bool(true))]))).contains("trait"), "{bad}");
    }
    assert!(invalid(s.list_staff(&q(vec![f("trait.curls_ball", Op::Eq, Value::Bool(true))]))).contains("only players"));
}

#[test]
fn the_field_catalogue_has_one_traits_field() {
    let s = store_with_caps_and_traits();
    let defs = s.field_catalogue(Subject::Player).unwrap();
    let traits: Vec<(&str, &str)> =
        defs.iter().filter(|d| d.group == "Traits").map(|d| (d.key.as_str(), d.label.as_str())).collect();
    assert_eq!(traits, vec![("traits", "Traits")]);
    for key in ["caps", "intl_goals", "youth_caps", "youth_goals"] {
        assert!(defs.iter().any(|d| d.key == key && d.group == "International"), "{key}");
    }
    assert!(s.field_catalogue(Subject::Staff).unwrap().iter().all(|d| d.group != "Traits"));
}
