//! Times the read side against a real scan (the development database, `fm-companion.db` in the
//! repository root, or the file named by `FM_DB`). Ignored by default: it needs that file.
//!
//!     cargo test -p fm-store --release --test real_db -- --ignored --nocapture
//!
//! Opening the file upgrades it to the current schema version, like any open does.

use std::time::Instant;

use fm_store::{Filter, Op, Query, Sort, Store, Subject, Value};

fn num(n: i64) -> Value {
    Value::Num(n as f64)
}
fn f(field: &str, op: Op, value: Value) -> Filter {
    Filter { field: field.into(), op, value }
}

fn path() -> String {
    std::env::var("FM_DB").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../fm-companion.db").into())
}

/// Runs `run` three times, prints the best time, and returns the best in milliseconds.
fn time(label: &str, mut run: impl FnMut() -> String) -> f64 {
    let mut best = f64::MAX;
    let mut what = String::new();
    for _ in 0..3 {
        let t = Instant::now();
        what = run();
        best = best.min(t.elapsed().as_secs_f64() * 1000.0);
    }
    println!("  {best:>8.1} ms  {label:<62} {what}");
    best
}

#[test]
#[ignore = "needs the development database"]
fn read_side_speed() {
    let p = path();
    if !std::path::Path::new(&p).exists() {
        println!("no database at {p}; skipping");
        return;
    }
    let s = Store::open(&p).unwrap();
    let sum = s.summary().unwrap();
    println!(
        "database: {} players, {} staff, {} clubs; ages at {} ({})",
        sum.players,
        sum.staff,
        sum.clubs,
        sum.reference_date,
        if sum.age_is_approximate { "approximate" } else { "in-game date" }
    );

    let players = |filters: Vec<Filter>, sort: Option<Sort>| {
        let page = s.list_players(&Query { filters, sort, ..Query::default() }).unwrap();
        format!("{} matches, first: {}", page.total, page.rows.first().map(|r| r.name.as_str()).unwrap_or("-"))
    };

    println!("player lists:");
    time("no filter, best CA first", || players(vec![], None));
    time("CA >= 150", || players(vec![f("ca", Op::Gte, num(150))], None));
    let three = time("pace >= 15, PA >= 160, division = Premier League", || {
        players(
            vec![f("attr.pace", Op::Gte, num(15)), f("pa", Op::Gte, num(160)), f("division", Op::Eq, Value::Text("Premier League".into()))],
            None,
        )
    });
    time("pace >= 18, finishing >= 18, ST >= 18 (three joins)", || {
        players(vec![f("attr.pace", Op::Gte, num(18)), f("attr.finishing", Op::Gte, num(18)), f("pos.ST", Op::Gte, num(18))], None)
    });
    time("age 16-18, PA >= 150, not for sale = false", || {
        players(vec![f("age", Op::Between, Value::List(vec![num(16), num(18)])), f("pa", Op::Gte, num(150)), f("not_for_sale", Op::Eq, Value::Bool(false))], None)
    });
    time("name contains 'smith'", || players(vec![f("name", Op::Contains, Value::Text("smith".into()))], None));
    time("club = Aveley", || players(vec![f("club", Op::Eq, Value::Text("Aveley".into()))], None));
    time("sort by pace desc, no filter", || players(vec![], Some(Sort { field: "attr.pace".into(), desc: true })));
    time("sort by age, filter CA >= 100", || players(vec![f("ca", Op::Gte, num(100))], Some(Sort { field: "age".into(), desc: false })));
    time("contract expires before 2031, wage >= 10000", || {
        players(vec![f("expires", Op::Lte, Value::Text("2030-12-31".into())), f("wage", Op::Gte, num(10_000))], None)
    });

    println!("staff lists:");
    let staff = |filters: Vec<Filter>| {
        let page = s.list_staff(&Query { filters, ..Query::default() }).unwrap();
        format!("{} matches, first: {}", page.total, page.rows.first().map(|r| r.name.as_str()).unwrap_or("-"))
    };
    time("no filter", || staff(vec![]));
    time("judging_player_ability >= 18, job type 14", || staff(vec![f("attr.judging_player_ability", Op::Gte, num(18)), f("job_type", Op::Eq, num(14))]));

    println!("clubs:");
    let clubs = |filters: Vec<Filter>| {
        let page = s.list_clubs(&Query { filters, ..Query::default() }).unwrap();
        format!("{} matches, first: {}", page.total, page.rows.first().map(|r| r.name.as_str()).unwrap_or("-"))
    };
    time("no filter (by name)", || clubs(vec![]));
    time("division = Premier League", || clubs(vec![f("division", Op::Eq, Value::Text("Premier League".into()))]));
    time("first-team average CA >= 120, sorted by it", || {
        let page = s
            .list_clubs(&Query { filters: vec![f("first_team_avg_ca", Op::Gte, num(120))], sort: Some(Sort { field: "first_team_avg_ca".into(), desc: true }), ..Query::default() })
            .unwrap();
        format!("{} matches, first: {}", page.total, page.rows.first().map(|r| r.name.as_str()).unwrap_or("-"))
    });

    println!("profiles and helpers:");
    time("player profile (Mbappé)", || format!("{}", s.player_profile(85139014).unwrap().map(|p| p.person.name).unwrap_or_default()));
    time("staff profile (Sharman)", || format!("{}", s.staff_profile(28123158).unwrap().map(|p| p.person.name).unwrap_or_default()));
    time("club profile (Aveley's club)", || {
        let uid = sum.latest_scan.as_ref().and_then(|_| {
            s.list_clubs(&Query { filters: vec![f("name", Op::Eq, Value::Text("Aveley".into()))], ..Query::default() }).unwrap().rows.first().map(|c| c.uid)
        });
        format!("{:?}", uid.and_then(|u| s.club_profile(u).unwrap()).map(|c| (c.players_total, c.staff_total)))
    });
    time("field catalogue (players)", || format!("{} fields", s.field_catalogue(Subject::Player).unwrap().len()));
    time("suggest nations starting 'en'", || format!("{:?}", s.suggest(Subject::Player, "nation", "en", 10).unwrap()));
    time("suggest clubs starting 'man'", || format!("{} clubs", s.suggest(Subject::Player, "club", "man", 20).unwrap().len()));
    time("summary", || format!("{} people", s.summary().unwrap().people));

    assert!(three < 300.0, "the three-filter query took {three:.0} ms; the target is under 300");
}
