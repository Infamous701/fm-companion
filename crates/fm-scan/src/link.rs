//! Follows the pointer chain from a person to their club and division (build step 6):
//! person -> contract -> team -> club, and team -> competition.
//!
//! Every pointer is checked before it is trusted: a team or club pointer must lead to an object
//! whose RTTI class is the layout's `team` or `club` class (when the layout names them). A wrong
//! offset, a stale pointer or a freed object fails that check instead of producing a bad name.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;

use fm_layout::{Layout, LayoutError};
use fm_memory::{MemError, ProcessMemory};

use crate::decode::{DecodeError, FmDate};
use crate::rtti::{class_of, ClassInfo, RttiAbi};
use crate::strings;

const NAME_MAX: usize = 256;

fn mem_err(what: &'static str, addr: u64) -> impl Fn(MemError) -> DecodeError {
    move |source| DecodeError::Mem { what, addr, source }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contract {
    pub address: u64,
    /// As stored. The design doc says whole pounds, which is not verified.
    pub weekly_wage: u32,
    /// Raw job type byte; its meanings are not mapped yet.
    pub job_type: u8,
    pub expires: Option<FmDate>,
    pub squad_number: u8,
    /// Names of the status flags that are set, in bit order.
    pub flags: Vec<String>,
    pub team: Option<Team>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Team {
    pub address: u64,
    /// `Some(false)`: the pointer does not lead to an object of the layout's team class.
    /// `None`: the layout names no team class, so it was not checked.
    pub class_ok: Option<bool>,
    pub team_type: Option<u8>,
    pub reputation: Option<u16>,
    pub club: Option<Club>,
    pub competition: Option<Competition>,
}

/// A contract's own fields, with its team as an address (not followed).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractFields {
    pub address: u64,
    pub weekly_wage: u32,
    pub job_type: u8,
    pub expires: Option<FmDate>,
    pub squad_number: u8,
    pub flags: Vec<String>,
    pub team: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Club {
    pub address: u64,
    pub uid: Option<u32>,
    pub class_ok: Option<bool>,
    pub name: Option<String>,
    pub short_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Competition {
    pub address: u64,
    pub uid: Option<u32>,
    pub name: Option<String>,
    pub short_name: Option<String>,
    /// The competition's reputation (0-10,000), if the layout has `competition.reputation`.
    pub reputation: Option<u16>,
}

/// How far a person's chain resolves, from the cheap pass (no strings read).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum LinkStatus {
    Complete,
    NoContract,
    /// The contract has no team pointer.
    NoTeam,
    TeamNotTeam,
    NoClub,
    ClubNotClub,
    NoCompetition,
    Unreadable,
}

impl LinkStatus {
    pub fn describe(self) -> &'static str {
        match self {
            LinkStatus::Complete => "contract, team, club and competition all resolve",
            LinkStatus::NoContract => "no contract (null pointer)",
            LinkStatus::NoTeam => "contract has no team",
            LinkStatus::TeamNotTeam => "team pointer is not a TEAM object",
            LinkStatus::NoClub => "team has no club",
            LinkStatus::ClubNotClub => "club pointer is not a CLUB object",
            LinkStatus::NoCompetition => "team has no competition",
            LinkStatus::Unreadable => "a pointer in the chain is unreadable",
        }
    }
}

struct Offsets {
    person_contract: u64,
    contract_team: u64,
    wage: u64,
    job_type: u64,
    expires: u64,
    flags: u64,
    flag_bits: Vec<(u8, String)>,
    squad: u64,
    team_type: u64,
    team_club: u64,
    team_competition: u64,
    team_reputation: u64,
    club_name: u64,
    club_short: u64,
    comp_name: u64,
    comp_short: u64,
    comp_reputation: Option<u64>,
    uid: u64,
}

pub struct Linker<'a> {
    mem: &'a dyn ProcessMemory,
    layout: &'a Layout,
    module: Range<u64>,
    abi: RttiAbi,
    text: u64,
    o: Offsets,
    classes: RefCell<HashMap<u64, Option<ClassInfo>>>,
}

