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
        c.execute_batch("DROP TABLE player_role; DROP TABLE squad_tactic; ALTER TABLE person DROP COLUMN short_id; ALTER TABLE contract DROP COLUMN loan_until; ALTER TABLE club DROP COLUMN wage_payroll; ALTER TABLE scan DROP COLUMN warnings; ALTER TABLE club DROP COLUMN transfer_available; ALTER TABLE club DROP COLUMN transfer_spent; DROP TABLE IF EXISTS player_season_stats; ALTER TABLE player DROP COLUMN condition; ALTER TABLE player DROP COLUMN match_sharpness; ALTER TABLE player DROP COLUMN value_as_of; UPDATE schema_version SET version = 13;").unwrap();
    }
    let s = Store::open(&t.0).unwrap();
    assert_eq!(count(&s, "SELECT MAX(version) FROM schema_version"), fm_store::SCHEMA_VERSION);
    assert_eq!(fm_store::SCHEMA_VERSION, 37);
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
        c.execute_batch("DROP TABLE squad_tactic; ALTER TABLE person DROP COLUMN short_id; ALTER TABLE contract DROP COLUMN loan_until; ALTER TABLE club DROP COLUMN wage_payroll; ALTER TABLE scan DROP COLUMN warnings; ALTER TABLE club DROP COLUMN transfer_available; ALTER TABLE club DROP COLUMN transfer_spent; DROP TABLE IF EXISTS player_season_stats; ALTER TABLE player DROP COLUMN condition; ALTER TABLE player DROP COLUMN match_sharpness; ALTER TABLE player DROP COLUMN value_as_of; UPDATE schema_version SET version = 14;").unwrap();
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
        c.execute_batch("ALTER TABLE squad_tactic DROP COLUMN roles; ALTER TABLE squad_tactic DROP COLUMN picked_players; ALTER TABLE squad_tactic DROP COLUMN mentality; ALTER TABLE squad_tactic DROP COLUMN instructions; ALTER TABLE squad_tactic DROP COLUMN source; ALTER TABLE person DROP COLUMN short_id; ALTER TABLE contract DROP COLUMN loan_until; ALTER TABLE club DROP COLUMN wage_payroll; ALTER TABLE scan DROP COLUMN warnings; ALTER TABLE club DROP COLUMN transfer_available; ALTER TABLE club DROP COLUMN transfer_spent; DROP TABLE IF EXISTS player_season_stats; ALTER TABLE player DROP COLUMN condition; ALTER TABLE player DROP COLUMN match_sharpness; ALTER TABLE player DROP COLUMN value_as_of; UPDATE schema_version SET version = 15;").unwrap();
    }
    let s = Store::open(&t.0).unwrap();
    assert_eq!(count(&s, "SELECT MAX(version) FROM schema_version"), fm_store::SCHEMA_VERSION);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM pragma_table_info('squad_tactic') WHERE name = 'roles'"), 1);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM pragma_table_info('squad_tactic') WHERE name = 'mentality'"), 1);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM pragma_table_info('squad_tactic') WHERE name = 'instructions'"), 1);
}

/// The Versus tab's role ranking runs on the stored role scores: with full attributes the player has a role, the
/// ranking lists him once among his league's first-team peers, best first, with every column filled, in every mode.
#[test]
fn the_versus_ranking_reads_the_stored_role_scores() {
    let (mut d, _) = data_with_full_players();
    let haaland = d.people.iter().find(|p| p.uid == 1).unwrap().clone();
    // two peers in his first team: one a little weaker, one without a birth date
    let mut weaker = haaland.clone();
    weaker.uid = 30;
    weaker.display_name = "Weaker Striker".into();
    {
        let pl = weaker.player.as_mut().unwrap();
        pl.attributes.iter_mut().for_each(|a| *a = a.saturating_sub(2).max(1));
        pl.current_ability = 150;
        pl.potential_ability = 160;
    }
    let mut undated = haaland.clone();
    undated.uid = 31;
    undated.display_name = "Undated Striker".into();
    undated.birth_date = None;
    d.people.push(weaker);
    d.people.push(undated);
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();

    for mode in [None, Some("forecast"), Some("pa")] {
        let vs = s.player_vs_league(1, None, false, None, mode).unwrap().expect("player 1 has a club and league");
        assert!(vs.role_name.is_some(), "{mode:?}: a role to rank by");
        let ladder = &vs.ladder;
        assert!(ladder.len() >= 3, "{mode:?}: the player and both peers, got {}", ladder.len());
        assert_eq!(ladder.iter().filter(|e| e.is_player).count(), 1, "{mode:?}");
        assert_eq!(ladder[0].rank, 1);
        assert!(ladder.windows(2).all(|w| w[0].place < w[1].place && w[0].rank <= w[1].rank && w[0].score >= w[1].score));
        let weaker = ladder.iter().find(|e| e.person_uid == 30).expect("the weaker peer is ranked");
        assert!(weaker.score < ladder.iter().find(|e| e.is_player).unwrap().score, "{mode:?}: weaker attributes score lower");
        assert_eq!((weaker.ca, weaker.pa), (Some(150), Some(160)));
        assert!(weaker.forecast_ca.is_some(), "3Y CA falls back to CA");
        assert!(ladder.iter().all(|e| !e.name.is_empty() && e.ca.is_some() && e.pa.is_some()));
        assert!(ladder.iter().all(|e| e.age.map_or(true, |a| (10..50).contains(&a))));
        assert_eq!(ladder.iter().find(|e| e.person_uid == 31).unwrap().age, None, "no birth date, no age");
        // the picker's scores are the stored ones, so the active role's score is the ranking's
        let picked = vs.available_roles.iter().find(|r| Some(&r.role) == vs.role_name.as_ref()).unwrap();
        let me = ladder.iter().find(|e| e.is_player).unwrap();
        assert!((picked.score - me.score).abs() < 0.051, "{mode:?}: picker {} vs ranking {}", picked.score, me.score);
    }
}

