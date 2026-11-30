//! Tests for `Store::squad_analysis`: best formations, tactic instruction fit, depth/lifecycle/profile
//! concerns, and per-player red flags.

mod common;

use common::{player, sample, GOLDEN};
use fm_store::{
    BackLineFilter, ConcernCategory, ConcernSeverity, PinnedPlayer, ScanData, SquadAnalysisOptions, SquadMode, Store,
    TacticOutcome,
};

fn build_scan() -> ScanData {
    let golden: serde_json::Value = serde_json::from_str(GOLDEN).unwrap();
    let c = &golden["cases"][0];
    let attrs = c["attributes"].as_object().unwrap();
    let pos_keys: Vec<String> = c["ratings"].as_object().unwrap().keys().cloned().collect();
    let mut d = sample();
    d.national_teams.clear();
    d.game_date = Some("2026-07-15".into());
    d.player_attribute_keys = attrs.keys().cloned().collect();
    d.position_keys = pos_keys.clone();
    let base_attrs: Vec<u8> = d
        .player_attribute_keys
        .iter()
        .map(|k| match k.as_str() {
            "injury_proneness" | "dirtiness" => 8,
            "consistency" | "important_matches" => 13,
            _ => 14,
        })
        .collect();

    let mk = |uid: u32, name: &str, pos: &str, birth: &str, expires: &str, overrides: &[(&str, u8)]| {
        let mut p = player(uid, name, None, Some(0x1000), 155, 160);
        p.birth_date = Some(birth.into());
        p.contract.as_mut().unwrap().expires_on = Some(expires.into());
        let pl = p.player.as_mut().unwrap();
        let mut a = base_attrs.clone();
        for &(k, v) in overrides {
            if let Some(i) = d.player_attribute_keys.iter().position(|x| x == k) {
                a[i] = v;
            }
        }
        pl.attributes = a;
        pl.positions = pos_keys.iter().map(|k| if k == pos { 20 } else { 1 }).collect();
        p
    };

    d.people = vec![
        mk(1, "Keeper One", "GK", "1998-01-01", "2029-06-30", &[]),
        mk(2, "Right Back", "DR", "2000-01-01", "2029-06-30", &[]),
        mk(
            3,
            "Slow Defender",
            "DC",
            "1994-01-01",
            "2027-06-30",
            &[("pace", 9), ("acceleration", 9), ("dirtiness", 17), ("injury_proneness", 16)],
        ),
        mk(4, "Fast Defender", "DC", "2001-01-01", "2029-06-30", &[("pace", 16), ("acceleration", 16)]),
        mk(5, "Left Back", "DL", "2000-01-01", "2029-06-30", &[]),
        mk(6, "Anchor Man", "DM", "1999-01-01", "2029-06-30", &[]),
        mk(
            7,
            "Lazy Playmaker",
            "MC",
            "2001-01-01",
            "2029-06-30",
            &[("work_rate", 8), ("stamina", 8), ("consistency", 6)],
        ),
        mk(8, "Box Mid", "MC", "2000-01-01", "2029-06-30", &[]),
        mk(9, "Right Wing", "AMR", "2002-01-01", "2029-06-30", &[]),
        mk(10, "Left Wing", "AML", "2002-01-01", "2029-06-30", &[]),
        mk(11, "Main Striker", "ST", "2001-01-01", "2029-06-30", &[]),
    ];
    d
}

#[test]
fn ranks_formations_and_flags_tactic_instruction_and_player_concerns() {
    let mut store = Store::open_in_memory().unwrap();
    let d = build_scan();
    let summary = store.write_scan(&d).unwrap();
    let tactic = TacticOutcome::Read {
        name: "Positive 4-3-3 DM Wide".into(),
        positions: ["GK", "DR", "DC", "DC", "DL", "DM", "MC", "MC", "AMR", "AML", "ST"].map(String::from).to_vec(),
        roles: vec![None; 11],
        picked_players: (1..=11).map(Some).collect(),
        mentality: Some("Positive".into()),
        instructions: vec![
            "Higher Defensive Line".into(),
            "High Press".into(),
            "Counter-Press".into(),
            "Get Stuck In".into(),
        ],
        saved_at: Some("2026-07-15T10:00:00Z".into()),
    };
    store.set_squad_tactic(summary.save_id, &tactic).unwrap();

    let view = store.squad_analysis(SquadMode::Now).unwrap().expect("analysis view");

    assert!(!view.formations.is_empty());
    assert_eq!(view.formations[0].name, "4-1-2-3 DM Wide");
    assert!(view.formations[0].is_current);
    assert_eq!(view.formations[0].filled_slots, 11);
    // Every formation name in the list is unique.
    let all_names: Vec<&str> = view.formations.iter().map(|f| f.name.as_str()).collect();
    let names: std::collections::HashSet<&str> = all_names.iter().copied().collect();
    assert_eq!(names.len(), all_names.len(), "duplicate formation names: {all_names:?}");

    let t = view.tactic.as_ref().expect("tactic info");
    assert_eq!(t.mentality.as_deref(), Some("Positive"));
    assert!(t.instructions.contains(&"Higher Defensive Line".to_string()));

    assert!(view.concerns.iter().any(|c| c.id == "tactic-high-line-pace" && c.severity == ConcernSeverity::High));
    assert!(view.concerns.iter().any(|c| c.id == "tactic-press-fitness" && c.category == ConcernCategory::TacticFit));
    assert!(view.concerns.iter().any(|c| c.id == "tactic-get-stuck-in"));
    assert!(view.concerns.iter().any(|c| c.id == "lifecycle-contracts"));

    let slow = view.player_concerns.iter().find(|p| p.uid == 3).expect("Slow Defender flagged");
    assert!(!slow.items.iter().any(|i| i.label.contains("Slow for high defensive line")));
    assert!(slow.items.iter().any(|i| i.label.contains("Injury prone")));
    assert!(slow.items.iter().any(|i| i.label.contains("Contract expiring")));

    let lazy = view.player_concerns.iter().find(|p| p.uid == 7).expect("Lazy Playmaker flagged");
    assert!(!lazy.items.iter().any(|i| i.label.contains("Low press")));
    assert!(lazy.items.iter().any(|i| i.label.contains("Inconsistent")));

    // Pillars are currently hidden.
    assert!(view.pillars.is_empty());
    assert_eq!(view.formations[0].top11_fit, 11);
    assert!(view.formations[0].dropped_top_players.is_empty());

    // Back-line filter and pinned players work as expected.
    let back3 = store
        .squad_analysis_with_options(&SquadAnalysisOptions {
            mode: SquadMode::Now,
            back_line: BackLineFilter::Back3Or5,
            allow_asymmetric: false,
            pinned: vec![PinnedPlayer { uid: 11, position: Some("ST".into()) }],
        })
        .unwrap()
        .expect("back3 view");
    assert!(back3.formations.iter().all(|f| f.positions.iter().filter(|p| *p == "DC").count() == 3));
    assert!(back3.formations.iter().all(|f| f.slots.iter().any(|s| s.uid == Some(11) && s.position == "ST")));
}
