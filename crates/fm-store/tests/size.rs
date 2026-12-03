//! Writes a synthetic scan the size of the FM27 save this project is developed against
//! (217,617 players, 121,718 staff, 40,106 clubs, 84,267 teams) and reports time and file size.
//! Ignored by default; run with:
//!     cargo test -p fm-store --release --test size -- --ignored --nocapture

mod common;

use std::time::Instant;

use common::TempDb;
use fm_store::{
    Club, Competition, Contract, Nation, Person, PersonKind, PlayerPart, ScanData, StaffPart, Store, Team,
};

const PLAYERS: u32 = 217_617;
const STAFF: u32 = 121_718;
const CLUBS: u32 = 40_106;
const TEAMS: u32 = 84_267;
const NATIONS: u32 = 250;
const COMPETITIONS: u32 = 2_000;

fn synthetic() -> ScanData {
    let mut d = ScanData {
        manager_name: "G Infamous".into(),
        save_name: None,
        save_cloud: None,
        game: "FM27".into(),
        game_version: "27.0.0.0".into(),
        layout_id: "fm27-27.0".into(),
        layout_verified: true,
        player_attribute_keys: (0..54).map(|i| format!("player_attribute_{i:02}")).collect(),
        position_keys: ["GK", "SW", "DL", "DC", "DR", "DM", "ML", "MC", "MR", "AML", "AMC", "AMR", "ST", "WBL", "WBR"]
            .map(String::from)
            .to_vec(),
        staff_attribute_keys: (0..49).map(|i| format!("staff_attribute_{i:02}")).collect(),
        ..ScanData::default()
    };
    d.nations = (1..=NATIONS)
        .map(|u| Nation { uid: u, name: format!("Nation {u}"), short_name: Some(format!("N{u}")), is_eu: None })
        .collect();
    d.competitions = (1..=COMPETITIONS)
        .map(|u| Competition { uid: u, name: format!("League {u}"), short_name: None, nation_uid: Some(u % NATIONS + 1), reputation: Some((u % 10_000) as u16) })
        .collect();
    d.clubs = (1..=CLUBS)
        .map(|u| Club { uid: u, name: format!("Club {u}"), short_name: Some(format!("C{u}")), nation_uid: Some(u % NATIONS + 1), is_women: Some(u % 7 == 0), ..Club::default() })
        .collect();
    d.teams = (0..TEAMS)
        .map(|i| Team {
            key: u64::from(i),
            club_uid: i % CLUBS + 1,
            team_type: if i < CLUBS { 0 } else { 3 },
            reputation: Some((i % 10_000) as u16),
            competition_uid: Some(i % COMPETITIONS + 1),
            ..Team::default()
        })
        .collect();
    let person = |uid: u32, kind: PersonKind| Person {
        uid,
        short_id: None,
        kind,
        first_name: Some(format!("First{}", uid % 5000)),
        last_name: Some(format!("Last{}", uid % 20000)),
        common_name: None,
        display_name: format!("First{} Last{}", uid % 5000, uid % 20000),
        birth_date: Some("1999-03-01".into()),
        is_female: uid % 5 == 0,
        nation_uid: Some(uid % NATIONS + 1),
        personality: Some([10; 8]),
        intl_caps: Some((uid % 50) as u16),
        intl_goals: Some((uid % 7) as u16),
        youth_caps: Some((uid % 20) as u8),
        youth_goals: Some((uid % 3) as u8),
        contract: None,
        player: None,
        staff: None,
    };
    for i in 0..PLAYERS {
        let mut p = person(i + 1, PersonKind::Player);
        p.contract = (i % 20 != 0).then(|| Contract {
            team_key: Some(u64::from(i % TEAMS)),
            weekly_wage: Some(1000 + i),
            expires_on: Some("2030-06-30".into()),
            squad_number: Some((i % 40) as u8),
            job_type: Some(1),
            ..Contract::default()
        });
        p.player = Some(PlayerPart {
            current_ability: (i % 200) as u16 + 1,
            potential_ability: (i % 200) as u16 + 1,
            home_reputation: Some(1000),
            current_reputation: Some(1000),
            world_reputation: Some(500),
            height_cm: Some(180),
            value: Some(100_000),
            best_position: Some("MC".into()),
            positions: (0..15).map(|j| ((i + j) % 20) as u8 + 1).collect(),
            attributes: (0..54).map(|j| ((i + j) % 20) as u8 + 1).collect(),
            ..PlayerPart::default()
        });
        d.people.push(p);
    }
    for i in 0..STAFF {
        let mut p = person(1_000_000 + i, PersonKind::Staff);
        p.contract = (i % 3 == 0).then(|| Contract { team_key: Some(u64::from(i % TEAMS)), job_type: Some(14), ..Contract::default() });
        p.staff = Some(StaffPart {
            current_ability: (i % 200) as u16 + 1,
            potential_ability: (i % 200) as u16 + 1,
            preferred_job: Some((i % 15) as u8),
            attributes: (0..49).map(|j| ((i + j) % 20) as u8 + 1).collect(),
            ..StaffPart::default()
        });
        d.people.push(p);
    }
    // The scanner hands people over in memory order, which is effectively random by id.
    let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
    for i in (1..d.people.len()).rev() {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        d.people.swap(i, (seed % (i as u64 + 1)) as usize);
    }
    d
}

fn file_mb(db: &TempDb) -> f64 {
    ["", "-wal"]
        .iter()
        .filter_map(|s| std::fs::metadata(format!("{}{s}", db.0.display())).ok())
        .map(|m| m.len() as f64 / 1_048_576.0)
        .sum()
}

#[test]
#[ignore = "slow: writes a full-size database"]
fn full_size_scan() {
    let t = Instant::now();
    let data = synthetic();
    println!("built synthetic scan: {} people in {:.1}s", data.people.len(), t.elapsed().as_secs_f64());

    let db = TempDb::new("size");
    let mut s = Store::open(&db.0).unwrap();

    let t = Instant::now();
    let first = s.write_scan(&data).unwrap();
    println!("first write:  {:.1}s, {} history rows", t.elapsed().as_secs_f64(), first.snapshots_written);
    println!("  phases (ms): {:?}", first.phases_ms);

    let t = Instant::now();
    let second = s.write_scan(&data).unwrap();
    println!("second write (replace, no changes): {:.1}s, {} history rows", t.elapsed().as_secs_f64(), second.snapshots_written);
    println!("  phases (ms): {:?}", second.phases_ms);

    s.connection().query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())).unwrap();
    println!("file size after checkpoint: {:.0} MB", file_mb(&db));
    for table in ["player_attribute", "player_position", "staff_attribute", "person", "person_snapshot"] {
        let n: i64 = s.connection().query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0)).unwrap();
        println!("  {table:<18} {n:>10} rows");
    }

    let t = Instant::now();
    let n: i64 = s
        .connection()
        .query_row(
            "SELECT COUNT(*) FROM v_player v
             JOIN v_player_attribute a ON a.person_uid = v.person_uid AND a.attribute = 'player_attribute_38' AND a.value >= 15
             JOIN player_position pp ON pp.person_uid = v.person_uid AND pp.position = 'ST' AND pp.rating >= 15
             WHERE v.potential_ability >= 160",
            [],
            |r| r.get(0),
        )
        .unwrap();
    println!("sample filter query: {n} rows in {:.0} ms", t.elapsed().as_secs_f64() * 1000.0);
}
