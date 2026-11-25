//! Filtering, sorting, and extra columns on player role scores (`role.<Role>`, `role.<POS>.<Role>`, `role_pa.*`).

mod common;

use common::data_with_full_players;
use fm_store::{Filter, Op, Query, Sort, Store, StoreError, Subject, Value};

fn setup() -> Store {
    let (d, _) = data_with_full_players();
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();
    s
}

#[test]
fn catalogue_includes_in_possession_roles_for_players_only() {
    let s = setup();
    let pf = s.field_catalogue(Subject::Player).unwrap();
    let roles: Vec<&str> = pf.iter().filter(|f| f.group == "Roles").map(|f| f.key.as_str()).collect();
    assert!(roles.contains(&"role.Goalkeeper"));
    assert!(roles.contains(&"role.Poacher"));
    assert!(roles.contains(&"role.Advanced Playmaker"));
    assert!(roles.len() >= 35);

    let sf = s.field_catalogue(Subject::Staff).unwrap();
    assert!(sf.iter().all(|f| f.group != "Roles"));
}

#[test]
fn filter_and_extra_column_by_role_name_and_position() {
    let s = setup();
    // Pick a player's best role from his profile to know an exact score in the fixture.
    let profile = s.player_profile(3).unwrap().unwrap();
    let best = profile.roles.as_ref().unwrap().best.clone();
    let role_key = format!("role.{}", best.name);
    let pos_role_key = format!("role.{}.{}", best.position, best.name);

    let page = s
        .list_players(&Query {
            filters: vec![Filter { field: role_key.clone(), op: Op::Gte, value: Value::Num(best.score - 0.01) }],
            sort: Some(Sort { field: role_key.clone(), desc: true }),
            columns: vec![role_key.clone(), pos_role_key.clone()],
            ..Query::default()
        })
        .unwrap();
    let row = page.rows.iter().find(|r| r.uid == 3).expect("player 3 matches his own best role");
    let Some(Value::Num(got_any)) = row.extra.get(&role_key) else { panic!("missing {role_key}") };
    let Some(Value::Num(got_pos)) = row.extra.get(&pos_role_key) else { panic!("missing {pos_role_key}") };
    assert!((*got_any - best.score).abs() < 1e-9);
    assert!((*got_pos - best.score).abs() < 1e-9);

    // Filtering strictly above his score excludes him.
    let above = s
        .list_players(&Query {
            filters: vec![Filter { field: pos_role_key, op: Op::Gte, value: Value::Num(best.score + 0.01) }],
            ..Query::default()
        })
        .unwrap();
    assert!(!above.rows.iter().any(|r| r.uid == 3));
}

#[test]
fn sorting_by_a_role_keeps_players_without_that_role_at_the_end() {
    let s = setup();
    let all = s.list_players(&Query::default()).unwrap().total;
    let sorted = s
        .list_players(&Query {
            sort: Some(Sort { field: "role.Goalkeeper".into(), desc: true }),
            columns: vec!["role.Goalkeeper".into()],
            ..Query::default()
        })
        .unwrap();
    assert_eq!(sorted.total, all, "sorting by a role must not drop outfield players");
    let scores: Vec<Option<f64>> = sorted
        .rows
        .iter()
        .map(|r| match r.extra.get("role.Goalkeeper") {
            Some(Value::Num(n)) => Some(*n),
            _ => None,
        })
        .collect();
    // All Some scores come before all None scores, and are descending.
    let first_none = scores.iter().position(|x| x.is_none()).unwrap_or(scores.len());
    assert!(scores[first_none..].iter().all(|x| x.is_none()));
    for w in scores[..first_none].windows(2) {
        assert!(w[0].unwrap() >= w[1].unwrap());
    }
}

#[test]
fn role_pa_uses_projected_score_at_pa() {
    let s = setup();
    let profile = s.player_profile(3).unwrap().unwrap();
    let at_pa = profile.at_pa.as_ref().unwrap().roles.as_ref().unwrap();
    let best_pa = &at_pa.best;
    let key = format!("role_pa.{}.{}", best_pa.position, best_pa.name);

    let page = s
        .list_players(&Query {
            filters: vec![Filter { field: key.clone(), op: Op::Gte, value: Value::Num(best_pa.score - 0.01) }],
            columns: vec![key.clone()],
            ..Query::default()
        })
        .unwrap();
    let row = page.rows.iter().find(|r| r.uid == 3).expect("player 3 matches at PA");
    let Some(Value::Num(got)) = row.extra.get(&key) else { panic!("missing {key}") };
    assert!((*got - best_pa.score).abs() < 1e-9);
}

#[test]
fn unknown_role_or_invalid_position_pair_is_rejected() {
    let s = setup();
    for bad in ["role.Not A Role", "role.GK.Poacher", "role_pa.ST.Goalkeeper"] {
        let err = s
            .list_players(&Query {
                filters: vec![Filter { field: bad.into(), op: Op::Gte, value: Value::Num(10.0) }],
                ..Query::default()
            })
            .unwrap_err();
        assert!(matches!(err, StoreError::Invalid(_)), "{bad}: got {err:?}");
    }
    // Staff list rejects role fields.
    let err = s
        .list_staff(&Query {
            filters: vec![Filter { field: "role.Poacher".into(), op: Op::Gte, value: Value::Num(10.0) }],
            ..Query::default()
        })
        .unwrap_err();
    assert!(matches!(err, StoreError::Invalid(_)));
}

#[test]
fn role_forecast_uses_three_year_forecast_score() {
    let s = setup();
    let profile = s.player_profile(3).unwrap().unwrap();
    let forecast_roles = profile.at_forecast.as_ref().expect("young player 3 has a 3Y forecast").roles.as_ref().unwrap();
    let best_f = &forecast_roles.best;
    let key = format!("role_forecast.{}.{}", best_f.position, best_f.name);
    let page = s
        .list_players(&Query {
            filters: vec![Filter { field: key.clone(), op: Op::Gte, value: Value::Num(best_f.score - 0.01) }],
            columns: vec![key.clone()],
            ..Query::default()
        })
        .unwrap();
    let row = page.rows.iter().find(|r| r.uid == 3).expect("player 3 matches at 3Y forecast");
    let Some(Value::Num(got)) = row.extra.get(&key) else { panic!("missing {key}") };
    assert!((*got - best_f.score).abs() < 1e-9);
}
