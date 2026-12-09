//! The Squad view: best XI by exact assignment, best-fit formation, depth and cover.

mod common;

use common::{count, player, sample, GOLDEN};
use fm_store::squad::{assign, cover, Cover, MIN_SQUAD_RATING};
use fm_store::{OptionFilters, OptionsQuery, ScanData, SquadView, Store, TacticOutcome};

#[test]
fn assign_beats_greedy() {
    // x: A 10, B 9; y: A 9.5, B 1. Taking the best player for x first gives x->A, y->B (11); the best is x->B, y->A (18.5).
    let s = vec![vec![Some(10.0), Some(9.0)], vec![Some(9.5), Some(1.0)]];
    assert_eq!(assign(&s), vec![Some(1), Some(0)]);
}

#[test]
fn assign_leaves_a_slot_empty_when_nobody_fits() {
    let s = vec![vec![Some(5.0)], vec![None]];
    assert_eq!(assign(&s), vec![Some(0), None]);
}

#[test]
fn assign_uses_a_player_once_and_breaks_ties_by_index() {
    let s = vec![vec![Some(7.0), Some(7.0)], vec![Some(7.0), Some(7.0)]];
    assert_eq!(assign(&s), vec![Some(0), Some(1)]);
}

#[test]
fn assign_fills_a_slot_rather_than_leave_it_for_a_better_total() {
    // A negative score still beats an empty slot.
    let s = vec![vec![Some(-3.0)], vec![Some(4.0)]];
    assert_eq!(assign(&s).iter().filter(|x| x.is_some()).count(), 1, "one member, one slot");
    let s = vec![vec![Some(-3.0), Some(1.0)], vec![Some(4.0), None]];
    assert_eq!(assign(&s), vec![Some(1), Some(0)]);
}

#[test]
fn cover_counts_close_first_team_backups_against_the_slots_needed() {
    assert_eq!(cover(15.0, &[], 1), Cover::None);
    assert_eq!(cover(15.0, &[13.2], 1), Cover::Covered);
    assert_eq!(cover(15.0, &[13.1], 1), Cover::Thin);
    assert_eq!(cover(15.0, &[14.5], 2), Cover::Thin, "two slots, one close backup");
    assert_eq!(cover(15.0, &[14.5, 13.5], 2), Cover::Covered);
    assert_eq!(cover(15.0, &[14.5, 12.0], 2), Cover::Thin);
}

#[test]
fn the_squad_minimum_is_accomplished() {
    assert_eq!(MIN_SQUAD_RATING, 15, "Competent ends at 14 in the game (docs/verification.md)");
}