impl<'a> Linker<'a> {
    pub fn new(
        mem: &'a dyn ProcessMemory,
        layout: &'a Layout,
        module: Range<u64>,
    ) -> Result<Linker<'a>, LayoutError> {
        let f = |s: &str, n: &str| -> Result<u64, LayoutError> { Ok(layout.field(s, n)?.offset.get()) };
        let status = layout.field("contract", "status_flags")?;
        let mut flag_bits: Vec<(u8, String)> = status
            .bits
            .iter()
            .flatten()
            .map(|(name, bit)| (*bit, name.clone()))
            .collect();
        flag_bits.sort();
        let o = Offsets {
            person_contract: f("person", "contract")?,
            contract_team: f("contract", "team")?,
            wage: f("contract", "weekly_wage")?,
            job_type: f("contract", "job_type")?,
            expires: f("contract", "expires_on")?,
            flags: status.offset.get(),
            flag_bits,
            squad: f("contract", "squad_number")?,
            team_type: f("team", "type")?,
            team_club: f("team", "club")?,
            team_competition: f("team", "competition")?,
            team_reputation: f("team", "reputation")?,
            club_name: f("club", "name")?,
            club_short: f("club", "short_name")?,
            comp_name: f("competition", "name")?,
            comp_short: f("competition", "short_name")?,
            comp_reputation: layout.field("competition", "reputation").ok().map(|x| x.offset.get()),
            uid: f("object", "unique_id")?,
        };
        Ok(Linker {
            mem,
            layout,
            module,
            abi: RttiAbi::from_layout(layout)?,
            text: layout.abi("string_text")?.get(),
            o,
            classes: RefCell::new(HashMap::new()),
        })
    }

    /// Does `addr` hold an object of the layout's class for `kind`? `None` if the layout names no
    /// class for it. An unreadable object is `Some(false)`.
    fn is_kind(&self, addr: u64, kind: &str) -> Option<bool> {
        let name = self.layout.class_names.get(kind)?;
        let want_offset = self.layout.class_offsets.get(kind).map(|o| o.get());
        let Ok(vtable) = self.mem.read_u64(addr) else {
            return Some(false);
        };
        let info = self
            .classes
            .borrow_mut()
            .entry(vtable)
            .or_insert_with(|| class_of(self.mem, &self.module, &self.abi, vtable))
            .clone();
        Some(match info {
            Some(c) => &c.type_name == name && want_offset.is_none_or(|w| u64::from(c.class_offset) == w),
            None => false,
        })
    }

    fn ptr(&self, addr: u64) -> Option<u64> {
        self.mem.read_u64(addr).ok()
    }

    /// Walks the chain without reading any strings. Fast enough to run over every person.
    pub fn check(&self, person: u64) -> LinkStatus {
        let Some(contract) = self.ptr(person + self.o.person_contract) else {
            return LinkStatus::Unreadable;
        };
        if contract == 0 {
            return LinkStatus::NoContract;
        }
        let Some(team) = self.ptr(contract + self.o.contract_team) else {
            return LinkStatus::Unreadable;
        };
        if team == 0 {
            return LinkStatus::NoTeam;
        }
        if self.is_kind(team, "team") == Some(false) {
            return LinkStatus::TeamNotTeam;
        }
        let Some(club) = self.ptr(team + self.o.team_club) else {
            return LinkStatus::Unreadable;
        };
        if club == 0 {
            return LinkStatus::NoClub;
        }
        if self.is_kind(club, "club") == Some(false) {
            return LinkStatus::ClubNotClub;
        }
        match self.ptr(team + self.o.team_competition) {
            None => LinkStatus::Unreadable,
            Some(0) => LinkStatus::NoCompetition,
            Some(_) => LinkStatus::Complete,
        }
    }

    /// Reads the person's contract and follows it to team, club and competition. `Ok(None)` when
    /// the person has no contract. Failing to read the contract itself is an error; failing to
    /// read something beyond it leaves that part `None`.
    pub fn contract(&self, person: u64) -> Result<Option<Contract>, DecodeError> {
        let Some(f) = self.contract_fields(person)? else {
            return Ok(None);
        };
        Ok(Some(Contract {
            address: f.address,
            weekly_wage: f.weekly_wage,
            job_type: f.job_type,
            expires: f.expires,
            squad_number: f.squad_number,
            flags: f.flags,
            team: f.team.map(|t| self.team(t)),
        }))
    }

    /// The contract's own fields and its team's address, without following the team (no strings
    /// read). For a full scan, where each team is resolved once.
    pub fn contract_fields(&self, person: u64) -> Result<Option<ContractFields>, DecodeError> {
        let at = person + self.o.person_contract;
        let address = self.mem.read_u64(at).map_err(mem_err("contract pointer", at))?;
        if address == 0 {
            return Ok(None);
        }
        self.contract_at(address).map(Some)
    }

    /// The fields of the contract object at `address` (any contract class: club, national or loan).
    pub fn contract_at(&self, address: u64) -> Result<ContractFields, DecodeError> {
        let u32_at = |what, off: u64| self.mem.read_u32(address + off).map_err(mem_err(what, address + off));
        let u8_at = |what, off: u64| self.mem.read_u8(address + off).map_err(mem_err(what, address + off));

        let weekly_wage = u32_at("weekly wage", self.o.wage)?;
        let job_type = u8_at("job type", self.o.job_type)?;
        let expires = FmDate::decode(u32_at("contract expiry", self.o.expires)?);
        let flag_byte = u8_at("status flags", self.o.flags)?;
        let squad_number = u8_at("squad number", self.o.squad)?;
        let flags = self
            .o
            .flag_bits
            .iter()
            .filter(|(bit, _)| flag_byte & (1 << bit) != 0)
            .map(|(_, name)| name.clone())
            .collect();
        let team = self.ptr(address + self.o.contract_team).filter(|&t| t != 0);

        Ok(ContractFields {
            address,
            weekly_wage,
            job_type,
            expires,
            squad_number,
            flags,
            team,
        })
    }

    fn string(&self, obj: u64, off: u64) -> Option<String> {
        strings::indirect(self.mem, obj + off, self.text, NAME_MAX)
    }

    /// The object's unique id (`object.unique_id`), if it is readable and plausible.
    pub fn uid(&self, obj: u64) -> Option<u32> {
        self.mem
            .read_u32(obj + self.o.uid)
            .ok()
            .filter(|&u| u != 0 && u != u32::MAX)
    }

    /// Reads a team and follows it to its club and competition.
    pub fn team(&self, address: u64) -> Team {
        let club = self.ptr(address + self.o.team_club).filter(|&c| c != 0).map(|c| Club {
            address: c,
            uid: self.uid(c),
            class_ok: self.is_kind(c, "club"),
            name: self.string(c, self.o.club_name),
            short_name: self.string(c, self.o.club_short),
        });
        let competition = self
            .ptr(address + self.o.team_competition)
            .filter(|&c| c != 0)
            .map(|c| Competition {
                address: c,
                uid: self.uid(c),
                name: self.string(c, self.o.comp_name),
                short_name: self.string(c, self.o.comp_short),
                reputation: self.o.comp_reputation.and_then(|o| self.mem.read_u16(c + o).ok()).filter(|&r| r <= 10_000),
            });
        Team {
            address,
            class_ok: self.is_kind(address, "team"),
            team_type: self.mem.read_u8(address + self.o.team_type).ok(),
            reputation: self.mem.read_u16(address + self.o.team_reputation).ok(),
            club,
            competition,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fixture::Fixture;

    struct World {
        f: Fixture,
        person: u64,
        contract: u64,
        team: u64,
        club: u64,
        other: u64,
    }

    fn off(f: &Fixture, s: &str, n: &str) -> u64 {
        f.layout.field(s, n).unwrap().offset.get()
    }

    /// A person with a full chain: contract -> team -> club ("Ajax"), team -> competition.
    fn world() -> World {
        let mut f = Fixture::new();
        let kind_off = |f: &Fixture, k: &str| f.layout.class_offset(k).unwrap().get() as u32;
        let name = |f: &Fixture, k: &str| f.layout.class_names[k].clone();
        let player = f.add_class(&name(&f, "player"), kind_off(&f, "player"));
        let staff = f.add_class(&name(&f, "staff"), kind_off(&f, "staff"));
        let club_vt = f.add_class(&name(&f, "club"), kind_off(&f, "club"));
        let team_vt = f.add_class(&name(&f, "team"), kind_off(&f, "team"));

        let person = f.add_person("player", player, 1, 100, 120, "Ada", "Byron");
        let other = f.add_person("staff", staff, 2, 90, 90, "Grace", "Hopper");
        let club = f.add_club(club_vt, team_vt, "Ajax", 1);
        let vec = f.mem_u64(club + off(&f, "club", "teams_begin"));
        let team = f.mem_u64(vec);

        let comp = f.alloc(0x100);
        f.indirect_string(comp + off(&f, "competition", "name"), "Eredivisie");
        f.indirect_string(comp + off(&f, "competition", "short_name"), "ERE");
        f.w64(team + off(&f, "team", "competition"), comp);
        f.w8(team + off(&f, "team", "type"), 1);
        f.w16(team + off(&f, "team", "reputation"), 7000);

        let contract = f.alloc(0x100);
        f.w64(contract + off(&f, "contract", "team"), team);
        f.w32(contract + off(&f, "contract", "weekly_wage"), 12_345);
        f.w8(contract + off(&f, "contract", "job_type"), 3);
        f.w32(contract + off(&f, "contract", "expires_on"), (2028 << 16) | 181);
        f.w8(contract + off(&f, "contract", "status_flags"), 0b0010_0001); // bits 0 and 5
        f.w8(contract + off(&f, "contract", "squad_number"), 7);
        f.w64(person + off(&f, "person", "contract"), contract);

        World { f, person, contract, team, club, other }
    }

    #[test]
    fn follows_the_whole_chain() {
        let w = world();
        let (mem, module) = w.f.build();
        let l = Linker::new(&mem, &w.f.layout, module).unwrap();

        assert_eq!(l.check(w.person), LinkStatus::Complete);
        let c = l.contract(w.person).unwrap().unwrap();
        assert_eq!(c.address, w.contract);
        assert_eq!((c.weekly_wage, c.job_type, c.squad_number), (12_345, 3, 7));
        assert_eq!(c.expires.unwrap().iso().as_deref(), Some("2028-06-29"));
        assert_eq!(c.flags, vec!["transfer_listed", "release_clause_set"]);

        let t = c.team.unwrap();
        assert_eq!(t.address, w.team);
        assert_eq!(t.class_ok, Some(true));
        assert_eq!((t.team_type, t.reputation), (Some(1), Some(7000)));
        let club = t.club.unwrap();
        assert_eq!(club.address, w.club);
        assert_eq!(club.class_ok, Some(true));
        assert_eq!(club.name.as_deref(), Some("Ajax"));
        let comp = t.competition.unwrap();
        assert_eq!(comp.name.as_deref(), Some("Eredivisie"));
        assert_eq!(comp.short_name.as_deref(), Some("ERE"));
    }

    #[test]
    fn no_contract() {
        let mut w = world();
        let at = w.person + off(&w.f, "person", "contract");
        w.f.w64(at, 0);
        let (mem, module) = w.f.build();
        let l = Linker::new(&mem, &w.f.layout, module).unwrap();
        assert_eq!(l.check(w.person), LinkStatus::NoContract);
        assert_eq!(l.contract(w.person).unwrap(), None);
    }

    #[test]
    fn team_pointer_to_the_wrong_class_is_caught() {
        let mut w = world();
        // Point the contract's team at a staff object instead of a team.
        let at = w.contract + off(&w.f, "contract", "team");
        w.f.w64(at, w.other);
        let (mem, module) = w.f.build();
        let l = Linker::new(&mem, &w.f.layout, module).unwrap();
        assert_eq!(l.check(w.person), LinkStatus::TeamNotTeam);
        let t = l.contract(w.person).unwrap().unwrap().team.unwrap();
        assert_eq!(t.class_ok, Some(false));
    }

    #[test]
    fn club_pointer_to_the_wrong_class_is_caught() {
        let mut w = world();
        let at = w.team + off(&w.f, "team", "club");
        w.f.w64(at, w.other);
        let (mem, module) = w.f.build();
        let l = Linker::new(&mem, &w.f.layout, module).unwrap();
        assert_eq!(l.check(w.person), LinkStatus::ClubNotClub);
        let club = l.contract(w.person).unwrap().unwrap().team.unwrap().club.unwrap();
        assert_eq!(club.class_ok, Some(false));
    }

    #[test]
    fn missing_links_are_reported() {
        let mut w = world();
        let club_at = w.team + off(&w.f, "team", "club");
        w.f.w64(club_at, 0);
        {
            let (mem, module) = w.f.build();
            let l = Linker::new(&mem, &w.f.layout, module).unwrap();
            assert_eq!(l.check(w.person), LinkStatus::NoClub);
            assert!(l.contract(w.person).unwrap().unwrap().team.unwrap().club.is_none());
        }
        let mut w = world();
        let comp_at = w.team + off(&w.f, "team", "competition");
        w.f.w64(comp_at, 0);
        let (mem, module) = w.f.build();
        let l = Linker::new(&mem, &w.f.layout, module).unwrap();
        assert_eq!(l.check(w.person), LinkStatus::NoCompetition);

        let mut w = world();
        let team_at = w.contract + off(&w.f, "contract", "team");
        w.f.w64(team_at, 0);
        let (mem, module) = w.f.build();
        let l = Linker::new(&mem, &w.f.layout, module).unwrap();
        assert_eq!(l.check(w.person), LinkStatus::NoTeam);
        assert!(l.contract(w.person).unwrap().unwrap().team.is_none());
    }

    #[test]
    fn unreadable_pointers() {
        let mut w = world();
        let at = w.person + off(&w.f, "person", "contract");
        w.f.w64(at, 0x1234_5678); // not mapped
        let (mem, module) = w.f.build();
        let l = Linker::new(&mem, &w.f.layout, module).unwrap();
        assert_eq!(l.check(w.person), LinkStatus::Unreadable);
        assert!(matches!(l.contract(w.person), Err(DecodeError::Mem { .. })));
    }

    #[test]
    fn without_class_names_nothing_is_class_checked() {
        let mut w = world();
        let at = w.contract + off(&w.f, "contract", "team");
        w.f.w64(at, w.other); // wrong class, but the layout can't tell
        let mut layout = w.f.layout.clone();
        layout.class_names.clear();
        let (mem, module) = w.f.build();
        let l = Linker::new(&mem, &layout, module).unwrap();
        assert_ne!(l.check(w.person), LinkStatus::TeamNotTeam);
        assert_eq!(l.contract(w.person).unwrap().unwrap().team.unwrap().class_ok, None);
    }
}
