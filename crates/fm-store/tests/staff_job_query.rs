//! Filtering, sorting, and extra columns on staff job ratings (`job.<id>`, `job_pa.<id>`),
//! willingness (`will.<id>`), and `best_job` / `best_job_score`.

mod common;

use common::sample;
use fm_store::{Filter, Op, Query, Sort, Store, StoreError, Subject, Value};

fn setup() -> (Store, u32) {
    let mut d = sample();
    d.staff_attribute_keys = vec![
        "coaching_set_pieces".into(),
        "coaching_tactical".into(),
        "determination".into(),
        "motivating".into(),
        "people_management".into(),
        "coaching_attacking".into(),
        "coaching_defending".into(),
        "coaching_technical".into(),
    ];
    let mut staff_uid = 0;
    for p in &mut d.people {
        if let Some(stf) = &mut p.staff {
            staff_uid = p.uid;
            stf.attributes = vec![18, 15, 14, 13, 14, 10, 10, 10];
            let mut prefs = vec![0u8; 15];
            prefs[7] = 20; // set_pieces
            prefs[2] = 12; // coach
            stf.job_preferences = prefs;
            stf.preferred_job = Some(7);
        }
    }
    assert_ne!(staff_uid, 0);
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&d).unwrap();
    (s, staff_uid)
}

#[test]
fn catalogue_includes_staff_job_and_willingness_fields_for_staff_only() {
    let (s, _) = setup();
    let sf = s.field_catalogue(Subject::Staff).unwrap();
    assert!(sf.iter().any(|f| f.key == "best_job"));
    assert!(sf.iter().any(|f| f.key == "best_job_score"));
    assert!(sf.iter().any(|f| f.key == "job.set_pieces"));
    assert!(sf.iter().any(|f| f.key == "job_pa.set_pieces"));
    assert!(sf.iter().any(|f| f.key == "will.set_pieces"));

    let pf = s.field_catalogue(Subject::Player).unwrap();
    assert!(!pf.iter().any(|f| f.key.starts_with("job.") || f.key.starts_with("will.")));
}

#[test]
fn filters_sorts_and_columns_work_for_staff_jobs_and_willingness() {
    let (s, staff_uid) = setup();
    let profile = s.staff_profile(staff_uid).unwrap().unwrap();
    let top = &profile.jobs[0];
    assert_eq!(top.id, "set_pieces");

    let job_key = format!("job.{}", top.id);
    let will_key = format!("will.{}", top.id);

    let page = s
        .list_staff(&Query {
            filters: vec![
                Filter { field: job_key.clone(), op: Op::Gte, value: Value::Num(top.score - 0.01) },
                Filter { field: will_key.clone(), op: Op::Gte, value: Value::Num(15.0) },
                Filter { field: "best_job".into(), op: Op::Eq, value: Value::Text(top.name.clone()) },
            ],
            sort: Some(Sort { field: job_key.clone(), desc: true }),
            columns: vec![job_key.clone(), will_key.clone(), "best_job".into(), "best_job_score".into()],
            ..Query::default()
        })
        .unwrap();

    let row = page
        .rows
        .iter()
        .find(|r| r.uid == staff_uid)
        .expect("staff matches his own best job and willingness");
    assert_eq!(row.extra.get(&job_key), Some(&Value::Num(top.score)));
    assert_eq!(row.extra.get(&will_key), Some(&Value::Num(20.0)));
    assert_eq!(row.extra.get("best_job"), Some(&Value::Text(top.name.clone())));
    assert_eq!(row.extra.get("best_job_score"), Some(&Value::Num(top.score)));
}

#[test]
fn rejects_unknown_staff_job_or_wrong_subject() {
    let (s, _) = setup();
    let err = s
        .list_staff(&Query {
            filters: vec![Filter { field: "job.not_a_job".into(), op: Op::Gte, value: Value::Num(10.0) }],
            ..Query::default()
        })
        .unwrap_err();
    assert!(matches!(err, StoreError::Invalid(_)));

    let err = s
        .list_players(&Query {
            filters: vec![Filter { field: "will.set_pieces".into(), op: Op::Gte, value: Value::Num(10.0) }],
            ..Query::default()
        })
        .unwrap_err();
    assert!(matches!(err, StoreError::Invalid(_)));
}
