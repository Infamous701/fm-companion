#![allow(dead_code)]

use std::path::PathBuf;

use fm_store::{
    Club, Competition, Contract, Nation, NationalStaff, NationalTeam, Person, PersonKind, PlayerPart, ScanData, StaffPart, Store, Team,
};

/// A fresh database file in the temp directory, removed (with its WAL files) on drop.
pub struct TempDb(pub PathBuf);

impl TempDb {
    pub fn new(name: &str) -> TempDb {
        let p = std::env::temp_dir().join(format!("fm-store-test-{}-{name}.db", std::process::id()));
        let t = TempDb(p);
        t.remove();
        t
    }
    fn remove(&self) {
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", self.0.display()));
        }
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        self.remove();
    }
}

pub fn player(uid: u32, name: &str, nation: Option<u32>, team: Option<u64>, ca: u16, pa: u16) -> Person {
    Person {
        uid,
        short_id: None,
        kind: PersonKind::Player,
        first_name: name.split_once(' ').map(|(f, _)| f.to_string()),
        last_name: name.split_once(' ').map(|(_, l)| l.to_string()),
        common_name: None,
        display_name: name.into(),
        birth_date: Some("2000-07-21".into()),
        is_female: false,
        nation_uid: nation,
        personality: Some([16, 11, 10, 12, 12, 11, 18, 6]),
        intl_caps: Some(12),
        intl_goals: Some(4),
        youth_caps: Some(9),
        youth_goals: Some(2),
        contract: team.map(|t| Contract {
            team_key: Some(t),
            weekly_wage: Some(1500),
            expires_on: Some("2031-06-30".into()),
            squad_number: Some(9),
            job_type: Some(1),
            ..Contract::default()
        }),
        player: Some(PlayerPart {
            current_ability: ca,
            potential_ability: pa,
            height_cm: Some(185),
            value: Some(1_000_000),
            best_position: Some("ST".into()),
            positions: vec![1, 20],
            attributes: vec![19, 18],
            traits: vec![(19, "comes_deep_to_get_ball".into())],
            ..PlayerPart::default()
        }),
        staff: None,
    }
}

pub fn staff(uid: u32, name: &str, team: Option<u64>, ca: u16) -> Person {
    Person {
        uid,
        short_id: None,
        kind: PersonKind::Staff,
        first_name: None,
        last_name: None,
        common_name: None,
        display_name: name.into(),
        birth_date: Some("1995-11-12".into()),
        is_female: false,
        nation_uid: None,
        personality: None,
        intl_caps: None,
        intl_goals: None,
        youth_caps: None,
        youth_goals: None,
        contract: team.map(|t| Contract { team_key: Some(t), job_type: Some(14), ..Contract::default() }),
        player: None,
        staff: Some(StaffPart {
            current_ability: ca,
            potential_ability: ca,
            preferred_job: Some(4),
            attributes: vec![10],
            ..StaffPart::default()
        }),
    }
}

