//! Schema version 11: saves are keyed by the game's save name, not the manager name.

mod common;

use std::path::Path;

use common::{count, TempDb};
use fm_store::{Store, SCHEMA_SQL, SCHEMA_VERSION};
use rusqlite::Connection;

/// Migrations 2..=10, in order (what a database from before version 11 went through).
const MIGRATIONS_TO_10: [&str; 9] = [
    include_str!("../../../db/migrations/002_verification.sql"),
    include_str!("../../../db/migrations/003_indexes.sql"),
    include_str!("../../../db/migrations/004_club_first_team.sql"),
    include_str!("../../../db/migrations/005_listed_for_loan.sql"),
    include_str!("../../../db/migrations/006_club_is_women.sql"),
    include_str!("../../../db/migrations/007_club_squad_stats.sql"),
    include_str!("../../../db/migrations/008_club_details.sql"),
    include_str!("../../../db/migrations/009_shortlists.sql"),
    include_str!("../../../db/migrations/010_default_shortlist.sql"),
];

/// Every table that holds a `save_id` or hangs off a list of a save.
const TABLES: [&str; 5] = ["save", "scan", "shortlist_list", "shortlist_entry", "person_note"];

/// A version 10 database holding two saves, each with a scan, a default list, an entry and a note.
fn version_10(path: &Path) {
    let conn = Connection::open(path).unwrap();
    conn.pragma_update(None, "foreign_keys", "ON").unwrap();
    conn.execute_batch(SCHEMA_SQL).unwrap();
    for sql in MIGRATIONS_TO_10 {
        conn.execute_batch(sql).unwrap();
    }
    let version: i64 = conn.query_row("SELECT MAX(version) FROM schema_version", [], |r| r.get(0)).unwrap();
    assert_eq!(version, 10, "the fixture must be a version 10 database");
    conn.execute_batch(
        "INSERT INTO save (save_id, manager_name) VALUES (1, 'G Infamous'), (2, 'Test G');
         INSERT INTO scan (save_id, game, game_version, layout_id, status)
             VALUES (1, 'FM27', '27.0.1.0', 'fm27-27.0', 'complete'), (2, 'FM27', '27.0.1.0', 'fm27-27.0', 'complete');
         INSERT INTO shortlist_list (list_id, save_id, name, is_default) VALUES (1, 1, 'Shortlist', 1), (2, 2, 'Shortlist', 1);
         INSERT INTO shortlist_entry (list_id, person_uid) VALUES (1, 5), (2, 6);
         INSERT INTO person_note (save_id, person_uid, note) VALUES (1, 5, 'good'), (2, 6, 'bad');",
    )
    .unwrap();
}

#[test]
fn migrating_a_version_10_database_keeps_everything() {
    let db = TempDb::new("migrate-11");
    version_10(&db.0);
    let before: Vec<i64> = {
        let conn = Connection::open(&db.0).unwrap();
        TABLES.iter().map(|t| conn.query_row(&format!("SELECT COUNT(*) FROM {t}"), [], |r| r.get(0)).unwrap()).collect()
    };

    let s = Store::open(&db.0).unwrap();

    // upgraded through 11 to the current version (12 added the national team tables, 20 added staff_job_preference)
    assert_eq!(count(&s, "SELECT MAX(version) FROM schema_version"), SCHEMA_VERSION);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM sqlite_master WHERE name = 'national_team'"), 1);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM sqlite_master WHERE name = 'staff_job_preference'"), 1);
    for (t, was) in TABLES.iter().zip(before) {
        assert_eq!(count(&s, &format!("SELECT COUNT(*) FROM {t}")), was, "{t} lost rows");
    }
    // Every id is kept, so everything that points at a save still does.
    assert_eq!(count(&s, "SELECT SUM(save_id) FROM save"), 3);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM scan JOIN save USING (save_id)"), 2);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM shortlist_list JOIN save USING (save_id)"), 2);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM person_note WHERE save_id = 2 AND note = 'bad'"), 1);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM pragma_foreign_key_check"), 0);
    // Foreign keys are back on for the connection the app uses.
    assert_eq!(count(&s, "PRAGMA foreign_keys"), 1);
    // Nothing has a save name yet: the first scan of each save adopts its row.
    assert_eq!(count(&s, "SELECT COUNT(*) FROM save WHERE save_name IS NOT NULL"), 0);
}

#[test]
fn two_saves_may_share_a_manager_name_but_not_a_save_name() {
    let db = TempDb::new("migrate-11-unique");
    version_10(&db.0);
    let s = Store::open(&db.0).unwrap();
    let conn = s.connection();

    conn.execute("INSERT INTO save (manager_name) VALUES ('G Infamous')", []).unwrap();
    conn.execute("INSERT INTO save (manager_name, save_name) VALUES ('G Infamous', 'G Infamous - Journey')", []).unwrap();
    assert!(
        conn.execute("INSERT INTO save (manager_name, save_name) VALUES ('X', 'g infamous - journey')", []).is_err(),
        "a save name that differs only by letter case is the same name"
    );
    // Any number of saves may have no name yet.
    conn.execute("INSERT INTO save (manager_name) VALUES ('Y')", []).unwrap();
}

#[test]
fn a_foreign_key_violation_unrelated_to_saves_does_not_block_the_migration() {
    let db = TempDb::new("migrate-11-unrelated");
    version_10(&db.0);
    {
        // A history row for a scan that does not exist: the bulk load does not enforce this one row by row.
        let conn = Connection::open(&db.0).unwrap();
        conn.pragma_update(None, "foreign_keys", "OFF").unwrap();
        conn.execute(
            "INSERT INTO person_snapshot (person_uid, scan_id, current_ability, potential_ability) VALUES (1, 999, 100, 100)",
            [],
        )
        .unwrap();
    }
    let s = Store::open(&db.0).expect("the migration only checks the tables that point at `save`");
    assert_eq!(count(&s, "SELECT MAX(version) FROM schema_version"), SCHEMA_VERSION);
}

#[test]
fn a_save_name_may_exist_once_per_cloud_flag() {
    let db = TempDb::new("migrate-11-cloud");
    version_10(&db.0);
    let s = Store::open(&db.0).unwrap();
    let conn = s.connection();
    let add = |name: &str, cloud: Option<i64>| {
        conn.execute("INSERT INTO save (manager_name, save_name, cloud) VALUES ('M', ?1, ?2)", rusqlite::params![name, cloud])
    };
    add("A", Some(0)).unwrap();
    add("A", Some(1)).unwrap();
    add("A", None).unwrap();
    assert!(add("a", Some(0)).is_err(), "the same name and flag, differing only by letter case");
    assert!(add("A", None).is_err(), "two saves with that name and no flag");
}
