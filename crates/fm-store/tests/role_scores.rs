//! `role_scores`: one score per role at every position rated 12+, now and at PA, equal to what the profile shows.

mod common;

use std::collections::HashMap;

use common::{data_with_full_players, GOLDEN};
use fm_store::role_scores::role_scores;
use fm_store::{roles, Store};

/// Harry Kane's attributes (1-20) and position ratings from the role golden file.
fn golden_kane() -> (HashMap<String, f64>, HashMap<String, i64>) {
    let golden: serde_json::Value = serde_json::from_str(GOLDEN).unwrap();
    let c = &golden["cases"][0];
    let attrs = c["attributes"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap())).collect();
    let ratings = c["ratings"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_i64().unwrap())).collect();
    (attrs, ratings)
}

#[test]
fn current_scores_match_roles_rate() {
    let (attrs, ratings) = golden_kane();
    let rated = roles::rate(&attrs, &ratings).unwrap();
    let rows = role_scores(&attrs, &ratings, Some("ST"), 150, 150, Some(30.0));
    let expected: Vec<(String, String, f64)> = rated
        .positions
        .iter()
        .flat_map(|p| p.roles.iter().map(move |r| (p.position.clone(), r.name.clone(), r.score)))
        .collect();
    let got: Vec<(String, String, f64)> = rows.iter().map(|r| (r.position.clone(), r.role.clone(), r.score)).collect();
    assert_eq!(got, expected);
    assert!(rows.iter().all(|r| r.score_at_pa.is_none()), "pa == ca leaves nothing to project");
}

#[test]
fn at_pa_scores_match_the_profile() {
    let (d, _) = data_with_full_players();
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();
    let profile = s.player_profile(3).unwrap().unwrap();
    let at = profile.at_pa.expect("uid 3 has PA above CA and a birth date");

    let attrs: HashMap<String, f64> = profile.attributes.iter().map(|a| (a.name.clone(), a.value as f64)).collect();
    let ratings: HashMap<String, i64> = profile.positions.iter().map(|p| (p.name.clone(), p.value)).collect();
    let (today, _) = s.reference_date().unwrap();
    let age: f64 = s
        .connection()
        .query_row("SELECT (julianday(?1) - julianday('2008-07-21')) / 365.25", [today], |r| r.get(0))
        .unwrap();
    let rows = role_scores(&attrs, &ratings, profile.best_position.as_deref(), profile.ca, profile.pa, Some(age));

    let at_roles = at.roles.expect("roles at PA");
    let mut checked = 0;
    for p in &at_roles.positions {
        for r in &p.roles {
            let row = rows.iter().find(|x| x.position == p.position && x.role == r.name).expect("a row for every role");
            let got = row.score_at_pa.expect("score at PA");
            assert!((got - r.score).abs() < 1e-9, "{} at {}: {got} vs {}", r.name, p.position, r.score);
            checked += 1;
        }
    }
    assert!(checked > 5, "only {checked} roles compared");
}

#[test]
fn no_birth_date_means_no_score_at_pa() {
    let (attrs, ratings) = golden_kane();
    let rows = role_scores(&attrs, &ratings, Some("ST"), 120, 170, None);
    assert!(!rows.is_empty());
    assert!(rows.iter().all(|r| r.score_at_pa.is_none()));
}

#[test]
fn no_position_rated_12_means_no_rows() {
    let (attrs, mut ratings) = golden_kane();
    for v in ratings.values_mut() {
        *v = 11;
    }
    assert!(role_scores(&attrs, &ratings, Some("ST"), 120, 170, Some(18.0)).is_empty());
}
