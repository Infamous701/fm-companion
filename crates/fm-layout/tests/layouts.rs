use fm_layout::{FieldType, Keys, LayoutError, LayoutSet, Offset, Selection};

fn real() -> LayoutSet {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../layouts");
    LayoutSet::load_dir(dir).expect("layouts/ should load")
}

fn sets(sources: &[(&str, &str)]) -> Result<LayoutSet, LayoutError> {
    LayoutSet::from_sources(sources.iter().map(|(n, t)| (*n, *t)))
}

const BASE: &str = r#"{"schema":1,"id":"a","game":"G","module":"m.dll","module_version":"1.0"}"#;

#[test]
fn the_real_files_load() {
    let set = real();
    assert_eq!(set.len(), 4);
    assert!(set.get("fm26-26.3").is_some());
    assert!(set.get("fm27-27.0").is_some());
    assert!(set.get("fm27-27.1").is_some());
    assert!(set.get("fm27-27.2").is_some());
}

#[test]
fn fm27_2_is_fm27_1_under_a_new_version() {
    let set = real();
    let (old, new) = (set.get("fm27-27.1").unwrap(), set.get("fm27-27.2").unwrap());
    assert_eq!(new.module_version, "27.2");
    assert_eq!((new.game.as_str(), new.module.as_str()), (old.game.as_str(), old.module.as_str()));
    // the same classes, offsets and fields (compared with a 27.1.1.0 scan on 2026-12-09)
    assert_eq!(new.class_names, old.class_names);
    for class in ["player", "player_staff", "staff", "human_manager", "club", "team"] {
        assert_eq!(new.class_offset(class).ok(), old.class_offset(class).ok(), "{class}");
    }
    assert_eq!(new.unverified_fields(), old.unverified_fields());
}

#[test]
fn fm27_1_is_fm27_0_under_a_new_version() {
    let set = real();
    let (old, new) = (set.get("fm27-27.0").unwrap(), set.get("fm27-27.1").unwrap());
    assert_eq!(new.module_version, "27.1");
    assert_eq!((new.game.as_str(), new.module.as_str()), (old.game.as_str(), old.module.as_str()));
    // the same classes, offsets and fields (checked against the game on 2026-11-18), and the same unverified ones
    assert_eq!(new.class_names, old.class_names);
    for class in ["player", "player_staff", "staff", "human_manager", "club", "team"] {
        assert_eq!(new.class_offset(class).ok(), old.class_offset(class).ok(), "{class}");
    }
    assert_eq!(new.unverified_fields(), old.unverified_fields());
}

#[test]
fn fm27_inherits_from_fm26_and_overrides() {
    let set = real();
    let l = set.get("fm27-27.0").unwrap();
    assert_eq!(l.game, "FM27");
    assert_eq!(l.module, "game_plugin.dll");
    assert_eq!(l.module_version, "27.0");
    // overridden
    assert_eq!(l.class_offset("human_manager").unwrap(), Offset(0x440));
    // inherited
    assert_eq!(l.class_offset("player").unwrap(), Offset(0x288));
    let first = l.field("person", "first_name").unwrap();
    assert_eq!(first.offset, Offset(0x50));
    assert_eq!(first.ty, FieldType::NestedString);
    assert_eq!(l.field("player", "current_ability").unwrap().offset, Offset(0x264));
    // fm27 corrects the nation labels; type is inherited where only the offset is overridden
    let nation = |n: &str| l.field("nation", n).unwrap().clone();
    assert_eq!(nation("name").offset, Offset(0x20));
    assert_eq!(nation("name").ty, FieldType::IndirectString);
    assert_eq!(nation("short_name").offset, Offset(0x28));
    assert_eq!(nation("nationality").offset, Offset(0x30));
    let fm26 = set.get("fm26-26.3").unwrap();
    assert_eq!(fm26.field("nation", "name").unwrap().offset, Offset(0x30));
    assert!(fm26.field("nation", "nationality").is_err());
    // abi block is inherited and its note skipped
    assert_eq!(l.abi("locator_class_offset").unwrap(), Offset(0x4));
    assert_eq!(l.abi("string_text").unwrap(), Offset(0x4));
    assert!(!l.abi.contains_key("_note"));
    assert!(matches!(l.abi("nope"), Err(LayoutError::NoAbi { .. })));
    // class names are fm27's own; club/team offsets added by fm27
    assert_eq!(l.class_names["player"], ".?AVACTUAL_PLAYER@db@@");
    assert_eq!(l.class_names.len(), 12); // with the national team, contract, loan contract and comp_stats classes
    assert_eq!(l.class_offset("club").unwrap(), Offset(0));
    assert!(set.get("fm26-26.3").unwrap().class_names.is_empty());
}

