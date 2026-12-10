//! Times the read side against a real scan (the development database, `fm-companion.db` in the
//! repository root, or the file named by `FM_DB`). Ignored by default: it needs that file.
//!
//!     cargo test -p fm-store --release --test real_db -- --ignored --nocapture
//!
//! Opening the file upgrades it to the current schema version, like any open does.

use std::time::Instant;

use fm_store::{Filter, Op, OptionsQuery, Query, Sort, Store, Subject, Value};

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

    // shortlists: a temporary list of the best 30 players, deleted again afterwards
    let list = s.shortlist_create("timing test (deleted after the run)").unwrap();
    let best = s.list_players(&Query { limit: 30, ..Query::default() }).unwrap();
    for r in &best.rows {
        s.shortlist_set(r.uid, Some(list), true).unwrap();
    }
    s.note_set(best.rows[0].uid, "timing test").unwrap();
    let on = |field: &str| f(field, Op::Eq, Value::Bool(true));
    let this = format!("list.{list}");
    time("on a shortlist (any list)", || players(vec![on("shortlisted")], None));
    time("on one shortlist", || players(vec![on(&this)], None));
    time("on one shortlist, sorted by age", || players(vec![on(&this)], Some(Sort { field: "age".into(), desc: false })));
    time("not on one shortlist", || players(vec![f(&this, Op::Eq, Value::Bool(false))], None));
    time("note contains 'timing'", || players(vec![f("note", Op::Contains, Value::Text("timing".into()))], None));
    time("50 rows with shortlisted, list and note columns", || {
        let cols = vec!["shortlisted".to_string(), this.clone(), "note".to_string()];
        let page = s.list_players(&Query { columns: cols, ..Query::default() }).unwrap();
        format!("{} rows", page.rows.len())
    });
    time("shortlists with counts", || format!("{} lists", s.shortlists().unwrap().len()));
    s.note_set(best.rows[0].uid, "").unwrap();
    s.shortlist_delete(list).unwrap();

    // extra columns: every attribute the database knows (up to 30), a few positions and fixed fields
    let mut extra: Vec<String> = s
        .field_catalogue(Subject::Player)
        .unwrap()
        .into_iter()
        .filter(|d| d.key.starts_with("attr."))
        .take(30)
        .map(|d| d.key)
        .collect();
    extra.extend(["pos.ST", "pos.GK", "height", "world_reputation", "personality.ambition"].map(String::from));
    let n = extra.len();
    let with_extra = |filters: Vec<Filter>, limit: u32| {
        let page = s.list_players(&Query { filters, limit, columns: extra.clone(), ..Query::default() }).unwrap();
        format!("{} matches, {} values on the first row", page.total, page.rows.first().map(|r| r.extra.len()).unwrap_or(0))
    };
    time(&format!("no filter, {n} extra columns"), || with_extra(vec![], 50));
    time(&format!("pace >= 15, {n} extra columns"), || with_extra(vec![f("attr.pace", Op::Gte, num(15))], 50));
    time(&format!("no filter, {n} extra columns, 500 rows"), || with_extra(vec![], 500));
    // several sorts
    let sorts = |levels: &[(&str, bool)], filters: Vec<Filter>| {
        let q = Query {
            filters,
            sort: levels.first().map(|(f, d)| Sort { field: (*f).into(), desc: *d }),
            then_by: levels.iter().skip(1).map(|(f, d)| Sort { field: (*f).into(), desc: *d }).collect(),
            ..Query::default()
        };
        let page = s.list_players(&q).unwrap();
        format!("{} matches, first: {}", page.total, page.rows.first().map(|r| r.name.as_str()).unwrap_or("-"))
    };
    time("sort PA desc (one level)", || sorts(&[("pa", true)], vec![]));
    time("sort PA desc, then CA desc", || sorts(&[("pa", true), ("ca", true)], vec![]));
    time("sort PA desc, CA desc, age asc", || sorts(&[("pa", true), ("ca", true), ("age", false)], vec![]));
    time("sort pace desc (one level, attribute)", || sorts(&[("attr.pace", true)], vec![]));
    time("sort pace desc, then finishing desc", || sorts(&[("attr.pace", true), ("attr.finishing", true)], vec![]));
    time("sort pace, finishing, ST rating (three joins)", || sorts(&[("attr.pace", true), ("attr.finishing", true), ("pos.ST", true)], vec![]));
    time("sort pace desc, then CA desc, CA >= 100", || sorts(&[("attr.pace", true), ("ca", true)], vec![f("ca", Op::Gte, num(100))]));
    time("sort club A-Z (one level, no index)", || sorts(&[("club", false)], vec![]));
    time("sort age (one level, no index)", || sorts(&[("age", false)], vec![]));
    time("sort age, then PA desc (no index on the first)", || sorts(&[("age", false), ("pa", true)], vec![]));
    time("sort club A-Z, CA desc, name (text, nulls last)", || sorts(&[("club", false), ("ca", true), ("name", false)], vec![]));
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

