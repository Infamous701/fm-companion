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
use crate::link::Linker;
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
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubInfo {
    pub uid: u32,
    pub name: String,
    pub short_name: Option<String>,
    /// Whether the game marks the club as a women's club; `None` when the layout has no such field.
    pub is_women: Option<bool>,
    pub address: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TeamInfo {
    /// The team object's address: unique within a scan, used as its key.
    pub address: u64,
    pub club_uid: u32,
    pub team_type: u8,
    pub reputation: Option<u16>,
    pub competition_uid: Option<u32>,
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
    pub competitions_without_name: usize,
    pub nations_without_name: usize,
}

#[derive(Debug, Clone, Default)]
pub struct Collected {
    pub players: Vec<(PlayerRecord, Option<ContractInfo>)>,
    pub staff: Vec<(StaffRecord, Option<ContractInfo>)>,
    pub nations: Vec<NationInfo>,
    pub competitions: Vec<CompetitionInfo>,
    pub clubs: Vec<ClubInfo>,
    pub teams: Vec<TeamInfo>,
    pub report: CollectReport,
}

/// Teams collected so far, and the competitions they refer to.
#[derive(Default)]
struct Teams {
    list: Vec<TeamInfo>,
    club_of: HashMap<u64, u32>,
    competitions: BTreeMap<u32, CompetitionInfo>,
}

impl Teams {
    /// Adds the team at `address` as a team of `club_uid`. `false` if it cannot be read.
    fn add(&mut self, linker: &Linker, address: u64, club_uid: u32, report: &mut CollectReport) -> bool {
        if self.club_of.contains_key(&address) {
            return true;
        }
        let t = linker.team(address);
        let Some(team_type) = t.team_type else {
            report.teams_unreadable += 1;
            return false;
        };
        let competition_uid = match t.competition {
            None => None,
            Some(c) => match (c.uid, c.name) {
                (Some(uid), Some(name)) => {
                    self.competitions.entry(uid).or_insert(CompetitionInfo { uid, name, short_name: c.short_name });
                    Some(uid)
                }
                _ => {
                    report.competitions_without_name += 1;
                    None
                }
            },
        };
        self.club_of.insert(address, club_uid);
        self.list.push(TeamInfo {
            address,
            club_uid,
            team_type,
            reputation: t.reputation,
            competition_uid,
        });
        true
    }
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
            clubs.push(ClubInfo { uid, name, short_name, is_women, address: p });
            club_teams.push((uid, teams));
        }
    }
    report.clubs_kept = clubs.len();

    let mut teams = Teams::default();
    for (club_uid, list) in &club_teams {
        for &t in list {
            if teams.add(&linker, t, *club_uid, &mut report) {
                report.teams_from_clubs += 1;
            }
        }
    }

    // ---- people
    let mut contract_of = |p: u64, report: &mut CollectReport| -> Option<ContractInfo> {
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
            Some(t) if teams.club_of.contains_key(&t) => (Some(t), Some(teams.club_of[&t])),
            Some(t) => {
                // Not in any club's vector: keep it only if its own club is one we collected.
                let resolved = linker.team(t);
                let club = resolved
                    .club
                    .filter(|c| c.class_ok != Some(false))
                    .and_then(|c| club_at.get(&c.address).copied());
                match club {
                    Some(club_uid) if resolved.class_ok != Some(false) && teams.add(&linker, t, club_uid, report) => {
                        report.teams_from_contracts += 1;
                        (Some(t), Some(club_uid))
                    }
                    _ => {
                        report.contracts_unlinked += 1;
                        (None, None)
                    }
                }
            }
        };
        Some(ContractInfo {
            team,
            club_uid,
            weekly_wage: f.weekly_wage,
            job_type: f.job_type,
            expires: f.expires.filter(|d| d.year >= FIRST_REAL_EXPIRY_YEAR),
            squad_number: (f.squad_number != NO_SQUAD_NUMBER).then_some(f.squad_number),
            flags: f.flags,
        })
    };

    let mut seen = HashSet::new();
    let mut players = Vec::new();
    let player_refs = find_players(mem, layout, cands, classes)?;
    report.players_found = player_refs.len();
    for r in &player_refs {
        match decode_player(mem, layout, r) {
            Ok(rec) => {
                seen.insert(rec.uid);
                let c = contract_of(r.p, &mut report);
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
                let c = contract_of(r.p, &mut report);
                staff.push((rec, c));
            }
            Err(_) => report.decode_failed += 1,
        }
    }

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

    Ok(Collected {
        players,
        staff,
        nations: nations.into_values().collect(),
        competitions: teams.competitions.into_values().collect(),
        clubs,
        teams: teams.list,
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
        extra_team: u64,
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

        World { f, team_a1, extra_team }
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
        assert_eq!(c.competitions, vec![CompetitionInfo { uid: 500, name: "Eredivisie".into(), short_name: None }]);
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