#[test]
fn class_names_must_be_strings() {
    let src = r#"{"schema":1,"id":"a","game":"G","module":"m","module_version":"1.0",
        "class_names":{"player":""}}"#;
    let e = sets(&[("a", src)]).unwrap_err();
    assert!(e.to_string().contains("class_names.player"), "{e}");
}

#[test]
fn fm26_values() {
    let set = real();
    let l = set.get("fm26-26.3").unwrap();
    assert_eq!(l.class_offset("human_manager").unwrap(), Offset(0x450));

    let attrs = l.field("player", "attributes").unwrap();
    assert_eq!(attrs.ty, FieldType::U8BlockX5);
    let Some(Keys::Map(map)) = &attrs.keys else { panic!("attributes keys should be a map") };
    assert_eq!(map.len(), 54);
    assert_eq!(map["pace"], Offset(0x26));
    assert_eq!(map["crossing"], Offset(0));

    let pos = l.field("player", "positions").unwrap();
    let Some(Keys::List(list)) = &pos.keys else { panic!("positions keys should be a list") };
    assert_eq!(list.len(), 15);
    assert_eq!(list[0], "GK");
}

#[test]
fn notes_are_skipped_and_extras_kept() {
    let set = real();
    let l = set.get("fm26-26.3").unwrap();
    assert!(!l.class_offsets.contains_key("_note"));
    let g = l.field("person", "gender_flags").unwrap();
    assert_eq!(g.extra["female_bit"], "0x10");
    let bits = l.field("contract", "status_flags").unwrap().bits.as_ref().unwrap();
    assert_eq!(bits["transfer_listed"], 0);
    assert_eq!(bits["release_clause_set"], 5);
}

#[test]
fn unverified_fields_and_warnings_are_reported() {
    let set = real();
    let l = set.get("fm26-26.3").unwrap();
    assert!(!l.field("person", "job_preferences").unwrap().verified);
    assert!(l.field("person", "first_name").unwrap().verified);
    assert_eq!(
        l.unverified_fields(),
        vec![
            "person.job_preferences".to_string(),
            "staff.attributes".to_string(),
            "staff.attributes_plain".to_string(),
        ]
    );
    assert!(l.warnings.is_empty(), "{:?}", l.warnings);
}