/// Opens a copy of a version 10 database (the backup made on 2026-11-17, or the file named by
/// `FM_MIGRATE_DB`) and checks that the migration to version 11 loses nothing. The original is not touched.
///
///     cargo test -p fm-store --release --test real_db migrates_the_real_backup -- --ignored --nocapture
#[test]
#[ignore = "needs a backup of a version 10 database"]
fn migrates_the_real_backup() {
    use rusqlite::Connection;
    let src = std::env::var("FM_MIGRATE_DB")
        .unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/../../fm-companion.db.bak-20261117").into());
    assert!(std::path::Path::new(&src).exists(), "{src} does not exist (set FM_MIGRATE_DB)");

    let dir = std::env::temp_dir().join(format!("fm-migrate-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let copy = dir.join("backup.db");
    for suffix in ["", "-wal", "-shm"] {
        let from = format!("{src}{suffix}");
        if std::path::Path::new(&from).exists() {
            std::fs::copy(&from, format!("{}{suffix}", copy.display())).unwrap();
        }
    }

    const TABLES: [&str; 6] = ["save", "scan", "shortlist_list", "shortlist_entry", "person_note", "person_snapshot"];
    let counts = |c: &Connection| -> Vec<i64> {
        TABLES.iter().map(|t| c.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0)).unwrap()).collect()
    };
    let (before, version) = {
        let c = Connection::open(&copy).unwrap();
        (counts(&c), c.query_row("SELECT MAX(version) FROM schema_version", [], |r| r.get::<_, i64>(0)).unwrap())
    };
    assert_eq!(version, 10, "the backup must be a version 10 database");

    let t = Instant::now();
    let store = Store::open(&copy).unwrap();
    println!("  migrated in {:.2} s", t.elapsed().as_secs_f64());
    let c = store.connection();
    let after = counts(c);
    for (t, (b, a)) in TABLES.iter().zip(before.iter().zip(&after)) {
        println!("  {t:<16} {b:>10} -> {a:>10}");
    }
    assert_eq!(before, after, "the migration changed a row count");
    assert_eq!(c.query_row("SELECT MAX(version) FROM schema_version", [], |r| r.get::<_, i64>(0)).unwrap(), 11);
    assert_eq!(c.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    assert_eq!(c.query_row("SELECT COUNT(*) FROM save WHERE save_name IS NOT NULL", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Squad view over a real scan (one with role rows: scanned with this schema). Use `FM_DB` to point at a copy,
/// since opening a file upgrades it.
#[test]
#[ignore = "needs a database scanned with schema version 14"]
fn squad_speed() {
    let p = path();
    if !std::path::Path::new(&p).exists() {
        eprintln!("no database at {p}: skipped");
        return;
    }
    let store = Store::open(&p).unwrap();
    println!("squad over {p}");
    let best = time("squad: assignment, depth, cover", || {
        match store.squad(false).unwrap() {
            Some(v) => format!(
                "{} ({}), total {:.1}, needs rescan {}",
                v.club_name,
                v.tactic.as_ref().map_or("no tactic", |t| t.name.as_str()),
                v.total,
                v.needs_rescan
            ),
            None => "no club".into(),
        }
    });
    assert!(best < 100.0, "squad() took {best:.1} ms");
    for at_pa in [false, true] {
        println!("  {}", if at_pa { "at PA" } else { "now" });
        if let Some(v) = store.squad(at_pa).unwrap() {
            for s in &v.slots {
                let who = s.starter.as_ref().map_or("-".to_string(), |e| format!("{} {:.1} ({})", e.name, e.score, e.role));
                println!("    {:<4} {who:<52} {:?}, {} deep", s.position, s.cover, s.depth.len());
            }
        }
    }
}

/// The better options of every slot of the squad, now and at PA, over a real scan (one with a tactic stored: scan with
/// the game running). Use `FM_DB` to point at a copy.
#[test]
#[ignore = "needs a database scanned with schema version 15 and a tactic"]
fn squad_options_speed() {
    let p = path();
    if !std::path::Path::new(&p).exists() {
        eprintln!("no database at {p}: skipped");
        return;
    }
    let store = Store::open(&p).unwrap();
    for at_pa in [false, true] {
        let Some(view) = store.squad(at_pa).unwrap() else { return };
        println!("  {}", if at_pa { "at PA" } else { "today" });
        let (mut worst, mut worst_any) = (0.0f64, 0.0f64);
        for slot in view.slots.iter().filter(|s| s.starter.is_some()) {
            let st = slot.starter.as_ref().unwrap();
            let q = OptionsQuery { position: slot.position.clone(), role: Some(st.role.clone()), roles: Vec::new(), above: Some(st.score), at_pa, forecast: false, max_value: None, max_wage: None, limit: 50, order: Default::default(), order_desc: None, filters: Default::default() };
            let t = Instant::now();
            let rows = store.squad_options(&q).unwrap();
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            worst = worst.max(ms);
            let best = rows.first().map_or("nobody".to_string(), |r| format!("{} ({}) {:.1}", r.name, r.club_name.as_deref().unwrap_or("free agent"), r.score));
            println!("    {:<4} {:<26} {:>3} rows, best: {best:<48} {ms:>6.1} ms", slot.position, st.name, rows.len());
        }
        // the positions the tactic does not use: every candidate in his best role
        for other in &view.other_positions {
            let above = other.depth.first().map(|e| e.score);
            let q = OptionsQuery { position: other.position.clone(), role: None, roles: Vec::new(), above, at_pa, forecast: false, max_value: None, max_wage: None, limit: 10, order: Default::default(), order_desc: None, filters: Default::default() };
            let t = Instant::now();
            let rows = store.squad_options(&q).unwrap();
            let ms = t.elapsed().as_secs_f64() * 1000.0;
            worst_any = worst_any.max(ms);
            println!("    {:<4} (not in the tactic, {} of ours) {:>3} rows {ms:>6.1} ms", other.position, other.depth.len(), rows.len());
        }
        assert!(worst < 100.0, "an options query took {worst:.1} ms");
        // each candidate's best role is a window over every player rated 15+ there: slower, still a click's wait
        assert!(worst_any < 250.0, "a role-less options query took {worst_any:.1} ms");
    }
}

#[test]
#[ignore]
fn squad_overview_speed() {
    use fm_store::SquadMode;
    let store = Store::open(&path()).unwrap();
    let overview = time("squad_overview", || {
        let o = store.squad_overview().unwrap();
        o.map_or("no club".to_string(), |o| {
            format!("{} expiring, {} injuries, {} youth", o.expiring.len(), o.injuries.len(), o.youth.len())
        })
    });
    let analysis = time("squad_analysis (Now)", || {
        let v = store.squad_analysis(SquadMode::Now).unwrap();
        v.map_or("no club".to_string(), |v| format!("{} formations", v.formations.len()))
    });
    println!("squad_overview {overview:.1} ms, squad_analysis {analysis:.1} ms");
    assert!(overview < 100.0, "squad_overview took {overview:.1} ms");
}

#[test]
#[ignore = "needs the development database"]
fn vs_league_speed() {
    let store = Store::open(&path()).unwrap();
    // the user's best-paid player, against his league, the user's squad and in the PA view
    let squad = store.squad_overview().unwrap().expect("a club");
    let uid = squad.top_wages.first().map(|p| p.uid).expect("a first-team player");
    let mut worst: f64 = 0.0;
    for (label, my_squad, mode) in [("league", false, None), ("my squad", true, None), ("at PA", false, Some("pa"))] {
        let ms = time(&format!("player_vs_league ({label})"), || {
            let v = store.player_vs_league(uid, None, my_squad, None, mode).unwrap();
            v.map_or("none".to_string(), |v| format!("{} peers", v.sample_size))
        });
        worst = worst.max(ms);
    }
    // was about 7 s on a 213,000-player save before the peers' attributes were read by player
    assert!(worst < 200.0, "player_vs_league took {worst:.1} ms");
}