#[test]
fn a_version_25_database_marks_its_stored_tactic_as_read_from_the_save_file() {
    let t = TempDb::new("tactic-source-25");
    {
        let (d, _) = data_with_full_players();
        let mut s = Store::open(&t.0).unwrap();
        let sum = s.write_scan(&d).unwrap();
        let read = fm_store::TacticOutcome::Read {
            from_game: true,
            name: "Mine".into(),
            positions: vec!["GK".into()],
            roles: Vec::new(),
            picked_players: Vec::new(),
            mentality: None,
            instructions: Vec::new(),
            saved_at: None,
        };
        s.set_squad_tactic(sum.save_id, &read).unwrap();
    }
    {
        let c = Connection::open(&t.0).unwrap();
        c.execute_batch("ALTER TABLE squad_tactic DROP COLUMN source; ALTER TABLE contract DROP COLUMN loan_until; ALTER TABLE club DROP COLUMN wage_payroll; ALTER TABLE scan DROP COLUMN warnings; ALTER TABLE club DROP COLUMN transfer_available; ALTER TABLE club DROP COLUMN transfer_spent; DROP TABLE IF EXISTS player_season_stats; ALTER TABLE player DROP COLUMN condition; ALTER TABLE player DROP COLUMN match_sharpness; ALTER TABLE player DROP COLUMN value_as_of; UPDATE schema_version SET version = 25;").unwrap();
    }
    let s = Store::open(&t.0).unwrap();
    assert_eq!(count(&s, "SELECT MAX(version) FROM schema_version"), fm_store::SCHEMA_VERSION);
    // before version 26 every tactic came from the save file
    assert_eq!(count(&s, "SELECT COUNT(*) FROM squad_tactic WHERE source = 'save'"), 1);
}

#[test]
fn a_version_28_database_gains_the_payroll_column_on_open() {
    let t = TempDb::new("wage-payroll-28");
    {
        let (d, _) = data_with_full_players();
        let mut s = Store::open(&t.0).unwrap();
        s.write_scan(&d).unwrap();
    }
    {
        let c = Connection::open(&t.0).unwrap();
        c.execute_batch("ALTER TABLE club DROP COLUMN wage_payroll; ALTER TABLE scan DROP COLUMN warnings; ALTER TABLE club DROP COLUMN transfer_available; ALTER TABLE club DROP COLUMN transfer_spent; DROP TABLE IF EXISTS player_season_stats; ALTER TABLE player DROP COLUMN condition; ALTER TABLE player DROP COLUMN match_sharpness; ALTER TABLE player DROP COLUMN value_as_of; UPDATE schema_version SET version = 28;").unwrap();
    }
    let s = Store::open(&t.0).unwrap();
    assert_eq!(count(&s, "SELECT MAX(version) FROM schema_version"), fm_store::SCHEMA_VERSION);
    // the clubs stay, with no payroll until the next scan
    assert!(count(&s, "SELECT COUNT(*) FROM club") > 0);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM club WHERE wage_payroll IS NOT NULL"), 0);
}

#[test]
fn a_version_29_database_gains_the_season_stats_table_on_open() {
    let t = TempDb::new("season-stats-29");
    {
        let (d, _) = data_with_full_players();
        let mut s = Store::open(&t.0).unwrap();
        s.write_scan(&d).unwrap();
    }
    {
        let c = Connection::open(&t.0).unwrap();
        c.execute_batch("DROP TABLE player_season_stats; ALTER TABLE scan DROP COLUMN warnings; ALTER TABLE club DROP COLUMN transfer_available; ALTER TABLE club DROP COLUMN transfer_spent; DROP TABLE IF EXISTS player_season_stats; ALTER TABLE player DROP COLUMN condition; ALTER TABLE player DROP COLUMN match_sharpness; ALTER TABLE player DROP COLUMN value_as_of; UPDATE schema_version SET version = 29;").unwrap();
    }
    let s = Store::open(&t.0).unwrap();
    assert_eq!(count(&s, "SELECT MAX(version) FROM schema_version"), fm_store::SCHEMA_VERSION);
    // the players stay, with no statistics until the next scan
    assert!(count(&s, "SELECT COUNT(*) FROM player") > 0);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM player_season_stats"), 0);
}