#[test]
fn fm27_marks_the_checked_staff_attributes_verified() {
    let set = real();
    let l = set.get("fm27-27.0").unwrap();
    let u = l.unverified_fields();

    // Whole fields are verified; only the hidden attributes are listed, per key.
    assert!(!u.contains(&"staff.attributes".to_string()));
    assert!(!u.contains(&"staff.attributes_plain".to_string()));
    assert!(!u.contains(&"person.job_preferences".to_string()));
    let x5: Vec<&String> = u.iter().filter(|f| f.starts_with("staff.attributes.")).collect();
    let plain: Vec<&String> = u.iter().filter(|f| f.starts_with("staff.attributes_plain.")).collect();
    // 69: also the four national_team_container fields, contract.person, the six unverified tactic_memory fields
    // (mentality verified 2026-12-06; team_short_id_back verified 2026-12-07), the 12 unverified injury fields
    // (injury.treatment verified 2026-12-07; remaining player.injuries, injury_list, injury, injury_type including
    // severity still marked unverified), the 3 unverified comp_stats_record fields (fouls_against,
    // reds, xg_faced; passes, fouls, key tackles and headers verified 2026-12-08), the 2 unverified
    // season_stats_record penalty fields (2026-12-08), and comp_stats.season_start and season_end
    // (2026-12-08); player.match_sharpness was verified 2026-12-08.
    assert_eq!((x5.len(), plain.len(), u.len()), (5, 23, 69));
    // caps, goals, youth caps and goals, every named trait (2026-12-03), tactic_memory.mentality & player.condition (2026-12-06),
    // tactic_memory.team_short_id_back & injury.treatment (2026-12-07)
    for f in [
        "person.intl_caps",
        "person.intl_goals",
        "person.youth_caps",
        "person.youth_goals",
        "person.traits",
        "person.traits.dictates_tempo",
        "tactic_memory.mentality",
        "tactic_memory.team_short_id_back",
        "injury.treatment",
        "player.condition",
        "player.match_sharpness",
    ] {
        assert!(!u.contains(&f.to_string()), "{f}");
    }
    // personality: adaptability was checked in the game, the other seven were not
    let pers: Vec<&String> = u.iter().filter(|f| f.starts_with("person.personality.")).collect();
    assert_eq!(pers.len(), 7);
    assert!(!u.contains(&"person.personality.adaptability".to_string()));
    // The current date was checked against the game's top bar (2026-11-15); the start date was not. The date copy
    // that used to be cross-checked against it is no longer read.
    assert!(!u.contains(&"clock.current_date".to_string()));
    assert!(u.contains(&"clock.start_date".to_string()));
    assert!(!u.contains(&"clock.current_date_copy".to_string()));
    for f in ["player.guide_value", "player.transfer_value", "player.morale"] {
        assert!(u.contains(&f.to_string()), "{f}");
    }
    assert!(u.contains(&"staff.attributes.gk_handling".to_string()));
    assert!(u.contains(&"staff.attributes_plain.tempo".to_string()));

    // The ones seen on screen are not listed.
    for seen in ["coaching_attacking", "gk_shot_stopping", "judging_player_ability", "authority", "working_with_youngsters"] {
        assert!(!u.iter().any(|f| f.ends_with(&format!(".{seen}"))), "{seen}");
    }

    // Every listed key really is a key of its field, and fm26 is unchanged.
    for name in ["attributes", "attributes_plain"] {
        let f = l.field("staff", name).unwrap();
        let Some(Keys::Map(m)) = &f.keys else { panic!() };
        assert!(f.unverified_keys.iter().all(|k| m.contains_key(k)));
    }
    assert_eq!(set.get("fm26-26.3").unwrap().unverified_fields().len(), 3);
}