/// Two clubs, three teams, four players (two share a name), one member of staff and one
/// player who is also staff.
pub fn sample() -> ScanData {
    let mut both = player(20, "Player Coach", None, None, 90, 100);
    both.kind = PersonKind::PlayerStaff;
    ScanData {
        manager_name: "G Infamous".into(),
        save_name: None,
        save_cloud: None,
        game: "FM27".into(),
        game_version: "27.0.0.0".into(),
        layout_id: "fm27-27.0".into(),
        layout_verified: true,
        game_date: None,
        duration_ms: Some(1234),
        my_club_uid: Some(100),
        player_attribute_keys: vec!["pace".into(), "finishing".into()],
        position_keys: vec!["GK".into(), "ST".into()],
        staff_attribute_keys: vec!["coaching_attacking".into()],
        nations: vec![
            Nation { uid: 769, name: "France".into(), short_name: Some("FRA".into()), is_eu: None },
            Nation { uid: 786, name: "Norway".into(), short_name: Some("NOR".into()), is_eu: None },
        ],
        competitions: vec![Competition {
            uid: 500,
            name: "Premier League".into(),
            short_name: Some("Premier League".into()),
            nation_uid: None,
            reputation: Some(7322),
        }],
        clubs: vec![
            Club { uid: 100, name: "Manchester City".into(), short_name: Some("Man City".into()), is_women: Some(false), ..Club::default() },
            Club { uid: 101, name: "Real Madrid C.F.".into(), short_name: Some("Real Madrid".into()), is_women: None, ..Club::default() },
        ],
        teams: vec![
            Team { key: 0x1000, club_uid: 100, team_type: 0, reputation: Some(9277), competition_uid: Some(500), ..Team::default() },
            Team { key: 0x1001, club_uid: 100, team_type: 3, reputation: Some(5000), competition_uid: None, ..Team::default() },
            Team { key: 0x2000, club_uid: 101, team_type: 0, reputation: Some(9900), competition_uid: None, ..Team::default() },
        ],
        // Norway's men's senior team (Haaland, its captain) and France's under-21s (nobody)
        national_teams: vec![
            NationalTeam {
                nation_uid: 786,
                is_women: Some(false),
                team_type: 0,
                reputation: Some(6450),
                competition_uid: Some(500),
                captain_uid: Some(1),
                vice_captain_uid: None,
                squad: vec![1, 3],
                // James Sharman is its head coach, and Haaland (a player) its scout
                staff: vec![NationalStaff { person_uid: 10, job_type: 16 }, NationalStaff { person_uid: 1, job_type: 34 }],
            },
            NationalTeam { nation_uid: 769, is_women: Some(false), team_type: 10, ..NationalTeam::default() },
        ],
        people: vec![
            player(1, "Erling Haaland", Some(786), Some(0x1000), 194, 195),
            player(2, "Kylian Mbappé", Some(769), Some(0x2000), 196, 197),
            player(3, "John Smith", None, None, 60, 80),
            player(4, "john smith", None, Some(0x1001), 50, 70),
            staff(10, "James Sharman", Some(0x1000), 180),
            both,
        ],
    }
}

pub fn count(store: &Store, sql: &str) -> i64 {
    store.connection().query_row(sql, [], |r| r.get(0)).unwrap()
}

/// Every row of every table, as text, sorted: two equal dumps mean equal databases.
pub fn dump(store: &Store) -> Vec<String> {
    let conn = store.connection();
    let tables: Vec<String> = conn
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let mut out = Vec::new();
    for t in tables {
        let mut st = conn.prepare(&format!("SELECT * FROM {t}")).unwrap();
        let n = st.column_count();
        let mut rows: Vec<String> = st
            .query_map([], |r| {
                let cells: Vec<String> = (0..n)
                    .map(|i| format!("{:?}", r.get::<_, rusqlite::types::Value>(i).unwrap()))
                    .collect();
                Ok(format!("{t}: {}", cells.join(" | ")))
            })
            .unwrap()
            .map(Result::unwrap)
            .collect();
        rows.sort();
        out.extend(rows);
    }
    out
}

pub const GOLDEN: &str = include_str!("../fixtures/roles_golden.json");

/// The sample scan with every player given the first golden player's full attributes and ratings.
pub fn data_with_full_players() -> (fm_store::ScanData, serde_json::Value) {
    let golden: serde_json::Value = serde_json::from_str(GOLDEN).unwrap();
    let c = golden["cases"][0].clone(); // Harry Kane, a striker
    let attrs = c["attributes"].as_object().unwrap();
    let ratings = c["ratings"].as_object().unwrap();
    let mut d = sample();
    d.player_attribute_keys = attrs.keys().cloned().collect();
    d.position_keys = ratings.keys().cloned().collect();
    let a: Vec<u8> = attrs.values().map(|v| v.as_u64().unwrap() as u8).collect();
    let p: Vec<u8> = ratings.values().map(|v| v.as_u64().unwrap() as u8).collect();
    for person in d.people.iter_mut() {
        if let Some(pl) = person.player.as_mut() {
            pl.attributes = a.clone();
            pl.positions = p.clone();
        }
        if person.uid == 3 {
            person.birth_date = Some("2008-07-21".into());
            let pl = person.player.as_mut().unwrap();
            pl.current_ability = 120;
            pl.potential_ability = 170;
            pl.best_position = Some("ST".into());
        }
        if person.uid == 2 {
            let pl = person.player.as_mut().unwrap();
            pl.potential_ability = pl.current_ability; // nothing left to grow
        }
    }
    (d, c)
}

