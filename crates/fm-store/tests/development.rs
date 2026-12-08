mod common;

use common::{count, player, sample, TempDb};
use fm_store::{DevelopmentRange, Query, Sort, Store, Value};

#[test]
fn attribute_history_records_diffs_only_and_handles_rewind() {
    let db = TempDb::new("attr-hist");
    let mut store = Store::open(&db.0).unwrap();

    // Scan 1 (2026-08-01): baseline — 0 attribute history rows written.
    // In `sample()`, Haaland is uid 1 (CA 194, value 1_000_000, pace 19, finishing 18).
    let mut s1 = sample();
    s1.save_name = Some("Career A".into());
    s1.game_date = Some("2026-08-01".into());
    store.write_scan(&s1).unwrap();
    assert_eq!(count(&store, "SELECT COUNT(*) FROM player_attribute_history"), 0);

    // Scan 2 (2026-11-01): Haaland's pace 19 -> 20 (finishing unchanged at 18); CA 194 -> 196, value 1M -> 2.5M.
    let mut s2 = s1.clone();
    s2.game_date = Some("2026-11-01".into());
    if let Some(p) = s2.people.iter_mut().find(|p| p.uid == 1) {
        let pl = p.player.as_mut().unwrap();
        pl.current_ability = 196;
        pl.value = Some(2_500_000);
        pl.attributes[0] = 20; // pace 19 -> 20
    }
    store.write_scan(&s2).unwrap();
    assert_eq!(count(&store, "SELECT COUNT(*) FROM player_attribute_history"), 1);

    // Scan 3 (2027-02-01): Haaland's finishing 18 -> 17 (decline), pace unchanged at 20; CA 196 -> 198.
    let mut s3 = s2.clone();
    s3.game_date = Some("2027-02-01".into());
    if let Some(p) = s3.people.iter_mut().find(|p| p.uid == 1) {
        let pl = p.player.as_mut().unwrap();
        pl.current_ability = 198;
        pl.value = Some(3_000_000);
        pl.attributes[1] = 17; // finishing 18 -> 17
    }
    store.write_scan(&s3).unwrap();
    assert_eq!(count(&store, "SELECT COUNT(*) FROM player_attribute_history"), 2);

    // PlayerProfile carries chronological attribute_history.
    let prof = store.player_profile(1).unwrap().unwrap();
    assert_eq!(prof.attribute_history.len(), 2);
    assert_eq!(prof.attribute_history[0].attribute, "pace");
    assert_eq!((prof.attribute_history[0].old_value, prof.attribute_history[0].new_value), (19, 20));
    assert_eq!(prof.attribute_history[1].attribute, "finishing");
    assert_eq!((prof.attribute_history[1].old_value, prof.attribute_history[1].new_value), (18, 17));

    // Squad development over "all" sees CA +4, Value +2M, pace +1, finishing -1 (attr_net = 0).
    let dev_all = store.squad_development(None, DevelopmentRange::All).unwrap().unwrap();
    assert_eq!(dev_all.scan_count, 3);
    assert_eq!(
        dev_all.available_ranges,
        vec![DevelopmentRange::ThreeMonths, DevelopmentRange::SixMonths, DevelopmentRange::All]
    );
    let h_all = dev_all.players.iter().find(|p| p.uid == 1).unwrap();
    assert_eq!(h_all.ca_delta, 4);
    assert_eq!(h_all.value_delta, Some(2_000_000));
    assert_eq!(h_all.attr_net, 0);
    assert_eq!(h_all.top_attr_changes.len(), 2);

    // Squad development over "3m" (2026-11-01 -> 2027-02-01) sees CA +2, Value +500k, only finishing -1.
    let dev_3m = store.squad_development(None, DevelopmentRange::ThreeMonths).unwrap().unwrap();
    let h_3m = dev_3m.players.iter().find(|p| p.uid == 1).unwrap();
    assert_eq!(h_3m.ca_delta, 2);
    assert_eq!(h_3m.value_delta, Some(500_000));
    assert_eq!(h_3m.top_attr_changes.len(), 1);
    assert_eq!(h_3m.top_attr_changes[0].attribute, "finishing");
    assert_eq!(h_3m.top_attr_changes[0].delta, -1);

    // Players list query exposes ca_delta and value_delta.
    let page = store
        .list_players(&Query {
            columns: vec!["ca_delta".into(), "value_delta".into()],
            sort: Some(Sort { field: "ca_delta".into(), desc: true }),
            limit: 10,
            ..Query::default()
        })
        .unwrap();
    let row = page.rows.iter().find(|r| r.uid == 1).unwrap();
    assert_eq!(row.extra.get("ca_delta"), Some(&Value::Num(4.0)));
    assert_eq!(row.extra.get("value_delta"), Some(&Value::Num(2_000_000.0)));

    // Rewind to 2026-11-15: scan 3 (2027-02-01) attribute history row is deleted!
    let mut s_rewind = s2.clone();
    s_rewind.game_date = Some("2026-11-15".into());
    store.write_scan(&s_rewind).unwrap();
    assert_eq!(count(&store, "SELECT COUNT(*) FROM player_attribute_history"), 1);
}

