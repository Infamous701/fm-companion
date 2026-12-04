mod common;

use common::{count, dump, player, sample, TempDb};
use fm_store::{Contract, ScanData, Store, StoreError, SCHEMA_VERSION};

#[test]
fn a_new_database_gets_the_schema() {
    let s = Store::open_in_memory().unwrap();
    assert_eq!(count(&s, "SELECT version FROM schema_version"), SCHEMA_VERSION);
    for t in ["save", "scan", "attribute", "nation", "club", "team", "person", "contract", "player", "player_attribute",
              "staff", "staff_attribute", "person_snapshot", "shortlist_list", "shortlist_entry", "person_note",
              "setting", "national_team", "national_squad"] {
        assert_eq!(count(&s, &format!("SELECT COUNT(*) FROM sqlite_master WHERE name = '{t}'")), 1, "{t}");
    }
    // Foreign keys are on for this connection.
    assert_eq!(count(&s, "PRAGMA foreign_keys"), 1);
    // is_eu is nullable: unknown stays unknown.
    assert_eq!(count(&s, "SELECT \"notnull\" FROM pragma_table_info('nation') WHERE name = 'is_eu'"), 0);
}

#[test]
fn reopening_keeps_data_and_schema() {
    let db = TempDb::new("reopen");
    {
        let mut s = Store::open(&db.0).unwrap();
        s.write_scan(&sample()).unwrap();
    }
    let s = Store::open(&db.0).unwrap();
    assert_eq!(count(&s, "SELECT COUNT(*) FROM person"), 6);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM schema_version"), 1);
    assert_eq!(count(&s, "PRAGMA foreign_keys"), 1);
}

#[test]
fn a_newer_schema_is_refused() {
    let db = TempDb::new("newer");
    {
        let s = Store::open(&db.0).unwrap();
        s.connection().execute("UPDATE schema_version SET version = ?1", [SCHEMA_VERSION + 1]).unwrap();
    }
    assert!(matches!(
        Store::open(&db.0),
        Err(StoreError::NewerSchema { found, supported }) if found == SCHEMA_VERSION + 1 && supported == SCHEMA_VERSION
    ));
}

#[test]
fn another_sqlite_file_is_refused_and_untouched() {
    let db = TempDb::new("foreign");
    {
        let c = rusqlite::Connection::open(&db.0).unwrap();
        c.execute_batch("CREATE TABLE notes (x TEXT); INSERT INTO notes VALUES ('keep me');").unwrap();
    }
    assert!(matches!(Store::open(&db.0), Err(StoreError::NotAStore)));
    let c = rusqlite::Connection::open(&db.0).unwrap();
    let n: i64 = c.query_row("SELECT COUNT(*) FROM sqlite_master", [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1, "nothing was added to the other database");
}

#[test]
fn a_scan_is_written_and_the_views_work() {
    let mut s = Store::open_in_memory().unwrap();
    let sum = s.write_scan(&sample()).unwrap();
    assert_eq!((sum.people, sum.players, sum.staff, sum.clubs, sum.teams), (6, 5, 1, 2, 3));

    assert_eq!(count(&s, "SELECT COUNT(*) FROM player"), 5);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM staff"), 1);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM player_attribute"), 10);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM player_position"), 10);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM staff_attribute"), 1);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM contract"), 4);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM person WHERE kind = 'player_staff'"), 1);
    assert_eq!(count(&s, "SELECT adaptability FROM person WHERE person_uid = 1"), 16);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM person WHERE adaptability IS NULL"), 1); // staff without
    assert_eq!(count(&s, "SELECT status = 'complete' FROM scan"), 1);
    assert_eq!(count(&s, "SELECT player_count FROM scan"), 5);

    // The contract's club comes from its team.
    assert_eq!(count(&s, "SELECT club_uid FROM contract WHERE person_uid = 1"), 100);

    // The design doc's kind of filter, through the view.
    let names: Vec<(String, String, String)> = s
        .connection()
        .prepare(
            "SELECT v.display_name, v.club, IFNULL(v.competition, '-')
             FROM v_player v
             JOIN v_player_attribute a ON a.person_uid = v.person_uid AND a.attribute = 'pace' AND a.value >= 15
             WHERE v.potential_ability >= 190
             ORDER BY v.potential_ability DESC",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert_eq!(
        names,
        vec![
            ("Kylian Mbappé".into(), "Real Madrid C.F.".into(), "-".into()),
            ("Erling Haaland".into(), "Manchester City".into(), "Premier League".into()),
        ]
    );
    assert_eq!(count(&s, "SELECT player_count FROM v_club WHERE club_uid = 100"), 2);
}

#[test]
fn display_names_shared_by_two_people_are_not_unique() {
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&sample()).unwrap();
    // "John Smith" and "john smith" clash; everyone else is unique.
    assert_eq!(count(&s, "SELECT COUNT(*) FROM person WHERE name_is_unique = 0"), 2);
    assert_eq!(count(&s, "SELECT name_is_unique FROM person WHERE person_uid = 1"), 1);
}

