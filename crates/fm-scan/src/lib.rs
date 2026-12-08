//! Finds game objects in process memory and decodes them through a layout.
//!
//! Recognition (build step 4):
//! 1. [`collect_candidates`]: every 8-byte-aligned heap word that points into the game module.
//!    The word's own address is the object slot `p`; its value is a candidate vtable.
//! 2. [`rtti::class_of`]: a candidate is a real vtable only if the pointer before it leads to a
//!    valid MSVC RTTI Complete Object Locator. That gives the class offset (distance from `p` to
//!    the start of the complete object) and the mangled type name.
//! 3. [`recognise`]: each kind is matched by the layout's RTTI type name (`class_names`), and
//!    its class offset picks which part of the object to read; a mismatch is reported, never
//!    guessed. Layouts without names fall back to class offsets alone. People are gated on UID
//!    and CA/PA, clubs on shape (team vector and name); teams come from club vectors.

pub mod candidates;
pub mod clock;
pub mod collect;
pub mod comp_stats;
pub mod decode;
pub mod link;
pub mod recognise;
pub mod rtti;
pub mod save_name;
pub mod season_stats;
pub mod singleton;
pub mod stat_detail;
pub mod staff;
pub mod strings;
pub mod tactic;

pub use candidates::{collect_candidates, Candidates};
pub use decode::{
    decode_player, find_players, is_female, read_names, Attribute, BirthDate, DecodeError, FmDate, Names,
    PersonRef, PlayerRecord, PlayerRef,
};
pub use staff::{decode_staff, find_staff, preferred_job, StaffRecord, StaffRef};
pub use clock::{read_clock, GameClock};
pub use save_name::{read_save_name, SaveName};
pub use comp_stats::{read_comp_stats, CompPlayerRecord, CompSeason, CompStats, CompStatsFields, MemoryCompStats};
pub use season_stats::{read_stats_index, RecordFields, SeasonRecord, StatsFile, StatsIndex};
pub use stat_detail::{add_detail, Detail, DetailFields, DETAIL_LEN, DETAIL_STATS};
pub use tactic::{read_memory_tactics, MemoryTactic, MemoryTactics};
pub use collect::{
    collect, ClubInfo, CollectReport, Collected, CompetitionInfo, ContractInfo, NationInfo, NationalTeamInfo, TeamInfo,
};
pub use link::{Club, Competition, Contract, ContractFields, LinkStatus, Linker, Team};
pub use recognise::{
    classify, recognise, ClassCount, Classified, ClubReport, Method, PeopleReport, Report, Sample,
};
pub use rtti::{class_of, ClassInfo, RttiAbi};

#[cfg(test)]
mod fixture;