#[test]
fn squad_development_includes_loaned_out_players() {
    let db = TempDb::new("dev-loan");
    let mut store = Store::open(&db.0).unwrap();

    let mut s1 = sample();
    s1.save_name = Some("Loan Career".into());
    s1.game_date = Some("2026-08-01".into());
    let mut loanee = player(105, "Youth Loanee", Some(786), Some(0x2000), 120, 160);
    loanee.contract.as_mut().unwrap().loan_from_club_uid = Some(100); // owned by Man City (100), playing at Real Madrid (101)
    s1.people.push(loanee);
    store.write_scan(&s1).unwrap();

    let mut s2 = s1.clone();
    s2.game_date = Some("2026-12-01".into());
    s2.people.iter_mut().find(|p| p.uid == 105).unwrap().player.as_mut().unwrap().current_ability = 127;
    store.write_scan(&s2).unwrap();

    let dev = store.squad_development(Some(100), DevelopmentRange::All).unwrap().unwrap();
    let l = dev.players.iter().find(|p| p.uid == 105).expect("loaned-out player included");
    assert!(l.on_loan);
    assert_eq!(l.loan_club.as_deref(), Some("Real Madrid C.F."));
    assert_eq!(l.ca_delta, 7);
}

#[test]
fn squad_development_ignores_null_game_date_for_range_cutoff_and_marks_available_ranges() {
    let db = TempDb::new("dev-null-date");
    let mut store = Store::open(&db.0).unwrap();

    // Scan 1: 3 Jul 2030
    let mut s1 = sample();
    s1.save_name = Some("Future Save".into());
    s1.game_date = Some("2030-07-03".into());
    store.write_scan(&s1).unwrap();

    // Scan 2: game_date failed to read (NULL), so scanned_at is real-world ~2026.
    // Scan 3: legacy sentinel game_date '1900-01-01' (from before clock.rs rejected < 1990).
    // Neither must be mistaken for an older in-game date when computing 3m/6m/1y windows.
    let mut s2 = s1.clone();
    s2.game_date = None;
    store.write_scan(&s2).unwrap();

    let mut s2b = s1.clone();
    s2b.game_date = None;
    let sentinel_scan_id = store.write_scan(&s2b).unwrap().scan_id;
    store
        .connection()
        .execute("UPDATE scan SET game_date = '1900-01-01' WHERE scan_id = ?1", [sentinel_scan_id])
        .unwrap();

    // Scan 4: 1 Sep 2030 (~2 months after Scan 1 — shorter than 3m).
    let mut s3 = s1.clone();
    s3.game_date = Some("2030-09-01".into());
    s3.people.iter_mut().find(|p| p.uid == 1).unwrap().player.as_mut().unwrap().current_ability = 196;
    store.write_scan(&s3).unwrap();

    for range in [
        DevelopmentRange::ThreeMonths,
        DevelopmentRange::SixMonths,
        DevelopmentRange::OneYear,
        DevelopmentRange::All,
    ] {
        let dev = store.squad_development(None, range).unwrap().unwrap();
        assert_eq!(dev.from_date.as_deref(), Some("2030-07-03"));
        assert_eq!(dev.to_date.as_deref(), Some("2030-09-01"));
        // Only `All` is available because the in-game span (Jul -> Sep 2030) is under 3 months.
        assert_eq!(dev.available_ranges, vec![DevelopmentRange::All]);
    }

    // Player profile history must also strip the 1900-01-01 sentinel date to None.
    let profile = store.player_profile(1).unwrap().unwrap();
    assert!(profile.history.iter().all(|h| h.game_date.as_deref() != Some("1900-01-01")));
}