/// The sample scan with the club's players replaced: `(uid, [(position, rating)])`; every other position is rated 1,
/// every player has Harry Kane's attributes, so role scores differ only through the position ratings.
/// A club player for these tests: uid, team key, and his ratings at the positions he plays.
type Member<'a> = (u32, u64, &'a [(&'a str, u8)]);

fn squad_scan(players: &[(u32, &[(&str, u8)])]) -> ScanData {
    let with_team: Vec<Member> = players.iter().map(|(u, r)| (*u, 0x1000u64, *r)).collect();
    squad_scan_teams(&with_team)
}

/// As `squad_scan`, each player in the given team of the club (0x1000 the first team, 0x1001 a youth team).
fn squad_scan_teams(players: &[Member]) -> ScanData {
    let golden: serde_json::Value = serde_json::from_str(GOLDEN).unwrap();
    let c = &golden["cases"][0];
    let attrs = c["attributes"].as_object().unwrap();
    let keys: Vec<String> = c["ratings"].as_object().unwrap().keys().cloned().collect();
    let mut d = sample();
    d.national_teams.clear();
    d.player_attribute_keys = attrs.keys().cloned().collect();
    d.position_keys = keys.clone();
    let attr_values: Vec<u8> = attrs.values().map(|v| v.as_u64().unwrap() as u8).collect();
    let mut people = Vec::new();
    for (uid, team, rated) in players {
        let mut p = player(*uid, &format!("Player {uid}"), None, Some(*team), 150, 150);
        let pl = p.player.as_mut().unwrap();
        pl.attributes = attr_values.clone();
        pl.positions = keys.iter().map(|k| rated.iter().find(|(r, _)| r == k).map_or(1, |(_, v)| *v)).collect();
        people.push(p);
    }
    // someone at another club, better than anyone here at ST: never part of this club's squad
    let mut other = player(900, "Other Club", None, Some(0x2000), 190, 190);
    let pl = other.player.as_mut().unwrap();
    pl.attributes = attr_values;
    pl.positions = keys.iter().map(|k| if k == "ST" { 20 } else { 1 }).collect();
    people.push(other);
    d.people = people;
    d
}

/// A squad that fills 4-4-2 and nothing better: 1 GK, 4 DC, DR, DL, MR, ML, 2 MC, 2 ST (uids 1..=14).
fn full_442() -> ScanData {
    let list: Vec<(u32, Vec<(&str, u8)>)> = vec![
        (1, vec![("GK", 16)]),
        (2, vec![("DC", 15)]),
        (3, vec![("DC", 15)]),
        (4, vec![("DC", 15)]),
        (5, vec![("DC", 15)]),
        (6, vec![("DR", 15)]),
        (7, vec![("DL", 15)]),
        (8, vec![("MR", 15)]),
        (9, vec![("ML", 15)]),
        (10, vec![("MC", 15)]),
        (11, vec![("MC", 15)]),
        (12, vec![("ST", 16)]),
        (13, vec![("ST", 15)]),
    ];
    let refs: Vec<(u32, &[(&str, u8)])> = list.iter().map(|(u, v)| (*u, v.as_slice())).collect();
    squad_scan(&refs)
}

fn open(d: &ScanData) -> Store {
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(d).unwrap();
    s
}

#[test]
fn squad_is_none_without_a_club() {
    let mut d = full_442();
    d.my_club_uid = None;
    assert!(open(&d).squad(false).unwrap().is_none());
}

#[test]
fn squad_with_no_role_rows_needs_a_rescan() {
    let s = open(&full_442());
    s.connection().execute("DELETE FROM player_role", []).unwrap();
    let save = latest_save(&s);
    s.set_squad_tactic(save, &read("Mine", &SHAPE_442)).unwrap();
    let v = s.squad(false).unwrap().expect("the club has players");
    assert!(v.needs_rescan);
    assert!(v.slots.is_empty(), "no XI without role scores, whatever the tactic");
}

#[test]
fn a_shape_the_club_cannot_fill_leaves_slots_empty_without_an_outfielder_in_goal() {
    let d = squad_scan(&[(2, &[("DC", 15)]), (3, &[("DC", 15)]), (4, &[("ST", 15)])]);
    let s = open(&d);
    let v = squad_in(&s, &SHAPE_442);
    let gk = &v.slots[0];
    assert_eq!(gk.position, "GK");
    assert!(gk.starter.is_none());
    assert_eq!(gk.cover, Cover::None);
    assert!(gk.depth.is_empty());
    assert_eq!(v.slots.iter().filter(|x| x.starter.is_some()).count(), 3, "2 DC and 1 ST");
}

#[test]
fn a_player_is_used_once_and_ties_go_to_the_lower_uid() {
    let s = open(&full_442());
    let v = squad_in(&s, &SHAPE_442);
    let mut uids: Vec<u32> = v.slots.iter().filter_map(|x| x.starter.as_ref().map(|e| e.uid)).collect();
    let n = uids.len();
    uids.sort_unstable();
    uids.dedup();
    assert_eq!(uids.len(), n, "a player in two slots");
    // four equal centre-backs (uids 2..=5) for two slots: the lowest uids start, in slot order
    let dc: Vec<u32> = v.slots.iter().filter(|x| x.position == "DC").map(|x| x.starter.as_ref().unwrap().uid).collect();
    assert_eq!(dc, vec![2, 3]);
    // the same answer every time
    let again = squad_in(&s, &SHAPE_442);
    assert_eq!(v, again);
}

#[test]
fn a_player_good_at_two_positions_starts_where_he_adds_most() {
    // uid 7 is rated at both DC and ST; uid 8 only at ST. With 3 DC (2, 3, 7) and 2 ST (7, 8) he starts once.
    let d = squad_scan(&[
        (1, &[("GK", 16)]),
        (2, &[("DC", 15)]),
        (3, &[("DC", 15)]),
        (7, &[("DC", 15), ("ST", 15)]),
        (8, &[("ST", 15)]),
    ]);
    let s = open(&d);
    let v = squad_in(&s, &SHAPE_442);
    let uids: Vec<u32> = v.slots.iter().filter_map(|x| x.starter.as_ref().map(|e| e.uid)).collect();
    assert_eq!(uids.iter().filter(|u| **u == 7).count(), 1);
}

#[test]
fn depth_lists_everyone_rated_at_the_position_and_marks_cover() {
    let s = open(&full_442());
    let v = squad_in(&s, &SHAPE_442);
    let dc = v.slots.iter().find(|x| x.position == "DC").unwrap();
    let ids: Vec<u32> = dc.depth.iter().map(|e| e.uid).collect();
    assert_eq!(ids, vec![2, 4, 5], "the slot's starter, then the centre-backs outside the XI (uid 3 starts in the other slot)");
    assert!(dc.depth[0].starter && !dc.depth[1].starter);
    assert_eq!(dc.cover, Cover::Covered, "uid 4 scores the same and is not in the XI");
    let gk = &v.slots[0];
    assert_eq!(gk.depth.len(), 1);
    assert_eq!(gk.cover, Cover::None);
    // other clubs' players never appear
    assert!(v.slots.iter().all(|x| x.depth.iter().all(|e| e.uid != 900)));
    let st = v.slots.iter().find(|x| x.position == "ST").unwrap();
    assert_eq!(st.starter.as_ref().unwrap().uid, 12, "rated 16 beats 15");
    assert!(count(&s, "SELECT COUNT(*) FROM player_role WHERE person_uid = 900") > 0, "he has role rows, just not in this squad");
}

#[test]
fn depth_is_the_starter_then_players_outside_the_xi() {
    let s = open(&full_442());
    let v = squad_in(&s, &SHAPE_442);
    let dcs: Vec<&fm_store::SlotPick> = v.slots.iter().filter(|x| x.position == "DC").collect();
    assert_eq!(dcs.len(), 2);
    // the second centre-back slot: its starter (uid 3) first, though uid 2 has the same score and the lower id
    let second = dcs[1];
    assert_eq!(second.depth[0].uid, 3);
    assert!(second.depth[0].starter);
    // uid 2 starts in the other centre-back slot: not a backup here
    assert!(second.depth.iter().all(|e| e.uid != 2));
    // nobody in any slot's list starts anywhere but that slot
    for slot in &v.slots {
        assert!(slot.depth.iter().all(|e| e.starter || e.starts_at.is_none()), "{} lists a starter from elsewhere", slot.position);
    }
}

#[test]
fn competent_players_cannot_play_the_position_here() {
    // DC rated 14 (Competent): no centre-back at all on this screen, though the profile lists their roles
    let d = squad_scan(&[(1, &[("GK", 16)]), (2, &[("DC", 14)]), (3, &[("DC", 14)])]);
    let s = open(&d);
    let v = squad_in(&s, &SHAPE_442);
    for dc in v.slots.iter().filter(|x| x.position == "DC") {
        assert!(dc.starter.is_none());
        assert!(dc.depth.is_empty());
        assert_eq!(dc.cover, Cover::None);
    }
}

#[test]
fn youth_players_are_future_cover_not_cover() {
    let mut d = squad_scan_teams(&[
        (1, 0x1000, &[("GK", 16)]),
        (30, 0x1001, &[("GK", 16)]),
        (31, 0x1001, &[("GK", 16)]),
    ]);
    for p in d.people.iter_mut() {
        if p.uid == 30 {
            let pl = p.player.as_mut().unwrap();
            pl.current_ability = 100;
            pl.potential_ability = 190; // grows a lot: close to the starter at PA
        }
    }
    let s = open(&d);
    let v = squad_in(&s, &SHAPE_442);
    let gk = &v.slots[0];
    assert_eq!(gk.starter.as_ref().unwrap().uid, 1, "a tie goes to the lower uid");
    assert_eq!(gk.cover, Cover::None, "no first-team backup");
    let y30 = gk.depth.iter().find(|e| e.uid == 30).unwrap();
    let y31 = gk.depth.iter().find(|e| e.uid == 31).unwrap();
    assert!(!y30.first_team && !y31.first_team);
    assert!(y30.score_at_pa.is_some());
    assert!(y30.future, "his score at PA is within the gap");
    assert!(y31.future, "at his ceiling, but level with the starter now: ready if promoted");
    assert!(gk.future_cover);
    assert!(gk.depth.iter().find(|e| e.uid == 1).unwrap().first_team);
}

#[test]
fn two_slots_with_one_close_backup_are_thin() {
    let d = squad_scan(&[(1, &[("GK", 16)]), (2, &[("DC", 15)]), (3, &[("DC", 15)]), (4, &[("DC", 15)])]);
    let s = open(&d);
    let v = squad_in(&s, &SHAPE_442);
    for dc in v.slots.iter().filter(|x| x.position == "DC") {
        assert_eq!(dc.needed, 2);
        assert_eq!(dc.cover, Cover::Thin);
    }
}

#[test]
fn needed_is_the_number_of_slots_at_the_position() {
    let s = open(&full_442());
    let v = squad_in(&s, &SHAPE_442);
    let needed = |p: &str| v.slots.iter().find(|x| x.position == p).unwrap().needed;
    assert_eq!((needed("GK"), needed("DC"), needed("ST"), needed("DR")), (1, 2, 2, 1));
}

#[test]
fn a_position_with_only_youth_players_starts_one_and_has_no_cover() {
    let d = squad_scan_teams(&[(40, 0x1001, &[("GK", 16)]), (41, 0x1001, &[("GK", 16)]), (2, 0x1000, &[("DC", 15)])]);
    let s = open(&d);
    let v = squad_in(&s, &SHAPE_442);
    let gk = &v.slots[0];
    let starter = gk.starter.as_ref().expect("the best goalkeeper starts, youth or not");
    assert_eq!(starter.uid, 40);
    assert!(!starter.first_team);
    assert_eq!(gk.cover, Cover::None, "no first-team backup");
    assert!(gk.future_cover, "uid 41 is level with him");
}

#[test]
fn the_short_name_is_the_name_the_game_uses() {
    let mut d = squad_scan(&[(1, &[("GK", 16)]), (2, &[("DC", 15)]), (3, &[("DC", 15)])]);
    for p in d.people.iter_mut() {
        match p.uid {
            1 => {
                p.first_name = Some("Gianluigi".into());
                p.last_name = Some("Donnarumma".into());
                p.common_name = None;
                p.display_name = "Gianluigi Donnarumma".into();
            }
            2 => {
                p.first_name = Some("Virgil".into());
                p.last_name = Some("van Dijk".into());
                p.common_name = None;
                p.display_name = "Virgil van Dijk".into();
            }
            3 => {
                p.first_name = Some("Vitor".into());
                p.last_name = Some("Machado Ferreira".into());
                p.common_name = Some("Vitinha".into());
                p.display_name = "Vitinha".into();
            }
            _ => {}
        }
    }
    let s = open(&d);
    let v = squad_in(&s, &SHAPE_442);
    let short = |uid: u32| {
        v.slots.iter().flat_map(|x| x.depth.iter()).find(|e| e.uid == uid).map(|e| e.short_name.clone()).unwrap()
    };
    assert_eq!(short(1), "Donnarumma");
    assert_eq!(short(2), "van Dijk");
    assert_eq!(short(3), "Vitinha", "a common name is used whole");
}

#[test]
fn depth_entries_carry_the_age_at_the_game_date() {
    let mut d = squad_scan(&[(1, &[("GK", 16)]), (2, &[("GK", 15)])]);
    d.game_date = Some("2026-07-20".into()); // the day before their 26th birthday (born 2000-07-21)
    for p in d.people.iter_mut() {
        if p.uid == 2 {
            p.birth_date = None;
        }
    }
    let s = open(&d);
    let v = squad_in(&s, &SHAPE_442);
    let gk = &v.slots[0];
    assert_eq!(gk.depth.iter().find(|e| e.uid == 1).unwrap().age, Some(25));
    assert_eq!(gk.depth.iter().find(|e| e.uid == 2).unwrap().age, None);
}

fn positions(list: &[&str]) -> Vec<String> {
    list.iter().map(|p| p.to_string()).collect()
}

const SHAPE_442: [&str; 11] = ["GK", "DR", "DC", "DC", "DL", "MR", "MC", "MC", "ML", "ST", "ST"];
const SHAPE_523: [&str; 11] = ["GK", "WBR", "DC", "DC", "WBL", "DM", "DC", "DM", "AMR", "ST", "AML"];

/// A scan written, and the save it belongs to.
fn open_with_save(d: &ScanData) -> (Store, i64) {
    let mut s = Store::open_in_memory().unwrap();
    let sum = s.write_scan(d).unwrap();
    (s, sum.save_id)
}

fn latest_save(s: &Store) -> i64 {
    s.connection().query_row("SELECT save_id FROM scan ORDER BY scan_id DESC LIMIT 1", [], |r| r.get(0)).unwrap()
}

fn read(name: &str, list: &[&str]) -> TacticOutcome {
    TacticOutcome::Read {
        from_game: false,
        name: name.into(),
        positions: positions(list),
        roles: Vec::new(),
        picked_players: Vec::new(),
        mentality: None,
        instructions: Vec::new(),
        saved_at: Some("2026-11-19 14:53".into()),
    }
}

/// The squad in a shape: the user's tactic is set to it, as the scan would have stored it.
fn squad_in(s: &Store, shape: &[&str]) -> SquadView {
    s.set_squad_tactic(latest_save(s), &read("Test shape", shape)).unwrap();
    s.squad(false).unwrap().expect("the club has players")
}

/// The same, with everyone judged at his potential.
fn squad_in_pa(s: &Store, shape: &[&str]) -> SquadView {
    s.set_squad_tactic(latest_save(s), &read("Test shape", shape)).unwrap();
    s.squad(true).unwrap().expect("the club has players")
}

#[test]
fn the_tactics_shape_is_the_squads_shape() {
    let (s, save) = open_with_save(&full_442());
    s.set_squad_tactic(save, &read("Positive 5-2-3 DM Wide", &SHAPE_523)).unwrap();
    let v = s.squad(false).unwrap().unwrap();
    let got: Vec<&str> = v.slots.iter().map(|x| x.position.as_str()).collect();
    assert_eq!(got, SHAPE_523.to_vec(), "the slots in the order the tactic holds them");
    assert!(v.slots.iter().filter(|x| x.position == "DC").all(|x| x.needed == 3));
    let info = v.tactic.expect("the tactic is carried with the view");
    assert_eq!((info.name.as_str(), info.saved_at.as_deref()), ("Positive 5-2-3 DM Wide", Some("2026-11-19 14:53")));
    assert_eq!(v.tactic_note, None);
    assert!(!v.needs_rescan);
}

#[test]
fn a_tactic_read_from_the_game_says_so_and_has_no_save_time() {
    let (s, save) = open_with_save(&full_442());
    let TacticOutcome::Read { name, positions, roles, picked_players, instructions, .. } = read("Live", &SHAPE_523) else { unreachable!() };
    let live = TacticOutcome::Read { from_game: true, name, positions, roles, picked_players, mentality: None, instructions, saved_at: None };
    s.set_squad_tactic(save, &live).unwrap();
    let info = s.squad(false).unwrap().unwrap().tactic.unwrap();
    assert!(info.from_game);
    assert_eq!(info.saved_at, None);
    let source: String = s.connection().query_row("SELECT source FROM squad_tactic WHERE save_id = ?1", [save], |r| r.get(0)).unwrap();
    assert_eq!(source, "game");
    // and a later save-file read says the save file again
    s.set_squad_tactic(save, &read("Saved", &SHAPE_523)).unwrap();
    assert!(!s.squad(false).unwrap().unwrap().tactic.unwrap().from_game);
}

#[test]
fn a_failed_later_read_keeps_the_last_good_tactic_and_says_so() {
    let (s, save) = open_with_save(&full_442());
    s.set_squad_tactic(save, &read("Mine", &SHAPE_523)).unwrap();
    s.set_squad_tactic(save, &TacticOutcome::Unavailable { note: "the save file was not found".into() }).unwrap();
    let v = s.squad(false).unwrap().unwrap();
    assert_eq!(v.slots.len(), 11, "still built in the last good tactic");
    assert_eq!(v.tactic.unwrap().name, "Mine");
    assert_eq!(v.tactic_note.as_deref(), Some("the save file was not found"));
    // a good read clears the note
    s.set_squad_tactic(save, &read("Mine again", &SHAPE_523)).unwrap();
    assert_eq!(s.squad(false).unwrap().unwrap().tactic_note, None);
}

#[test]
fn without_a_tactic_there_is_no_xi_and_the_reason_is_given() {
    let (s, save) = open_with_save(&full_442());
    let v = s.squad(false).unwrap().expect("the club is still shown");
    assert!(v.tactic.is_none() && v.slots.is_empty());
    assert_eq!(v.club_name, "Manchester City");
    assert!(v.tactic_note.is_some(), "a hint even when nothing was ever read");
    assert!(!v.needs_rescan, "the scan has role scores: it is the tactic that is missing");
    s.set_squad_tactic(save, &TacticOutcome::Unavailable { note: "Cloud saves are not read yet.".into() }).unwrap();
    let v = s.squad(false).unwrap().unwrap();
    assert!(v.tactic.is_none() && v.slots.is_empty());
    assert_eq!(v.tactic_note.as_deref(), Some("Cloud saves are not read yet."));
}

#[test]
fn a_sweeper_plays_as_a_centre_back() {
    let (s, save) = open_with_save(&full_442());
    let with_sweeper = ["GK", "SW", "DC", "DC", "DR", "DL", "MC", "MC", "AML", "AMR", "ST"];
    s.set_squad_tactic(save, &read("Sweeper", &with_sweeper)).unwrap();
    let v = s.squad(false).unwrap().unwrap();
    assert_eq!(v.slots.iter().filter(|x| x.position == "DC").count(), 3);
    assert!(v.slots.iter().all(|x| x.position != "SW"));
}

#[test]
fn a_tactic_that_cannot_be_used_is_not_used() {
    let (s, save) = open_with_save(&full_442());
    s.set_squad_tactic(save, &read("Odd", &["GK", "DC", "DC", "DC", "DC", "XX", "MC", "MC", "ST", "ST", "ST"])).unwrap();
    let v = s.squad(false).unwrap().unwrap();
    assert!(v.tactic.is_none() && v.slots.is_empty());
    assert!(v.tactic_note.unwrap().contains("XX"));
    s.set_squad_tactic(save, &read("Short", &["GK", "DC", "DC"])).unwrap();
    let v = s.squad(false).unwrap().unwrap();
    assert!(v.slots.is_empty());
    assert!(v.tactic_note.is_some());
}

#[test]
fn a_tactic_belongs_to_its_save() {
    let (s, save) = open_with_save(&full_442());
    s.set_squad_tactic(save + 99, &read("Someone else's", &SHAPE_523)).unwrap_err();
    assert!(s.squad(false).unwrap().unwrap().tactic.is_none());
}

#[test]
fn a_club_nobody_of_whom_is_rated_15_has_an_empty_xi_not_a_rescan_request() {
    // a fresh scan: the role rows exist (another club's player has them), but no one at this club is rated 12+
    let d = squad_scan(&[(2, &[("DC", 10)]), (3, &[("MC", 11)])]);
    let s = open(&d);
    assert!(count(&s, "SELECT COUNT(*) FROM player_role") > 0);
    let v = squad_in(&s, &SHAPE_442);
    assert!(!v.needs_rescan, "rescanning cannot give these players ratings");
    assert!(v.slots.iter().all(|x| x.starter.is_none()));
}

/// uid 1 in the first team (CA = PA, rated 16 in goal) and a youth goalkeeper (uid 30) who is rated the same now but has
/// a long way to grow; uid 31 is a youth goalkeeper with nothing left to grow.
fn goalkeepers_young_and_old() -> ScanData {
    let mut d = squad_scan_teams(&[(1, 0x1000, &[("GK", 16)]), (30, 0x1001, &[("GK", 16)]), (31, 0x1001, &[("GK", 16)])]);
    for p in d.people.iter_mut() {
        if p.uid == 30 {
            let pl = p.player.as_mut().unwrap();
            pl.current_ability = 100;
            pl.potential_ability = 190;
        }
    }
    d
}

#[test]
fn the_pa_view_picks_the_xi_on_potential() {
    let s = open(&goalkeepers_young_and_old());
    let now = squad_in(&s, &SHAPE_442);
    assert!(!now.at_pa);
    assert_eq!(now.slots[0].starter.as_ref().unwrap().uid, 1, "now: level scores, the lower id starts");
    let pa = squad_in_pa(&s, &SHAPE_442);
    assert!(pa.at_pa);
    let starter = pa.slots[0].starter.as_ref().unwrap();
    assert_eq!(starter.uid, 30, "at PA the prospect is the best goalkeeper");
    let first = pa.slots[0].depth.iter().find(|e| e.uid == 1).unwrap();
    assert!(starter.score > first.score, "the score shown is the score at PA: {} vs {}", starter.score, first.score);
    // the same player's score is his PA score where there is one, his current score where there is none
    let y31 = pa.slots[0].depth.iter().find(|e| e.uid == 31).unwrap();
    assert!((y31.score - now.slots[0].depth.iter().find(|e| e.uid == 31).unwrap().score).abs() < 1e-9, "nothing to project");
}

#[test]
fn at_pa_everyone_outside_the_xi_counts_as_cover_and_nobody_is_future_cover() {
    let s = open(&goalkeepers_young_and_old());
    let now = squad_in(&s, &SHAPE_442);
    assert_eq!(now.slots[0].cover, Cover::None, "now only first-team players cover");
    assert!(now.slots[0].future_cover);
    let pa = squad_in_pa(&s, &SHAPE_442);
    assert_ne!(pa.slots[0].cover, Cover::None, "at PA a youth goalkeeper is a backup like any other");
    assert!(!pa.slots[0].future_cover);
    assert!(pa.slots[0].depth.iter().all(|e| !e.future));
}

#[test]
fn depth_entries_carry_the_contract_end_date() {
    let mut d = squad_scan(&[(1, &[("GK", 16)]), (2, &[("GK", 15)])]);
    for p in d.people.iter_mut() {
        if p.uid == 2 {
            p.contract.as_mut().unwrap().expires_on = Some("2027-06-30".into());
        }
    }
    let s = open(&d);
    let v = squad_in(&s, &SHAPE_442);
    let gk = &v.slots[0];
    assert_eq!(gk.depth.iter().find(|e| e.uid == 1).unwrap().contract_expires.as_deref(), Some("2031-06-30"));
    assert_eq!(gk.depth.iter().find(|e| e.uid == 2).unwrap().contract_expires.as_deref(), Some("2027-06-30"));
}

// ---- better options: players elsewhere who beat the starter ----

/// A club with two strikers (rated 15, uids 10 and 11) and candidates: 20 (rated 18) and 21 (rated 20) at the other club,
/// 22 (rated 15, no better), 24 (rated 14: not good enough at the position), 23 in the user's own youth team (rated 20)
/// and, from the helper, 900 (rated 20, at the other club).
fn candidate_scan() -> ScanData {
    squad_scan_teams(&[
        (10, 0x1000, &[("ST", 15)]),
        (11, 0x1000, &[("ST", 15)]),
        (20, 0x2000, &[("ST", 18)]),
        (21, 0x2000, &[("ST", 20)]),
        (22, 0x2000, &[("ST", 15)]),
        (23, 0x1001, &[("ST", 20)]),
        (24, 0x2000, &[("ST", 14)]),
    ])
}

fn tweak(d: &mut ScanData, uid: u32, f: impl FnOnce(&mut fm_store::Person)) {
    f(d.people.iter_mut().find(|p| p.uid == uid).unwrap());
}

/// The query for the first striker slot of the 4-4-2: his role, and his score as the bar to beat.
fn better_than_the_striker(s: &Store, at_pa: bool) -> OptionsQuery {
    let v = if at_pa { squad_in_pa(s, &SHAPE_442) } else { squad_in(s, &SHAPE_442) };
    let st = v.slots.iter().find(|x| x.position == "ST").unwrap().starter.clone().expect("a striker");
    OptionsQuery { position: "ST".into(), role: Some(st.role), roles: Vec::new(), above: Some(st.score), at_pa, forecast: false, max_value: None, max_wage: None, limit: 50, order: Default::default(), order_desc: None, filters: OptionFilters::default() }
}

fn uids(rows: &[fm_store::OptionRow]) -> Vec<u32> {
    rows.iter().map(|r| r.uid).collect()
}

#[test]
fn better_options_are_better_players_elsewhere_best_first() {
    let s = open(&candidate_scan());
    let rows = s.squad_options(&better_than_the_striker(&s, false)).unwrap();
    // 21 and 900 are rated 20 (level, lower id first), then 20 (rated 18), then 22 (equals starter). Not 24 (rated 14) or 23 (our own).
    assert_eq!(uids(&rows), vec![21, 900, 20, 22]);
    assert!(rows[0].score >= rows[1].score && rows[1].score > rows[2].score);
    let top = &rows[0];
    assert_eq!((top.club_uid, top.club_name.as_deref()), (Some(101), Some("Real Madrid C.F.")));
    assert_eq!(top.value, Some(1_000_000));
    assert_eq!(top.wage, Some(1500));
    assert_eq!(top.contract_expires.as_deref(), Some("2031-06-30"));
    assert!(top.age.is_some());
}

#[test]
fn a_free_agent_is_an_option() {
    let mut d = candidate_scan();
    tweak(&mut d, 21, |p| p.contract = None);
    let s = open(&d);
    let rows = s.squad_options(&better_than_the_striker(&s, false)).unwrap();
    let fa = rows.iter().find(|r| r.uid == 21).expect("the free agent is listed");
    assert_eq!((fa.club_uid, fa.wage, fa.contract_expires.clone()), (None, None, None));
}

#[test]
fn realistic_limits_cut_by_value_and_wage_and_keep_what_cannot_be_judged() {
    let mut d = candidate_scan();
    tweak(&mut d, 20, |p| {
        p.player.as_mut().unwrap().value = Some(80_000_000);
        p.contract.as_mut().unwrap().weekly_wage = Some(500_000);
    });
    tweak(&mut d, 21, |p| p.player.as_mut().unwrap().value = Some(5_000_000));
    tweak(&mut d, 900, |p| {
        p.player.as_mut().unwrap().value = None;
        p.contract.as_mut().unwrap().weekly_wage = None;
    });
    let s = open(&d);
    let base = better_than_the_striker(&s, false);
    let by_value = s.squad_options(&OptionsQuery { max_value: Some(10_000_000), ..base.clone() }).unwrap();
    assert_eq!(uids(&by_value), vec![21, 900, 22], "80M is over the limit; an unknown value is kept");
    let by_wage = s.squad_options(&OptionsQuery { max_wage: Some(100_000), ..base.clone() }).unwrap();
    assert_eq!(uids(&by_wage), vec![21, 900, 22]);
    let both = s.squad_options(&OptionsQuery { max_value: Some(10_000_000), max_wage: Some(100_000), ..base }).unwrap();
    assert_eq!(uids(&both), vec![21, 900, 22]);
}

#[test]
fn only_players_of_the_clubs_gender_are_options() {
    let mut d = candidate_scan();
    tweak(&mut d, 21, |p| p.is_female = true);
    let s = open(&d);
    let rows = s.squad_options(&better_than_the_striker(&s, false)).unwrap();
    assert!(rows.iter().all(|r| r.uid != 21));
    assert!(rows.iter().any(|r| r.uid == 900));
}

#[test]
fn in_the_pa_view_potential_makes_a_player_better() {
    let mut d = squad_scan_teams(&[(10, 0x1000, &[("ST", 15)]), (30, 0x2000, &[("ST", 15)])]);
    tweak(&mut d, 30, |p| {
        let pl = p.player.as_mut().unwrap();
        pl.current_ability = 100;
        pl.potential_ability = 190;
    });
    let s = open(&d);
    let now = s.squad_options(&better_than_the_striker(&s, false)).unwrap();
    assert!(uids(&now).contains(&30), "level today is included");
    let now_row = now.iter().find(|r| r.uid == 30).unwrap();
    assert_eq!(now_row.score, now_row.score_now);
    let pa = s.squad_options(&better_than_the_striker(&s, true)).unwrap();
    let row = pa.iter().find(|r| r.uid == 30).expect("better at PA");
    assert!(row.score_at_pa.is_some() && row.score > row.score_now);
}

#[test]
fn the_list_is_capped_and_a_slot_without_a_starter_lists_everyone_rated_15() {
    let s = open(&candidate_scan());
    let base = better_than_the_striker(&s, false);
    let capped = s.squad_options_page(&OptionsQuery { limit: 2, ..base.clone() }).unwrap();
    assert_eq!(capped.rows.len(), 2);
    assert_eq!(capped.total, 4, "total reflects all matching targets before limit");
    let all = s.squad_options(&OptionsQuery { above: None, ..base }).unwrap();
    assert_eq!(uids(&all), vec![21, 900, 20, 22], "all rated 15+ elsewhere, not 24 (14) and not our own");
}

#[test]
fn the_view_carries_the_clubs_top_wage_for_suggesting_a_limit() {
    let mut d = candidate_scan();
    tweak(&mut d, 11, |p| p.contract.as_mut().unwrap().weekly_wage = Some(777_000));
    let s = open(&d);
    assert_eq!(squad_in(&s, &SHAPE_442).club_top_wage, Some(777_000));
}

// ---- every position on the pitch: positions the tactic does not use ----

#[test]
fn positions_the_tactic_does_not_use_list_the_clubs_players_there_best_first() {
    // 4-4-2 has no AMC: 40 (rated 17) and 41 (rated 15) can play there, 42 (rated 14) cannot; 10 starts at ST and is rated 16 at AMC
    let d = squad_scan_teams(&[
        (10, 0x1000, &[("ST", 18), ("AMC", 16)]),
        (40, 0x1000, &[("AMC", 17)]),
        (41, 0x1001, &[("AMC", 15)]),
        (42, 0x1000, &[("AMC", 14)]),
    ]);
    let s = open(&d);
    let v = squad_in(&s, &SHAPE_442);
    let amc = v.other_positions.iter().find(|p| p.position == "AMC").expect("AMC is not in a 4-4-2");
    let order: Vec<u32> = amc.depth.iter().map(|e| e.uid).collect();
    assert_eq!(order.len(), 3, "not the player rated 14, nor anyone at another club");
    assert!(order.contains(&10) && order.contains(&40) && order.contains(&41));
    assert!(amc.depth.windows(2).all(|w| w[0].score >= w[1].score), "best first");
    assert!(amc.depth.iter().all(|e| !e.starter));
    let kane = amc.depth.iter().find(|e| e.uid == 10).unwrap();
    assert!(kane.starts_at.is_some(), "he is in the XI (at ST): tagged, still listed");
    assert!(!amc.depth.iter().find(|e| e.uid == 41).unwrap().first_team, "youth team player is flagged");
    assert!(amc.depth.iter().all(|e| !e.role.is_empty()));
}

#[test]
fn only_positions_the_tactic_leaves_out_are_other_positions() {
    let s = open(&full_442());
    let v = squad_in(&s, &SHAPE_442);
    let mut got: Vec<&str> = v.other_positions.iter().map(|p| p.position.as_str()).collect();
    got.sort_unstable();
    let mut want = vec!["AML", "AMC", "AMR", "DM", "WBL", "WBR"];
    want.sort_unstable();
    assert_eq!(got, want, "4-4-2 uses GK, DL, DC, DR, ML, MC, MR and ST");
}

#[test]
fn other_positions_follow_the_pa_view() {
    let mut d = squad_scan_teams(&[(10, 0x1000, &[("ST", 15)]), (50, 0x1000, &[("AMC", 15)]), (51, 0x1000, &[("AMC", 15)])]);
    tweak(&mut d, 51, |p| {
        let pl = p.player.as_mut().unwrap();
        pl.current_ability = 100;
        pl.potential_ability = 190;
    });
    let s = open(&d);
    let now = squad_in(&s, &SHAPE_442);
    let pa = squad_in_pa(&s, &SHAPE_442);
    let first = |v: &SquadView| v.other_positions.iter().find(|p| p.position == "AMC").unwrap().depth[0].uid;
    assert_eq!(first(&now), 50, "level today, lower id first");
    assert_eq!(first(&pa), 51, "better at PA");
}

#[test]
fn no_tactic_means_no_other_positions() {
    let s = open(&full_442());
    let v = s.squad(false).unwrap().unwrap();
    assert!(v.other_positions.is_empty());
}

fn amc_query(above: Option<f64>) -> OptionsQuery {
    OptionsQuery { position: "AMC".into(), role: None, roles: Vec::new(), above, at_pa: false, forecast: false, max_value: None, max_wage: None, limit: 50, order: Default::default(), order_desc: None, filters: OptionFilters::default() }
}

#[test]
fn without_a_role_each_candidate_is_scored_in_his_best_role() {
    let d = squad_scan_teams(&[(10, 0x1000, &[("ST", 15)]), (60, 0x2000, &[("AMC", 18)]), (61, 0x2000, &[("AMC", 15)])]);
    let s = open(&d);
    let rows = s.squad_options(&amc_query(None)).unwrap();
    let ids = uids(&rows);
    assert_eq!(ids, vec![60, 61], "the other club's players rated 15+ at AMC, best first");
    for r in &rows {
        // his score is the highest any role gives him at AMC
        let best: f64 = s
            .connection()
            .query_row("SELECT MAX(score) FROM player_role WHERE person_uid = ?1 AND position = 'AMC'", [r.uid], |x| x.get(0))
            .unwrap();
        assert!((r.score - best).abs() < 1e-9, "{} scored in {}: {} vs best {}", r.uid, r.role, r.score, best);
        let in_role: f64 = s
            .connection()
            .query_row("SELECT score FROM player_role WHERE person_uid = ?1 AND position = 'AMC' AND role = ?2", rusqlite::params![r.uid, r.role], |x| x.get(0))
            .unwrap();
        assert!((in_role - r.score).abs() < 1e-9, "the row names the role the score is in");
    }
    assert!(rows.windows(2).all(|w| w[0].score >= w[1].score));
    assert_eq!(uids(&rows).iter().filter(|u| **u == 60).count(), 1, "one row per player, not one per role");
}

#[test]
fn without_a_role_the_bar_is_the_clubs_best_there_and_own_players_are_excluded() {
    let d = squad_scan_teams(&[(10, 0x1000, &[("ST", 15)]), (60, 0x2000, &[("AMC", 18)]), (61, 0x2000, &[("AMC", 15)]), (62, 0x1000, &[("AMC", 17)])]);
    let s = open(&d);
    let ours = squad_in(&s, &SHAPE_442).other_positions.into_iter().find(|p| p.position == "AMC").unwrap().depth[0].score;
    let rows = s.squad_options(&amc_query(Some(ours))).unwrap();
    assert_eq!(uids(&rows), vec![60], "only the player rated 18 beats our 17; 62 is our own");
    assert!(!rows[0].role.is_empty());
}

#[test]
fn without_a_role_the_pa_view_ranks_on_potential() {
    let mut d = squad_scan_teams(&[(10, 0x1000, &[("ST", 15)]), (60, 0x2000, &[("AMC", 15)]), (61, 0x2000, &[("AMC", 15)])]);
    tweak(&mut d, 61, |p| {
        let pl = p.player.as_mut().unwrap();
        pl.current_ability = 100;
        pl.potential_ability = 190;
    });
    let s = open(&d);
    let now = s.squad_options(&amc_query(None)).unwrap();
    assert_eq!(uids(&now), vec![60, 61], "level today: lower id first");
    let pa = s.squad_options(&OptionsQuery { at_pa: true, ..amc_query(None) }).unwrap();
    assert_eq!(uids(&pa), vec![61, 60], "better at PA");
    assert!(pa[0].score > pa[0].score_now);
}

#[test]
fn a_player_in_the_xi_is_tagged_with_his_slot() {
    let d = squad_scan_teams(&[(10, 0x1000, &[("ST", 18), ("AMC", 16)])]);
    let s = open(&d);
    let v = squad_in(&s, &SHAPE_442);
    let st = v.slots.iter().find(|x| x.position == "ST").unwrap().index;
    let amc = v.other_positions.iter().find(|p| p.position == "AMC").unwrap();
    assert_eq!(amc.depth[0].starts_at, Some(st));
}

// ---- the role picker: the club's players in one chosen role ----

#[test]
fn roles_at_a_position_are_the_roles_offered_there() {
    let st = fm_store::roles::roles_at("ST");
    assert!(st.len() >= 3 && st.iter().any(|r| r.contains("Striker") || r.contains("Forward")), "{st:?}");
    assert!(fm_store::roles::roles_at("GK").iter().any(|r| r.contains("Goalkeeper")));
    assert!(fm_store::roles::roles_at("XX").is_empty());
}

#[test]
fn the_club_in_one_role_is_ranked_in_that_role_with_the_xi_tagged() {
    let d = squad_scan_teams(&[
        (10, 0x1000, &[("ST", 18), ("AMC", 16)]),
        (40, 0x1000, &[("AMC", 17)]),
        (41, 0x1001, &[("AMC", 15)]),
        (42, 0x1000, &[("AMC", 14)]),
    ]);
    let s = open(&d);
    let save = latest_save(&s);
    s.set_squad_tactic(save, &read("Mine", &SHAPE_442)).unwrap();
    let role = fm_store::roles::roles_at("AMC").remove(0);
    let rows = s.squad_role("AMC", &role, false).unwrap();
    assert_eq!(rows.len(), 3, "not the player rated 14");
    assert!(rows.iter().all(|e| e.role == role && !e.starter));
    assert!(rows.windows(2).all(|w| w[0].score >= w[1].score));
    let stored: f64 = s
        .connection()
        .query_row("SELECT score FROM player_role WHERE person_uid = 40 AND position = 'AMC' AND role = ?1", [&role], |x| x.get(0))
        .unwrap();
    assert!((rows.iter().find(|e| e.uid == 40).unwrap().score - stored).abs() < 1e-9);
    let st = squad_in(&s, &SHAPE_442).slots.iter().find(|x| x.position == "ST").unwrap().index;
    assert_eq!(rows.iter().find(|e| e.uid == 10).unwrap().starts_at, Some(st));
    assert!(!rows.iter().find(|e| e.uid == 41).unwrap().first_team);
}

#[test]
fn the_club_in_one_role_follows_the_pa_view_and_handles_no_tactic() {
    let mut d = squad_scan_teams(&[(50, 0x1000, &[("AMC", 15)]), (51, 0x1000, &[("AMC", 15)])]);
    tweak(&mut d, 51, |p| {
        let pl = p.player.as_mut().unwrap();
        pl.current_ability = 100;
        pl.potential_ability = 190;
    });
    let s = open(&d);
    let role = fm_store::roles::roles_at("AMC").remove(0);
    let now = s.squad_role("AMC", &role, false).unwrap();
    assert_eq!(now.iter().map(|e| e.uid).collect::<Vec<_>>(), vec![50, 51], "no tactic: still lists, level today, lower id first");
    assert!(now.iter().all(|e| e.starts_at.is_none()));
    let pa = s.squad_role("AMC", &role, true).unwrap();
    assert_eq!(pa[0].uid, 51, "better at PA");
    assert!(s.squad_role("AMC", "No Such Role", false).unwrap().is_empty());
}

#[test]
fn with_a_role_the_row_names_it() {
    let s = open(&candidate_scan());
    let q = better_than_the_striker(&s, false);
    let rows = s.squad_options(&q).unwrap();
    assert!(rows.iter().all(|r| Some(&r.role) == q.role.as_ref()));
}

// ---- more filters on the targets: age, contract ending, listed, wonderkids ----

/// The candidates (all rated 15+ at ST, born 2000, so 25 on 14 Jul 2026), with: 20 born 1990 (36), 21 born 2007 (19),
/// 22 born 2007 with PA 100 and a contract ending in March 2027, 20 also listed for loan, 900 transfer listed.
fn filter_scan() -> ScanData {
    let mut d = candidate_scan();
    d.game_date = Some("2026-07-14".into());
    tweak(&mut d, 20, |p| {
        p.birth_date = Some("1990-01-01".into());
        p.contract.as_mut().unwrap().listed_for_loan = true;
    });
    tweak(&mut d, 21, |p| p.birth_date = Some("2007-01-01".into()));
    tweak(&mut d, 22, |p| {
        p.birth_date = Some("2007-01-01".into());
        p.player.as_mut().unwrap().potential_ability = 100;
        p.contract.as_mut().unwrap().expires_on = Some("2027-03-01".into());
    });
    tweak(&mut d, 900, |p| p.contract.as_mut().unwrap().transfer_listed = true);
    d
}

fn with(s: &Store, f: OptionFilters) -> Vec<u32> {
    let q = OptionsQuery { above: None, filters: f, ..better_than_the_striker(s, false) };
    let mut ids = uids(&s.squad_options(&q).unwrap());
    ids.sort_unstable();
    ids
}

#[test]
fn the_age_range_cuts_the_targets_and_keeps_an_unknown_age() {
    let mut d = filter_scan();
    tweak(&mut d, 900, |p| p.birth_date = None);
    let s = open(&d);
    assert_eq!(with(&s, OptionFilters::default()), vec![20, 21, 22, 900]);
    assert_eq!(with(&s, OptionFilters { max_age: Some(25), ..Default::default() }), vec![21, 22, 900], "not the 36-year-old; no birth date is kept");
    assert_eq!(with(&s, OptionFilters { min_age: Some(30), ..Default::default() }), vec![20, 900]);
    assert_eq!(with(&s, OptionFilters { min_age: Some(20), max_age: Some(30), ..Default::default() }), vec![900], "19 and 36 are out");
}

#[test]
fn contract_ending_means_within_a_year_of_the_game_date_and_not_a_free_agent() {
    let mut d = filter_scan();
    tweak(&mut d, 21, |p| p.contract = None);
    let s = open(&d);
    assert_eq!(with(&s, OptionFilters { contract_ending: true, ..Default::default() }), vec![22], "ends 1 Mar 2027; the rest run to 2031; 21 has no contract");
}

#[test]
fn listed_means_for_transfer_or_for_loan() {
    let s = open(&filter_scan());
    assert_eq!(with(&s, OptionFilters { listed: true, ..Default::default() }), vec![20, 900]);
}

#[test]
fn a_wonderkid_is_20_or_under_with_150_potential() {
    let mut d = filter_scan();
    // 900 born 2005-01-01 -> age 21 on 2026-07-14 with high PA: excluded by <= 20 cut-off.
    tweak(&mut d, 900, |p| p.birth_date = Some("2005-01-01".into()));
    let s = open(&d);
    assert_eq!(with(&s, OptionFilters { wonderkid: true, ..Default::default() }), vec![21], "22 has 100 PA and 900 is 21");
}

#[test]
fn filters_combine_and_work_without_a_role() {
    let s = open(&filter_scan());
    assert_eq!(with(&s, OptionFilters { listed: true, max_age: Some(30), ..Default::default() }), vec![900]);
    let q = OptionsQuery { role: None, above: None, filters: OptionFilters { wonderkid: true, ..Default::default() }, ..better_than_the_striker(&s, false) };
    assert_eq!(uids(&s.squad_options(&q).unwrap()), vec![21]);
}

#[test]
fn realistic_rep_filters_by_contract_and_age() {
    let mut d = candidate_scan();
    // My club (team 0x1000) has reputation 6000.
    let my_club = d.my_club_uid.unwrap();
    d.teams.iter_mut().find(|t| t.club_uid == my_club && t.team_type == 0).unwrap().reputation = Some(6000);
    // 20: contracted >1yr, not listed, age ~24 -> floor +450 (6450): push to 6600 so excluded
    tweak(&mut d, 20, |p| {
        p.player.as_mut().unwrap().current_reputation = Some(6600);
        p.contract.as_mut().unwrap().expires_on = Some("2029-06-30".into());
    });
    // 21: young (<=21), contracted -> floor +0 (6000): 6100 excluded
    tweak(&mut d, 21, |p| {
        p.player.as_mut().unwrap().current_reputation = Some(6100);
        p.birth_date = Some("2006-01-01".into());
        p.contract.as_mut().unwrap().expires_on = Some("2029-06-30".into());
    });
    // 22: transfer listed -> floor +750 (6750): 6700 kept
    tweak(&mut d, 22, |p| {
        p.player.as_mut().unwrap().current_reputation = Some(6700);
        p.contract.as_mut().unwrap().transfer_listed = true;
    });
    // 900: free agent -> floor +1200 (7200): 7100 kept
    tweak(&mut d, 900, |p| {
        p.contract = None;
        p.player.as_mut().unwrap().current_reputation = Some(7100);
    });
    let s = open(&d);
    assert_eq!(with(&s, OptionFilters { realistic_rep: true, ..Default::default() }), vec![22, 900]);
}

#[test]
fn tactic_roles_score_each_slot_in_its_role() {
    let mut d = full_442();
    // Make striker 10 great at Target Forward (heading/jumping_reach/strength) and mediocre at Poacher,
    // and striker 11 great at Poacher (finishing/acceleration/pace/off_the_ball) and mediocre at Target Forward.
    let target_attrs = [
        ("heading", 20), ("jumping_reach", 20), ("strength", 20), ("bravery", 18), ("balance", 18),
        ("finishing", 8), ("acceleration", 8), ("pace", 8), ("off_the_ball", 8),
    ];
    let poacher_attrs = [
        ("finishing", 20), ("acceleration", 20), ("pace", 20), ("off_the_ball", 20), ("anticipation", 18),
        ("heading", 6), ("jumping_reach", 6), ("strength", 6),
    ];
    let attr_names = d.player_attribute_keys.clone();
    let set_attrs = |pl: &mut fm_store::PlayerPart, overrides: &[(&str, u8)]| {
        for (k, v) in overrides {
            let idx = attr_names.iter().position(|name| name == k).expect("known attribute");
            pl.attributes[idx] = *v;
        }
    };
    tweak(&mut d, 12, |p| set_attrs(p.player.as_mut().unwrap(), &target_attrs));
    tweak(&mut d, 13, |p| set_attrs(p.player.as_mut().unwrap(), &poacher_attrs));
    let (s, save) = open_with_save(&d);
    let mut roles: Vec<Option<String>> = vec![None; 11];
    // In SHAPE_442, slots 9 and 10 are both ST: put Poacher on slot 9 and Target Forward on slot 10.
    roles[9] = Some("Poacher".into());
    roles[10] = Some("Target Forward".into());
    s.set_squad_tactic(
        save,
        &TacticOutcome::Read {
            from_game: false,
            name: "Two-role 4-4-2".into(),
            positions: positions(&SHAPE_442),
            roles,
            picked_players: Vec::new(),
            mentality: None,
            instructions: Vec::new(),
            saved_at: Some("2026-11-22T12:00:00Z".into()),
        },
    )
    .unwrap();
    let v = s.squad(false).unwrap().unwrap();
    assert_eq!(v.slots[9].role.as_deref(), Some("Poacher"));
    assert_eq!(v.slots[10].role.as_deref(), Some("Target Forward"));
    assert_eq!(v.slots[9].starter.as_ref().unwrap().uid, 13, "poacher specialist should take the Poacher slot");
    assert_eq!(v.slots[9].starter.as_ref().unwrap().role, "Poacher");
    assert_eq!(v.slots[10].starter.as_ref().unwrap().uid, 12, "target specialist should take the Target Forward slot");
    assert_eq!(v.slots[10].starter.as_ref().unwrap().role, "Target Forward");
    // Slots without a tactic role fall back to best role as before.
    assert_eq!(v.slots[0].role, None);
    assert!(v.slots[0].starter.is_some());
}

#[test]
fn picked_xi_uses_in_game_starters_when_mine_is_selected_and_best_xi_when_best() {
    let mut d = full_442();
    let target_attrs = [
        ("heading", 20), ("jumping_reach", 20), ("strength", 20), ("bravery", 18), ("balance", 18),
        ("finishing", 8), ("acceleration", 8), ("pace", 8), ("off_the_ball", 8),
    ];
    let poacher_attrs = [
        ("finishing", 20), ("acceleration", 20), ("pace", 20), ("off_the_ball", 20), ("anticipation", 18),
        ("heading", 6), ("jumping_reach", 6), ("strength", 6),
    ];
    let attr_names = d.player_attribute_keys.clone();
    let set_attrs = |pl: &mut fm_store::PlayerPart, overrides: &[(&str, u8)]| {
        for (k, v) in overrides {
            let idx = attr_names.iter().position(|name| name == k).expect("known attribute");
            pl.attributes[idx] = *v;
        }
    };
    tweak(&mut d, 12, |p| set_attrs(p.player.as_mut().unwrap(), &target_attrs));
    tweak(&mut d, 13, |p| set_attrs(p.player.as_mut().unwrap(), &poacher_attrs));
    let (s, save) = open_with_save(&d);
    // Pick them swapped (uid 12 in slot 9, uid 13 in slot 10) to simulate the user's in-game XI.
    let mut picked = vec![None; 11];
    picked[9] = Some(12);
    picked[10] = Some(13);
    let mut roles = vec![None; 11];
    roles[9] = Some("Poacher".into());
    roles[10] = Some("Target Forward".into());
    s.set_squad_tactic(
        save,
        &TacticOutcome::Read {
            from_game: false,
            name: "Picked 4-4-2".into(),
            positions: positions(&SHAPE_442),
            roles,
            picked_players: picked,
            mentality: None,
            instructions: Vec::new(),
            saved_at: Some("2026-11-24T22:00:00Z".into()),
        },
    )
    .unwrap();

    let mine = s.squad_view(fm_store::SquadMode::Now, fm_store::SquadSelection::Mine).unwrap().unwrap();
    assert!(mine.has_picked_xi);
    assert_eq!(mine.selection, fm_store::SquadSelection::Mine);
    assert_eq!(mine.slots[9].starter.as_ref().unwrap().uid, 12);
    assert_eq!(mine.slots[10].starter.as_ref().unwrap().uid, 13);
    assert!(mine.slots[0].starter.is_none(), "unpicked slot stays empty in My XI");

    let best = s.squad_view(fm_store::SquadMode::Now, fm_store::SquadSelection::Best).unwrap().unwrap();
    assert!(best.has_picked_xi);
    assert_eq!(best.selection, fm_store::SquadSelection::Best);
    assert_eq!(best.slots[9].starter.as_ref().unwrap().uid, 13);
    assert_eq!(best.slots[10].starter.as_ref().unwrap().uid, 12);
}

/// FM said nobody is picked (the user cleared the XI): My XI keeps every slot empty, as the game does, and each slot's
/// cover is judged from the best player who could fill it. An unknown selection still falls back to the Best XI.
#[test]
fn a_cleared_xi_stays_empty_and_an_unknown_one_is_the_best_xi() {
    let d = full_442();
    let (s, save) = open_with_save(&d);
    let read = |picked: Vec<Option<u32>>| TacticOutcome::Read {
        from_game: true,
        name: "Cleared 4-4-2".into(),
        positions: positions(&SHAPE_442),
        roles: vec![None; 11],
        picked_players: picked,
        mentality: None,
        instructions: Vec::new(),
        saved_at: None,
    };
    s.set_squad_tactic(save, &read(vec![None; 11])).unwrap();
    let mine = s.squad_view(fm_store::SquadMode::Now, fm_store::SquadSelection::Mine).unwrap().unwrap();
    assert_eq!(mine.selection, fm_store::SquadSelection::Mine);
    assert!(!mine.has_picked_xi);
    assert_eq!(mine.slots.len(), 11);
    assert!(mine.slots.iter().all(|sl| sl.starter.is_none()), "nobody starts");
    assert!(mine.slots.iter().all(|sl| sl.depth.iter().all(|e| !e.starter)));
    assert_eq!(mine.total, 0.0);
    assert!(mine.slots.iter().any(|sl| sl.cover != fm_store::Cover::None), "cover is judged from the best who could play");
    // asking for the Best XI still builds one
    let best = s.squad_view(fm_store::SquadMode::Now, fm_store::SquadSelection::Best).unwrap().unwrap();
    assert!(best.slots.iter().all(|sl| sl.starter.is_some()));

    // no selection known (no entries): the Best XI, as before
    s.set_squad_tactic(save, &read(Vec::new())).unwrap();
    let unknown = s.squad_view(fm_store::SquadMode::Now, fm_store::SquadSelection::Mine).unwrap().unwrap();
    assert_eq!(unknown.selection, fm_store::SquadSelection::Best);
    assert!(unknown.slots.iter().all(|sl| sl.starter.is_some()));
}

#[test]
fn picked_xi_keeps_out_of_position_starters_on_pitch() {
    // Player 10 is a natural DC (20) with DR rating 14 (< 15); player 11 is a natural DR (20) with DC rating 1.
    let d = squad_scan_teams(&[
        (10, 0x1000, &[("DC", 20), ("DR", 14)]),
        (11, 0x1000, &[("DR", 20), ("DC", 1)]),
    ]);
    let (s, save) = open_with_save(&d);
    let pos = positions(&SHAPE_442);
    let dr_idx = pos.iter().position(|p| p == "DR").unwrap();
    let dc_idx = pos.iter().position(|p| p == "DC").unwrap();
    // Swap them in the saved tactic: uid 10 at DR, uid 11 at DC.
    let mut picked = vec![None; 11];
    picked[dr_idx] = Some(10);
    picked[dc_idx] = Some(11);
    let mut roles = vec![None; 11];
    roles[dr_idx] = Some("Inside Full-Back".into());
    roles[dc_idx] = Some("Centre-Back".into());
    s.set_squad_tactic(
        save,
        &TacticOutcome::Read {
            from_game: false,
            name: "Swapped 4-4-2".into(),
            positions: pos,
            roles,
            picked_players: picked,
            mentality: None,
            instructions: Vec::new(),
            saved_at: Some("2026-11-30T06:00:00Z".into()),
        },
    )
    .unwrap();

    let mine = s.squad_view(fm_store::SquadMode::Now, fm_store::SquadSelection::Mine).unwrap().unwrap();
    let dr_starter = mine.slots[dr_idx].starter.as_ref().expect("out-of-position DR starter should be shown in My XI");
    assert_eq!(dr_starter.uid, 10);
    let dc_starter = mine.slots[dc_idx].starter.as_ref().expect("out-of-position DC starter should be shown in My XI");
    assert_eq!(dc_starter.uid, 11);

    // Best XI still uses natural positions (rating >= 15) and is unaffected by out-of-position fallback.
    let best = s.squad_view(fm_store::SquadMode::Now, fm_store::SquadSelection::Best).unwrap().unwrap();
    assert_eq!(best.slots[dr_idx].starter.as_ref().unwrap().uid, 11);
    assert!(
        best.slots.iter().any(|sl| sl.position == "DC" && sl.starter.as_ref().is_some_and(|e| e.uid == 10)),
        "uid 10 should start at DC in Best XI"
    );
}

#[test]
fn multi_role_options_match_best_of_selected_roles() {
    let mut d = squad_scan_teams(&[
        (10, 0x1000, &[("ST", 16)]), // our striker
        (20, 0x2000, &[("ST", 20)]), // strong Target Forward elsewhere
        (21, 0x2000, &[("ST", 20)]), // strong Poacher elsewhere
    ]);
    let attr_names = d.player_attribute_keys.clone();
    let set_attrs = |pl: &mut fm_store::PlayerPart, overrides: &[(&str, u8)]| {
        for (k, v) in overrides {
            let idx = attr_names.iter().position(|name| name == k).expect("known attribute");
            pl.attributes[idx] = *v;
        }
    };
    let target_attrs = [
        ("heading", 20), ("jumping_reach", 20), ("strength", 20), ("bravery", 18), ("balance", 18),
        ("finishing", 8), ("acceleration", 8), ("pace", 8), ("off_the_ball", 8),
    ];
    let poacher_attrs = [
        ("finishing", 20), ("acceleration", 20), ("pace", 20), ("off_the_ball", 20), ("anticipation", 18),
        ("heading", 6), ("jumping_reach", 6), ("strength", 6),
    ];
    tweak(&mut d, 20, |p| set_attrs(p.player.as_mut().unwrap(), &target_attrs));
    tweak(&mut d, 21, |p| set_attrs(p.player.as_mut().unwrap(), &poacher_attrs));
    let s = open(&d);

    let q_both = OptionsQuery {
        position: "ST".into(),
        role: None,
        roles: vec!["Target Forward".into(), "Poacher".into()],
        above: None,
        at_pa: false,
        forecast: false,
        max_value: None,
        max_wage: None,
        limit: 50,
        order: Default::default(),
        order_desc: None,
        filters: OptionFilters::default(),
    };
    let rows = s.squad_options(&q_both).unwrap();
    assert!(rows.iter().all(|r| r.uid != 10), "excludes our own club");
    let r20 = rows.iter().find(|r| r.uid == 20).unwrap();
    let r21 = rows.iter().find(|r| r.uid == 21).unwrap();
    assert_eq!(r20.role, "Target Forward");
    assert_eq!(r21.role, "Poacher");
    assert!(rows.iter().all(|r| r.role == "Target Forward" || r.role == "Poacher"));

    // Single-role `roles` matches `role: Some(...)` and restricts every player to that role.
    let q_one = OptionsQuery {
        roles: vec!["Poacher".into()],
        ..q_both.clone()
    };
    let one_rows = s.squad_options(&q_one).unwrap();
    assert!(one_rows.iter().all(|r| r.role == "Poacher"));
    assert_eq!(one_rows[0].uid, 21);

    // Forecast mode with multi-role succeeds without missing-column errors.
    let q_forecast = OptionsQuery { forecast: true, ..q_both };
    let f_rows = s.squad_options(&q_forecast).unwrap();
    assert_eq!(f_rows.len(), rows.len());

    // `role_any.<POS>.<R1>|<R2>` in `list_players` matches the exact OR set (20 as TF, 21 as Poacher).
    let bar = r20.score.min(r21.score) - 0.01;
    let listed = s
        .list_players(&fm_store::Query {
            filters: vec![
                fm_store::Filter { field: "pos.ST".into(), op: fm_store::Op::Gte, value: fm_store::Value::Num(15.0) },
                fm_store::Filter { field: "club_uid".into(), op: fm_store::Op::Ne, value: fm_store::Value::Num(100.0) },
                fm_store::Filter {
                    field: "role_any.ST.Target Forward|Poacher".into(),
                    op: fm_store::Op::Gte,
                    value: fm_store::Value::Num(bar),
                },
            ],
            sort: None,
            then_by: vec![],
            limit: 50,
            offset: 0,
            columns: vec![],
        })
        .unwrap();
    let list_uids: Vec<u32> = listed.rows.iter().map(|r| r.uid).collect();
    assert!(list_uids.contains(&20) && list_uids.contains(&21));
    assert!(!list_uids.contains(&10));

    // Position-less `role_any.<R1>|<R2>` also matches either role at any position.
    let listed_no_pos = s
        .list_players(&fm_store::Query {
            filters: vec![fm_store::Filter {
                field: "role_any.Target Forward|Poacher".into(),
                op: fm_store::Op::Gte,
                value: fm_store::Value::Num(bar),
            }],
            sort: None,
            then_by: vec![],
            limit: 50,
            offset: 0,
            columns: vec![],
        })
        .unwrap();
    let np_uids: Vec<u32> = listed_no_pos.rows.iter().map(|r| r.uid).collect();
    assert!(np_uids.contains(&20) && np_uids.contains(&21));
}

#[test]
fn options_sort_orders_and_split_listing_and_contract_windows() {
    let mut d = candidate_scan();
    d.game_date = Some("2026-07-01".into());
    // 20: age ~20, value 50M, wage 100k, transfer listed, expires in 5 months (2026-12-01)
    tweak(&mut d, 20, |p| {
        p.birth_date = Some("2006-01-01".into());
        p.player.as_mut().unwrap().value = Some(50_000_000);
        let c = p.contract.as_mut().unwrap();
        c.weekly_wage = Some(100_000);
        c.transfer_listed = true;
        c.listed_for_loan = false;
        c.expires_on = Some("2026-12-01".into());
    });
    // 21: age ~30, value 5M, wage 20k, loan listed, expires in 18 months (2028-01-01)
    tweak(&mut d, 21, |p| {
        p.birth_date = Some("1996-01-01".into());
        p.player.as_mut().unwrap().value = Some(5_000_000);
        let c = p.contract.as_mut().unwrap();
        c.weekly_wage = Some(20_000);
        c.transfer_listed = false;
        c.listed_for_loan = true;
        c.expires_on = Some("2028-01-01".into());
    });
    // 900: free agent, age ~25, value None, wage None
    tweak(&mut d, 900, |p| {
        p.birth_date = Some("2001-01-01".into());
        p.player.as_mut().unwrap().value = None;
        p.contract = None;
    });
    // 22: age ~28, value None (not for sale), wage 200k, expires 2030
    tweak(&mut d, 22, |p| {
        p.birth_date = Some("1998-01-01".into());
        p.player.as_mut().unwrap().value = None;
        let c = p.contract.as_mut().unwrap();
        c.weekly_wage = Some(200_000);
        c.expires_on = Some("2030-06-30".into());
    });
    let s = open(&d);
    let base = OptionsQuery { above: None, ..better_than_the_striker(&s, false) };

    // Youngest: 20 (20) -> 900 (25) -> 22 (28) -> 21 (30)
    let youngest = s.squad_options(&OptionsQuery { order: fm_store::OptionOrder::Youngest, ..base.clone() }).unwrap();
    assert_eq!(uids(&youngest), vec![20, 900, 22, 21]);

    // Cheapest: 900 (free agent) -> 21 (5M) -> 20 (50M) -> 22 (unknown value last)
    let cheapest = s.squad_options(&OptionsQuery { order: fm_store::OptionOrder::Cheapest, ..base.clone() }).unwrap();
    assert_eq!(uids(&cheapest), vec![900, 21, 20, 22]);

    // Wage: 21 (20k) -> 20 (100k) -> 22 (200k) -> 900 (no wage last)
    let wage = s.squad_options(&OptionsQuery { order: fm_store::OptionOrder::Wage, ..base.clone() }).unwrap();
    assert_eq!(uids(&wage), vec![21, 20, 22, 900]);

    // Split Transfer listed vs Loan listed
    let tl = s
        .squad_options(&OptionsQuery {
            filters: OptionFilters { transfer_listed: true, ..Default::default() },
            ..base.clone()
        })
        .unwrap();
    assert_eq!(uids(&tl), vec![20]);

    let ll = s
        .squad_options(&OptionsQuery {
            filters: OptionFilters { loan_listed: true, ..Default::default() },
            ..base.clone()
        })
        .unwrap();
    assert_eq!(uids(&ll), vec![21]);

    let both = s
        .squad_options(&OptionsQuery {
            filters: OptionFilters { transfer_listed: true, loan_listed: true, ..Default::default() },
            ..base.clone()
        })
        .unwrap();
    assert_eq!(uids(&both), vec![21, 20]);

    // Contract ending windows: 6m catches 20 only; 24m catches 20 and 21 (not 22 or free agent 900)
    let c6 = s
        .squad_options(&OptionsQuery {
            filters: OptionFilters { contract_ending_months: Some(6), ..Default::default() },
            ..base.clone()
        })
        .unwrap();
    assert_eq!(uids(&c6), vec![20]);

    let c24 = s
        .squad_options(&OptionsQuery {
            filters: OptionFilters { contract_ending_months: Some(24), ..Default::default() },
            ..base
        })
        .unwrap();
    assert_eq!(uids(&c24), vec![21, 20]);
}

#[test]
fn a_picked_starter_whose_contract_is_elsewhere_is_still_on_the_pitch() {
    // the game's XI holds 900, whose contract the scan stores at another club (a loan the scan does not decode)
    let d = squad_scan_teams(&[(10, 0x1000, &[("DC", 20)])]);
    let (s, save) = open_with_save(&d);
    let pos = positions(&SHAPE_442);
    let st = pos.iter().position(|p| p == "ST").unwrap();
    let dc = pos.iter().position(|p| p == "DC").unwrap();
    let mut picked = vec![None; 11];
    picked[st] = Some(900);
    picked[dc] = Some(10);
    s.set_squad_tactic(
        save,
        &TacticOutcome::Read {
            from_game: true,
            name: "Loanee".into(),
            positions: pos,
            roles: vec![None; 11],
            picked_players: picked,
            mentality: None,
            instructions: Vec::new(),
            saved_at: None,
        },
    )
    .unwrap();
    let mine = s.squad_view(fm_store::SquadMode::Now, fm_store::SquadSelection::Mine).unwrap().unwrap();
    assert_eq!(mine.slots[st].starter.as_ref().map(|e| e.uid), Some(900), "the game's pick is shown");
    assert_eq!(mine.slots[dc].starter.as_ref().map(|e| e.uid), Some(10));
    // Best XI is built from the club's own players only
    let best = s.squad_view(fm_store::SquadMode::Now, fm_store::SquadSelection::Best).unwrap().unwrap();
    assert!(best.slots.iter().all(|sl| sl.starter.as_ref().is_none_or(|e| e.uid != 900)));
}

#[test]
fn a_player_out_on_loan_is_in_the_depth_but_never_starts_covers_or_is_a_target() {
    // 21 (rated 20 at ST, better than both our strikers) is ours, out on loan at Real Madrid
    let mut d = candidate_scan();
    tweak(&mut d, 21, |p| {
        let c = p.contract.as_mut().unwrap();
        c.loan_from_club_uid = Some(100);
        c.loan_until = Some("2027-06-30".into());
    });
    let s = open(&d);
    let v = squad_in(&s, &SHAPE_442);
    assert!(v.slots.iter().all(|x| x.starter.as_ref().is_none_or(|e| e.uid != 21)), "he is away, so never in the XI");
    let st = v.slots.iter().find(|x| x.position == "ST").unwrap();
    let away = st.depth.iter().find(|e| e.uid == 21).expect("listed in the depth");
    assert_eq!(away.on_loan_at.as_deref(), Some("Real Madrid C.F."));
    assert_eq!(away.loan_until.as_deref(), Some("2027-06-30"));
    assert!(!away.starter && !away.future);
    assert!(st.depth.iter().filter(|e| e.uid != 21).all(|e| e.on_loan_at.is_none()), "the club's own players are at home");
    assert!(st.depth.iter().all(|e| e.uid != 20 && e.uid != 900), "other clubs' players are not listed");
    // the club's own loanee is not a transfer target
    let rows = s.squad_options(&better_than_the_striker(&s, false)).unwrap();
    assert_eq!(uids(&rows), vec![900, 20, 22]);
}

#[test]
fn a_player_loaned_in_is_in_the_depth_with_the_club_he_belongs_to() {
    // 11 plays for us on loan from Real Madrid
    let mut d = candidate_scan();
    tweak(&mut d, 11, |p| {
        let c = p.contract.as_mut().unwrap();
        c.loan_from_club_uid = Some(101);
        c.loan_until = Some("2027-06-30".into());
    });
    let s = open(&d);
    let v = squad_in(&s, &SHAPE_442);
    let st = v.slots.iter().find(|x| x.position == "ST").unwrap();
    let e = st.depth.iter().find(|e| e.uid == 11).expect("he is in the depth");
    assert_eq!((e.loaned_from.as_deref(), e.on_loan_at.as_deref(), e.loan_until.as_deref()), (Some("Real Madrid C.F."), None, Some("2027-06-30")));
    let own = st.depth.iter().find(|e| e.uid == 10).unwrap();
    assert_eq!((own.loaned_from.as_deref(), own.loan_until.as_deref()), (None, None));
}

/// Gives `uid` one injury from 2026-07-01 that he returns from on `back` and is fully fit from on `fit` (days counted
/// from the start), and sets the in-game date to 2026-07-18.
fn injure(d: &mut ScanData, uid: u32, back: u16, fit: u16) {
    d.game_date = Some("2026-07-18".into());
    tweak(d, uid, |p| {
        p.player.as_mut().unwrap().injuries = vec![fm_store::Injury {
            name: "twisted ankle".into(),
            start_date: Some("2026-07-01".into()),
            days_to_return: back,
            days_out: fit,
            treatment: 1,
        }];
    });
}

#[test]
fn an_injured_player_is_in_the_depth_but_never_in_the_best_xi_or_the_cover() {
    // 12 (rated 16 at ST, the best striker) returns from injury on 2026-08-10, fit on 2026-08-30
    let mut d = full_442();
    injure(&mut d, 12, 40, 60);
    let s = open(&d);
    let v = squad_in(&s, &SHAPE_442);
    assert!(v.slots.iter().all(|x| x.starter.as_ref().is_none_or(|e| e.uid != 12)), "he is injured, so not in the Best XI");
    let st = v.slots.iter().find(|x| x.position == "ST" && x.starter.as_ref().is_some_and(|e| e.uid == 13)).expect("13 starts");
    let hurt = st.depth.iter().find(|e| e.uid == 12).expect("listed in the depth");
    assert_eq!(hurt.injury.as_deref(), Some("injured"));
    assert_eq!(hurt.injury_name.as_deref(), Some("twisted ankle"));
    assert_eq!((hurt.injury_return.as_deref(), hurt.injury_fit.as_deref()), (Some("2026-08-10"), Some("2026-08-30")));
    assert!(!hurt.future);
    assert_ne!(st.cover, Cover::Covered, "an injured backup is not cover");
    assert!(st.depth.iter().filter(|e| e.uid != 12).all(|e| e.injury.is_none()), "everyone else is fit");
}

#[test]
fn a_returning_player_counts_like_anyone() {
    // 12 returned from injury on 2026-07-10 and is fully fit on 2026-07-31
    let mut d = full_442();
    injure(&mut d, 12, 9, 30);
    let s = open(&d);
    let v = squad_in(&s, &SHAPE_442);
    let st = v.slots.iter().find(|x| x.starter.as_ref().is_some_and(|e| e.uid == 12)).expect("he starts");
    let e = st.starter.as_ref().unwrap();
    assert_eq!((e.injury.as_deref(), e.injury_fit.as_deref()), (Some("returning"), Some("2026-07-31")));
}

#[test]
fn my_xi_keeps_an_injured_pick() {
    // the game's XI is the authority: an injured player the user picked stays in it, tagged
    let mut d = full_442();
    injure(&mut d, 12, 40, 60);
    let (s, save) = open_with_save(&d);
    let st = SHAPE_442.iter().position(|p| *p == "ST").unwrap();
    let mut picked_players = vec![None; SHAPE_442.len()];
    picked_players[st] = Some(12);
    let t = TacticOutcome::Read {
        from_game: true,
        name: "Picked".into(),
        positions: positions(&SHAPE_442),
        roles: Vec::new(),
        picked_players,
        mentality: None,
        instructions: Vec::new(),
        saved_at: None,
    };
    s.set_squad_tactic(save, &t).unwrap();
    let mine = s.squad_view(fm_store::SquadMode::Now, fm_store::SquadSelection::Mine).unwrap().unwrap();
    let e = mine.slots[st].starter.as_ref().expect("his pick is kept");
    assert_eq!((e.uid, e.injury.as_deref()), (12, Some("injured")));
}

#[test]
fn womens_club_excludes_male_candidates() {
    let mut d = candidate_scan();
    let my_club = d.my_club_uid.unwrap();
    d.clubs.iter_mut().find(|c| c.uid == my_club).unwrap().is_women = Some(true);
    for uid in [10, 11, 21] {
        tweak(&mut d, uid, |p| p.is_female = true);
    }
    let s = open(&d);
    let rows = s.squad_options(&better_than_the_striker(&s, false)).unwrap();
    assert_eq!(uids(&rows), vec![21]);
}

#[test]
fn pa_view_respects_value_and_wage_limits() {
    let mut d = candidate_scan();
    tweak(&mut d, 20, |p| {
        p.player.as_mut().unwrap().potential_ability = 190;
        p.player.as_mut().unwrap().value = Some(5_000_000);
        p.contract.as_mut().unwrap().weekly_wage = Some(50_000);
    });
    tweak(&mut d, 21, |p| {
        p.player.as_mut().unwrap().potential_ability = 190;
        p.player.as_mut().unwrap().value = Some(50_000_000);
        p.contract.as_mut().unwrap().weekly_wage = Some(50_000);
    });
    tweak(&mut d, 22, |p| {
        p.player.as_mut().unwrap().potential_ability = 190;
        p.player.as_mut().unwrap().value = Some(5_000_000);
        p.contract.as_mut().unwrap().weekly_wage = Some(300_000);
    });
    let s = open(&d);
    let base = better_than_the_striker(&s, true);
    let rows = s
        .squad_options(&OptionsQuery {
            max_value: Some(10_000_000),
            max_wage: Some(100_000),
            ..base
        })
        .unwrap();
    // 20 fits both limits, 900 has unknown value/wage (kept), 21 exceeds value, 22 exceeds wage.
    assert!(uids(&rows).contains(&20) && uids(&rows).contains(&900));
    assert!(!uids(&rows).contains(&21) && !uids(&rows).contains(&22));
}

#[test]
fn options_are_empty_without_a_manager_club() {
    let mut d = candidate_scan();
    d.my_club_uid = None;
    let s = open(&d);
    let page = s
        .squad_options_page(&OptionsQuery {
            position: "ST".into(),
            role: None,
            roles: Vec::new(),
            above: None,
            at_pa: false,
            forecast: false,
            max_value: None,
            max_wage: None,
            limit: 50,
            order: Default::default(),
            order_desc: None,
            filters: OptionFilters::default(),
        })
        .unwrap();
    assert!(page.rows.is_empty());
    assert_eq!(page.total, 0);
}

#[test]
fn options_rejects_limit_zero_and_over_200() {
    let s = open(&candidate_scan());
    let base = better_than_the_striker(&s, false);
    assert!(matches!(
        s.squad_options_page(&OptionsQuery { limit: 0, ..base.clone() }),
        Err(fm_store::StoreError::Invalid(_))
    ));
    assert!(matches!(
        s.squad_options_page(&OptionsQuery { limit: 201, ..base }),
        Err(fm_store::StoreError::Invalid(_))
    ));
}

#[test]
fn staff_on_high_wage_do_not_raise_club_top_wage() {
    let mut d = candidate_scan();
    tweak(&mut d, 11, |p| p.contract.as_mut().unwrap().weekly_wage = Some(120_000));
    let mut coach = common::staff(800, "Club Coach", Some(0x1000), 180);
    coach.contract.as_mut().unwrap().weekly_wage = Some(999_000);
    d.people.push(coach);
    let s = open(&d);
    assert_eq!(squad_in(&s, &SHAPE_442).club_top_wage, Some(120_000));
}

#[test]
fn exact_age_wonderkid_and_contract_expiry_boundaries() {
    let mut d = candidate_scan();
    d.game_date = Some("2026-07-01".into());
    // 20: turns 20 today, PA 150 (wonderkid), contract expires yesterday (2026-06-30)
    tweak(&mut d, 20, |p| {
        p.birth_date = Some("2006-07-01".into());
        p.player.as_mut().unwrap().potential_ability = 150;
        p.contract.as_mut().unwrap().expires_on = Some("2026-06-30".into());
    });
    // 21: turns 21 today, PA 190 (not a wonderkid), contract expires today (2026-07-01)
    tweak(&mut d, 21, |p| {
        p.birth_date = Some("2005-07-01".into());
        p.player.as_mut().unwrap().potential_ability = 190;
        p.contract.as_mut().unwrap().expires_on = Some("2026-07-01".into());
    });
    // 22: still 20 today (turns 21 tomorrow), PA 150 (wonderkid), contract expires in exactly 1 year (2027-07-01)
    tweak(&mut d, 22, |p| {
        p.birth_date = Some("2005-07-02".into());
        p.player.as_mut().unwrap().potential_ability = 150;
        p.contract.as_mut().unwrap().expires_on = Some("2027-07-01".into());
    });
    // 900: 25 today, contract expires 1 day past 1 year (2027-07-02)
    let mut c900 = d.people.iter().find(|p| p.uid == 20).unwrap().contract.clone().unwrap();
    c900.weekly_wage = Some(10_000);
    c900.expires_on = Some("2027-07-02".into());
    tweak(&mut d, 900, |p| {
        p.birth_date = Some("2001-07-01".into());
        p.player.as_mut().unwrap().potential_ability = 149;
        p.contract = Some(c900);
    });
    let s = open(&d);
    let base = better_than_the_striker(&s, false);

    let wk = s
        .squad_options(&OptionsQuery {
            filters: OptionFilters { wonderkid: true, ..Default::default() },
            ..base.clone()
        })
        .unwrap();
    assert_eq!(uids(&wk), vec![20, 22], "20 and 22 are <=20 with PA >=150; 21 turned 21 today");

    let min21 = s
        .squad_options(&OptionsQuery {
            filters: OptionFilters { min_age: Some(21), ..Default::default() },
            ..base.clone()
        })
        .unwrap();
    assert_eq!(uids(&min21), vec![21, 900]);

    let max20 = s
        .squad_options(&OptionsQuery {
            filters: OptionFilters { max_age: Some(20), ..Default::default() },
            ..base.clone()
        })
        .unwrap();
    assert_eq!(uids(&max20), vec![20, 22]);

    let exp = s
        .squad_options(&OptionsQuery {
            filters: OptionFilters { contract_ending: true, ..Default::default() },
            ..base
        })
        .unwrap();
    assert_eq!(uids(&exp), vec![21, 22], "2026-07-01 and 2027-07-01 are in window; 2026-06-30 and 2027-07-02 are out");
}
