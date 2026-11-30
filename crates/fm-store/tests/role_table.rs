//! `player_role`: the scan stores every player's role scores, equal to what the profile shows.

mod common;

use std::collections::BTreeMap;

use common::{count, data_with_full_players, TempDb};
use fm_store::Store;
use rusqlite::Connection;

type Key = (String, String);

/// `(position, role) -> (score, score at PA)` as the table holds it for one player.
fn stored(s: &Store, uid: u32) -> BTreeMap<Key, (f64, Option<f64>)> {
    let mut st = s
        .connection()
        .prepare("SELECT position, role, score, score_at_pa FROM player_role WHERE person_uid = ?1")
        .unwrap();
    let rows = st
        .query_map([uid], |r| Ok(((r.get(0)?, r.get(1)?), (r.get(2)?, r.get(3)?))))
        .unwrap();
    rows.map(|r| r.unwrap()).collect()
}

#[test]
fn the_scan_stores_the_profiles_role_scores() {
    let (d, _) = data_with_full_players();
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();
    let uids: Vec<u32> = {
        let mut st = s.connection().prepare("SELECT person_uid FROM player").unwrap();
        st.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect()
    };
    let (mut compared, mut with_pa) = (0, 0);
    for uid in uids {
        let profile = s.player_profile(uid).unwrap().unwrap();
        let rows = stored(&s, uid);
        let mut want: BTreeMap<Key, (f64, Option<f64>)> = BTreeMap::new();
        for p in &profile.roles.as_ref().unwrap().positions {
            for r in &p.roles {
                want.insert((p.position.clone(), r.name.clone()), (r.score, None));
            }
        }
        if let Some(at) = profile.at_pa.as_ref().and_then(|a| a.roles.as_ref()) {
            for p in &at.positions {
                for r in &p.roles {
                    want.get_mut(&(p.position.clone(), r.name.clone())).expect("a current row").1 = Some(r.score);
                }
            }
        }
        assert_eq!(rows.len(), want.len(), "player {uid}");
        for (k, (score, at_pa)) in &want {
            let (got, got_pa) = rows.get(k).unwrap_or_else(|| panic!("player {uid} lacks {k:?}"));
            assert!((got - score).abs() < 1e-9, "player {uid} {k:?}: {got} vs {score}");
            match (got_pa, at_pa) {
                (Some(a), Some(b)) => assert!((a - b).abs() < 1e-9, "player {uid} {k:?} at PA: {a} vs {b}"),
                (None, None) => {}
                other => panic!("player {uid} {k:?} at PA differs: {other:?}"),
            }
            compared += 1;
            with_pa += at_pa.is_some() as i32;
        }
    }
    assert!(compared > 20, "only {compared} rows compared");
    assert!(with_pa > 5, "only {with_pa} rows with a score at PA");
}

#[test]
fn a_second_scan_replaces_the_rows() {
    let (d, _) = data_with_full_players();
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();
    let first = count(&s, "SELECT COUNT(*) FROM player_role");
    assert!(first > 0);
    s.write_scan(&d).unwrap();
    assert_eq!(count(&s, "SELECT COUNT(*) FROM player_role"), first);
}

#[test]
fn a_version_13_database_gains_an_empty_table_on_open() {
    let t = TempDb::new("role-table-13");
    {
        let (d, _) = data_with_full_players();
        let mut s = Store::open(&t.0).unwrap();
        s.write_scan(&d).unwrap();
    }
    {
        // what a version 13 database looks like: no player_role, no squad_tactic, schema_version 13
        let c = Connection::open(&t.0).unwrap();
        c.execute_batch("DROP TABLE player_role; DROP TABLE squad_tactic; ALTER TABLE person DROP COLUMN short_id; UPDATE schema_version SET version = 13;").unwrap();
    }
    let s = Store::open(&t.0).unwrap();
    assert_eq!(count(&s, "SELECT MAX(version) FROM schema_version"), fm_store::SCHEMA_VERSION);
    assert_eq!(fm_store::SCHEMA_VERSION, 23);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM player_role"), 0);
    assert!(count(&s, "SELECT COUNT(*) FROM player") > 0, "the players stay");
}

#[test]
fn a_version_14_database_gains_the_tactic_table_on_open() {
    let t = TempDb::new("tactic-table-14");
    {
        let (d, _) = data_with_full_players();
        let mut s = Store::open(&t.0).unwrap();
        s.write_scan(&d).unwrap();
    }
    {
        let c = Connection::open(&t.0).unwrap();
        c.execute_batch("DROP TABLE squad_tactic; ALTER TABLE person DROP COLUMN short_id; UPDATE schema_version SET version = 14;").unwrap();
    }
    let s = Store::open(&t.0).unwrap();
    assert_eq!(count(&s, "SELECT MAX(version) FROM schema_version"), fm_store::SCHEMA_VERSION);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM squad_tactic"), 0);
    assert!(count(&s, "SELECT COUNT(*) FROM player_role") > 0, "the role scores stay");
}

#[test]
fn a_version_15_database_gains_the_roles_column_on_open() {
    let t = TempDb::new("tactic-roles-15");
    {
        let (d, _) = data_with_full_players();
        let mut s = Store::open(&t.0).unwrap();
        s.write_scan(&d).unwrap();
    }
    {
        let c = Connection::open(&t.0).unwrap();
        c.execute_batch("ALTER TABLE squad_tactic DROP COLUMN roles; ALTER TABLE squad_tactic DROP COLUMN picked_players; ALTER TABLE squad_tactic DROP COLUMN mentality; ALTER TABLE squad_tactic DROP COLUMN instructions; ALTER TABLE person DROP COLUMN short_id; UPDATE schema_version SET version = 15;").unwrap();
    }
    let s = Store::open(&t.0).unwrap();
    assert_eq!(count(&s, "SELECT MAX(version) FROM schema_version"), fm_store::SCHEMA_VERSION);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM pragma_table_info('squad_tactic') WHERE name = 'roles'"), 1);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM pragma_table_info('squad_tactic') WHERE name = 'mentality'"), 1);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM pragma_table_info('squad_tactic') WHERE name = 'instructions'"), 1);
}
