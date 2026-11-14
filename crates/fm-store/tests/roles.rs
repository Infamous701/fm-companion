//! The Rust role ratings against (1) an independent JS implementation of the formula in
//! `roles/fm27.json`, on real players from an FM27 scan, and (2) the order FM27 itself lists the roles
//! in, for lists the model reproduces exactly (a regression guard, not an accuracy claim).

use std::collections::HashMap;

use serde_json::Value;

const GOLDEN: &str = include_str!("fixtures/roles_golden.json");

fn floats(v: &Value) -> HashMap<String, f64> {
    v.as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap())).collect()
}

fn ints(v: &Value) -> HashMap<String, i64> {
    v.as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_i64().unwrap())).collect()
}

#[test]
fn matches_the_independent_implementation() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let cases = golden["cases"].as_array().unwrap();
    assert!(cases.len() >= 8);
    for c in cases {
        let who = c["player"].as_str().unwrap();
        let got = fm_store::roles::rate(&floats(&c["attributes"]), &ints(&c["ratings"])).unwrap_or_else(|| panic!("{who}: no roles"));
        let want = &c["expected"];
        let positions = want["positions"].as_array().unwrap();
        assert_eq!(got.positions.len(), positions.len(), "{who}: positions");
        for (g, w) in got.positions.iter().zip(positions) {
            assert_eq!(g.position, w["position"].as_str().unwrap(), "{who}");
            assert_eq!(g.rating, w["rating"].as_i64().unwrap(), "{who} {}", g.position);
            let roles = w["roles"].as_array().unwrap();
            assert_eq!(g.roles.len(), roles.len(), "{who} {}: role count", g.position);
            for (gr, wr) in g.roles.iter().zip(roles) {
                assert_eq!(gr.name, wr["name"].as_str().unwrap(), "{who} {}: order", g.position);
                let s = wr["score"].as_f64().unwrap();
                assert!((gr.score - s).abs() < 1e-9, "{who} {} {}: got {}, want {s}", g.position, gr.name, gr.score);
            }
        }
        let best = &want["best"];
        assert_eq!(got.best.name, best["name"].as_str().unwrap(), "{who}: best role");
        assert_eq!(got.best.position, best["position"].as_str().unwrap(), "{who}: best position");
    }
}

#[test]
fn reproduces_the_order_the_game_lists() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let orders = golden["game_orders"].as_array().unwrap();
    assert!(orders.len() >= 10, "{} game orders", orders.len());
    for o in orders {
        let (who, pos) = (o["player"].as_str().unwrap(), o["position"].as_str().unwrap());
        let got = fm_store::roles::rate(&floats(&o["attributes"]), &ints(&o["ratings"])).unwrap();
        let list = got.positions.iter().find(|p| p.position == pos).unwrap_or_else(|| panic!("{who}: no {pos} list"));
        let names: Vec<&str> = list.roles.iter().map(|r| r.name.as_str()).collect();
        let game: Vec<&str> = o["order"].as_array().unwrap().iter().map(|v| v.as_str().unwrap()).collect();
        assert_eq!(names, game, "{who} at {pos}");
    }
}

#[test]
fn roles_carry_their_attributes_for_highlighting() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let c = &golden["cases"][0];
    let got = fm_store::roles::rate(&floats(&c["attributes"]), &ints(&c["ratings"])).unwrap();
    let role = &got.positions[0].roles[0];
    assert!(!role.key.is_empty());
    assert!(role.key.iter().all(|a| c["attributes"].get(a).is_some()), "key attributes are attribute names");
    assert!(role.preferable.iter().all(|a| c["attributes"].get(a).is_some()));
}
