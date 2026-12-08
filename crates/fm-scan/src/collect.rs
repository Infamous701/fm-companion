//! Collects everything one scan stores (build step 9): every player and member of staff with
//! their contract, every club with its teams, and the competitions and nations they refer to.
//!
//! The result is referentially complete: every team belongs to a collected club, every contract
//! points to a collected team (or to none), every competition and nation that is referred to is
//! collected. Anything that cannot be placed is dropped and counted in [`CollectReport`], never
//! left dangling. Objects that fail to read (the game's memory changes while we scan) are
//! skipped and counted too; the caller decides how many failures are acceptable.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

use fm_layout::{Layout, LayoutError};
use fm_memory::ProcessMemory;

use crate::candidates::Candidates;
use crate::decode::{decode_player, find_players, DecodeError, FmDate, PlayerRecord};
use crate::link::{ContractFields, Linker};
use crate::recognise::{select, ClassCount, ClubShape};
use crate::staff::{decode_staff, find_staff, StaffRecord};
use crate::strings;

const NAME_MAX: usize = 256;
/// The game writes 1900-01-02 as the expiry of contracts without one; anything this early is
/// treated as "no expiry".
const FIRST_REAL_EXPIRY_YEAR: u16 = 1950;
/// Squad number the game uses for "no number".
const NO_SQUAD_NUMBER: u8 = 255;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NationInfo {
    pub uid: u32,
    pub name: String,
    pub code: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompetitionInfo {
    pub uid: u32,
    pub name: String,
    pub short_name: Option<String>,
    pub reputation: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ClubInfo {
    pub uid: u32,
    pub name: String,
    pub short_name: Option<String>,
    /// Whether the game marks the club as a women's club; `None` when the layout has no such field.
    pub is_women: Option<bool>,
    pub address: u64,
    /// The club's own nation (the one the game shows under its name), and the nation whose league it plays
    /// in (Swansea: Wales and England). Read through `club.nation` / `club.league_nation`; `None` when the
    /// layout has no such field or the nation has no name.
    pub nation: Option<NationInfo>,
    pub league_nation: Option<NationInfo>,
    /// 1 professional, 2 semi-professional, 3 amateur (`club.professional_status`); other values are `None`.
    pub professional_status: Option<u8>,
    /// Facility levels from the club-info object (`club.info` -> `club_info.*`): 1-20, or 0 for "None"
    /// (the game stores 255); other values are `None`.
    pub training_facilities: Option<u8>,
    pub youth_facilities: Option<u8>,
    pub academy_coaching: Option<u8>,
    pub youth_recruitment: Option<u8>,
    /// The bank balance in pounds (`club.finance` -> `club_finance.balance`), negative in debt.
    pub balance: Option<i64>,
    /// The transfer budget in pounds (`club_finance.budgets` -> `club_budget.transfer_budget`); never negative.
    pub transfer_budget: Option<i64>,
    /// The wage budget in pounds per week (`club_finance.wage_budget`); never negative.
    pub wage_budget: Option<i64>,
    /// The weekly payroll as the game counts it, bonuses included, in pounds (`club_finance.wage_payroll`; only the
    /// user's club's is known to be right); never negative.
    pub wage_payroll: Option<i64>,
    /// What is left of the transfer budget, in pounds (`club_finance.transfer_available`, the game's Available Budget;
    /// checked on the user's club only); never negative.
    pub transfer_available: Option<i64>,
    /// Transfer money spent this season, in pounds (`club_finance.transfer_spent`); never negative.
    pub transfer_spent: Option<i64>,
}

/// The club fields read beyond the name and teams, with the layout's offsets (each optional: FM26 has none).
struct ClubExtras {
    nation: Option<u64>,
    league_nation: Option<u64>,
    professional_status: Option<u64>,
    info: Option<u64>,
    training: Option<u64>,
    youth_facilities: Option<u64>,
    coaching: Option<u64>,
    recruitment: Option<u64>,
    finance: Option<u64>,
    balance: Option<u64>,
    budgets: Option<u64>,
    transfer_budget: Option<u64>,
    wage_budget: Option<u64>,
    wage_payroll: Option<u64>,
    transfer_available: Option<u64>,
    transfer_spent: Option<u64>,
    nation_name: u64,
    nation_code: u64,
    uid: u64,
    text: u64,
}

impl ClubExtras {
    fn from_layout(layout: &Layout) -> Result<ClubExtras, LayoutError> {
        let opt = |s: &str, n: &str| layout.field(s, n).ok().map(|f| f.offset.get());
        Ok(ClubExtras {
            nation: opt("club", "nation"),
            league_nation: opt("club", "league_nation"),
            professional_status: opt("club", "professional_status"),
            info: opt("club", "info"),
            training: opt("club_info", "training_facilities"),
            youth_facilities: opt("club_info", "youth_facilities"),
            coaching: opt("club_info", "academy_coaching"),
            recruitment: opt("club_info", "youth_recruitment"),
            finance: opt("club", "finance"),
            balance: opt("club_finance", "balance"),
            budgets: opt("club_finance", "budgets"),
            transfer_budget: opt("club_budget", "transfer_budget"),
            wage_budget: opt("club_finance", "wage_budget"),
            wage_payroll: opt("club_finance", "wage_payroll"),
            transfer_available: opt("club_finance", "transfer_available"),
            transfer_spent: opt("club_finance", "transfer_spent"),
            nation_name: layout.field("nation", "name")?.offset.get(),
            nation_code: layout.field("nation", "short_name")?.offset.get(),
            uid: layout.field("object", "unique_id")?.offset.get(),
            text: layout.abi("string_text")?.get(),
        })
    }

    /// The nation object the pointer at `club + off` leads to: its uid, name and short code.
    fn nation_at(&self, mem: &dyn ProcessMemory, club: u64, off: Option<u64>) -> Option<NationInfo> {
        let n = mem.read_u64(club + off?).ok().filter(|&n| n != 0)?;
        let uid = mem.read_u32(n + self.uid).ok().filter(|&u| u != 0 && u != u32::MAX)?;
        let name = strings::indirect(mem, n + self.nation_name, self.text, NAME_MAX)?;
        let code = strings::indirect(mem, n + self.nation_code, self.text, NAME_MAX);
        Some(NationInfo { uid, name, code })
    }

    /// The byte at `ptr_field` -> `off` of the club (a sub-object's field).
    fn sub_u8(&self, mem: &dyn ProcessMemory, club: u64, ptr_field: Option<u64>, off: Option<u64>) -> Option<u8> {
        let obj = mem.read_u64(club + ptr_field?).ok().filter(|&o| o != 0)?;
        mem.read_u8(obj + off?).ok()
    }

    fn read(&self, mem: &dyn ProcessMemory, club: u64, into: &mut ClubInfo) {
        into.nation = self.nation_at(mem, club, self.nation);
        into.league_nation = self.nation_at(mem, club, self.league_nation);
        into.professional_status = self.professional_status.and_then(|o| mem.read_u8(club + o).ok()).filter(|v| (1..=3).contains(v));
        // facility levels run 1-20; the game stores "None" as 255 (a club without a youth set-up)
        let level = |v: Option<u8>| match v {
            Some(255) => Some(0),
            Some(v @ 1..=20) => Some(v),
            _ => None,
        };
        into.training_facilities = level(self.sub_u8(mem, club, self.info, self.training));
        into.youth_facilities = level(self.sub_u8(mem, club, self.info, self.youth_facilities));
        into.academy_coaching = level(self.sub_u8(mem, club, self.info, self.coaching));
        into.youth_recruitment = level(self.sub_u8(mem, club, self.info, self.recruitment));
        let fin = self.finance.and_then(|f| mem.read_u64(club + f).ok()).filter(|&o| o != 0);
        let i32_at = |obj: Option<u64>, off: Option<u64>| -> Option<i64> {
            let raw = mem.read_u32(obj? + off?).ok()?;
            Some(i64::from(raw as i32))
        };
        into.balance = i32_at(fin, self.balance);
        // the budget record the finance object points to (the transfer budget); money budgets are never negative
        let record = self.budgets.and_then(|b| mem.read_u64(fin? + b).ok()).filter(|&r| r != 0);
        into.transfer_budget = i32_at(record, self.transfer_budget).filter(|&v| v >= 0);
        // The other budget figures sit in the finance object itself, but hold them only for a club the game keeps a
        // budget for (one with a budget record, those in the leagues the save runs): for the rest the same bytes
        // are other data (floats such as 1.0, read as 1,065,353,216). Seen in a full scan, 2026-12-08.
        let budgeted = record.and(fin);
        into.wage_budget = i32_at(budgeted, self.wage_budget).filter(|&v| v >= 0);
        into.wage_payroll = i32_at(budgeted, self.wage_payroll).filter(|&v| v >= 0);
        into.transfer_available = i32_at(budgeted, self.transfer_available).filter(|&v| v >= 0);
        into.transfer_spent = i32_at(budgeted, self.transfer_spent).filter(|&v| v >= 0);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamInfo {
    /// The team object's address: unique within a scan, used as its key.
    pub address: u64,
    /// The team's short id (`object.short_id`, `team + 0x8`), when the layout has it.
    pub short_id: Option<u32>,
    pub club_uid: u32,
    pub team_type: u8,
    pub reputation: Option<u16>,
    pub competition_uid: Option<u32>,
    /// The captain and vice captain (`team.captain`, `team.vice_captain`), when they are people the scan read.
    pub captain_uid: Option<u32>,
    pub vice_captain_uid: Option<u32>,
}

/// A national team (class `national_team`), found through its nation's container (`national_team_container`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NationalTeamInfo {
    /// The team object's address: unique within a scan.
    pub address: u64,
    pub nation_uid: u32,
    /// From the container (`national_team_container.is_women`); `None` when unreadable or not 0/1.
    pub is_women: Option<bool>,
    /// The team type byte, the same code club teams use (0 the senior team, 10 under-21, ...).
    pub team_type: u8,
    pub reputation: Option<u16>,
    pub competition_uid: Option<u32>,
    pub captain_uid: Option<u32>,
    pub vice_captain_uid: Option<u32>,
    /// The squad list's players, in the game's order (only people this scan read).
    pub squad: Vec<u32>,
    /// The people with a job at the team (a contract naming it; class_names full_contract and basic_contract), each
    /// job once: (person uid, contract job code). Only people this scan read.
    pub staff: Vec<(u32, u8)>,
}

/// A contract, cleaned: placeholders removed, its team placed or dropped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractInfo {
    /// Address of a collected team, or `None`.
    pub team: Option<u64>,
    pub club_uid: Option<u32>,
    pub weekly_wage: u32,
    pub job_type: u8,
    pub expires: Option<FmDate>,
    pub squad_number: Option<u8>,
    pub flags: Vec<String>,
    /// On loan: the club that holds the player's own contract (`team` and `club_uid` are then the borrowing
    /// club's, the squad number the loan's, the wage and expiry his own contract's), and the day the loan ends.
    pub loan_from_club_uid: Option<u32>,
    pub loan_until: Option<FmDate>,
}

/// What was found, kept and dropped.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CollectReport {
    pub players_found: usize,
    pub staff_found: usize,
    /// Player or staff objects that could not be decoded (skipped).
    pub decode_failed: usize,
    /// People whose contract could not be read (kept, without a contract).
    pub contract_failed: usize,
    /// Staff whose unique id is already a player's (skipped).
    pub duplicate_people: usize,
    /// Objects of the club class looked at.
    pub club_objects: usize,
    pub clubs_kept: usize,
    /// Club objects that fail the shape check (no teams, no plausible name).
    pub clubs_not_shaped: usize,
    pub clubs_without_uid: usize,
    pub duplicate_club_uids: usize,
    /// Teams reached through club team vectors.
    pub teams_from_clubs: usize,
    /// Teams not in any club's vector, added because a contract points to them.
    pub teams_from_contracts: usize,
    /// Teams whose type byte could not be read (dropped).
    pub teams_unreadable: usize,
    /// Contracts whose team could not be placed at a collected club (kept, without team/club).
    pub contracts_unlinked: usize,
    /// Players whose contract names one team of their club but who are listed in another team's
    /// squad (an under-21 or under-18 player whose contract points to the first team): placed in
    /// the team that lists them.
    pub placed_by_squad: usize,
    /// Loan contracts read (class_names `loan_contract`); the people placed at the borrowing club through one; loan
    /// contracts that could not be read or whose team is no collected club's.
    pub loans_read: usize,
    pub loans_placed: usize,
    pub loans_unplaced: usize,
    pub competitions_without_name: usize,
    pub nations_without_name: usize,
    /// National team containers looked at, and the ones dropped because their nation could not be read.
    pub national_containers: usize,
    pub national_containers_without_nation: usize,
    /// National teams kept, and the ones dropped because their type byte could not be read.
    pub national_teams: usize,
    pub national_teams_unreadable: usize,
    /// Squad entries of national teams that are not a player this scan read (left out of the squad).
    pub national_squad_unknown: usize,
    /// Jobs at national teams kept, and the ones dropped because the contract's person is not someone this scan read.
    pub national_staff: usize,
    pub national_staff_unknown: usize,
    /// Why national teams were not collected (the layout's classes do not match the game), if so.
    pub national_problem: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct Collected {
    pub players: Vec<(PlayerRecord, Option<ContractInfo>)>,
    pub staff: Vec<(StaffRecord, Option<ContractInfo>)>,
    pub nations: Vec<NationInfo>,
    pub competitions: Vec<CompetitionInfo>,
    pub clubs: Vec<ClubInfo>,
    pub teams: Vec<TeamInfo>,
    /// Empty when the layout has no national team classes (FM26).
    pub national_teams: Vec<NationalTeamInfo>,
    pub report: CollectReport,
}

/// The pointers of a `begin`..`end` vector at `obj + begin_off` / `obj + end_off`, nulls left out. `None` when the
/// vector is unreadable or holds more than `max` entries (then it is not the vector we think it is).
fn pointer_vec(mem: &dyn ProcessMemory, obj: u64, begin_off: u64, end_off: u64, max: u64) -> Option<Vec<u64>> {
    let (begin, end) = (mem.read_u64(obj + begin_off).ok()?, mem.read_u64(obj + end_off).ok()?);
    if begin == 0 && end == 0 {
        return Some(Vec::new());
    }
    if begin == 0 || end < begin || (end - begin) % 8 != 0 || (end - begin) / 8 > max {
        return None;
    }
    let bytes = mem.read_vec(begin, (end - begin) as usize).ok()?;
    Some(bytes.as_chunks::<8>().0.iter().map(|s| u64::from_le_bytes(*s)).filter(|&p| p != 0).collect())
}

/// A national team read before the people are: its squad and captains are still pointers.
struct RawNationalTeam {
    info: NationalTeamInfo,
    /// Person objects (their start, class part 0), as the squad list holds them.
    squad: Vec<u64>,
    /// Person slots, as `team.captain` and `team.vice_captain` hold them.
    captain: Option<u64>,
    vice_captain: Option<u64>,
}

/// The jobs at national teams: every contract object (class_names `full_contract` and `basic_contract`) whose
/// `contract.team` is one of `teams`, with its person (`contract.person`, a slot) and job (`contract.job_type`). A
/// national job is a contract of its own, which `person.contract` (the club job) does not lead to. Nothing is added
/// when the layout lacks the classes or `contract.person`.
fn national_staff(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    cands: &Candidates,
    classes: &[ClassCount],
    uid_of: &HashMap<u64, u32>,
    teams: &mut [NationalTeamInfo],
    report: &mut CollectReport,
) {
    let Ok(person_at) = layout.field("contract", "person").map(|f| f.offset.get()) else { return };
    let (Ok(team_at), Ok(job_at)) = (layout.field("contract", "team"), layout.field("contract", "job_type")) else { return };
    let (team_at, job_at) = (team_at.offset.get(), job_at.offset.get());
    let index: HashMap<u64, usize> = teams.iter().enumerate().map(|(i, t)| (t.address, i)).collect();
    let mut seen = HashSet::new();
    for kind in ["full_contract", "basic_contract"] {
        let Some(sel) = select(layout, classes, kind) else { continue };
        if sel.problem.is_some() {
            continue;
        }
        for class in &sel.classes {
            for &c in &cands.by_target[&class.info.vtable] {
                let Some(&i) = mem.read_u64(c + team_at).ok().and_then(|t| index.get(&t)) else { continue };
                let (Ok(person), Ok(job)) = (mem.read_u64(c + person_at), mem.read_u8(c + job_at)) else { continue };
                match uid_of.get(&person) {
                    Some(&uid) if seen.insert((i, uid, job)) => teams[i].staff.push((uid, job)),
                    Some(_) => {}
                    None => report.national_staff_unknown += 1,
                }
            }
        }
    }
    report.national_staff = teams.iter().map(|t| t.staff.len()).sum();
}

/// More national teams than a container holds: a longer list is not one.
const NATIONAL_TEAMS_MAX: u64 = 32;

/// Every national team, through the containers (`national_team_container`): their nation, gender, type,
/// reputation, competition, squad and captains. Empty when the layout has no national team classes.
#[allow(clippy::too_many_arguments)]
fn national_teams(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    linker: &Linker,
    cands: &Candidates,
    classes: &[ClassCount],
    extras: &ClubExtras,
    teams: &mut Teams,
    nations: &mut BTreeMap<u32, NationInfo>,
    report: &mut CollectReport,
) -> Result<Vec<RawNationalTeam>, LayoutError> {
    let (Some(sel), Some(team_sel)) = (select(layout, classes, "national_team_container"), select(layout, classes, "national_team")) else {
        return Ok(Vec::new());
    };
    if let Some(problem) = sel.problem.or(team_sel.problem) {
        report.national_problem = Some(problem);
        return Ok(Vec::new());
    }
    let team_vtables: HashSet<u64> = team_sel.classes.iter().map(|c| c.info.vtable).collect();
    let field = |n: &str| layout.field("national_team_container", n).map(|f| f.offset.get());
    let (begin, end, is_women_at, nation_at) = (field("teams_begin")?, field("teams_end")?, field("is_women")?, field("nation")?);
    let team_off = |n: &str| layout.field("team", n).ok().map(|f| f.offset.get());
    let (squad_off, captain_off) = (teams.squad, (team_off("captain"), team_off("vice_captain")));

    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for class in &sel.classes {
        for &c in &cands.by_target[&class.info.vtable] {
            report.national_containers += 1;
            let Some(nation) = extras.nation_at(mem, c, Some(nation_at)) else {
                report.national_containers_without_nation += 1;
                continue;
            };
            let is_women = match mem.read_u8(c + is_women_at) {
                Ok(0) => Some(false),
                Ok(1) => Some(true),
                _ => None,
            };
            for t in pointer_vec(mem, c, begin, end, NATIONAL_TEAMS_MAX).unwrap_or_default() {
                // only objects of the national team class, each once
                if mem.read_u64(t).ok().is_none_or(|vt| !team_vtables.contains(&vt)) || !seen.insert(t) {
                    continue;
                }
                let read = linker.team(t);
                let Some(team_type) = read.team_type else {
                    report.national_teams_unreadable += 1;
                    continue;
                };
                let competition_uid = read.competition.and_then(|k| match (k.uid, k.name) {
                    (Some(uid), Some(name)) => {
                        teams.competitions.entry(uid).or_insert(CompetitionInfo { uid, name, short_name: k.short_name, reputation: k.reputation });
                        Some(uid)
                    }
                    _ => {
                        report.competitions_without_name += 1;
                        None
                    }
                });
                let squad = squad_off.and_then(|(b, e)| pointer_vec(mem, t, b, e, SQUAD_MAX)).unwrap_or_default();
                let slot = |off: Option<u64>| off.and_then(|o| mem.read_u64(t + o).ok()).filter(|&p| p != 0);
                out.push(RawNationalTeam {
                    info: NationalTeamInfo {
                        address: t,
                        nation_uid: nation.uid,
                        is_women,
                        team_type,
                        reputation: read.reputation,
                        competition_uid,
                        captain_uid: None,
                        vice_captain_uid: None,
                        squad: Vec::new(),
                        staff: Vec::new(),
                    },
                    squad,
                    captain: slot(captain_off.0),
                    vice_captain: slot(captain_off.1),
                });
            }
            nations.entry(nation.uid).or_insert(nation);
        }
    }
    report.national_teams = out.len();
    Ok(out)
}

/// Teams collected so far, and the competitions they refer to.
#[derive(Default)]
struct Teams {
    list: Vec<TeamInfo>,
    club_of: HashMap<u64, u32>,
    competitions: BTreeMap<u32, CompetitionInfo>,
    /// `team.players_begin` and `team.players_end`, if the layout has them.
    squad: Option<(u64, u64)>,
    /// Person object (its start, class part 0) -> the teams whose squad lists it.
    member_of: HashMap<u64, Vec<u64>>,
    /// Teams for which `read_squad` read at least one squad member.
    has_squad: HashSet<u64>,
    /// `team.captain` and `team.vice_captain`, if the layout has them.
    captain_offsets: (Option<u64>, Option<u64>),
    /// `object.short_id`, if the layout has it.
    short_id_offset: Option<u64>,
    /// The captain and vice captain pointers of each team in `list` (person slots), resolved to people later.
    captain_slots: Vec<(Option<u64>, Option<u64>)>,
}

/// More entries than any squad holds: a longer list is not a squad and is ignored.
const SQUAD_MAX: u64 = 400;

impl Teams {
    /// Records the people the team's squad list points to. An unreadable or implausible list is
    /// skipped: the contract's own team is then kept for everyone.
    fn read_squad(&mut self, mem: &dyn ProcessMemory, team: u64) {
        let Some((begin_off, end_off)) = self.squad else { return };
        let (Ok(begin), Ok(end)) = (mem.read_u64(team + begin_off), mem.read_u64(team + end_off)) else { return };
        if begin == 0 || end < begin || (end - begin) % 8 != 0 || (end - begin) / 8 > SQUAD_MAX {
            return;
        }
        let Ok(bytes) = mem.read_vec(begin, (end - begin) as usize) else { return };
        let mut any = false;
        for slot in bytes.as_chunks::<8>().0 {
            let person = u64::from_le_bytes(*slot);
            if person != 0 {
                self.member_of.entry(person).or_default().push(team);
                any = true;
            }
        }
        if any {
            self.has_squad.insert(team);
        }
    }

    /// The team (and club) a person belongs to: the contract's team, unless that team's squad
    /// does not list them and another collected team does. Prefers another team of the same club
    /// (e.g. U19/reserve), and falls back to another club's team (e.g. Spanish B-clubs like
    /// Barça Atlètic / Real Madrid Castilla that have their own club UID, or loan destinations)
    /// only when the contract's team has a readable squad list that excludes this person.
    fn placed(&self, person: u64, contract_team: u64) -> Option<(u64, u32)> {
        let lists = self.member_of.get(&person)?;
        if lists.contains(&contract_team) {
            return None;
        }
        let club = self.club_of.get(&contract_team)?;
        if let Some(same_club_team) = lists.iter().copied().find(|t| self.club_of.get(t) == Some(club)) {
            return Some((same_club_team, *club));
        }
        if self.has_squad.contains(&contract_team) {
            if let Some(other_team) = lists.iter().copied().find(|t| self.club_of.contains_key(t)) {
                return Some((other_team, self.club_of[&other_team]));
            }
        }
        None
    }

    /// Adds the team at `address` as a team of `club_uid`. `false` if it cannot be read.
    fn add(&mut self, mem: &dyn ProcessMemory, linker: &Linker, address: u64, club_uid: u32, report: &mut CollectReport) -> bool {
        if self.club_of.contains_key(&address) {
            return true;
        }
        let t = linker.team(address);
        let Some(team_type) = t.team_type else {
            report.teams_unreadable += 1;
            return false;
        };
        self.read_squad(mem, address);
        let competition_uid = match t.competition {
            None => None,
            Some(c) => match (c.uid, c.name) {
                (Some(uid), Some(name)) => {
                    self.competitions.entry(uid).or_insert(CompetitionInfo { uid, name, short_name: c.short_name, reputation: c.reputation });
                    Some(uid)
                }
                _ => {
                    report.competitions_without_name += 1;
                    None
                }
            },
        };
        self.club_of.insert(address, club_uid);
        let slot = |off: Option<u64>| off.and_then(|o| mem.read_u64(address + o).ok()).filter(|&p| p != 0);
        let short_id = self.short_id_offset.and_then(|o| mem.read_u32(address + o).ok());
        self.captain_slots.push((slot(self.captain_offsets.0), slot(self.captain_offsets.1)));
        self.list.push(TeamInfo {
            address,
            short_id,
            club_uid,
            team_type,
            reputation: t.reputation,
            competition_uid,
            captain_uid: None,
            vice_captain_uid: None,
        });
        true
    }
}

/// The club of a contract's team: a collected team's, or, for a team in no club's vector, its own club's when that
/// club was collected (the team is then added). `None` when it belongs to no collected club.
fn team_club(
    mem: &dyn ProcessMemory,
    linker: &Linker,
    club_at: &HashMap<u64, u32>,
    teams: &mut Teams,
    t: u64,
    report: &mut CollectReport,
) -> Option<u32> {
    if let Some(&club) = teams.club_of.get(&t) {
        return Some(club);
    }
    let resolved = linker.team(t);
    let club = resolved.club.filter(|c| c.class_ok != Some(false)).and_then(|c| club_at.get(&c.address).copied())?;
    (resolved.class_ok != Some(false) && teams.add(mem, linker, t, club, report)).then(|| {
        report.teams_from_contracts += 1;
        club
    })
}

/// Collects one complete scan. Reads only.
pub fn collect(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    module: Range<u64>,
    cands: &Candidates,
    classes: &[ClassCount],
) -> Result<Collected, DecodeError> {
    let linker = Linker::new(mem, layout, module)?;
    let mut report = CollectReport::default();

    // ---- clubs (by class, then shape) and their teams
    let invalid = |msg: String| LayoutError::Invalid { id: layout.id.clone(), at: "class_names.club".into(), msg };
    let sel = select(layout, classes, "club")
        .ok_or_else(|| invalid("the layout has no club class name or offset, so clubs cannot be found".into()))?;
    if let Some(problem) = sel.problem {
        return Err(invalid(problem).into());
    }
    let shape = ClubShape::from_layout(layout)?;
    let text = layout.abi("string_text")?.get();
    let club_short = layout.field("club", "short_name")?.offset.get();
    // a layout without the field (FM26) leaves clubs without a gender
    let club_is_women = layout.field("club", "is_women").ok().map(|f| f.offset.get());
    let extras = ClubExtras::from_layout(layout)?;

    let mut clubs = Vec::new();
    let mut club_at: HashMap<u64, u32> = HashMap::new();
    let mut club_uids = HashSet::new();
    let mut club_teams: Vec<(u32, Vec<u64>)> = Vec::new();
    for class in &sel.classes {
        for &p in &cands.by_target[&class.info.vtable] {
            report.club_objects += 1;
            let Some((name, first_team, n)) = shape.check(mem, p) else {
                report.clubs_not_shaped += 1;
                continue;
            };
            let Some(uid) = linker.uid(p) else {
                report.clubs_without_uid += 1;
                continue;
            };
            if !club_uids.insert(uid) {
                report.duplicate_club_uids += 1;
                continue;
            }
            let teams = mem
                .read_vec(first_team, (n * 8) as usize)
                .map(|b| {
                    b.chunks_exact(8)
                        .map(|s| u64::from_le_bytes(s.try_into().unwrap()))
                        .filter(|&t| t != 0)
                        .collect()
                })
                .unwrap_or_default();
            let short_name = strings::indirect(mem, p + club_short, text, NAME_MAX);
            let is_women = club_is_women.and_then(|o| match mem.read_vec(p + o, 1).ok()?[0] {
                0 => Some(false),
                1 => Some(true),
                _ => None,
            });
            club_at.insert(p, uid);
            let mut info = ClubInfo { uid, name, short_name, is_women, address: p, ..ClubInfo::default() };
            extras.read(mem, p, &mut info);
            clubs.push(info);
            club_teams.push((uid, teams));
        }
    }
    report.clubs_kept = clubs.len();

    let mut teams = Teams::default();
    // A layout without the squad list keeps every contract's own team.
    if let (Ok(b), Ok(e)) = (layout.field("team", "players_begin"), layout.field("team", "players_end")) {
        teams.squad = Some((b.offset.get(), e.offset.get()));
    }
    let team_opt = |n: &str| layout.field("team", n).ok().map(|f| f.offset.get());
    teams.captain_offsets = (team_opt("captain"), team_opt("vice_captain"));
    teams.short_id_offset = layout.field("object", "short_id").ok().map(|f| f.offset.get());
    for (club_uid, list) in &club_teams {
        for &t in list {
            if teams.add(mem, &linker, t, *club_uid, &mut report) {
                report.teams_from_clubs += 1;
            }
        }
    }

    // ---- national teams (their own classes; squads and captains are resolved once the people are read)
    let mut national_nations: BTreeMap<u32, NationInfo> = BTreeMap::new();
    let raw_national = national_teams(mem, layout, &linker, cands, classes, &extras, &mut teams, &mut national_nations, &mut report)?;

    // ---- loans: a player on loan has, besides his own contract, a loan contract (class_names `loan_contract`)
    // naming the borrowing club's team; keyed by the person slot it names
    let mut loan_of: HashMap<u64, ContractFields> = HashMap::new();
    if let (Ok(person_at), Some(sel)) = (layout.field("contract", "person").map(|f| f.offset.get()), select(layout, classes, "loan_contract")) {
        if sel.problem.is_none() {
            for class in &sel.classes {
                for &slot in &cands.by_target[&class.info.vtable] {
                    let Some(c) = slot.checked_sub(u64::from(class.info.class_offset)) else { continue };
                    match (mem.read_u64(c + person_at), linker.contract_at(c)) {
                        (Ok(person), Ok(f)) if person != 0 && f.team.is_some() => {
                            report.loans_read += 1;
                            loan_of.insert(person, f);
                        }
                        _ => report.loans_unplaced += 1,
                    }
                }
            }
        }
    }

    // ---- people
    // `p` is the person's slot, `start` the start of its object (what squad lists point to).
    let mut contract_of = |p: u64, start: u64, report: &mut CollectReport| -> Option<ContractInfo> {
        let f = match linker.contract_fields(p) {
            Ok(Some(f)) => f,
            Ok(None) => return None,
            Err(_) => {
                report.contract_failed += 1;
                return None;
            }
        };
        let (team, club_uid) = match f.team {
            None => (None, None),
            Some(t) => match team_club(mem, &linker, &club_at, &mut teams, t, report) {
                Some(club_uid) => (Some(t), Some(club_uid)),
                None => {
                    report.contracts_unlinked += 1;
                    (None, None)
                }
            },
        };
        // The contract names the club's first team for youth and affiliated B-club players too;
        // the squad lists say which team (and club) they actually play in.
        let (team, club_uid) = match team.and_then(|t| teams.placed(start, t)) {
            Some((squad_team, squad_club)) => {
                report.placed_by_squad += 1;
                (Some(squad_team), Some(squad_club))
            }
            None => (team, club_uid),
        };
        let mut info = ContractInfo {
            team,
            club_uid,
            weekly_wage: f.weekly_wage,
            job_type: f.job_type,
            expires: f.expires.filter(|d| d.year >= FIRST_REAL_EXPIRY_YEAR),
            squad_number: (f.squad_number != NO_SQUAD_NUMBER).then_some(f.squad_number),
            flags: f.flags,
            loan_from_club_uid: None,
            loan_until: None,
        };
        // On loan: he plays for the borrowing club, in the team of it whose squad lists him
        if let Some(loan) = loan_of.get(&p) {
            let loan_team = loan.team.expect("loans are kept only with a team");
            match team_club(mem, &linker, &club_at, &mut teams, loan_team, report) {
                Some(loan_club) if Some(loan_club) != club_uid => {
                    report.loans_placed += 1;
                    // a team of the borrowing club whose squad lists him (the lending club's squad keeps listing
                    // its loaned-out players, so another club's list is no guide here)
                    let (t, c) = teams.placed(start, loan_team).filter(|&(_, c)| c == loan_club).unwrap_or((loan_team, loan_club));
                    info.loan_from_club_uid = club_uid;
                    info.team = Some(t);
                    info.club_uid = Some(c);
                    info.squad_number = (loan.squad_number != NO_SQUAD_NUMBER).then_some(loan.squad_number);
                    info.loan_until = loan.expires.filter(|d| d.year >= FIRST_REAL_EXPIRY_YEAR);
                }
                Some(_) => {}
                None => report.loans_unplaced += 1,
            }
        }
        Some(info)
    };

    let mut seen = HashSet::new();
    let mut players = Vec::new();
    let player_refs = find_players(mem, layout, cands, classes)?;
    report.players_found = player_refs.len();
    for r in &player_refs {
        match decode_player(mem, layout, r) {
            Ok(rec) => {
                seen.insert(rec.uid);
                let c = contract_of(r.p, r.p - r.class_offset, &mut report);
                players.push((rec, c));
            }
            Err(_) => report.decode_failed += 1,
        }
    }

    let mut staff = Vec::new();
    let staff_refs = find_staff(mem, layout, cands, classes)?;
    report.staff_found = staff_refs.len();
    for r in &staff_refs {
        if seen.contains(&r.uid) {
            report.duplicate_people += 1;
            continue;
        }
        match decode_staff(mem, layout, r) {
            Ok(rec) => {
                seen.insert(rec.uid);
                let c = contract_of(r.p, r.p - r.class_offset, &mut report);
                staff.push((rec, c));
            }
            Err(_) => report.decode_failed += 1,
        }
    }

    // ---- captains: a team's pointers lead to a person's slot; keep the ones that are people this scan read
    let read: HashSet<u32> = players.iter().map(|(p, _)| p.uid).chain(staff.iter().map(|(s, _)| s.uid)).collect();
    let uid_of: HashMap<u64, u32> = player_refs
        .iter()
        .map(|r| (r.p, r.uid))
        .chain(staff_refs.iter().map(|r| (r.p, r.uid)))
        .filter(|(_, u)| read.contains(u))
        .collect();
    for (t, (cap, vice)) in teams.list.iter_mut().zip(&teams.captain_slots) {
        t.captain_uid = cap.and_then(|p| uid_of.get(&p).copied());
        t.vice_captain_uid = vice.and_then(|p| uid_of.get(&p).copied());
    }
    // national squads list players by the start of their object, captains by their slot
    let player_at_start: HashMap<u64, u32> = player_refs
        .iter()
        .filter(|r| read.contains(&r.uid))
        .map(|r| (r.p - r.class_offset, r.uid))
        .collect();
    let national: Vec<NationalTeamInfo> = raw_national
        .into_iter()
        .map(|raw| {
            let mut info = raw.info;
            let mut in_squad = HashSet::new();
            for start in raw.squad {
                match player_at_start.get(&start) {
                    Some(&uid) if in_squad.insert(uid) => info.squad.push(uid),
                    Some(_) => {}
                    None => report.national_squad_unknown += 1,
                }
            }
            info.captain_uid = raw.captain.and_then(|p| uid_of.get(&p).copied());
            info.vice_captain_uid = raw.vice_captain.and_then(|p| uid_of.get(&p).copied());
            info
        })
        .collect();
    let mut national = national;
    national_staff(mem, layout, cands, classes, &uid_of, &mut national, &mut report);

    // ---- nations: every one a person refers to; one without a name is dropped from the person
    let mut nations: BTreeMap<u32, NationInfo> = BTreeMap::new();
    let mut place = |uid: &mut Option<u32>, name: &Option<String>, code: &Option<String>, report: &mut CollectReport| {
        if let Some(u) = *uid {
            match name {
                Some(n) => {
                    nations.entry(u).or_insert(NationInfo { uid: u, name: n.clone(), code: code.clone() });
                }
                None => {
                    report.nations_without_name += 1;
                    *uid = None;
                }
            }
        }
    };
    for (rec, _) in &mut players {
        place(&mut rec.nation_uid, &rec.nation, &rec.nation_code, &mut report);
    }
    for (rec, _) in &mut staff {
        place(&mut rec.nation_uid, &rec.nation, &rec.nation_code, &mut report);
    }
    // the clubs' own nations and league nations (read with their names, so always placeable)
    for c in &clubs {
        for n in [&c.nation, &c.league_nation].into_iter().flatten() {
            nations.entry(n.uid).or_insert_with(|| n.clone());
        }
    }
    // the national teams' nations (read with their names too)
    for (uid, n) in national_nations {
        nations.entry(uid).or_insert(n);
    }

    Ok(Collected {
        players,
        staff,
        nations: nations.into_values().collect(),
        competitions: teams.competitions.into_values().collect(),
        clubs,
        teams: teams.list,
        national_teams: national,
        report,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidates::collect_candidates;
    use crate::fixture::Fixture;
    use crate::recognise::classify;
    use fm_memory::Region;

    fn o(f: &Fixture, s: &str, n: &str) -> u64 {
        f.layout.field(s, n).unwrap().offset.get()
    }

    /// Gives `obj` the unique id `uid`.
    fn set_uid(f: &mut Fixture, obj: u64, uid: u32) {
        let at = obj + o(f, "object", "unique_id");
        f.w32(at, uid);
    }

    /// A contract with `team`, wage 500, expiry `expires` (raw), squad number `squad`.
    fn contract(f: &mut Fixture, person: u64, team: u64, expires: u32, squad: u8) {
        let c = f.alloc(0x100);
        f.w64(c + o(f, "contract", "team"), team);
        f.w32(c + o(f, "contract", "weekly_wage"), 500);
        f.w8(c + o(f, "contract", "job_type"), 1);
        f.w32(c + o(f, "contract", "expires_on"), expires);
        f.w8(c + o(f, "contract", "squad_number"), squad);
        f.w64(person + o(f, "person", "contract"), c);
    }

    fn nation(f: &mut Fixture, person: u64, uid: u32, name: Option<&str>) {
        let n = f.alloc(0x100);
        set_uid(f, n, uid);
        if let Some(name) = name {
            f.indirect_string(n + o(f, "nation", "name"), name);
            f.indirect_string(n + o(f, "nation", "short_name"), &name[..3].to_uppercase());
        }
        f.w64(person + o(f, "person", "nation"), n);
    }

    struct World {
        f: Fixture,
        team_a1: u64,
        /// Ajax's second team (from its club vector).
        team_a2: u64,
        /// PSV's only team.
        team_p1: u64,
        extra_team: u64,
        /// The player class's vtable.
        player: u64,
    }

    /// Two clubs (Ajax with two teams, PSV with one), a competition on Ajax's first team, one
    /// shapeless club object, and people covering every placement case.
    fn world() -> World {
        let mut f = Fixture::new();
        let kind_off = |f: &Fixture, k: &str| f.layout.class_offset(k).unwrap().get() as u32;
        let name = |f: &Fixture, k: &str| f.layout.class_names[k].clone();
        let player = f.add_class(&name(&f, "player"), kind_off(&f, "player"));
        let staff = f.add_class(&name(&f, "staff"), kind_off(&f, "staff"));
        let club_vt = f.add_class(&name(&f, "club"), kind_off(&f, "club"));
        let team_vt = f.add_class(&name(&f, "team"), kind_off(&f, "team"));

        let ajax = f.add_club(club_vt, team_vt, "Ajax", 2);
        set_uid(&mut f, ajax, 100);
        f.indirect_string(ajax + o(&f, "club", "short_name"), "AJA");
        let psv = f.add_club(club_vt, team_vt, "PSV", 1);
        set_uid(&mut f, psv, 101);
        let no_uid = f.add_club(club_vt, team_vt, "Nameless FC", 1); // uid 0
        let shapeless = f.add_object(club_vt); // no teams, no name
        let _ = (no_uid, shapeless);
        // the game marks PSV as a women's club (a value other than 0 or 1 would read as unknown)
        let is_women_at = o(&f, "club", "is_women");
        f.w8(psv + is_women_at, 1);

        let ajax_vec = f.mem_u64(ajax + o(&f, "club", "teams_begin"));
        let team_a1 = f.mem_u64(ajax_vec);
        let comp = f.alloc(0x100);
        set_uid(&mut f, comp, 500);
        f.indirect_string(comp + o(&f, "competition", "name"), "Eredivisie");
        f.w64(team_a1 + o(&f, "team", "competition"), comp);
        let nameless_comp = f.alloc(0x100);
        set_uid(&mut f, nameless_comp, 501);
        let psv_vec = f.mem_u64(psv + o(&f, "club", "teams_begin"));
        let team_p1 = f.mem_u64(psv_vec);
        f.w64(team_p1 + o(&f, "team", "competition"), nameless_comp);

        // A team of Ajax that no club vector lists, and a team whose club is not a club.
        let extra_team = f.add_object(team_vt);
        f.w64(extra_team + o(&f, "team", "club"), ajax);
        let orphan_team = f.add_object(team_vt);
        let not_a_club = f.add_person("staff", staff, 77, 50, 50, "Not", "AClub");
        f.w64(orphan_team + o(&f, "team", "club"), not_a_club);

        let date = |y: u32, d: u32| (y << 16) | d;
        let p1 = f.add_person("player", player, 1, 150, 160, "Ada", "Byron");
        contract(&mut f, p1, team_a1, date(1900, 2), 255); // placeholders
        nation(&mut f, p1, 769, Some("France"));
        let p2 = f.add_person("player", player, 2, 120, 130, "Alan", "Turing");
        contract(&mut f, p2, extra_team, date(2030, 181), 9);
        nation(&mut f, p2, 770, None); // nation without a name
        let p3 = f.add_person("player", player, 3, 100, 110, "Grace", "Orphan");
        contract(&mut f, p3, orphan_team, date(2030, 181), 4);
        f.add_person("player", player, 4, 90, 100, "No", "Contract");
        let s1 = f.add_person("staff", staff, 10, 140, 150, "Jose", "Coach");
        contract(&mut f, s1, team_a1, date(2029, 181), 255);
        f.add_person("staff", staff, 1, 90, 90, "Same", "Uid"); // uid of player 1

        let team_a2 = f.mem_u64(ajax_vec + 8);
        World { f, team_a1, team_a2, team_p1, extra_team, player }
    }

    fn run(w: &World) -> Collected {
        let (mem, module) = w.f.build();
        let regions: Vec<Region> = mem.regions().unwrap().into_iter().filter(|r| r.is_game_data()).collect();
        let cands = collect_candidates(&mem, &regions, module.clone(), 1 << 16);
        let classes = classify(&mem, &w.f.layout, &module, &cands).unwrap().classes;
        collect(&mem, &w.f.layout, module, &cands, &classes).unwrap()
    }

    #[test]
    fn collects_a_referentially_complete_scan() {
        let w = world();
        let c = run(&w);
        let r = &c.report;

        // clubs: Ajax and PSV kept; one without uid, one without shape
        let clubs: Vec<(u32, &str, Option<&str>)> =
            c.clubs.iter().map(|k| (k.uid, k.name.as_str(), k.short_name.as_deref())).collect();
        assert_eq!(clubs, vec![(100, "Ajax", Some("AJA")), (101, "PSV", None)]);
        assert_eq!((r.club_objects, r.clubs_kept, r.clubs_without_uid, r.clubs_not_shaped), (4, 2, 1, 1));
        assert_eq!(c.clubs.iter().map(|k| k.is_women).collect::<Vec<_>>(), vec![Some(false), Some(true)]);

        // teams: 3 from vectors, 1 added from a contract; every team's club is collected
        assert_eq!((r.teams_from_clubs, r.teams_from_contracts), (3, 1));
        assert_eq!(c.teams.len(), 4);
        let club_uids: HashSet<u32> = c.clubs.iter().map(|k| k.uid).collect();
        assert!(c.teams.iter().all(|t| club_uids.contains(&t.club_uid)));
        assert!(c.teams.iter().any(|t| t.address == w.extra_team && t.club_uid == 100));

        // competitions: Eredivisie kept; the nameless one dropped from its team
        assert_eq!(c.competitions, vec![CompetitionInfo { uid: 500, name: "Eredivisie".into(), short_name: None, reputation: Some(0) }]);
        assert_eq!(r.competitions_without_name, 1);
        let a1 = c.teams.iter().find(|t| t.address == w.team_a1).unwrap();
        assert_eq!(a1.competition_uid, Some(500));
        assert!(c.teams.iter().all(|t| t.competition_uid.is_none_or(|u| u == 500)));

        // people
        assert_eq!((r.players_found, c.players.len()), (4, 4));
        assert_eq!(r.staff_found, 3); // Jose, the not-a-club person, and the duplicate uid
        assert_eq!(r.duplicate_people, 1);
        assert_eq!(c.staff.len(), 2);
        assert_eq!(r.decode_failed, 0);

        let contract_of = |uid: u32| c.players.iter().find(|(p, _)| p.uid == uid).unwrap().1.clone();
        let c1 = contract_of(1).unwrap();
        assert_eq!((c1.team, c1.club_uid), (Some(w.team_a1), Some(100)));
        assert_eq!((c1.expires, c1.squad_number), (None, None), "placeholders are cleaned");
        let c2 = contract_of(2).unwrap();
        assert_eq!((c2.team, c2.club_uid, c2.squad_number), (Some(w.extra_team), Some(100), Some(9)));
        assert_eq!(c2.expires.unwrap().iso().as_deref(), Some("2030-06-30"));
        let c3 = contract_of(3).unwrap();
        assert_eq!((c3.team, c3.club_uid), (None, None), "its team's club is not a club");
        assert_eq!(r.contracts_unlinked, 1);
        assert_eq!(contract_of(4), None);

        // nations: France kept; the nameless one dropped from player 2
        assert_eq!(c.nations, vec![NationInfo { uid: 769, name: "France".into(), code: Some("FRA".into()) }]);
        assert_eq!(r.nations_without_name, 1);
        let p2 = &c.players.iter().find(|(p, _)| p.uid == 2).unwrap().0;
        assert_eq!(p2.nation_uid, None);

        // personality bytes are read (zero in the fixture, one per layout key)
        assert_eq!(c.players[0].0.personality.len(), 8);
        assert_eq!(c.players[0].0.personality[0].0, "adaptability");
    }

    /// Points `team`'s squad list at the given people (their slots).
    fn squad(f: &mut Fixture, team: u64, people: &[u64]) {
        let start = f.layout.class_offset("player").unwrap().get();
        let list = f.alloc(people.len() * 8);
        for (i, &p) in people.iter().enumerate() {
            f.w64(list + i as u64 * 8, p - start);
        }
        let (b, e) = (o(f, "team", "players_begin"), o(f, "team", "players_end"));
        f.w64(team + b, list);
        f.w64(team + e, list + people.len() as u64 * 8);
    }

    #[test]
    fn a_youth_player_is_placed_in_the_team_whose_squad_lists_him() {
        // As in the game, every contract names the club's first team; the squad lists say who is where.
        let mut w = world();
        let player = w.player;
        let f = &mut w.f;
        let expires = (2030 << 16) | 181;
        let senior = f.add_person("player", player, 20, 150, 160, "First", "Team");
        let youth = f.add_person("player", player, 21, 90, 140, "Young", "Player");
        let extra = f.add_person("player", player, 22, 80, 120, "Other", "Squad");
        for p in [senior, youth, extra] {
            contract(f, p, w.team_a1, expires, 30);
        }
        squad(f, w.team_a1, &[senior]);
        squad(f, w.team_a2, &[youth]);
        squad(f, w.extra_team, &[extra]); // Ajax's team that no club vector lists

        let c = run(&w);
        let team = |uid: u32| c.players.iter().find(|(p, _)| p.uid == uid).unwrap().1.as_ref().unwrap().team;
        assert_eq!(team(20), Some(w.team_a1), "listed in his contract's team: unchanged");
        assert_eq!(team(21), Some(w.team_a2), "listed only in the youth team: placed there");
        assert_eq!(team(22), Some(w.extra_team), "any collected team of the same club counts");
        assert_eq!(team(1), Some(w.team_a1), "listed nowhere: the contract's team");
        assert_eq!(c.report.placed_by_squad, 2);
    }

    #[test]
    fn a_player_on_loan_plays_for_the_borrowing_club() {
        // Ajax lends player 30 to PSV: his own contract is Ajax's, a loan contract names PSV's team, and Ajax's
        // squad list still lists him (as the game's does)
        let mut w = world();
        let player = w.player;
        let loan_vt = {
            let name = w.f.layout.class_names["loan_contract"].clone();
            w.f.add_class(&name, 0)
        };
        let f = &mut w.f;
        let loanee = f.add_person("player", player, 30, 120, 150, "On", "Loan");
        contract(f, loanee, w.team_a1, (2031 << 16) | 181, 255);
        squad(f, w.team_a1, &[loanee]);
        let loan = f.add_object(loan_vt);
        f.w64(loan + o(f, "contract", "person"), loanee);
        f.w64(loan + o(f, "contract", "team"), w.team_p1);
        f.w32(loan + o(f, "contract", "expires_on"), (2027 << 16) | 181);
        f.w8(loan + o(f, "contract", "squad_number"), 33);
        // a loan contract for someone already at the club it names changes nothing
        let home = f.add_person("player", player, 31, 100, 120, "Stays", "Home");
        contract(f, home, w.team_p1, (2030 << 16) | 181, 7);
        let same = f.add_object(loan_vt);
        f.w64(same + o(f, "contract", "person"), home);
        f.w64(same + o(f, "contract", "team"), w.team_p1);

        let c = run(&w);
        let of = |uid: u32| c.players.iter().find(|(p, _)| p.uid == uid).unwrap().1.clone().unwrap();
        let l = of(30);
        assert_eq!((l.team, l.club_uid, l.loan_from_club_uid), (Some(w.team_p1), Some(101), Some(100)));
        assert_eq!(l.squad_number, Some(33), "the loan's squad number");
        assert_eq!(l.expires.unwrap().iso().as_deref(), Some("2031-06-30"), "his own contract's expiry");
        assert_eq!(l.loan_until.unwrap().iso().as_deref(), Some("2027-06-30"));
        let h = of(31);
        assert_eq!((h.club_uid, h.loan_from_club_uid, h.squad_number), (Some(101), None, Some(7)));
        assert_eq!((c.report.loans_read, c.report.loans_placed), (2, 1));
    }

    #[test]
    fn reads_the_clubs_nation_status_facilities_and_balance() {
        let mut w = world();
        let f = &mut w.f;
        let ajax = f.mem_u64(w.team_a1 + o(f, "team", "club"));
        // two nations: the club's own and the league's (as Swansea: Wales, playing in England)
        let nation = |f: &mut Fixture, uid: u32, name: &str, code: &str| {
            let n = f.alloc(0x100);
            set_uid(f, n, uid);
            f.indirect_string(n + o(f, "nation", "name"), name);
            f.indirect_string(n + o(f, "nation", "short_name"), code);
            n
        };
        let wales = nation(f, 801, "Wales", "WAL");
        let england = nation(f, 802, "England", "ENG");
        let (club_nation, league_nation) = (o(f, "club", "nation"), o(f, "club", "league_nation"));
        f.w64(ajax + club_nation, wales);
        f.w64(ajax + league_nation, england);
        let status = o(f, "club", "professional_status");
        f.w8(ajax + status, 2);
        // the club-info object: training 20, youth facilities 12, academy coaching "None" (255), recruitment 21 (not a level)
        let info = f.alloc(0x200);
        let info_at = o(f, "club", "info");
        f.w64(ajax + info_at, info);
        for (field, v) in [("training_facilities", 20u8), ("youth_facilities", 12), ("academy_coaching", 255), ("youth_recruitment", 21)] {
            let at = o(f, "club_info", field);
            f.w8(info + at, v);
        }
        // the finance object: in debt
        let fin = f.alloc(0x900);
        let fin_at = o(f, "club", "finance");
        f.w64(ajax + fin_at, fin);
        let bal = o(f, "club_finance", "balance");
        f.w32(fin + bal, (-1_250_000i32) as u32);
        // its budget record (a transfer budget of 43.3M), and in the finance object a wage budget of 5.64M a week and
        // a payroll of 5.28M
        let rec = f.alloc(0x30);
        f.w64(fin + o(f, "club_finance", "budgets"), rec);
        f.w32(rec + o(f, "club_budget", "transfer_budget"), 43_300_000);
        f.w32(fin + o(f, "club_finance", "wage_budget"), 5_636_397);
        f.w32(fin + o(f, "club_finance", "wage_payroll"), 5_278_110);
        // and what is left of the transfer budget (302K euros) after 91.49K euros spent this season
        f.w32(fin + o(f, "club_finance", "transfer_available"), 259_841);
        f.w32(fin + o(f, "club_finance", "transfer_spent"), 78_596);
        // PSV: a club the game keeps no budget for (no budget record): a balance, and other data where the budgets
        // would be
        let other = f.mem_u64(w.team_p1 + o(f, "team", "club"));
        let fin2 = f.alloc(0x900);
        f.w64(other + fin_at, fin2);
        f.w32(fin2 + bal, 104_517);
        for field in ["wage_budget", "wage_payroll", "transfer_available", "transfer_spent"] {
            let at = o(f, "club_finance", field);
            f.w32(fin2 + at, 1.0f32.to_bits());
        }

        let c = run(&w);
        let a = c.clubs.iter().find(|k| k.uid == 100).unwrap();
        assert_eq!(a.nation.as_ref().map(|n| (n.uid, n.name.as_str(), n.code.as_deref())), Some((801, "Wales", Some("WAL"))));
        assert_eq!(a.league_nation.as_ref().map(|n| n.name.as_str()), Some("England"));
        assert_eq!(a.professional_status, Some(2));
        assert_eq!((a.training_facilities, a.youth_facilities, a.academy_coaching, a.youth_recruitment), (Some(20), Some(12), Some(0), None));
        assert_eq!(a.balance, Some(-1_250_000));
        assert_eq!((a.transfer_budget, a.wage_budget, a.wage_payroll), (Some(43_300_000), Some(5_636_397), Some(5_278_110)));
        assert_eq!((a.transfer_available, a.transfer_spent), (Some(259_841), Some(78_596)));
        // both nations are in the nation list, even though no person is from them
        assert!(c.nations.iter().any(|n| n.uid == 801) && c.nations.iter().any(|n| n.uid == 802));
        // PSV has no nation, status unknown (0 is not a status), no info object; a finance object without a budget
        // record: its balance, and no budgets
        let p = c.clubs.iter().find(|k| k.uid == 101).unwrap();
        assert_eq!((p.nation.is_none(), p.professional_status, p.training_facilities), (true, None, None));
        assert_eq!(p.balance, Some(104_517));
        assert_eq!((p.transfer_budget, p.wage_budget, p.wage_payroll), (None, None, None));
        assert_eq!((p.transfer_available, p.transfer_spent), (None, None));
    }

    #[test]
    fn a_teams_captain_is_a_person_the_scan_read() {
        let mut w = world();
        let player = w.player;
        let f = &mut w.f;
        let skipper = f.add_person("player", player, 40, 160, 170, "Cap", "Tain");
        contract(f, skipper, w.team_a1, (2030 << 16) | 181, 4);
        let not_a_person = f.alloc(0x100);
        let (cap, vice) = (o(f, "team", "captain"), o(f, "team", "vice_captain"));
        f.w64(w.team_a1 + cap, skipper);
        f.w64(w.team_a1 + vice, not_a_person);
        let c = run(&w);
        let a1 = c.teams.iter().find(|t| t.address == w.team_a1).unwrap();
        assert_eq!((a1.captain_uid, a1.vice_captain_uid), (Some(40), None), "a pointer to something else is no captain");
        // a team with neither set has neither
        let a2 = c.teams.iter().find(|t| t.address == w.team_a2).unwrap();
        assert_eq!((a2.captain_uid, a2.vice_captain_uid), (None, None));
    }

    #[test]
    fn a_squad_list_of_another_club_does_not_move_a_player_when_contract_team_has_no_squad_list() {
        let mut w = world();
        let player = w.player;
        let p = w.f.add_person("player", player, 30, 100, 120, "Ajax", "Man");
        contract(&mut w.f, p, w.team_a1, (2030 << 16) | 181, 7);
        squad(&mut w.f, w.team_p1, &[p]); // PSV lists him; Ajax's squad list was not read

        let c = run(&w);
        let got = c.players.iter().find(|(r, _)| r.uid == 30).unwrap().1.as_ref().unwrap();
        assert_eq!((got.team, got.club_uid), (Some(w.team_a1), Some(100)));
        assert_eq!(c.report.placed_by_squad, 0);
    }

    #[test]
    fn an_affiliated_b_club_player_is_placed_in_the_b_club_when_first_team_squad_excludes_him() {
        // Spanish B-teams (Barça Atlètic, Real Madrid Castilla) have their own club UID while
        // their players' contracts still point at the parent club's first team.
        let mut w = world();
        let player = w.player;
        let senior = w.f.add_person("player", player, 31, 160, 175, "Senior", "Star");
        let b_player = w.f.add_person("player", player, 32, 95, 130, "Atletic", "Kid");
        let expires = (2030 << 16) | 181;
        contract(&mut w.f, senior, w.team_a1, expires, 10);
        contract(&mut w.f, b_player, w.team_a1, expires, 34);
        squad(&mut w.f, w.team_a1, &[senior]);
        squad(&mut w.f, w.team_p1, &[b_player]);

        let c = run(&w);
        let got_senior = c.players.iter().find(|(r, _)| r.uid == 31).unwrap().1.as_ref().unwrap();
        let got_b = c.players.iter().find(|(r, _)| r.uid == 32).unwrap().1.as_ref().unwrap();
        assert_eq!((got_senior.team, got_senior.club_uid), (Some(w.team_a1), Some(100)));
        assert_eq!((got_b.team, got_b.club_uid), (Some(w.team_p1), Some(101)));
        assert_eq!(c.report.placed_by_squad, 1);
    }

    #[test]
    fn national_teams_come_from_their_nations_containers() {
        let mut w = world();
        let player = w.player;
        let f = &mut w.f;
        let name = |f: &Fixture, k: &str| f.layout.class_names[k].clone();
        let container_vt = f.add_class(&name(f, "national_team_container"), 0);
        let national_vt = f.add_class(&name(f, "national_team"), 0);
        let c_at = |f: &Fixture, n: &str| o(f, "national_team_container", n);

        // England's women's container (uid 9001, its own) with a senior team and an under-21 team, plus a club team
        // that is not a national team (skipped)
        let england = f.alloc(0x100);
        set_uid(f, england, 765);
        f.indirect_string(england + o(f, "nation", "name"), "England");
        f.indirect_string(england + o(f, "nation", "short_name"), "ENG");
        let container = f.add_big_object(container_vt, 0x200);
        set_uid(f, container, 9001);
        let (nation_at, women_at) = (c_at(f, "nation"), c_at(f, "is_women"));
        f.w64(container + nation_at, england);
        f.w8(container + women_at, 1);
        let senior = f.add_object(national_vt);
        let u21 = f.add_object(national_vt);
        f.w8(senior + o(f, "team", "type"), 0);
        f.w8(u21 + o(f, "team", "type"), 10);
        f.w16(senior + o(f, "team", "reputation"), 6450);
        let comp = f.alloc(0x100);
        set_uid(f, comp, 600);
        f.indirect_string(comp + o(f, "competition", "name"), "World Cup Qualifying");
        f.w64(senior + o(f, "team", "competition"), comp);
        let list = f.alloc(3 * 8);
        for (i, t) in [senior, u21, w.team_p1].into_iter().enumerate() {
            f.w64(list + i as u64 * 8, t);
        }
        let (b, e) = (c_at(f, "teams_begin"), c_at(f, "teams_end"));
        f.w64(container + b, list);
        f.w64(container + e, list + 3 * 8);

        // the senior squad: two players and something that is not one; the first is the captain
        let a = f.add_person("player", player, 50, 170, 180, "Leah", "Williamson");
        let b2 = f.add_person("player", player, 51, 160, 170, "Lucy", "Bronze");
        let not_a_player = f.alloc(0x100);
        let start = f.layout.class_offset("player").unwrap().get();
        let squad_list = f.alloc(3 * 8);
        for (i, q) in [a - start, b2 - start, not_a_player].into_iter().enumerate() {
            f.w64(squad_list + i as u64 * 8, q);
        }
        let (sb, se) = (o(f, "team", "players_begin"), o(f, "team", "players_end"));
        f.w64(senior + sb, squad_list);
        f.w64(senior + se, squad_list + 3 * 8);
        let cap = o(f, "team", "captain");
        f.w64(senior + cap, a);
        // national jobs: contracts of their own (full and basic) naming the team; one names someone not read, one a
        // club team (neither kept), and the same job twice counts once
        let staff_vt = f.layout.class_names["staff"].clone();
        let staff_vt = f.add_class(&staff_vt, f.layout.class_offset("staff").unwrap().get() as u32);
        let coach = f.add_person("staff", staff_vt, 60, 150, 160, "Sarina", "Wiegman");
        let full_vt = f.add_class(&name(f, "full_contract"), 0);
        let basic_vt = f.add_class(&name(f, "basic_contract"), 0);
        let (person_at, team_at, job_at) = (o(f, "contract", "person"), o(f, "contract", "team"), o(f, "contract", "job_type"));
        for (vt, who, team, job) in [(full_vt, coach, senior, 16u8), (full_vt, coach, senior, 16), (basic_vt, b2, u21, 2), (basic_vt, not_a_player, senior, 34), (basic_vt, coach, w.team_p1, 20)] {
            let k = f.add_object(vt);
            f.w64(k + person_at, who);
            f.w64(k + team_at, team);
            f.w8(k + job_at, job);
        }
        // a container whose nation pointer is null is dropped
        f.add_big_object(container_vt, 0x200);

        let c = run(&w);
        let r = &c.report;
        assert_eq!((r.national_containers, r.national_containers_without_nation, r.national_teams), (2, 1, 2));
        assert_eq!(r.national_problem, None);
        let s = c.national_teams.iter().find(|t| t.address == senior).unwrap();
        assert_eq!((s.nation_uid, s.is_women, s.team_type, s.reputation, s.competition_uid), (765, Some(true), 0, Some(6450), Some(600)));
        assert_eq!(s.squad, vec![50, 51]);
        assert_eq!(r.national_squad_unknown, 1);
        assert_eq!((s.captain_uid, s.vice_captain_uid), (Some(50), None));
        let y = c.national_teams.iter().find(|t| t.address == u21).unwrap();
        assert_eq!((y.team_type, y.squad.len(), y.competition_uid), (10, 0, None));
        // staff: the head coach once, a player who coaches the under-21s; the unknown person is counted, not kept
        assert_eq!(s.staff, vec![(60, 16)]);
        assert_eq!(y.staff, vec![(51, 2)]);
        assert_eq!((r.national_staff, r.national_staff_unknown), (2, 1));
        // the nation and the competition are collected; club teams and contracts are untouched
        assert!(c.nations.iter().any(|n| n.uid == 765 && n.name == "England"));
        assert!(c.competitions.iter().any(|k| k.uid == 600));
        assert_eq!(c.teams.len(), 4);
        let contract_team = |uid: u32| c.players.iter().find(|(p, _)| p.uid == uid).unwrap().1.clone();
        assert_eq!(contract_team(50), None, "a national squad is not a contract");
    }

    #[test]
    fn a_layout_without_national_team_classes_collects_none() {
        let w = world();
        let (mem, module) = w.f.build();
        let regions: Vec<Region> = mem.regions().unwrap().into_iter().filter(|r| r.is_game_data()).collect();
        let cands = collect_candidates(&mem, &regions, module.clone(), 1 << 16);
        let classes = classify(&mem, &w.f.layout, &module, &cands).unwrap().classes;
        let mut layout = w.f.layout.clone();
        for k in ["national_team", "national_team_container"] {
            layout.class_names.remove(k);
            layout.class_offsets.remove(k);
        }
        let c = collect(&mem, &layout, module, &cands, &classes).unwrap();
        assert!(c.national_teams.is_empty());
        assert_eq!(c.report.national_containers, 0);
    }

    #[test]
    fn a_layout_that_cannot_find_clubs_is_an_error() {
        let w = world();
        let (mem, module) = w.f.build();
        let regions: Vec<Region> = mem.regions().unwrap().into_iter().filter(|r| r.is_game_data()).collect();
        let cands = collect_candidates(&mem, &regions, module.clone(), 1 << 16);
        let classes = classify(&mem, &w.f.layout, &module, &cands).unwrap().classes;
        let mut layout = w.f.layout.clone();
        layout.class_names.remove("club");
        layout.class_offsets.remove("club");
        assert!(collect(&mem, &layout, module.clone(), &cands, &classes).is_err());

        let mut wrong = w.f.layout.clone();
        wrong.class_offsets.insert("club".into(), fm_layout::Offset(0x8));
        assert!(collect(&mem, &wrong, module, &cands, &classes).is_err());
    }
}