#[test]
fn a_second_scan_replaces_current_state_and_keeps_user_data() {
    let mut s = Store::open_in_memory().unwrap();
    let first = s.write_scan(&sample()).unwrap();
    s.shortlist_set(1, None, true).unwrap();
    s.note_set(1, "watch").unwrap();
    s.connection().execute("INSERT INTO setting (key, value) VALUES ('currency', 'EUR')", []).unwrap();

    let mut smaller = sample();
    smaller.people.retain(|p| p.uid != 3);
    for t in &mut smaller.national_teams { t.squad.retain(|&u| u != 3); t.staff.retain(|s| s.person_uid != 3) }
    let second = s.write_scan(&smaller).unwrap();

    assert_eq!(second.save_id, first.save_id);
    assert_ne!(second.scan_id, first.scan_id);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM person"), 5);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM scan"), 2);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM shortlist_entry"), 1);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM person_note"), 1);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM setting"), 1);
    // With uid 3 gone, "john smith" is now unique.
    assert_eq!(count(&s, "SELECT COUNT(*) FROM person WHERE name_is_unique = 0"), 0);
}

#[test]
fn history_is_written_only_on_change() {
    let mut s = Store::open_in_memory().unwrap();
    let first = s.write_scan(&sample()).unwrap();
    assert_eq!(first.snapshots_written, 6, "everyone is new");

    let again = s.write_scan(&sample()).unwrap();
    assert_eq!(again.snapshots_written, 0, "nothing changed");

    let mut changed = sample();
    changed.people[0].player.as_mut().unwrap().current_ability = 195; // Haaland grew
    let ca = s.write_scan(&changed).unwrap();
    assert_eq!(ca.snapshots_written, 1);

    let mut moved = changed.clone();
    moved.people[1].contract.as_mut().unwrap().team_key = Some(0x1000); // Mbappé moved club
    let club = s.write_scan(&moved).unwrap();
    assert_eq!(club.snapshots_written, 1);
    assert_eq!(
        count(&s, &format!("SELECT club_uid FROM person_snapshot WHERE person_uid = 2 AND scan_id = {}", club.scan_id)),
        100
    );
    assert_eq!(count(&s, "SELECT COUNT(*) FROM person_snapshot"), 8);
}

#[test]
fn a_rewound_save_drops_the_later_history() {
    let mut s = Store::open_in_memory().unwrap();
    let mut july = sample();
    july.game_date = Some("2026-07-01".into());
    s.write_scan(&july).unwrap();

    let mut september = july.clone();
    september.game_date = Some("2026-09-01".into());
    september.people[0].player.as_mut().unwrap().current_ability = 195;
    assert_eq!(s.write_scan(&september).unwrap().snapshots_written, 1);

    // Reloaded an August save in which Haaland had not grown yet.
    let mut august = july.clone();
    august.game_date = Some("2026-08-01".into());
    let sum = s.write_scan(&august).unwrap();
    assert_eq!(sum.snapshots_rewound, 1, "September's row is gone");
    assert_eq!(sum.snapshots_written, 0, "August matches July, the latest remaining history");
    assert_eq!(count(&s, "SELECT MAX(current_ability) FROM person_snapshot WHERE person_uid = 1"), 194);
}

#[test]
fn a_rewind_leaves_other_saves_alone() {
    let mut s = Store::open_in_memory().unwrap();
    let mut mine = sample();
    mine.game_date = Some("2026-09-01".into());
    s.write_scan(&mine).unwrap();

    let mut other = sample();
    other.manager_name = "Someone Else".into();
    other.game_date = Some("2026-09-01".into());
    s.write_scan(&other).unwrap();

    // The first save is reloaded from August. The other save's September history is not part of it.
    let mut august = mine.clone();
    august.game_date = Some("2026-08-01".into());
    let sum = s.write_scan(&august).unwrap();
    assert_eq!(sum.snapshots_rewound, 6, "only this save's September rows go");
    assert_eq!(
        count(
            &s,
            "SELECT COUNT(*) FROM person_snapshot ps JOIN scan c ON c.scan_id = ps.scan_id
             JOIN save v ON v.save_id = c.save_id WHERE v.manager_name = 'Someone Else'"
        ),
        6,
        "the other save keeps its history"
    );
}

#[test]
fn a_reload_to_the_same_date_keeps_the_history() {
    let mut s = Store::open_in_memory().unwrap();
    let mut first = sample();
    first.game_date = Some("2026-07-14".into());
    s.write_scan(&first).unwrap();

    let mut grown = first.clone();
    grown.people[0].player.as_mut().unwrap().current_ability = 195;
    assert_eq!(s.write_scan(&grown).unwrap().snapshots_written, 1);

    // Reloaded the same day and played it differently. Nothing is dated later than this scan, so nothing is
    // dropped: history is dated by the game's day alone, and the change is recorded as a new row. A known limit.
    let sum = s.write_scan(&first).unwrap();
    assert_eq!(sum.snapshots_rewound, 0);
    assert_eq!(sum.snapshots_written, 1, "the original ability is recorded again");
    assert_eq!(count(&s, "SELECT COUNT(*) FROM person_snapshot WHERE person_uid = 1"), 3);
}

