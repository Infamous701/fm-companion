//! What one complete scan hands to the store. Plain data: this crate knows nothing about game
//! memory or layouts.
//!
//! Attributes and positions are compact: the scan carries each list of names once
//! (`player_attribute_keys` and so on) and every person carries just the values, in that order.

/// One complete scan.
#[derive(Debug, Clone, Default)]
pub struct ScanData {
    /// The human manager's name. A label for the save: two careers can share it.
    pub manager_name: String,
    /// The game's save name (the loaded save's file name), which identifies the save (career). `None` when the
    /// scan could not read it: the save is then found by manager name. Blank counts as `None`.
    pub save_name: Option<String>,
    /// Whether the save is a Cloud save (`true`) or a Local one (`false`); `None` when unknown. The game allows the
    /// same save name once in each, so the name and this flag together identify the save.
    pub save_cloud: Option<bool>,
    /// "FM27".
    pub game: String,
    /// The game module's file version, e.g. "27.0.0.0".
    pub game_version: String,
    /// Layout file used, e.g. "fm27-27.0".
    pub layout_id: String,
    /// `false` when no layout matched the game version exactly.
    pub layout_verified: bool,
    /// In-game date, ISO `yyyy-mm-dd`, if known.
    pub game_date: Option<String>,
    pub duration_ms: Option<i64>,
    pub my_club_uid: Option<u32>,

    /// Names of player attributes; every player's `attributes` follows this order.
    pub player_attribute_keys: Vec<String>,
    /// Names of positions; every player's `positions` follows this order.
    pub position_keys: Vec<String>,
    /// Names of staff attributes; every staff member's `attributes` follows this order.
    pub staff_attribute_keys: Vec<String>,

    pub nations: Vec<Nation>,
    pub competitions: Vec<Competition>,
    pub clubs: Vec<Club>,
    pub teams: Vec<Team>,
    /// Every national team (men's and women's, every age level). Empty when the scan cannot read them (FM26).
    pub national_teams: Vec<NationalTeam>,
    pub people: Vec<Person>,
}

/// One national team. Its nation must be in `ScanData::nations` and its squad's people in `ScanData::people`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NationalTeam {
    pub nation_uid: u32,
    /// `None` when not known.
    pub is_women: Option<bool>,
    /// The same codes as `Team::team_type`: 0 the senior team, 10 under-21, ...
    pub team_type: u8,
    pub reputation: Option<u16>,
    pub competition_uid: Option<u32>,
    pub captain_uid: Option<u32>,
    pub vice_captain_uid: Option<u32>,
    /// Person uids, in the game's order, each once.
    pub squad: Vec<u32>,
    /// The people with a job at the team, each job once (a person may hold two).
    pub staff: Vec<NationalStaff>,
}

