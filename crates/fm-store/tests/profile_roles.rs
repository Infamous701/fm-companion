//! The profile's role ratings and the "at PA" projection that follows his best role, end to end through
//! the database: a player with a full set of attributes and position ratings (a real striker's, from the
//! role golden file) is written with `write_scan` and read back with `player_profile`.

mod common;

use common::sample;
use fm_store::Store;
use serde_json::Value;

const GOLDEN: &str = include_str!("fixtures/roles_golden.json");

/// The sample scan with every player given the first golden player's full attributes and ratings.
fn data_with_full_players() -> (fm_store::ScanData, Value) {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let c = golden["cases"][0].clone(); // Harry Kane, a striker
    let attrs = c["attributes"].as_object().unwrap();
    let ratings = c["ratings"].as_object().unwrap();
    let mut d = sample();
    d.player_attribute_keys = attrs.keys().cloned().collect();
    d.position_keys = ratings.keys().cloned().collect();
    let a: Vec<u8> = attrs.values().map(|v| v.as_u64().unwrap() as u8).collect();
    let p: Vec<u8> = ratings.values().map(|v| v.as_u64().unwrap() as u8).collect();
    for person in d.people.iter_mut() {
        if let Some(pl) = person.player.as_mut() {
            pl.attributes = a.clone();
            pl.positions = p.clone();
        }
        if person.uid == 3 {
            person.birth_date = Some("2008-07-21".into());
            let pl = person.player.as_mut().unwrap();
            pl.current_ability = 120;
            pl.potential_ability = 170;
            pl.best_position = Some("ST".into());
        }
        if person.uid == 2 {
            let pl = person.player.as_mut().unwrap();
            pl.potential_ability = pl.current_ability; // nothing left to grow
        }
    }
    (d, c)
}

#[test]
fn profile_has_role_ratings_with_the_best_role() {
    let (d, kane) = data_with_full_players();
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();
    let p = s.player_profile(3).unwrap().unwrap();
    let roles = p.roles.expect("roles");
    let want = &kane["expected"]["best"];
    assert_eq!((roles.best.name.as_str(), roles.best.position.as_str()), (want["name"].as_str().unwrap(), want["position"].as_str().unwrap()));
    assert!((roles.best.score - want["score"].as_f64().unwrap()).abs() < 1e-9);
    assert!(roles.positions.iter().all(|pr| pr.rating >= 12));
    assert!(roles.close > 0.0);
}

#[test]
fn at_pa_follows_the_best_roles_position() {
    let (d, _) = data_with_full_players();
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();
    let p = s.player_profile(3).unwrap().unwrap();
    let now = p.roles.as_ref().unwrap();
    let at = p.at_pa.expect("at_pa");
    assert_eq!(at.target, 170);
    assert_eq!(at.position, now.best.position);
    assert_eq!(at.based_on.as_ref(), Some(&now.best));
    assert!(!at.attributes.is_empty());
    let at_roles = at.roles.expect("roles at PA");
    // He grows, so his best role rates higher at PA; his position ratings stay as they are.
    assert!(at_roles.best.score > now.best.score, "{} vs {}", at_roles.best.score, now.best.score);
    let ratings = |r: &fm_store::PlayerRoles| r.positions.iter().map(|x| (x.position.clone(), x.rating)).collect::<Vec<_>>();
    assert_eq!(ratings(&at_roles), ratings(now));
}

#[test]
fn nothing_to_project_when_pa_is_not_above_ca() {
    let (d, _) = data_with_full_players();
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();
    let p = s.player_profile(2).unwrap().unwrap();
    assert!(p.at_pa.is_none());
    assert!(p.roles.is_some(), "roles do not depend on PA");
}