#[test]
fn saves_keep_separate_histories() {
    let mut s = Store::open_in_memory().unwrap();
    let a = s.write_scan(&sample()).unwrap();
    let mut other = sample();
    other.manager_name = "Someone Else".into();
    let b = s.write_scan(&other).unwrap();
    assert_ne!(a.save_id, b.save_id);
    assert_eq!(b.snapshots_written, 6, "a new save starts its own history");
    assert_eq!(count(&s, "SELECT COUNT(*) FROM save"), 2);
}

#[test]
fn a_failed_write_changes_nothing() {
    let db = TempDb::new("rollback");
    let mut s = Store::open(&db.0).unwrap();
    s.write_scan(&sample()).unwrap();
    let before = dump(&s);

    // Fails in our own check, part-way through the people (after deletes and many inserts).
    let mut bad_team = sample();
    bad_team.people[3].contract = Some(Contract { team_key: Some(0xDEAD), ..Contract::default() });
    assert!(matches!(s.write_scan(&bad_team), Err(StoreError::Invalid(_))));
    assert_eq!(dump(&s), before);

    // Fails in the reference check before commit: a person pointing at a nation that is not in the
    // scan (everything is already written by then, so this is a late rollback).
    let mut bad_nation = sample();
    bad_nation.people[4].nation_uid = Some(999);
    assert!(matches!(s.write_scan(&bad_nation), Err(StoreError::Invalid(_))));
    assert_eq!(dump(&s), before);

    // Fails inside SQLite: the same person twice.
    let mut duplicate = sample();
    duplicate.people.push(player(1, "Erling Haaland", None, None, 1, 1));
    assert!(s.write_scan(&duplicate).is_err());
    assert_eq!(dump(&s), before);

    // And the database still works afterwards.
    drop(s);
    let mut s = Store::open(&db.0).unwrap();
    assert_eq!(dump(&s), before);
    s.write_scan(&sample()).unwrap();
}

