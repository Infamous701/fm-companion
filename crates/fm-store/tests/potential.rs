//! The Rust projection against golden values from the research implementation
//! (`research/potential/from-json.js` logic): six real players from FM27 scans, the last a 43-year-old
//! whose PA is 103 above his CA (beyond the regression's range, so the CA fit spreads the rest).

use std::collections::HashMap;

use serde_json::Value;

const GOLDEN: &str = include_str!("fixtures/potential_golden.json");

#[test]
fn matches_the_research_implementation() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let cases = golden["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 6);
    for (i, c) in cases.iter().enumerate() {
        let attrs: HashMap<String, f64> =
            c["attributes"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap())).collect();
        let got = fm_store::potential::project(
            c["position"].as_str().unwrap(),
            c["age_years"].as_f64().unwrap(),
            c["ca"].as_f64().unwrap(),
            c["target"].as_f64().unwrap(),
            &attrs,
        )
        .unwrap_or_else(|| panic!("case {i}: no projection"));
        let expected = c["expected"].as_object().unwrap();
        assert_eq!(got.len(), expected.len(), "case {i}: attribute count");
        for p in &got {
            let want = expected[&p.name].as_f64().unwrap();
            assert!((p.value - want).abs() < 1e-9, "case {i} {}: got {}, want {want}", p.name, p.value);
        }
    }
}

#[test]
fn feet_stay_and_the_ceiling_rises() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let c = &golden["cases"][0];
    let attrs: HashMap<String, f64> =
        c["attributes"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap())).collect();
    let got = fm_store::potential::project(
        c["position"].as_str().unwrap(),
        c["age_years"].as_f64().unwrap(),
        c["ca"].as_f64().unwrap(),
        c["target"].as_f64().unwrap(),
        &attrs,
    )
    .unwrap();
    for p in &got {
        assert!((1.0..=20.0).contains(&p.value), "{} out of range: {}", p.name, p.value);
        if p.fixed {
            assert_eq!(p.value, attrs[&p.name], "{} is fixed", p.name);
        }
    }
    assert!(got.iter().any(|p| p.uncertain && p.name == "determination"));
    // A young striker going from CA 98 to 175 gains overall.
    let gained: f64 = got.iter().map(|p| p.value - attrs[&p.name]).sum();
    assert!(gained > 30.0, "total gain {gained}");
}

#[test]
fn far_beyond_the_data_stays_sane() {
    // The 43-year-old winger, CA 97 -> PA 200: the linear age and gain terms alone gave marking 3 -> 20.
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let c = &golden["cases"][5];
    let attrs: HashMap<String, f64> =
        c["attributes"].as_object().unwrap().iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap())).collect();
    let got = fm_store::potential::project("AMR", 43.0, 97.0, 200.0, &attrs).unwrap();
    let marking = got.iter().find(|p| p.name == "marking").unwrap().value;
    assert!(marking < 13.0, "marking {marking}");
    let pace = got.iter().find(|p| p.name == "pace").unwrap().value;
    assert!(pace > 8.0, "pace {pace}: the CA a winger gains should go mostly where it costs most");
}

#[test]
fn decline_never_increases_attributes() {
    let attrs: HashMap<String, f64> = [
        ("crossing", 16.0), ("dribbling", 20.0), ("finishing", 17.0), ("first_touch", 19.0),
        ("heading", 10.0), ("long_shots", 16.0), ("marking", 4.0), ("passing", 19.0),
        ("tackling", 7.0), ("technique", 20.0), ("corners", 15.0), ("free_kicks", 18.0),
        ("long_throws", 4.0), ("penalty_taking", 17.0), ("aggression", 10.0), ("anticipation", 17.0),
        ("bravery", 10.0), ("composure", 17.0), ("concentration", 15.0), ("decisions", 18.0),
        ("determination", 17.0), ("flair", 18.0), ("leadership", 17.0), ("off_the_ball", 15.0),
        ("positioning", 5.0), ("teamwork", 11.0), ("vision", 20.0), ("work_rate", 6.0),
        ("acceleration", 13.0), ("agility", 15.0), ("balance", 18.0), ("jumping_reach", 6.0),
        ("natural_fitness", 14.0), ("pace", 10.0), ("stamina", 11.0), ("strength", 9.0),
        ("left_foot", 20.0), ("right_foot", 10.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();

    let got = fm_store::potential::project("AMC", 39.1, 172.0, 136.0, &attrs).unwrap();
    for p in &got {
        let cur = attrs[&p.name];
        assert!(p.value <= cur + 1e-9, "{} increased on decline: {cur} -> {}", p.name, p.value);
    }
    let pace = got.iter().find(|p| p.name == "pace").unwrap().value;
    assert!(pace < 7.0, "pace should still decline sharply: {pace}");
}