#[test]
fn unverified_keys_must_name_real_keys() {
    let head = r#"{"schema":1,"id":"a","game":"G","module":"m","module_version":"1.0","staff":{"x":"#;
    let e = sets(&[(
        "a",
        &format!(r#"{head}{{"offset":"0x1","type":"u8_map","keys":{{"p":"0x1"}},"unverified_keys":["nope"]}}}}}}"#),
    )])
    .unwrap_err();
    assert!(e.to_string().contains("'nope' is not one of the field's keys"), "{e}");
    let e = sets(&[(
        "a",
        &format!(r#"{head}{{"offset":"0x1","type":"u8_map","keys":{{"p":"0x1"}},"unverified_keys":"p"}}}}}}"#),
    )])
    .unwrap_err();
    assert!(e.to_string().contains("must be a list"), "{e}");
    let ok = sets(&[(
        "a",
        &format!(r#"{head}{{"offset":"0x1","type":"u8_map","keys":{{"p":"0x1"}},"unverified_keys":["p"]}}}}}}"#),
    )])
    .unwrap();
    assert_eq!(ok.get("a").unwrap().unverified_fields(), vec!["staff.x.p".to_string()]);
}

#[test]
fn an_empty_attribute_map_warns() {
    let src = r#"{"schema":1,"id":"a","game":"G","module":"m","module_version":"1.0",
        "staff":{"x":{"offset":"0x1","type":"u8_map","keys":{}}}}"#;
    let set = sets(&[("a", src)]).unwrap();
    assert!(set.get("a").unwrap().warnings.iter().any(|w| w.contains("staff.x")));
}

#[test]
fn staff_attribute_keys() {
    let set = real();
    let l = set.get("fm27-27.0").unwrap();
    let map = |name: &str| match &l.field("staff", name).unwrap().keys {
        Some(Keys::Map(m)) => m.clone(),
        other => panic!("{name}: expected a key map, got {other:?}"),
    };
    let (x5, plain) = (map("attributes"), map("attributes_plain"));
    assert_eq!(l.field("staff", "attributes").unwrap().ty, FieldType::U8BlockX5);
    assert_eq!(l.field("staff", "attributes_plain").unwrap().ty, FieldType::U8Map);
    assert_eq!((x5.len(), plain.len()), (24, 25));

    // Spot checks against the field map (absolute offset = 0x10 + key).
    assert_eq!(x5["coaching_attacking"], Offset(0x22)); // 0x32
    assert_eq!(x5["negotiating"], Offset(0x31)); // 0x41
    assert_eq!(plain["authority"], Offset(0x4)); // 0x14
    assert_eq!(plain["width"], Offset(0x19)); // 0x29

    // The two maps never share an offset, and no name is used twice.
    let mut offsets: Vec<u64> = x5.values().chain(plain.values()).map(|o| o.get()).collect();
    offsets.sort_unstable();
    offsets.dedup();
    assert_eq!(offsets.len(), 49);
    assert!(x5.keys().all(|k| !plain.contains_key(k)));
}

#[test]
fn u8_map_needs_keys_and_unique_offsets() {
    let head = r#"{"schema":1,"id":"a","game":"G","module":"m","module_version":"1.0","staff":{"x":"#;
    let e = sets(&[("a", &format!(r#"{head}{{"offset":"0x1","type":"u8_map"}}}}}}"#))]).unwrap_err();
    assert!(e.to_string().contains("needs keys"), "{e}");
    let e = sets(&[(
        "a",
        &format!(r#"{head}{{"offset":"0x1","type":"u8_map","keys":{{"p":"0x2","q":"0x2"}}}}}}}}"#),
    )])
    .unwrap_err();
    assert!(e.to_string().contains("share offset"), "{e}");
}

#[test]
fn missing_field_is_an_error() {
    let set = real();
    let l = set.get("fm27-27.0").unwrap();
    assert!(matches!(l.field("player", "nope"), Err(LayoutError::NoField { .. })));
    assert!(matches!(l.class_offset("nope"), Err(LayoutError::NoClassOffset { .. })));
}

#[test]
fn select_by_file_version() {
    let set = real();
    let pick = |v: &str| match set.select(v).unwrap() {
        Selection::Exact(l) => ("exact", l.id.clone()),
        Selection::Nearest(l) => ("nearest", l.id.clone()),
    };
    assert_eq!(pick("27.0.0.2493426"), ("exact", "fm27-27.0".into()));
    assert_eq!(pick("27.0"), ("exact", "fm27-27.0".into()));
    assert_eq!(pick("26.3.1.5"), ("exact", "fm26-26.3".into()));
    // the 27.0 patch the game had from 2026-11-15, and the 27.1 update of 2026-11-18
    assert_eq!(pick("27.0.1.0"), ("exact", "fm27-27.0".into()));
    assert_eq!(pick("27.1.0.0"), ("exact", "fm27-27.1".into()));
    // the 27.2 update of 2026-12-09
    assert_eq!(pick("27.2.0.0"), ("exact", "fm27-27.2".into()));
    // Same major, newer than any layout: nearest is the highest that is not newer.
    assert_eq!(pick("27.3.0.1"), ("nearest", "fm27-27.2".into()));
    // Prefix must match on a dot boundary: 27.01 is not 27.0 (the parts are numbers, so it is 27.1).
    assert_eq!(pick("27.01.0.0"), ("exact", "fm27-27.1".into()));
    // Older than everything with that major: falls back to the highest overall.
    assert_eq!(pick("26.1.0.0"), ("nearest", "fm27-27.2".into()));
    // Unknown major.
    assert_eq!(pick("28.0.0.1"), ("nearest", "fm27-27.2".into()));
    assert!(matches!(set.select("abc"), Err(LayoutError::BadVersion(_))));
}

#[test]
fn missing_parent() {
    let e = sets(&[("a", r#"{"schema":1,"id":"a","extends":"zzz"}"#)]).unwrap_err();
    assert!(matches!(e, LayoutError::MissingParent { .. }), "{e}");
}

#[test]
fn cycle() {
    let e = sets(&[
        ("a", r#"{"schema":1,"id":"a","extends":"b"}"#),
        ("b", r#"{"schema":1,"id":"b","extends":"a"}"#),
    ])
    .unwrap_err();
    assert!(matches!(e, LayoutError::Cycle { .. }), "{e}");
}

#[test]
fn bad_hex_offset() {
    let src = r#"{"schema":1,"id":"a","game":"G","module":"m","module_version":"1.0",
        "player":{"x":{"offset":"264","type":"u16"}}}"#;
    let e = sets(&[("a", src)]).unwrap_err();
    assert!(matches!(e, LayoutError::Invalid { .. }), "{e}");
    assert!(e.to_string().contains("player.x"), "{e}");
}

#[test]
fn unknown_type() {
    let src = r#"{"schema":1,"id":"a","game":"G","module":"m","module_version":"1.0",
        "player":{"x":{"offset":"0x1","type":"u128"}}}"#;
    let e = sets(&[("a", src)]).unwrap_err();
    assert!(e.to_string().contains("unknown field type"), "{e}");
}

#[test]
fn u8_block_without_keys() {
    let src = r#"{"schema":1,"id":"a","game":"G","module":"m","module_version":"1.0",
        "player":{"x":{"offset":"0x1","type":"u8_block"}}}"#;
    let e = sets(&[("a", src)]).unwrap_err();
    assert!(e.to_string().contains("needs keys"), "{e}");
}

#[test]
fn x5_duplicate_offsets() {
    let src = r#"{"schema":1,"id":"a","game":"G","module":"m","module_version":"1.0",
        "player":{"x":{"offset":"0x1","type":"u8_block_x5","keys":{"p":"0x1","q":"0x1"}}}}"#;
    let e = sets(&[("a", src)]).unwrap_err();
    assert!(e.to_string().contains("share offset"), "{e}");
}

#[test]
fn wrong_schema_and_missing_module() {
    let e = sets(&[("a", r#"{"schema":2,"id":"a","game":"G","module":"m","module_version":"1.0"}"#)])
        .unwrap_err();
    assert!(e.to_string().contains("unsupported schema"), "{e}");

    let e = sets(&[("a", r#"{"schema":1,"id":"a","game":"G","module_version":"1.0"}"#)]).unwrap_err();
    assert!(e.to_string().contains("module"), "{e}");
}

#[test]
fn duplicate_id_and_duplicate_version() {
    let e = sets(&[("one", BASE), ("two", BASE)]).unwrap_err();
    assert!(matches!(e, LayoutError::DuplicateId { .. }), "{e}");

    let other = r#"{"schema":1,"id":"b","game":"G","module":"m.dll","module_version":"1.0"}"#;
    let e = sets(&[("one", BASE), ("two", other)]).unwrap_err();
    assert!(matches!(e, LayoutError::DuplicateVersion { .. }), "{e}");
}

#[test]
fn child_can_override_a_field_and_keeps_siblings() {
    let parent = r#"{"schema":1,"id":"p","game":"G","module":"m","module_version":"1.0",
        "player":{"a":{"offset":"0x1","type":"u8"},"b":{"offset":"0x2","type":"u8"}}}"#;
    let child = r#"{"schema":1,"id":"c","game":"G","module":"m","module_version":"2.0","extends":"p",
        "player":{"a":{"offset":"0x9"}}}"#;
    let set = sets(&[("p", parent), ("c", child)]).unwrap();
    let c = set.get("c").unwrap();
    // `a` keeps the parent's type because field objects merge key by key.
    assert_eq!(c.field("player", "a").unwrap().offset, Offset(0x9));
    assert_eq!(c.field("player", "a").unwrap().ty, FieldType::U8);
    assert_eq!(c.field("player", "b").unwrap().offset, Offset(0x2));
    assert_eq!(set.get("p").unwrap().field("player", "a").unwrap().offset, Offset(0x1));
}

#[test]
fn bad_json_and_empty_dir() {
    let e = sets(&[("broken.json", "{")]).unwrap_err();
    assert!(matches!(e, LayoutError::Json { .. }), "{e}");
    assert!(matches!(
        LayoutSet::from_sources(Vec::<(String, String)>::new()),
        Err(LayoutError::Empty(_))
    ));
    assert!(matches!(
        LayoutSet::load_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/does-not-exist")),
        Err(LayoutError::Io { .. })
    ));
}

#[test]
fn fm27_knows_the_loan_listed_bit_and_treats_it_as_verified() {
    let set = real();
    let l27 = set.get("fm27-27.0").unwrap();
    let bits = l27.field("contract", "status_flags").unwrap().bits.as_ref().unwrap();
    assert_eq!(bits["listed_for_loan"], 1);
    // the FM26 bits are still there: the layouts are merged, not replaced
    assert_eq!((bits["transfer_listed"], bits["listed_by_request"], bits["release_clause_set"]), (0, 3, 5));
    // checked against the game for several players, so it is not on the unverified list
    assert!(!l27.unverified_fields().iter().any(|f| f.contains("listed_for_loan")));
    // FM26 has no such bit
    let l26 = set.get("fm26-26.3").unwrap();
    assert!(!l26.field("contract", "status_flags").unwrap().bits.as_ref().unwrap().contains_key("listed_for_loan"));
}

#[test]
fn fm27_names_the_save_name_field() {
    let set = real();
    let f = set.get("fm27-27.0").unwrap().field("save", "name").unwrap();
    assert_eq!(f.offset, Offset(0x28));
    assert_eq!(f.ty, FieldType::IndirectString);
    assert!(f.verified, "checked against two careers on 2026-11-17");
    assert_eq!(f.extra["class"].as_str(), Some(".?AVSAVE_SYSTEM@@"));
}

#[test]
fn fm26_has_no_save_section() {
    assert!(real().get("fm26-26.3").unwrap().section("save").is_none());
}

#[test]
fn fm27_names_the_cloud_flag() {
    let set = real();
    let f = set.get("fm27-27.0").unwrap().field("save", "cloud").unwrap();
    assert_eq!(f.offset, Offset(0x78));
    assert_eq!(f.ty, FieldType::U32);
    assert!(f.verified, "checked on four saves, two of them with the same name, on 2026-11-17");
    assert_eq!(f.extra["class"].as_str(), Some(".?AVSAVE_SYSTEM@@"));
}

#[test]
fn a_save_file_block_is_data_not_a_memory_section() {
    let with = r#"{"schema":1,"id":"a","game":"G","module":"m.dll","module_version":"1.0",
        "save_file":{"_note":"x","tactic":{"record_marker":"44 00 02","slots":11}}}"#;
    let set = sets(&[("a", with)]).unwrap();
    let l = set.get("a").unwrap();
    let block = l.save_file().expect("the block is kept");
    assert_eq!(block["tactic"]["slots"], 11);
    assert!(block.get("_note").is_none(), "notes are removed");
    assert!(l.section("save_file").is_none(), "it is not a section of memory fields");
    let without = sets(&[("a", BASE)]).unwrap();
    assert!(without.get("a").unwrap().save_file().is_none());
}

#[test]
fn the_real_fm27_layouts_describe_the_tactic_in_a_save() {
    let set = real();
    for id in ["fm27-27.0", "fm27-27.1"] {
        let t = &set.get(id).unwrap().save_file().unwrap_or_else(|| panic!("{id} has no save_file"))["tactic"];
        assert_eq!(t["record_marker"], "44 00 02");
        assert_eq!(t["slots"], 11);
        assert_eq!(t["position_bits"].as_array().unwrap().len(), 15);
        assert_eq!(t["position_bits"][14], "ST");
    }
    assert!(set.get("fm26-26.3").unwrap().save_file().is_none(), "FM26 saves were not checked");
}

#[test]
fn fm27_maps_the_statistics_file_to_memory() {
    // Paired with the archived 2029/30 league records in memory, 2026-12-08.
    let set = real();
    let l = set.get("fm27-27.1").unwrap();
    for (k, off, ty) in [
        ("minutes", 0x17, FieldType::U16),
        ("goals_conceded", 0x19, FieldType::U8),
        ("clean_sheets", 0x1E, FieldType::U8),
        ("passes_attempted", 0x30, FieldType::U16),
        ("headers_attempted", 0x38, FieldType::U16),
        ("distance", 0x56, FieldType::U16),
        ("xg", 0x70, FieldType::U16),
        ("xa", 0x72, FieldType::U16),
        ("xgot_faced", 0x5C, FieldType::U16),
        ("shots_blocked", 0x9C, FieldType::U16),
    ] {
        let f = l.field("season_stats_record", k).unwrap();
        assert_eq!((f.offset, f.ty, f.verified), (Offset(off), ty, true), "{k}");
    }
    assert!(!l.field("season_stats_record", "penalties_taken").unwrap().verified);
}

#[test]
fn fm27_describes_comp_stats_in_memory() {
    let set = real();
    for id in ["fm27-27.0", "fm27-27.1"] {
        let l = set.get(id).unwrap();
        assert_eq!(l.class_name("comp_stats"), Some(".?AVGAME_COMP_STATS@@"));
        assert_eq!(l.field("comp_stats", "comp").unwrap().offset, Offset(0x7B8));
        assert_eq!(l.field("comp_stats", "comp_id").unwrap().offset, Offset(0xC));
        let archived = l.field("comp_stats", "archived").unwrap();
        assert_eq!(archived.offset, Offset(0x125C));
        assert_eq!(archived.extra["archived_value"], u64::from(u32::MAX));
        let players = l.field("comp_stats", "players").unwrap();
        assert_eq!(players.offset, Offset(0x1278));
        assert_eq!(players.extra["record_size"], 172);

        let xg = l.field("comp_stats_record", "xg").unwrap();
        assert_eq!((xg.offset, xg.ty, xg.verified), (Offset(0x18), FieldType::F32, true));
        let xa = l.field("comp_stats_record", "xa").unwrap();
        assert_eq!((xa.offset, xa.ty, xa.verified), (Offset(0x1C), FieldType::F32, true));
        assert_eq!(l.field("comp_stats_record", "minutes").unwrap().offset, Offset(0x34));
        assert_eq!(l.field("comp_stats_record", "subs").unwrap().offset, Offset(0x95));
        // Checked on the Performance screen 2026-12-08 (seven Aveley players).
        for (k, off) in [
            ("passes_attempted", 0x38), ("fouls", 0x46), ("key_tackles", 0x5A), ("key_headers", 0x5C), ("passes_completed", 0x3A), ("tackles_attempted", 0x3C),
            ("tackles_won", 0x3E), ("dribbles", 0x40), ("shots", 0x42), ("shots_on_target", 0x44),
            ("distance", 0x4A), ("offsides", 0x4C), ("crosses_attempted", 0x4E), ("crosses_completed", 0x50),
            ("key_passes", 0x58), ("interceptions", 0x5E), ("saves_held", 0x62), ("saves_parried", 0x64),
            ("saves_tipped", 0x66), ("headers_attempted", 0x68), ("headers_won", 0x6A), ("shots_blocked", 0x6E),
            ("chances_created", 0x70), ("possession_won", 0x76), ("possession_lost", 0x78), ("clearances", 0x7A),
            ("progressive_passes", 0x7E), ("sprints", 0x80),
        ] {
            let f = l.field("comp_stats_record", k).unwrap();
            assert_eq!((f.offset, f.ty, f.verified), (Offset(off), FieldType::U16, true), "{k}");
        }
        for (k, off, ty) in [
            ("goals_conceded", 0xD, FieldType::U8),
            ("clean_sheets", 0xA3, FieldType::U8),
            ("xgot_faced", 0x2C, FieldType::F32),
        ] {
            let f = l.field("comp_stats_record", k).unwrap();
            assert_eq!((f.offset, f.ty, f.verified), (Offset(off), ty, true), "{k}");
        }
        for k in ["xg_faced", "fouls_against", "reds"] {
            assert!(!l.field("comp_stats_record", k).unwrap().verified, "{k}");
        }
    }
    let fm26 = set.get("fm26-26.3").unwrap();
    assert!(fm26.class_name("comp_stats").is_none());
    assert!(fm26.section("comp_stats").is_none());
    assert!(fm26.section("comp_stats_record").is_none());
}