fn ids(s: &Store) -> Vec<(i64, String, String)> {
    s.connection()
        .prepare("SELECT attribute_id, applies_to, name FROM attribute ORDER BY attribute_id")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn attribute_ids_are_stable_and_separate_for_players_and_staff() {
    let mut s = Store::open_in_memory().unwrap();
    let mut d = sample();
    d.staff_attribute_keys = vec!["pace".into()]; // same name as a player attribute
    s.write_scan(&d).unwrap();
    let first = ids(&s);
    assert_eq!(first.len(), 3, "{first:?}"); // player pace, player finishing, staff pace
    assert_eq!(count(&s, "SELECT COUNT(DISTINCT attribute_id) FROM attribute WHERE name = 'pace'"), 2);

    // Names are stored once; each row holds an id.
    assert_eq!(count(&s, "SELECT COUNT(*) FROM v_player_attribute WHERE attribute = 'pace'"), 5);
    assert_eq!(count(&s, "SELECT value FROM v_staff_attribute WHERE person_uid = 10 AND attribute = 'pace'"), 10);

    // A later scan with a new attribute (and a different order) keeps the old ids.
    d.player_attribute_keys = vec!["finishing".into(), "pace".into(), "flair".into()];
    for p in &mut d.people {
        if let Some(pl) = &mut p.player {
            pl.attributes = vec![pl.attributes[1], pl.attributes[0], 12];
        }
    }
    s.write_scan(&d).unwrap();
    let second = ids(&s);
    assert_eq!(&second[..3], &first[..]);
    assert_eq!(second.len(), 4);
    assert_eq!(second[3].2, "flair");
    // Values followed their names, not their position in the list.
    assert_eq!(count(&s, "SELECT value FROM v_player_attribute WHERE person_uid = 1 AND attribute = 'pace'"), 19);
    assert_eq!(count(&s, "SELECT value FROM v_player_attribute WHERE person_uid = 1 AND attribute = 'flair'"), 12);
}

fn index_sql(s: &Store) -> Vec<String> {
    s.connection()
        .prepare("SELECT name || ': ' || sql FROM sqlite_master WHERE type = 'index' AND sql IS NOT NULL ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

#[test]
fn indexes_are_rebuilt_after_a_write_and_restored_after_a_failure() {
    let mut s = Store::open_in_memory().unwrap();
    let fresh = index_sql(&s);
    assert!(fresh.iter().any(|i| i.starts_with("player_attribute_lookup")), "{fresh:?}");

    s.write_scan(&sample()).unwrap();
    assert_eq!(index_sql(&s), fresh);

    let mut bad = sample();
    bad.people[4].nation_uid = Some(999);
    assert!(s.write_scan(&bad).is_err());
    assert_eq!(index_sql(&s), fresh);
    // and they are used: a filter by name through the view still uses the lookup index
    let plan: Vec<String> = s
        .connection()
        .prepare("EXPLAIN QUERY PLAN SELECT person_uid FROM v_player_attribute WHERE attribute = 'pace' AND value >= 15")
        .unwrap()
        .query_map([], |r| r.get(3))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    assert!(plan.iter().any(|p| p.contains("player_attribute_lookup")), "{plan:?}");
    // the cache size is back to normal after a write
    assert_eq!(count(&s, "PRAGMA cache_size"), -2000);
}

#[test]
fn malformed_scans_are_rejected_before_writing() {
    let mut s = Store::open_in_memory().unwrap();
    let cases: Vec<(&str, Box<dyn Fn(&mut ScanData)>)> = vec![
        ("empty manager", Box::new(|d| d.manager_name = " ".into())),
        ("short attributes", Box::new(|d| d.people[0].player.as_mut().unwrap().attributes.pop().map(|_| ()).unwrap())),
        ("short positions", Box::new(|d| d.people[0].player.as_mut().unwrap().positions.clear())),
        ("player without player part", Box::new(|d| d.people[0].player = None)),
        ("staff with player part", Box::new(|d| d.people[4].player = d.people[0].player.clone())),
        ("duplicate team key", Box::new(|d| { let t = d.teams[0].clone(); d.teams.push(t); })),
        ("duplicate attribute name", Box::new(|d| d.player_attribute_keys[1] = "pace".into())),
    ];
    for (name, f) in cases {
        let mut d = sample();
        f(&mut d);
        let e = s.write_scan(&d).unwrap_err();
        assert!(matches!(e, StoreError::Invalid(_)), "{name}: {e}");
        assert_eq!(count(&s, "SELECT COUNT(*) FROM scan"), 0, "{name}");
    }
}

#[test]
fn a_scan_leaves_no_large_write_ahead_log_behind() {
    let db = TempDb::new("wal");
    let mut s = Store::open(&db.0).unwrap();
    s.write_scan(&sample()).unwrap();
    let wal = format!("{}-wal", db.0.display());
    let len = std::fs::metadata(&wal).map(|m| m.len()).unwrap_or(0);
    assert_eq!(len, 0, "the log should have been folded back into the database file");
    // and the data is all there
    assert_eq!(count(&s, "SELECT COUNT(*) FROM person"), 6);
}

#[test]
fn a_reference_to_something_not_written_rejects_the_whole_scan() {
    // Foreign keys are not enforced row by row during the bulk load (for speed), so the references
    // that come from the game are checked before commit. A bad one must still reject everything.
    let db = TempDb::new("bad-ref");
    let mut s = Store::open(&db.0).unwrap();
    s.write_scan(&sample()).unwrap();

    let mut bad = sample();
    bad.teams[0].club_uid = 999; // no such club
    let err = s.write_scan(&bad).unwrap_err().to_string();
    assert!(err.contains("team") && err.contains("club") && err.contains("nothing was saved"), "{err}");

    let mut bad = sample();
    bad.people[0].nation_uid = Some(424_242); // no such nation
    let err = s.write_scan(&bad).unwrap_err().to_string();
    assert!(err.contains("person") && err.contains("nation"), "{err}");

    // the first scan is untouched, and foreign keys are enforced again for everything else
    assert_eq!(count(&s, "SELECT COUNT(*) FROM scan"), 1);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM person"), 6);
    assert_eq!(count(&s, "PRAGMA foreign_keys"), 1);
}

#[test]
fn people_are_stored_whatever_order_they_arrive_in() {
    let mut reversed = sample();
    reversed.people.reverse();
    let a = Store::open_in_memory().unwrap();
    let mut a = a;
    a.write_scan(&sample()).unwrap();
    let mut b = Store::open_in_memory().unwrap();
    b.write_scan(&reversed).unwrap();
    for sql in [
        "SELECT group_concat(person_uid || ':' || display_name, ',') FROM (SELECT * FROM person ORDER BY person_uid)",
        "SELECT group_concat(person_uid || ':' || attribute_id || ':' || value, ',') FROM player_attribute",
        "SELECT COUNT(*) FROM person_snapshot",
    ] {
        let q = |s: &Store| s.connection().query_row(sql, [], |r| r.get::<_, Option<String>>(0).or_else(|_| r.get::<_, i64>(0).map(|n| Some(n.to_string())))).unwrap();
        assert_eq!(q(&a), q(&b), "{sql}");
    }
}

// ---- which save a scan belongs to: the game's save name, else the manager's name

fn named(save_name: Option<&str>) -> ScanData {
    let mut d = sample();
    d.save_name = save_name.map(String::from);
    d
}

fn saves(s: &Store) -> i64 {
    count(s, "SELECT COUNT(*) FROM save")
}

fn name_of(s: &Store, save_id: i64) -> Option<String> {
    s.connection().query_row("SELECT save_name FROM save WHERE save_id = ?1", [save_id], |r| r.get(0)).unwrap()
}

#[test]
fn the_same_manager_with_two_save_names_is_two_saves() {
    let mut s = Store::open_in_memory().unwrap();
    let a = s.write_scan(&named(Some("A"))).unwrap();
    s.shortlist_set(1, None, true).unwrap(); // on A's default list
    let b = s.write_scan(&named(Some("B"))).unwrap();

    assert_ne!(a.save_id, b.save_id);
    assert_eq!(saves(&s), 2);
    assert_eq!(b.snapshots_written, 6, "B starts its own history");
    assert_eq!(count(&s, "SELECT COUNT(*) FROM shortlist_list"), 2, "each save has its own default list");
    let on = |name: &str| {
        count(
            &s,
            &format!(
                "SELECT COUNT(*) FROM shortlist_entry e JOIN shortlist_list l ON l.list_id = e.list_id
                 JOIN save v ON v.save_id = l.save_id WHERE v.save_name = '{name}'"
            ),
        )
    };
    assert_eq!((on("A"), on("B")), (1, 0));
}

#[test]
fn the_first_named_scan_adopts_the_old_save() {
    let mut s = Store::open_in_memory().unwrap();
    let old = s.write_scan(&named(None)).unwrap();
    let a = s.write_scan(&named(Some("A"))).unwrap();
    assert_eq!(a.save_id, old.save_id);
    assert_eq!(name_of(&s, old.save_id).as_deref(), Some("A"));
    assert_eq!(saves(&s), 1);

    // The save now has a name, so a different name is a different career, not an adoption.
    let b = s.write_scan(&named(Some("B"))).unwrap();
    assert_ne!(b.save_id, old.save_id);
    assert_eq!(saves(&s), 2);
}

#[test]
fn a_scan_without_a_name_uses_the_newest_save_of_that_manager() {
    let mut s = Store::open_in_memory().unwrap();
    let a = s.write_scan(&named(Some("A"))).unwrap();
    let b = s.write_scan(&named(Some("B"))).unwrap();
    let unnamed = s.write_scan(&named(None)).unwrap();
    assert_eq!(unnamed.save_id, b.save_id);
    assert_eq!(name_of(&s, a.save_id).as_deref(), Some("A"));
    assert_eq!(name_of(&s, b.save_id).as_deref(), Some("B"), "an unreadable name never blanks a stored one");
    assert_eq!(saves(&s), 2);
}

#[test]
fn save_names_differing_only_in_case_are_one_save() {
    let mut s = Store::open_in_memory().unwrap();
    let first = s.write_scan(&named(Some("Test G - Liverpool"))).unwrap();
    let again = s.write_scan(&named(Some("test g - liverpool"))).unwrap();
    assert_eq!(again.save_id, first.save_id);
    assert_eq!(saves(&s), 1);
}

#[test]
fn a_blank_save_name_is_no_name() {
    let mut s = Store::open_in_memory().unwrap();
    let blank = s.write_scan(&named(Some("  "))).unwrap();
    assert_eq!(name_of(&s, blank.save_id), None);
    let a = s.write_scan(&named(Some("A"))).unwrap();
    assert_eq!(a.save_id, blank.save_id, "a real name adopts the save that had none");
    assert_eq!(saves(&s), 1);
}

#[test]
fn two_unclaimed_saves_adopt_the_newer() {
    let mut s = Store::open_in_memory().unwrap();
    let first = s.write_scan(&named(None)).unwrap();
    // A second save with the same manager name and a newer scan (what a merged old database can hold).
    s.connection().execute("INSERT INTO save (manager_name) VALUES ('G Infamous')", []).unwrap();
    s.connection()
        .execute(
            "INSERT INTO scan (save_id, game, game_version, layout_id, status)
             VALUES (2, 'FM27', '27.0.0.0', 'fm27-27.0', 'complete')",
            [],
        )
        .unwrap();
    let x = s.write_scan(&named(Some("X"))).unwrap();
    assert_eq!(x.save_id, 2);
    assert_ne!(x.save_id, first.save_id);
}

#[test]
fn adoption_is_rolled_back_when_the_scan_fails() {
    let mut s = Store::open_in_memory().unwrap();
    let old = s.write_scan(&named(None)).unwrap();
    let mut bad = named(Some("A"));
    bad.teams[0].club_uid = 999; // no such club: rejected after the write has begun
    assert!(s.write_scan(&bad).is_err());
    assert_eq!(name_of(&s, old.save_id), None, "the failed scan did not claim the save");
    assert_eq!(saves(&s), 1);
}

#[test]
fn summary_reports_the_save_name() {
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&named(Some("Test G - Liverpool"))).unwrap();
    let info = s.summary().unwrap().latest_scan.unwrap();
    assert_eq!(info.save_name.as_deref(), Some("Test G - Liverpool"));
    assert_eq!(info.manager_name, "G Infamous", "the manager name stays as the label");

    s.write_scan(&named(None)).unwrap(); // an unreadable name leaves the stored one alone
    assert_eq!(s.summary().unwrap().latest_scan.unwrap().save_name.as_deref(), Some("Test G - Liverpool"));
}

#[test]
fn adoption_is_reported_so_the_user_can_be_told() {
    let mut s = Store::open_in_memory().unwrap();
    assert!(!s.write_scan(&named(None)).unwrap().adopted_save, "nothing to adopt yet");
    assert!(s.write_scan(&named(Some("A"))).unwrap().adopted_save, "the old save was given its name");
    assert!(!s.write_scan(&named(Some("A"))).unwrap().adopted_save, "it already has it");
    assert!(!s.write_scan(&named(Some("B"))).unwrap().adopted_save, "a new career is not an adoption");
}

#[test]
fn a_scan_without_a_name_never_rewinds_a_named_save() {
    let mut s = Store::open_in_memory().unwrap();
    let mut july = named(Some("A"));
    july.game_date = Some("2026-07-01".into());
    s.write_scan(&july).unwrap();
    let mut september = july.clone();
    september.game_date = Some("2026-09-01".into());
    september.people[0].player.as_mut().unwrap().current_ability = 195;
    s.write_scan(&september).unwrap();

    // A scan whose save name could not be read (or from a game version with no such field), with an earlier date.
    let mut unnamed = named(None);
    unnamed.game_date = Some("2026-08-01".into());
    let sum = s.write_scan(&unnamed).unwrap();
    assert_eq!(sum.snapshots_rewound, 0, "it cannot tell that this is a reloaded save");
    assert_eq!(count(&s, "SELECT MAX(current_ability) FROM person_snapshot WHERE person_uid = 1"), 195);
}

// ---- Cloud and Local: the game allows one save name in each, so the flag is part of the identity

fn named_in(save_name: &str, cloud: Option<bool>) -> ScanData {
    let mut d = named(Some(save_name));
    d.save_cloud = cloud;
    d
}

fn cloud_of(s: &Store, save_id: i64) -> Option<bool> {
    let v: Option<i64> =
        s.connection().query_row("SELECT cloud FROM save WHERE save_id = ?1", [save_id], |r| r.get(0)).unwrap();
    v.map(|v| v != 0)
}

#[test]
fn the_same_save_name_in_cloud_and_local_is_two_saves() {
    let mut s = Store::open_in_memory().unwrap();
    let local = s.write_scan(&named_in("Test G - PSG", Some(false))).unwrap();
    let cloud = s.write_scan(&named_in("Test G - PSG", Some(true))).unwrap();
    assert_ne!(local.save_id, cloud.save_id);
    assert_eq!(saves(&s), 2);
    assert_eq!((cloud_of(&s, local.save_id), cloud_of(&s, cloud.save_id)), (Some(false), Some(true)));

    // Each is found again by its own flag, whatever was scanned in between.
    assert_eq!(s.write_scan(&named_in("Test G - PSG", Some(true))).unwrap().save_id, cloud.save_id);
    assert_eq!(s.write_scan(&named_in("test g - psg", Some(false))).unwrap().save_id, local.save_id);
    assert_eq!(saves(&s), 2);
}

#[test]
fn an_unknown_flag_uses_the_newest_save_with_that_name_and_changes_neither_flag() {
    let mut s = Store::open_in_memory().unwrap();
    let local = s.write_scan(&named_in("Test G - PSG", Some(false))).unwrap();
    let cloud = s.write_scan(&named_in("Test G - PSG", Some(true))).unwrap();
    let unknown = s.write_scan(&named_in("Test G - PSG", None)).unwrap();
    assert_eq!(unknown.save_id, cloud.save_id, "the newest of the two");
    assert_eq!((cloud_of(&s, local.save_id), cloud_of(&s, cloud.save_id)), (Some(false), Some(true)));
    assert_eq!(saves(&s), 2);
}

#[test]
fn a_known_flag_completes_a_save_scanned_without_one() {
    let mut s = Store::open_in_memory().unwrap();
    let first = s.write_scan(&named_in("A", None)).unwrap();
    assert_eq!(cloud_of(&s, first.save_id), None);
    let again = s.write_scan(&named_in("A", Some(true))).unwrap();
    assert_eq!(again.save_id, first.save_id);
    assert_eq!(cloud_of(&s, first.save_id), Some(true));
    assert_eq!(saves(&s), 1);
    // And an unreadable flag later does not blank it.
    s.write_scan(&named_in("A", None)).unwrap();
    assert_eq!(cloud_of(&s, first.save_id), Some(true));
}

#[test]
fn adoption_gives_the_save_its_flag_too() {
    let mut s = Store::open_in_memory().unwrap();
    let old = s.write_scan(&named(None)).unwrap();
    let a = s.write_scan(&named_in("A", Some(false))).unwrap();
    assert!(a.adopted_save);
    assert_eq!(a.save_id, old.save_id);
    assert_eq!(cloud_of(&s, old.save_id), Some(false));
}

#[test]
fn summary_reports_the_cloud_flag() {
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&named_in("A", Some(true))).unwrap();
    assert_eq!(s.summary().unwrap().latest_scan.unwrap().cloud, Some(true));
    s.write_scan(&named_in("A", None)).unwrap(); // an unreadable flag leaves the stored one alone
    assert_eq!(s.summary().unwrap().latest_scan.unwrap().cloud, Some(true));
}

/// A Cloud PSG career scanned in July and September (a CA change in September), written last so it is the newest save
/// of that name, after a Local PSG career.
fn two_psg_careers() -> Store {
    let mut s = Store::open_in_memory().unwrap();
    let mut local = named_in("Test G - PSG", Some(false));
    local.game_date = Some("2026-07-01".into());
    s.write_scan(&local).unwrap();
    let mut july = named_in("Test G - PSG", Some(true));
    july.game_date = Some("2026-07-01".into());
    s.write_scan(&july).unwrap();
    let mut september = july.clone();
    september.game_date = Some("2026-09-01".into());
    september.people[0].player.as_mut().unwrap().current_ability = 195;
    s.write_scan(&september).unwrap();
    s
}

#[test]
fn an_unknown_flag_scan_among_same_name_saves_never_rewinds() {
    let mut s = two_psg_careers();
    // The name was read, the flag was not: it may be either career, and it lands in the newest. Its earlier date must
    // not delete that career's September history.
    let mut unknown = named_in("Test G - PSG", None);
    unknown.game_date = Some("2026-08-01".into());
    let sum = s.write_scan(&unknown).unwrap();
    assert_eq!(sum.snapshots_rewound, 0);
    assert_eq!(count(&s, "SELECT MAX(current_ability) FROM person_snapshot WHERE person_uid = 1"), 195);
}

#[test]
fn an_unknown_flag_scan_in_a_save_with_a_known_flag_never_rewinds() {
    let mut s = Store::open_in_memory().unwrap();
    let mut july = named_in("Test G - PSG", Some(true));
    july.game_date = Some("2026-07-01".into());
    s.write_scan(&july).unwrap();
    let mut september = july.clone();
    september.game_date = Some("2026-09-01".into());
    september.people[0].player.as_mut().unwrap().current_ability = 195;
    s.write_scan(&september).unwrap();

    // Only one save has this name, but it is a Cloud save and this scan cannot say whether it is one.
    let mut unknown = named_in("Test G - PSG", None);
    unknown.game_date = Some("2026-08-01".into());
    assert_eq!(s.write_scan(&unknown).unwrap().snapshots_rewound, 0);
    assert_eq!(count(&s, "SELECT MAX(current_ability) FROM person_snapshot WHERE person_uid = 1"), 195);
}

#[test]
fn a_scan_with_both_name_and_flag_still_rewinds_its_own_save() {
    let mut s = two_psg_careers();
    let mut august = named_in("Test G - PSG", Some(true));
    august.game_date = Some("2026-08-01".into());
    assert_eq!(s.write_scan(&august).unwrap().snapshots_rewound, 1, "a reload of the Cloud career is still recognised");
}

#[test]
fn national_teams_and_their_squads_are_written_and_replaced() {
    let mut s = Store::open_in_memory().unwrap();
    let summary = s.write_scan(&sample()).unwrap();
    assert_eq!(summary.national_teams, 2);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM national_team"), 2);
    // Norway's senior team, its captain and its squad in the game's order
    assert_eq!(
        count(&s, "SELECT COUNT(*) FROM national_team WHERE nation_uid = 786 AND team_type = 0 AND is_women = 0
                   AND reputation = 6450 AND competition_uid = 500 AND captain_uid = 1"),
        1
    );
    assert_eq!(count(&s, "SELECT person_uid FROM national_squad WHERE position = 0"), 1);
    assert_eq!(count(&s, "SELECT person_uid FROM national_squad WHERE position = 1"), 3);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM national_squad"), 2);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM national_team WHERE nation_uid = 769 AND team_type = 10 AND is_women = 0"), 1);

    // the next scan replaces them
    let mut next = sample();
    next.national_teams.truncate(1);
    next.national_teams[0].squad = vec![3];
    s.write_scan(&next).unwrap();
    assert_eq!(count(&s, "SELECT COUNT(*) FROM national_team"), 1);
    assert_eq!(count(&s, "SELECT person_uid FROM national_squad"), 3);
}