#[test]
fn a_version_30_database_gains_scan_warnings_on_open_and_keeps_its_scans() {
    let t = TempDb::new("scan-warnings-30");
    {
        let (d, _) = data_with_full_players();
        let mut s = Store::open(&t.0).unwrap();
        s.write_scan(&d).unwrap();
    }
    {
        let c = Connection::open(&t.0).unwrap();
        c.execute_batch("ALTER TABLE scan DROP COLUMN warnings; ALTER TABLE club DROP COLUMN transfer_available; ALTER TABLE club DROP COLUMN transfer_spent; ALTER TABLE player_season_stats DROP COLUMN minutes; ALTER TABLE player_season_stats DROP COLUMN xg; ALTER TABLE player_season_stats DROP COLUMN xa; ALTER TABLE player_season_stats DROP COLUMN passes_attempted; ALTER TABLE player_season_stats DROP COLUMN passes_completed; ALTER TABLE player_season_stats DROP COLUMN key_passes; ALTER TABLE player_season_stats DROP COLUMN chances_created; ALTER TABLE player_season_stats DROP COLUMN progressive_passes; ALTER TABLE player_season_stats DROP COLUMN dribbles; ALTER TABLE player_season_stats DROP COLUMN shots; ALTER TABLE player_season_stats DROP COLUMN shots_on_target; ALTER TABLE player_season_stats DROP COLUMN crosses_attempted; ALTER TABLE player_season_stats DROP COLUMN crosses_completed; ALTER TABLE player_season_stats DROP COLUMN offsides; ALTER TABLE player_season_stats DROP COLUMN tackles_attempted; ALTER TABLE player_season_stats DROP COLUMN tackles_won; ALTER TABLE player_season_stats DROP COLUMN key_tackles; ALTER TABLE player_season_stats DROP COLUMN interceptions; ALTER TABLE player_season_stats DROP COLUMN headers_attempted; ALTER TABLE player_season_stats DROP COLUMN headers_won; ALTER TABLE player_season_stats DROP COLUMN key_headers; ALTER TABLE player_season_stats DROP COLUMN shots_blocked; ALTER TABLE player_season_stats DROP COLUMN clearances; ALTER TABLE player_season_stats DROP COLUMN possession_won; ALTER TABLE player_season_stats DROP COLUMN possession_lost; ALTER TABLE player_season_stats DROP COLUMN sprints; ALTER TABLE player_season_stats DROP COLUMN distance; ALTER TABLE player_season_stats DROP COLUMN goals_conceded; ALTER TABLE player_season_stats DROP COLUMN clean_sheets; ALTER TABLE player_season_stats DROP COLUMN saves_held; ALTER TABLE player_season_stats DROP COLUMN saves_parried; ALTER TABLE player_season_stats DROP COLUMN saves_tipped; ALTER TABLE player_season_stats DROP COLUMN xg_faced; ALTER TABLE player_season_stats DROP COLUMN xgot_faced; DROP INDEX player_season_stats_club; ALTER TABLE player_season_stats DROP COLUMN ago; ALTER TABLE player_season_stats DROP COLUMN calendar; CREATE INDEX player_season_stats_club ON player_season_stats (club_uid, season); ALTER TABLE player DROP COLUMN condition; ALTER TABLE player DROP COLUMN match_sharpness; ALTER TABLE player DROP COLUMN value_as_of; UPDATE schema_version SET version = 30;").unwrap();
    }
    let s = Store::open(&t.0).unwrap();
    assert_eq!(count(&s, "SELECT MAX(version) FROM schema_version"), fm_store::SCHEMA_VERSION);
    let latest = s.summary().unwrap().latest_scan.unwrap();
    assert!(latest.warnings.is_empty(), "an older scan has none");
}

#[test]
fn the_latest_scan_lists_what_it_could_not_read() {
    let t = TempDb::new("scan-warnings");
    let (d, _) = data_with_full_players();
    let mut s = Store::open(&t.0).unwrap();
    let sum = s.write_scan(&d).unwrap();
    let said = vec!["Season statistics could not be read this time.".to_string(), "Two\nlines become one.".to_string()];
    s.set_scan_warnings(sum.scan_id, &said).unwrap();
    assert_eq!(
        s.summary().unwrap().latest_scan.unwrap().warnings,
        vec!["Season statistics could not be read this time.", "Two lines become one."]
    );
    s.set_scan_warnings(sum.scan_id, &[]).unwrap();
    assert!(s.summary().unwrap().latest_scan.unwrap().warnings.is_empty());
}