/// A job at a national team. The person must be in `ScanData::people`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NationalStaff {
    pub person_uid: u32,
    /// The contract job code, as `Contract::job_type`.
    pub job_type: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Nation {
    pub uid: u32,
    pub name: String,
    pub short_name: Option<String>,
    /// `None` when not known.
    pub is_eu: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Competition {
    pub uid: u32,
    pub name: String,
    pub short_name: Option<String>,
    pub nation_uid: Option<u32>,
    /// The competition's reputation, 0-10,000.
    pub reputation: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Club {
    pub uid: u32,
    pub name: String,
    pub short_name: Option<String>,
    /// The club's own nation (the one the game shows under its name).
    pub nation_uid: Option<u32>,
    /// A women's club, as the game marks it; `None` when the scan could not read it.
    pub is_women: Option<bool>,
    /// The nation whose league the club plays in (Swansea: Wales, in England's).
    pub league_nation_uid: Option<u32>,
    /// 1 professional, 2 semi-professional, 3 amateur.
    pub professional_status: Option<u8>,
    /// Facility levels 1-20, 0 for the game's "None".
    pub training_facilities: Option<u8>,
    pub youth_facilities: Option<u8>,
    pub academy_coaching: Option<u8>,
    pub youth_recruitment: Option<u8>,
    /// Bank balance in pounds.
    pub balance: Option<i64>,
    /// Transfer budget in pounds; wage budget in pounds per week.
    pub transfer_budget: Option<i64>,
    pub wage_budget: Option<i64>,
    /// The weekly payroll as the game counts it (bonuses included), pounds; right for the user's club.
    pub wage_payroll: Option<i64>,
    /// What is left of the transfer budget, and what was spent on transfers this season, pounds (the game's Available
    /// Budget and Spent This Season; right for the user's club).
    pub transfer_available: Option<i64>,
    pub transfer_spent: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Team {
    /// The scanner's own handle for this team (e.g. its address), unique within the scan.
    /// Contracts refer to teams by it; the store assigns the database `team_id`.
    pub key: u64,
    pub club_uid: u32,
    pub team_type: u8,
    pub reputation: Option<u16>,
    pub competition_uid: Option<u32>,
    /// The team's captain and vice captain (person uids).
    pub captain_uid: Option<u32>,
    pub vice_captain_uid: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PersonKind {
    Player,
    Staff,
    /// A player who is also a member of staff (stored with a player part).
    PlayerStaff,
}

impl PersonKind {
    pub fn as_str(self) -> &'static str {
        match self {
            PersonKind::Player => "player",
            PersonKind::Staff => "staff",
            PersonKind::PlayerStaff => "player_staff",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub uid: u32,
    pub short_id: Option<u32>,
    pub kind: PersonKind,
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub common_name: Option<String>,
    pub display_name: String,
    /// ISO `yyyy-mm-dd`.
    pub birth_date: Option<String>,
    pub is_female: bool,
    pub nation_uid: Option<u32>,
    /// Adaptability, ambition, loyalty, pressure, professionalism, sportsmanship, temperament,
    /// controversy (the schema's column order), 1-20.
    pub personality: Option<[u8; 8]>,
    /// Full internationals played and goals in them (staff keep their playing record). `None` when unread.
    pub intl_caps: Option<u16>,
    pub intl_goals: Option<u16>,
    pub youth_caps: Option<u8>,
    pub youth_goals: Option<u8>,
    pub contract: Option<Contract>,
    /// Required for `Player` and `PlayerStaff`.
    pub player: Option<PlayerPart>,
    /// Required for `Staff`.
    pub staff: Option<StaffPart>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Contract {
    /// `Team::key` of the team the contract is with.
    pub team_key: Option<u64>,
    /// If `None`, the team's club is used.
    pub club_uid: Option<u32>,
    pub job_type: Option<u8>,
    /// Whole pounds, as the game stores it.
    pub weekly_wage: Option<u32>,
    /// ISO `yyyy-mm-dd`.
    pub expires_on: Option<String>,
    pub squad_number: Option<u8>,
    pub transfer_listed: bool,
    pub listed_by_request: bool,
    pub not_for_sale: bool,
    pub release_clause_set: bool,
    /// Listed for loan (bit 1 of the status flags; checked against the game for several players).
    pub listed_for_loan: bool,
    /// On loan: the club holding his own contract (`club_uid` is then the borrowing club), and the day the loan
    /// ends (ISO `yyyy-mm-dd`).
    pub loan_from_club_uid: Option<u32>,
    pub loan_until: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlayerPart {
    pub current_ability: u16,
    pub potential_ability: u16,
    pub home_reputation: Option<u16>,
    pub current_reputation: Option<u16>,
    pub world_reputation: Option<u16>,
    pub height_cm: Option<u16>,
    pub left_foot: Option<u8>,
    pub right_foot: Option<u8>,
    pub morale: Option<u8>,
    /// Condition and match sharpness, 0-10000 as the game stores them (schema version 36); `None` when not read.
    pub condition: Option<u16>,
    pub match_sharpness: Option<u16>,
    /// Whole pounds.
    pub value: Option<u32>,
    pub value_is_estimate: bool,
    pub best_position: Option<String>,
    /// Ratings 0-20, in `ScanData::position_keys` order.
    pub positions: Vec<u8>,
    /// Values 1-20, in `ScanData::player_attribute_keys` order.
    pub attributes: Vec<u8>,
    /// Traits (preferred moves) the player has: `(bit, layout key)`, in bit order.
    pub traits: Vec<(u8, String)>,
    /// The injuries he has now, in the game's order (schema version 28); empty when fit.
    pub injuries: Vec<Injury>,
    /// His competitive statistics for the last and the current season (schema version 30), one entry per season, kind
    /// of competition and team; empty when none were read.
    pub season_stats: Vec<SeasonStats>,
}

/// A player's statistics for one season, kind of competition and team.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SeasonStats {
    /// The year the season starts (2029 is 2029/30, or the calendar year 2029).
    pub season: u16,
    /// How many seasons ago, for this line's team's league: 0 the season in progress, 1 the one before (schema
    /// version 35). Leagues start their seasons at different times, so this is set per line, not from one date.
    pub ago: u8,
    /// `true` when the team's league plays a calendar-year season (named "2030", not "2030/31"; schema version 35).
    pub calendar: bool,
    /// The game's code: 1 league, 2 cup; others as read.
    pub kind: u8,
    /// The team's short id in the game.
    pub team_short_id: u32,
    /// The team's club, when the scan read it.
    pub club_uid: Option<u32>,
    pub starts: u16,
    pub subs: u16,
    pub goals: u16,
    pub assists: u16,
    pub player_of_match: u16,
    pub yellows: u16,
    pub reds: u16,
    pub rated_apps: u16,
    /// Sum of the match ratings x 10.
    pub rating_sum: u32,
    pub fouls: u32,
    pub fouls_against: u32,
    /// The detailed statistics (schema version 34), in `SEASON_DETAIL_COLUMNS` order; `None` when not read.
    pub detail: Option<[u32; SEASON_DETAIL_LEN]>,
}

/// How many detailed season statistics a line has.
pub const SEASON_DETAIL_LEN: usize = 34;

/// The detailed season statistics' columns in `player_season_stats`, in order (the same names as the layout keys
/// `fm_scan::DETAIL_STATS`). `xg`, `xa`, `xg_faced` and `xgot_faced` are hundredths; `distance` is in units of
/// 10 m.
pub const SEASON_DETAIL_COLUMNS: [&str; SEASON_DETAIL_LEN] = [
    "minutes",
    "xg",
    "xa",
    "passes_attempted",
    "passes_completed",
    "key_passes",
    "chances_created",
    "progressive_passes",
    "dribbles",
    "shots",
    "shots_on_target",
    "crosses_attempted",
    "crosses_completed",
    "offsides",
    "tackles_attempted",
    "tackles_won",
    "key_tackles",
    "interceptions",
    "headers_attempted",
    "headers_won",
    "key_headers",
    "shots_blocked",
    "clearances",
    "possession_won",
    "possession_lost",
    "sprints",
    "distance",
    "goals_conceded",
    "clean_sheets",
    "saves_held",
    "saves_parried",
    "saves_tipped",
    "xg_faced",
    "xgot_faced",
];

/// One injury a player has now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Injury {
    /// The game's short name, e.g. "ruptured Achilles tendon".
    pub name: String,
    /// ISO date it happened.
    pub start_date: Option<String>,
    /// Days from `start_date` until he returns from injury (training again, not yet fully fit).
    pub days_to_return: u16,
    /// Days from `start_date` until he is fully fit.
    pub days_out: u16,
    /// The game's treatment code: 1 Physio, 2 Specialist; others are not named.
    pub treatment: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StaffPart {
    pub current_ability: u16,
    pub potential_ability: u16,
    pub home_reputation: Option<u16>,
    pub current_reputation: Option<u16>,
    pub world_reputation: Option<u16>,
    pub preferred_job: Option<u8>,
    /// Full job-preference (willingness) table from FM's memory (indices 0-14, values 0-20).
    pub job_preferences: Vec<u8>,
    /// Values as shown, in `ScanData::staff_attribute_keys` order.
    pub attributes: Vec<u8>,
}

/// What a completed write did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanSummary {
    pub scan_id: i64,
    pub save_id: i64,
    pub people: usize,
    pub players: usize,
    pub staff: usize,
    pub clubs: usize,
    pub teams: usize,
    pub national_teams: usize,
    /// History rows added (only people whose CA, PA, value or club changed).
    pub snapshots_written: usize,
    /// History rows removed because this scan's in-game date is earlier (a rewound save).
    pub snapshots_rewound: usize,
    /// This scan gave its save name to an existing save that had none (so that save's shortlists, notes and
    /// history now belong to the career with that name).
    pub adopted_save: bool,
    /// How long each phase of the write took, in milliseconds, in order (for logs).
    pub phases_ms: Vec<(&'static str, u64)>,
}
