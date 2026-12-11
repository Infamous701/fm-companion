//! The value estimate for players who are not for sale (`fm_store::value`, `models/fm27-value.json`): the Rust trees
//! give what the research script gave for the same inputs (`tests/data/value-golden.json`, written by
//! `research/value/fit.js`).

use serde::Deserialize;

#[derive(Deserialize)]
struct Golden {
    features: Vec<f64>,
    estimate: f64,
}

#[test]
fn matches_the_research_script() {
    let golden: Vec<Golden> = serde_json::from_str(include_str!("data/value-golden.json")).unwrap();
    assert!(golden.len() >= 10);
    for g in &golden {
        let got = fm_store::value::estimate(&g.features);
        assert!((got - g.estimate).abs() <= 1.0 + g.estimate * 1e-9, "{got} vs {}", g.estimate);
    }
}

#[test]
fn a_better_player_is_worth_more() {
    let golden: Vec<Golden> = serde_json::from_str(include_str!("data/value-golden.json")).unwrap();
    // the golden rows run from the lowest to the highest ability
    let first = fm_store::value::estimate(&golden[0].features);
    let last = fm_store::value::estimate(&golden[golden.len() - 1].features);
    assert!(last > first * 10.0, "{first} -> {last}");
}

mod common;

use common::{count, sample};
use fm_store::Store;

/// Player 1 of the sample, not for sale this scan (the game then gives no value), at `date` in the game.
fn not_for_sale(data: &mut fm_store::ScanData, date: &str) {
    data.game_date = Some(date.into());
    let p = data.people.iter_mut().find(|p| p.uid == 1).unwrap();
    p.contract.as_mut().unwrap().not_for_sale = true;
    p.player.as_mut().unwrap().value = None;
}

#[test]
fn a_player_not_for_sale_gets_an_estimate() {
    let mut data = sample();
    not_for_sale(&mut data, "2030-09-01");
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&data).unwrap();
    assert!(count(&s, "SELECT value FROM player WHERE person_uid = 1") > 0);
    assert_eq!(count(&s, "SELECT value_is_estimate FROM player WHERE person_uid = 1"), 1);
    assert_eq!(count(&s, "SELECT value_as_of IS NULL FROM player WHERE person_uid = 1"), 1);
    // the others keep the game's own value, unmarked
    assert_eq!(count(&s, "SELECT COUNT(*) FROM player WHERE person_uid <> 1 AND value_is_estimate = 1"), 0);
    // and the history keeps only the game's values
    assert_eq!(count(&s, "SELECT COUNT(*) FROM person_snapshot WHERE person_uid = 1 AND value IS NOT NULL"), 0);
    let row = &s.list_players(&fm_store::Query { filters: Vec::new(), sort: None, then_by: Vec::new(), offset: 0, limit: 50, columns: Vec::new() })
        .unwrap()
        .rows
        .into_iter()
        .find(|r| r.uid == 1)
        .unwrap()
        .clone();
    assert!(row.not_for_sale && row.value_estimate && row.value_as_of.is_none() && row.value.is_some());
    let p = s.player_profile(1).unwrap().unwrap();
    assert!(p.value_estimate && p.value_as_of.is_none() && p.value == row.value);
}

/// The estimate follows how the game values his club's other first-team players: one club-mate the game values 64
/// times higher moves it 64^(1/3) = 4 times higher (shrunk by n / (n + 2) with n = 1).
#[test]
fn the_estimate_follows_the_club() {
    let estimate_with_mate_at = |mate_value: u32| {
        let mut data = sample();
        not_for_sale(&mut data, "2030-09-01");
        let mut mate = common::player(5, "Club Mate", Some(786), Some(0x1000), 150, 160);
        mate.player.as_mut().unwrap().value = Some(mate_value);
        data.people.push(mate);
        let mut s = Store::open_in_memory().unwrap();
        s.write_scan(&data).unwrap();
        count(&s, "SELECT value FROM player WHERE person_uid = 1") as f64
    };
    let low = estimate_with_mate_at(1_000_000);
    let high = estimate_with_mate_at(64_000_000);
    assert!((high / low - 4.0).abs() < 0.01, "{low} -> {high}");
}

/// An estimate is trimmed near the most the game values anyone in the scan but not capped: a player the model
/// rates far above everyone the game values is shown above them.
#[test]
fn the_estimate_can_pass_the_games_top_value() {
    let mut data = sample();
    not_for_sale(&mut data, "2030-09-01");
    for p in data.people.iter_mut().filter(|p| p.uid != 1) {
        if let Some(pl) = p.player.as_mut() {
            pl.value = pl.value.map(|_| 1_000);
        }
    }
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&data).unwrap();
    assert!(count(&s, "SELECT COUNT(*) FROM player WHERE value_is_estimate = 0 AND value = 1000") > 0);
    let v = count(&s, "SELECT value FROM player WHERE person_uid = 1");
    assert!(v > 1_000, "{v}: above everyone the game values");
}

#[test]
fn the_last_value_the_game_gave_comes_first() {
    let mut data = sample();
    data.game_date = Some("2030-07-10".into());
    data.people.iter_mut().find(|p| p.uid == 1).unwrap().player.as_mut().unwrap().value = Some(86_600_000);
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&data).unwrap();
    not_for_sale(&mut data, "2030-09-01");
    s.write_scan(&data).unwrap();
    assert_eq!(count(&s, "SELECT value FROM player WHERE person_uid = 1"), 86_600_000);
    assert_eq!(count(&s, "SELECT value_is_estimate FROM player WHERE person_uid = 1"), 1);
    let as_of: String = s.connection().query_row("SELECT value_as_of FROM player WHERE person_uid = 1", [], |r| r.get(0)).unwrap();
    assert_eq!(as_of, "2030-07-10");
    let p = s.player_profile(1).unwrap().unwrap();
    assert_eq!((p.value, p.value_as_of.as_deref()), (Some(86_600_000), Some("2030-07-10")));
}

#[test]
fn a_value_more_than_a_year_old_is_not_used() {
    let mut data = sample();
    data.game_date = Some("2029-07-10".into());
    data.people.iter_mut().find(|p| p.uid == 1).unwrap().player.as_mut().unwrap().value = Some(86_600_000);
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&data).unwrap();
    not_for_sale(&mut data, "2030-09-01");
    s.write_scan(&data).unwrap();
    assert_ne!(count(&s, "SELECT value FROM player WHERE person_uid = 1"), 86_600_000, "an estimate instead");
    assert_eq!(count(&s, "SELECT value_as_of IS NULL FROM player WHERE person_uid = 1"), 1);
}

#[test]
fn a_version_36_database_gains_the_column_on_open() {
    let t = common::TempDb::new("value-36");
    {
        let mut s = Store::open(&t.0).unwrap();
        s.write_scan(&sample()).unwrap();
    }
    {
        let c = rusqlite::Connection::open(&t.0).unwrap();
        c.execute_batch("ALTER TABLE player DROP COLUMN value_as_of; UPDATE schema_version SET version = 36;").unwrap();
    }
    let s = Store::open(&t.0).unwrap();
    assert_eq!(count(&s, "SELECT MAX(version) FROM schema_version"), fm_store::SCHEMA_VERSION);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM player WHERE value_as_of IS NOT NULL"), 0);
    assert!(count(&s, "SELECT COUNT(*) FROM player") > 0, "the players stay");
}