#[test]
fn a_national_team_with_an_unknown_person_or_nation_is_refused_and_changes_nothing() {
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&sample()).unwrap();
    let before = dump(&s);
    let mut bad = sample();
    bad.national_teams[0].squad.push(999);
    assert!(matches!(s.write_scan(&bad), Err(StoreError::Invalid(_))));
    let mut twice = sample();
    twice.national_teams[0].squad = vec![1, 1];
    assert!(matches!(s.write_scan(&twice), Err(StoreError::Invalid(_))));
    let mut no_one = sample();
    no_one.national_teams[0].staff.push(fm_store::NationalStaff { person_uid: 999, job_type: 16 });
    assert!(matches!(s.write_scan(&no_one), Err(StoreError::Invalid(_))));
    let mut nowhere = sample();
    nowhere.national_teams[0].nation_uid = 1;
    assert!(matches!(s.write_scan(&nowhere), Err(StoreError::Invalid(_))));
    assert_eq!(dump(&s), before);
}

#[test]
fn a_player_on_loan_is_stored_at_the_borrowing_club_with_his_own_club_and_the_loan_end() {
    let mut d = sample();
    // the first player plays for club 101 on loan from club 100
    let p = d.people.iter_mut().find(|p| p.player.is_some() && p.contract.is_some()).unwrap();
    let uid = p.uid;
    let c = p.contract.as_mut().unwrap();
    c.team_key = Some(0x2000);
    c.club_uid = Some(101);
    c.loan_from_club_uid = Some(100);
    c.loan_until = Some("2027-06-30".into());
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();
    let row: (u32, Option<u32>, Option<String>) = s
        .connection()
        .query_row("SELECT club_uid, loan_from_club_uid, loan_until FROM contract WHERE person_uid = ?1", [uid], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .unwrap();
    assert_eq!(row, (101, Some(100), Some("2027-06-30".into())));
}

#[test]
fn a_club_profile_lists_its_players_out_on_loan_with_their_loans() {
    let mut d = sample();
    // the first player belongs to club 100 and plays for club 101 on loan
    let p = d.people.iter_mut().find(|p| p.player.is_some() && p.contract.is_some()).unwrap();
    let uid = p.uid;
    let c = p.contract.as_mut().unwrap();
    c.team_key = Some(0x2000);
    c.club_uid = Some(101);
    c.loan_from_club_uid = Some(100);
    c.loan_until = Some("2027-06-30".into());
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();

    let home = s.club_profile(100).unwrap().unwrap();
    assert!(home.players.iter().all(|r| r.uid != uid), "he plays elsewhere");
    assert_eq!(home.loaned_out.iter().map(|r| r.uid).collect::<Vec<_>>(), vec![uid]);
    let loan = home.loans.iter().find(|l| l.uid == uid).expect("his loan");
    assert_eq!(
        (loan.from_club.as_deref(), loan.at_club_uid, loan.at_club.as_deref(), loan.until.as_deref()),
        (Some("Manchester City"), Some(101), Some("Real Madrid C.F."), Some("2027-06-30"))
    );

    let away = s.club_profile(101).unwrap().unwrap();
    assert!(away.players.iter().any(|r| r.uid == uid), "in the borrowing club's squad");
    assert!(away.loaned_out.is_empty());
    assert_eq!(away.loans.iter().map(|l| (l.uid, l.from_club_uid)).collect::<Vec<_>>(), vec![(uid, 100)], "the loan of the player it borrowed");
}

#[test]
fn a_scan_with_attributes_on_the_wrong_scale_is_refused_and_changes_nothing() {
    let db = TempDb::new("attr_scale");
    let mut s = Store::open(&db.0).unwrap();
    s.write_scan(&sample()).unwrap();
    let before = dump(&s);

    // the game's raw 0-100 bytes instead of 0-20 (a player's, then a staff member's)
    let mut raw_player = sample();
    let pl = raw_player.people.iter_mut().find_map(|p| p.player.as_mut()).unwrap();
    pl.attributes[0] = 80;
    match s.write_scan(&raw_player) {
        Err(StoreError::Invalid(msg)) => assert!(msg.contains("is 80, outside 0-20"), "{msg}"),
        other => panic!("expected the scan to be refused, got {other:?}"),
    }
    assert_eq!(dump(&s), before);

    let mut raw_staff = sample();
    let st = raw_staff.people.iter_mut().find_map(|p| p.staff.as_mut()).unwrap();
    st.attributes[0] = 21;
    assert!(matches!(s.write_scan(&raw_staff), Err(StoreError::Invalid(_))));
    assert_eq!(dump(&s), before);

    // 0 and 20 are real values
    let mut edges = sample();
    let pl = edges.people.iter_mut().find_map(|p| p.player.as_mut()).unwrap();
    pl.attributes[0] = 0;
    pl.attributes[1] = 20;
    s.write_scan(&edges).unwrap();
}
