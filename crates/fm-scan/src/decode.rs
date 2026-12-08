//! Decodes player records through the layout.
//!
//! Two stages, so a full scan stays fast: [`find_players`] makes one cheap pass (UID and CA/PA)
//! over every recognised player object, and [`decode_player`] then reads the whole record for the
//! ones you ask for. Person fields are read at `p + offset`; player-block fields at
//! `(p - class_offset) + offset`, where `p` is the slot of the person vtable (see `rtti`).
//!
//! Field *semantics* live here (a date is year in the high 16 bits and day-of-year in the low 9;
//! an attribute is stored on a 0-100 scale and shown as that divided by five), but every
//! *position* comes from the layout.

use std::collections::HashSet;

use fm_layout::{FieldType, Keys, Layout, LayoutError, Offset};
use fm_memory::{MemError, ProcessMemory};

use crate::candidates::Candidates;
use crate::recognise::{check_person, select, ClassCount};
use crate::strings;

const NAME_MAX: usize = 256;
const NATION_MAX: usize = 128;
const INJURY_NAME_MAX: usize = 128;
/// More injury records than any player has at once: a longer list is a misread and is skipped.
const INJURIES_MAX: u64 = 16;
/// `fm_date`: year in the upper 16 bits, day of the year (1..=366) in the low 9 bits.
const DATE_YEAR_SHIFT: u32 = 16;
const DATE_DAY_MASK: u32 = 0x1FF;
const DATE_YEARS: std::ops::RangeInclusive<u32> = 1900..=2100;
/// `u8_block_x5`: stored on a 0-100 scale; the displayed 1-20 value is the byte divided by 5,
/// rounded. Stored bytes are not always multiples of five (Mbappé's crossing is stored as 74
/// and shows as 15).
const X5: u32 = 5;
const ATTRIBUTE_MAX: u32 = 20;
/// Heights outside this range are treated as unknown (centimetres).
const HEIGHT_CM: std::ops::RangeInclusive<u16> = 140..=220;
/// Kinds that carry a player block, in the order they are searched.
const PLAYER_KINDS: [&str; 2] = ["player", "player_staff"];

#[derive(Debug, thiserror::Error)]
pub enum DecodeError {
    #[error(transparent)]
    Layout(#[from] LayoutError),
    #[error("reading {what} at 0x{addr:X}: {source}")]
    Mem {
        what: &'static str,
        addr: u64,
        source: MemError,
    },
}

pub(crate) fn mem_err(what: &'static str, addr: u64) -> impl Fn(MemError) -> DecodeError {
    move |source| DecodeError::Mem { what, addr, source }
}

/// A person object found by the cheap pass (UID and CA/PA only): a player or a member of staff.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonRef {
    /// `player` or `player_staff` (a player who is also staff) for players; `staff` or
    /// `human_manager` for staff.
    pub kind: &'static str,
    /// Slot of the person vtable.
    pub p: u64,
    pub class_offset: u64,
    pub uid: u32,
    pub ca: u16,
    pub pa: u16,
}

/// A player found by [`find_players`].
pub type PlayerRef = PersonRef;

/// Finds every recognised player object with a plausible UID and CA/PA, one per UID, by UID.
pub fn find_players(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    cands: &Candidates,
    classes: &[ClassCount],
) -> Result<Vec<PlayerRef>, LayoutError> {
    let uid_off = layout.field("object", "unique_id")?.offset.get();
    let ca_off = layout.field("player", "current_ability")?.offset.get();
    let pa_off = layout.field("player", "potential_ability")?.offset.get();

    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for kind in PLAYER_KINDS {
        let Some(sel) = select(layout, classes, kind) else {
            continue;
        };
        for class in sel.classes {
            let class_offset = u64::from(class.info.class_offset);
            for &p in &cands.by_target[&class.info.vtable] {
                if let Some((uid, ca, pa)) = check_person(mem, p, class_offset, uid_off, ca_off, pa_off) {
                    if seen.insert(uid) {
                        out.push(PlayerRef { kind, p, class_offset, uid, ca, pa });
                    }
                }
            }
        }
    }
    out.sort_by_key(|r| r.uid);
    Ok(out)
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Names {
    pub first: Option<String>,
    pub last: Option<String>,
    pub common: Option<String>,
}

impl Names {
    /// The common name if there is one, otherwise first and last joined.
    pub fn display(&self) -> Option<String> {
        if let Some(c) = &self.common {
            return Some(c.clone());
        }
        let parts: Vec<&str> = [&self.first, &self.last]
            .into_iter()
            .filter_map(|n| n.as_deref())
            .collect();
        (!parts.is_empty()).then(|| parts.join(" "))
    }
}

/// The female bit of `person.gender_flags`, from the layout's `female_bit` property.
fn female_mask(layout: &Layout) -> Result<u8, LayoutError> {
    let bad = || LayoutError::Invalid {
        id: layout.id.clone(),
        at: "person.gender_flags".into(),
        msg: "female_bit must be a hex mask that fits in a byte, like \"0x10\"".into(),
    };
    layout
        .field("person", "gender_flags")?
        .extra
        .get("female_bit")
        .and_then(|v| v.as_str())
        .and_then(Offset::parse)
        .and_then(|m| u8::try_from(m.get()).ok())
        .filter(|&m| m != 0)
        .ok_or_else(bad)
}

/// Whether the person at `p` is female (the female bit of the person's gender flags).
pub fn is_female(mem: &dyn ProcessMemory, layout: &Layout, p: u64) -> Result<bool, DecodeError> {
    let mask = female_mask(layout)?;
    let at = p + layout.field("person", "gender_flags")?.offset.get();
    let flags = mem.read_u8(at).map_err(mem_err("gender flags", at))?;
    Ok(flags & mask != 0)
}

/// Reads the three name fields of the person at `p`. Unreadable names are `None`.
pub fn read_names(mem: &dyn ProcessMemory, layout: &Layout, p: u64) -> Result<Names, LayoutError> {
    let text = layout.abi("string_text")?.get();
    let at = |field: &str| -> Result<Option<String>, LayoutError> {
        let off = layout.field("person", field)?.offset.get();
        Ok(strings::nested(mem, p + off, text, NAME_MAX))
    };
    Ok(Names {
        first: at("first_name")?,
        last: at("last_name")?,
        common: at("common_name")?,
    })
}

/// Condition and match sharpness are stored 0-10000 (100.00%).
const FITNESS_MAX: u16 = 10_000;

/// A game date (`fm_date`): a year and a day of that year.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FmDate {
    pub year: u16,
    pub day_of_year: u16,
}

/// One injury a player has now (layout `player.injuries` -> `injury_list` -> `injury`, named by `injury_type`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Injury {
    /// The game's short name, e.g. "ruptured Achilles tendon".
    pub name: String,
    /// The day it happened.
    pub start: Option<FmDate>,
    /// Days from `start` until he returns from injury (back in training, not yet fully fit).
    pub days_to_return: u16,
    /// Days from `start` until he is fully fit (the game's Returning estimate is around this).
    pub days_out: u16,
    /// The game's treatment code: 1 Physio, 2 Specialist; other values are seen and not named.
    pub treatment: u8,
}

/// Birth dates are plain game dates.
pub type BirthDate = FmDate;

impl FmDate {
    /// `None` when the year or day is outside what the game can produce.
    pub fn decode(raw: u32) -> Option<FmDate> {
        let year = raw >> DATE_YEAR_SHIFT;
        let day = raw & DATE_DAY_MASK;
        (DATE_YEARS.contains(&year) && (1..=366).contains(&day)).then_some(FmDate {
            year: year as u16,
            day_of_year: day as u16,
        })
    }

    /// `yyyy-mm-dd`, or `None` for day 366 of a non-leap year.
    pub fn iso(&self) -> Option<String> {
        let y = u32::from(self.year);
        let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
        let months = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        let mut left = u32::from(self.day_of_year);
        for (i, days) in months.iter().enumerate() {
            if left <= *days {
                return Some(format!("{y:04}-{:02}-{left:02}", i + 1));
            }
            left -= days;
        }
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub name: String,
    /// The byte as stored, on a 0-100 scale (not always a multiple of five).
    pub raw: u8,
    /// Displayed value: raw / 5 rounded half up, at most 20.
    pub value: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerRecord {
    pub uid: u32,
    pub short_id: Option<u32>,
    pub kind: &'static str,
    pub address: u64,
    pub names: Names,
    /// Common name if present, else first and last name.
    pub name: String,
    pub is_female: bool,
    /// Country name, e.g. "France".
    pub nation: Option<String>,
    /// Short code of the nation, e.g. "FRA".
    pub nation_code: Option<String>,
    /// The nation object's unique id.
    pub nation_uid: Option<u32>,
    pub birth: Option<BirthDate>,
    pub ca: u16,
    pub pa: u16,
    pub height_cm: Option<u16>,
    pub home_reputation: u16,
    pub current_reputation: u16,
    pub world_reputation: u16,
    /// Hidden personality as stored (1-20), in the layout's order.
    pub personality: Vec<(String, u8)>,
    /// Full internationals played and goals scored in them; `None` when the layout has no such field.
    pub intl_caps: Option<u16>,
    pub intl_goals: Option<u16>,
    pub youth_caps: Option<u8>,
    pub youth_goals: Option<u8>,
    /// Traits (preferred moves) set in the layout's `person.traits` flag word: `(bit, key)`, in bit order.
    pub traits: Vec<(u8, String)>,
    /// The injuries he has now, in the game's order; empty when he is fit (or the layout has no injury fields).
    pub injuries: Vec<Injury>,
    /// His row in the season statistics index (`player.stats_row`); `None` when the layout has no such field or it
    /// cannot be read.
    pub stats_row: Option<u32>,
    /// Condition, 0-10000 (FM shows it as a percentage; `player.condition`). `None` when the layout has no such field,
    /// it cannot be read or is out of range.
    pub condition: Option<u16>,
    /// Match sharpness, 0-10000 (`player.match_sharpness`); `None` as for `condition`.
    pub match_sharpness: Option<u16>,
    /// Unverified (layout says so): the field map's "Guide Value", whole pounds. Looks like the
    /// player's value (Mbappé £161.6M). `None` when the game stores its "not set" marker or the
    /// layout's not-for-sale marker.
    pub guide_value: Option<u32>,
    /// The guide value holds the layout's `not_for_sale_value` (FM shows "Not For Sale").
    pub not_for_sale: bool,
    /// Unverified: the field map's "Transfer Value". All-ones ("not set") for nearly every player
    /// in FM27; `None` then.
    pub transfer_value: Option<u32>,
    /// Unverified (layout says so).
    pub morale: Option<u8>,
    /// Position ratings as stored, in layout order (all 15 positions).
    pub positions: Vec<(String, u8)>,
    /// Attributes in memory order.
    pub attributes: Vec<Attribute>,
}

/// Displayed attribute value from a stored byte: `raw / 5` rounded half up, capped at 20.
fn attribute_value(raw: u8) -> u8 {
    ((u32::from(raw) * 2 + X5) / (X5 * 2)).min(ATTRIBUTE_MAX) as u8
}

/// The fields every person has, read at `p + offset` (players and staff alike).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PersonCommon {
    pub short_id: Option<u32>,
    pub names: Names,
    pub name: String,
    pub is_female: bool,
    pub nation: Option<String>,
    pub nation_code: Option<String>,
    pub nation_uid: Option<u32>,
    pub birth: Option<BirthDate>,
    pub personality: Vec<(String, u8)>,
    pub intl_caps: Option<u16>,
    pub intl_goals: Option<u16>,
    pub youth_caps: Option<u8>,
    pub youth_goals: Option<u8>,
}

pub(crate) fn read_person(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    p: u64,
    uid: u32,
) -> Result<PersonCommon, DecodeError> {
    let off = |section: &str, name: &str| -> Result<u64, LayoutError> {
        Ok(layout.field(section, name)?.offset.get())
    };
    let short_id = layout
        .field("object", "short_id")
        .ok()
        .and_then(|f| mem.read_u32(p + f.offset.get()).ok())
        .filter(|&v| v != 0 && v != u32::MAX);
    let names = read_names(mem, layout, p)?;
    let name = names.display().unwrap_or_else(|| format!("(uid {uid})"));
    let female = is_female(mem, layout, p)?;

    // Nation: pointer to a nation object with a name, a short code and a unique id.
    let text = layout.abi("string_text")?.get();
    let nation_obj = mem.read_u64(p + off("person", "nation")?).ok().filter(|&n| n != 0);
    let nation_string = |field: &str| -> Result<Option<String>, LayoutError> {
        let o = off("nation", field)?;
        Ok(nation_obj.and_then(|n| strings::indirect(mem, n + o, text, NATION_MAX)))
    };
    let nation = nation_string("name")?;
    let nation_code = nation_string("short_name")?;
    let uid_off = off("object", "unique_id")?;
    let nation_uid = nation_obj
        .and_then(|n| mem.read_u32(n + uid_off).ok())
        .filter(|&u| u != 0 && u != u32::MAX);

    let birth_at = p + off("person", "birth_date")?;
    let birth = BirthDate::decode(mem.read_u32(birth_at).map_err(mem_err("birth date", birth_at))?);

    // Hidden personality: one byte per name in the layout's list. Unreadable is empty, not fatal.
    let personality = match &layout.field("person", "personality")?.keys {
        Some(Keys::List(keys)) => {
            let at = p + off("person", "personality")?;
            mem.read_vec(at, keys.len())
                .map(|bytes| keys.iter().cloned().zip(bytes).collect())
                .unwrap_or_default()
        }
        _ => Vec::new(),
    };

    // International caps and goals: optional (older layouts have no offsets); unreadable is `None`.
    let u16_opt = |name: &str| -> Option<u16> {
        let f = layout.field("person", name).ok()?;
        mem.read_u16(p + f.offset.get()).ok()
    };
    let intl_caps = u16_opt("intl_caps");
    let intl_goals = u16_opt("intl_goals");
    let u8_opt = |name: &str| -> Option<u8> {
        let f = layout.field("person", name).ok()?;
        mem.read_u8(p + f.offset.get()).ok()
    };
    let youth_caps = u8_opt("youth_caps");
    let youth_goals = u8_opt("youth_goals");

    Ok(PersonCommon {
        short_id,
        names,
        name,
        is_female: female,
        nation,
        nation_code,
        nation_uid,
        birth,
        personality,
        intl_caps,
        intl_goals,
        youth_caps,
        youth_goals,
    })
}

/// Reads a `u8_block_x5` or `u8_map` field of the object at `block`, in memory order, as
/// `(key offset, attribute)`. A `u8_block_x5` byte is shown divided by five (rounded); a `u8_map`
/// byte is shown as stored. Any other type, or an empty key map, reads nothing.
pub(crate) fn read_attributes(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    block: u64,
    section: &str,
    field: &str,
) -> Result<Vec<(u64, Attribute)>, DecodeError> {
    let f = layout.field(section, field)?;
    let scaled = match f.ty {
        FieldType::U8BlockX5 => true,
        FieldType::U8Map => false,
        _ => return Ok(Vec::new()),
    };
    let Some(Keys::Map(keys)) = &f.keys else {
        return Ok(Vec::new());
    };
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let base = block + f.offset.get();
    let span = keys.values().map(|o| o.get()).max().unwrap_or(0) as usize + 1;
    let bytes = mem.read_vec(base, span).map_err(mem_err("attributes", base))?;
    let mut list: Vec<(u64, &String)> = keys.iter().map(|(n, o)| (o.get(), n)).collect();
    list.sort();
    Ok(list
        .into_iter()
        .map(|(o, name)| {
            let raw = bytes[o as usize];
            let value = if scaled { attribute_value(raw) } else { raw };
            (o, Attribute { name: name.clone(), raw, value })
        })
        .collect())
}

/// The traits (preferred moves) set in the person's `person.traits` flag word, as `(bit, key)` in bit order.
/// Only bits the layout names are read. No field in the layout, or an unreadable word, is no traits.
pub(crate) fn read_traits(mem: &dyn ProcessMemory, layout: &Layout, p: u64) -> Vec<(u8, String)> {
    let Ok(f) = layout.field("person", "traits") else { return Vec::new() };
    let Some(bits) = &f.bits else { return Vec::new() };
    let Ok(word) = mem.read_u64(p + f.offset.get()) else { return Vec::new() };
    let mut out: Vec<(u8, String)> =
        bits.iter().filter(|(_, &b)| word >> b & 1 == 1).map(|(name, &b)| (b, name.clone())).collect();
    out.sort_unstable();
    out
}

/// The injuries a player has now: the list `player.injuries` points at (block-relative), each record named by its
/// injury type. No injury fields in the layout, a null or unreadable list, or one longer than any player has, is no
/// injuries; a record that cannot be read is skipped.
pub(crate) fn read_injuries(mem: &dyn ProcessMemory, layout: &Layout, block: u64) -> Vec<Injury> {
    let off = |s: &str, n: &str| layout.field(s, n).ok().map(|f| f.offset.get());
    let (Some(list_at), Some(begin_at), Some(end_at)) =
        (off("player", "injuries"), off("injury_list", "begin"), off("injury_list", "end"))
    else {
        return Vec::new();
    };
    let (Some(kind_at), Some(date_at), Some(return_at), Some(out_at), Some(treatment_at), Some(name_at)) = (
        off("injury", "kind"),
        off("injury", "start_date"),
        off("injury", "days_to_return"),
        off("injury", "days_out"),
        off("injury", "treatment"),
        off("injury_type", "name"),
    ) else {
        return Vec::new();
    };
    let Ok(text) = layout.abi("string_text").map(|o| o.get()) else { return Vec::new() };
    let Some(list) = mem.read_u64(block + list_at).ok().filter(|&l| l != 0) else { return Vec::new() };
    let (Ok(begin), Ok(end)) = (mem.read_u64(list + begin_at), mem.read_u64(list + end_at)) else { return Vec::new() };
    if begin == 0 || end <= begin || (end - begin) % 8 != 0 || (end - begin) / 8 > INJURIES_MAX {
        return Vec::new();
    }
    (0..(end - begin) / 8)
        .filter_map(|i| {
            let rec = mem.read_u64(begin + i * 8).ok().filter(|&r| r != 0)?;
            let kind = mem.read_u64(rec + kind_at).ok().filter(|&k| k != 0)?;
            Some(Injury {
                name: strings::indirect(mem, kind + name_at, text, INJURY_NAME_MAX)?,
                start: mem.read_u32(rec + date_at).ok().and_then(FmDate::decode),
                days_to_return: mem.read_u16(rec + return_at).ok()?,
                days_out: mem.read_u16(rec + out_at).ok()?,
                treatment: mem.read_u8(rec + treatment_at).ok()?,
            })
        })
        .collect()
}

/// Reads the full record of one player.
pub fn decode_player(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    r: &PlayerRef,
) -> Result<PlayerRecord, DecodeError> {
    let off = |section: &str, name: &str| -> Result<u64, LayoutError> {
        Ok(layout.field(section, name)?.offset.get())
    };
    let block = r.p.checked_sub(r.class_offset).ok_or(DecodeError::Mem {
        what: "player block",
        addr: r.p,
        source: MemError::ReadFailed { addr: r.p, len: 0 },
    })?;

    let person = read_person(mem, layout, r.p, r.uid)?;

    let u16_at = |name: &'static str, field: &str| -> Result<u16, DecodeError> {
        let at = block + off("player", field)?;
        mem.read_u16(at).map_err(mem_err(name, at))
    };
    let ca = u16_at("current ability", "current_ability")?;
    let pa = u16_at("potential ability", "potential_ability")?;
    let height_cm = u16_at("height", "height_cm").ok().filter(|h| HEIGHT_CM.contains(h));
    let home_reputation = u16_at("home reputation", "home_reputation")?;
    let current_reputation = u16_at("current reputation", "current_reputation")?;
    let world_reputation = u16_at("world reputation", "world_reputation")?;
    // Money the game has not set is stored as all ones.
    let money = |field: &str| -> Result<Option<u32>, LayoutError> {
        Ok(mem.read_u32(block + off("player", field)?).ok().filter(|&v| v != u32::MAX))
    };
    let not_for_sale_value = layout
        .field("player", "guide_value")?
        .extra
        .get("not_for_sale_value")
        .and_then(|v| v.as_u64());
    let guide = money("guide_value")?;
    let not_for_sale = guide.is_some_and(|v| Some(u64::from(v)) == not_for_sale_value);
    let guide_value = guide.filter(|_| !not_for_sale);
    let transfer_value = money("transfer_value")?;
    let morale = mem.read_u8(block + off("player", "morale")?).ok();

    let positions = match &layout.field("player", "positions")?.keys {
        Some(Keys::List(names)) => {
            let at = block + off("player", "positions")?;
            let bytes = mem.read_vec(at, names.len()).map_err(mem_err("positions", at))?;
            names.iter().cloned().zip(bytes).collect()
        }
        _ => Vec::new(),
    };

    let attributes = read_attributes(mem, layout, block, "player", "attributes")?
        .into_iter()
        .map(|(_, a)| a)
        .collect();

    let traits = read_traits(mem, layout, r.p);
    let injuries = read_injuries(mem, layout, block);
    let stats_row = layout.field("player", "stats_row").ok().and_then(|f| mem.read_u32(block + f.offset.get()).ok());
    let fitness = |name: &str| {
        let f = layout.field("player", name).ok()?;
        mem.read_u16(block + f.offset.get()).ok().filter(|v| *v <= FITNESS_MAX)
    };
    let (condition, match_sharpness) = (fitness("condition"), fitness("match_sharpness"));

    Ok(PlayerRecord {
        uid: r.uid,
        short_id: person.short_id,
        kind: r.kind,
        address: r.p,
        names: person.names,
        name: person.name,
        is_female: person.is_female,
        nation: person.nation,
        nation_code: person.nation_code,
        nation_uid: person.nation_uid,
        birth: person.birth,
        ca,
        pa,
        height_cm,
        home_reputation,
        current_reputation,
        world_reputation,
        personality: person.personality,
        intl_caps: person.intl_caps,
        intl_goals: person.intl_goals,
        youth_caps: person.youth_caps,
        youth_goals: person.youth_goals,
        traits,
        injuries,
        stats_row,
        condition,
        match_sharpness,
        guide_value,
        not_for_sale,
        transfer_value,
        morale,
        positions,
        attributes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidates::collect_candidates;
    use crate::fixture::Fixture;
    use crate::recognise::classify;
    use fm_memory::Region;

    fn date(year: u32, day: u32) -> u32 {
        (year << 16) | day
    }

    #[test]
    fn dates_decode() {
        let d = BirthDate::decode(date(1997, 100)).unwrap();
        assert_eq!((d.year, d.day_of_year), (1997, 100));
        assert_eq!(d.iso().as_deref(), Some("1997-04-10"));
        assert_eq!(BirthDate::decode(date(2000, 60)).unwrap().iso().as_deref(), Some("2000-02-29"));
        assert_eq!(BirthDate::decode(date(1999, 60)).unwrap().iso().as_deref(), Some("1999-03-01"));
        assert_eq!(BirthDate::decode(date(2000, 366)).unwrap().iso().as_deref(), Some("2000-12-31"));
        assert_eq!(BirthDate::decode(date(1999, 365)).unwrap().iso().as_deref(), Some("1999-12-31"));
        assert_eq!(BirthDate::decode(date(1999, 1)).unwrap().iso().as_deref(), Some("1999-01-01"));
        // day 366 in a non-leap year decodes, but has no calendar date
        assert_eq!(BirthDate::decode(date(1999, 366)).unwrap().iso(), None);
    }

    #[test]
    fn impossible_dates_are_rejected() {
        assert_eq!(BirthDate::decode(0), None);
        assert_eq!(BirthDate::decode(date(1997, 0)), None);
        assert_eq!(BirthDate::decode(date(1997, 367)), None);
        assert_eq!(BirthDate::decode(date(1899, 10)), None);
        assert_eq!(BirthDate::decode(date(2101, 10)), None);
        assert_eq!(BirthDate::decode(u32::MAX), None);
    }

    #[test]
    fn attribute_rounding() {
        for (raw, shown) in [(0, 0), (5, 1), (90, 18), (91, 18), (92, 18), (93, 19), (97, 19), (100, 20), (102, 20), (255, 20)] {
            assert_eq!(attribute_value(raw), shown, "raw {raw}");
        }
    }

    #[test]
    fn name_precedence() {
        let n = |f: Option<&str>, l: Option<&str>, c: Option<&str>| Names {
            first: f.map(String::from),
            last: l.map(String::from),
            common: c.map(String::from),
        };
        assert_eq!(n(Some("Ricardo"), Some("Santos"), Some("Kaká")).display().as_deref(), Some("Kaká"));
        assert_eq!(n(Some("Ada"), Some("Byron"), None).display().as_deref(), Some("Ada Byron"));
        assert_eq!(n(None, Some("Byron"), None).display().as_deref(), Some("Byron"));
        assert_eq!(n(None, None, None).display(), None);
    }

    /// One fully populated player; returns the fixture and the ref to decode.
    fn one_player() -> (Fixture, PlayerRef) {
        let mut f = Fixture::new();
        let off = f.layout.class_offset("player").unwrap().get();
        let vt = f.add_class(&f.layout.class_names["player"].clone(), off as u32);
        let p = f.add_person("player", vt, 4242, 128, 130, "Michel", "Vlap");
        let block = p - off;
        let o = |f: &Fixture, s: &str, n: &str| f.layout.field(s, n).unwrap().offset.get();

        let birth = p + o(&f, "person", "birth_date");
        f.w32(birth, date(1997, 100));
        let height = block + o(&f, "player", "height_cm");
        f.w16(height, 183);
        for (name, v) in [("home_reputation", 100), ("current_reputation", 200), ("world_reputation", 300)] {
            let at = block + o(&f, "player", name);
            f.w16(at, v);
        }
        // nation object with a name at nation.name
        let nation = f.alloc(0x100);
        let nation_name = nation + o(&f, "nation", "name");
        f.indirect_string(nation_name, "Netherlands");
        let nation_code = nation + o(&f, "nation", "short_name");
        f.indirect_string(nation_code, "NED");
        let nation_nationality = nation + o(&f, "nation", "nationality");
        f.indirect_string(nation_nationality, "Dutch");
        let nation_uid = nation + o(&f, "object", "unique_id");
        f.w32(nation_uid, 769);
        let at = p + o(&f, "person", "nation");
        f.w64(at, nation);
        // positions: ST = 20, AMC = 17
        let pos = block + o(&f, "player", "positions");
        f.w8(pos + 12, 20); // ST is index 12 in the layout's list
        f.w8(pos + 10, 17); // AMC is index 10
        // value: guide value set, transfer value "not set" (all ones)
        let at = block + o(&f, "player", "guide_value");
        f.w32(at, 158_952);
        let at = block + o(&f, "player", "transfer_value");
        f.w32(at, u32::MAX);
        // attributes: pace raw 90 (=18), finishing raw 93 (=19)
        let attrs = block + o(&f, "player", "attributes");
        f.w8(attrs + 0x26, 90);
        f.w8(attrs + 0x2, 93);
        // international record: 121 caps, 85 goals
        let at = p + o(&f, "person", "intl_caps");
        f.w16(at, 121);
        let at = p + o(&f, "person", "intl_goals");
        f.w16(at, 85);
        // youth record: 14 caps, 8 goals
        let at = p + o(&f, "person", "youth_caps");
        f.w8(at, 14);
        let at = p + o(&f, "person", "youth_goals");
        f.w8(at, 8);
        // traits: comes deep (bit 19), tries long range passes (43), cuts inside from right wing (58),
        // and bit 48, which the layout does not name
        let at = p + o(&f, "person", "traits");
        f.w64(at, 1 << 19 | 1 << 43 | 1 << 48 | 1 << 58);
        // condition 87.20% (Excellent), match sharpness 63.94%
        let at = block + o(&f, "player", "condition");
        f.w16(at, 8720);
        let at = block + o(&f, "player", "match_sharpness");
        f.w16(at, 6394);

        let r = PlayerRef { kind: "player", p, class_offset: off, uid: 4242, ca: 128, pa: 130 };
        (f, r)
    }

    #[test]
    fn decodes_a_full_record() {
        let (f, r) = one_player();
        let (mem, _) = f.build();
        let rec = decode_player(&mem, &f.layout, &r).unwrap();

        assert_eq!((rec.uid, rec.kind), (4242, "player"));
        assert_eq!(rec.name, "Michel Vlap");
        assert_eq!(rec.names.common, None);
        // The country name and code, not the nationality adjective ("Dutch").
        assert_eq!(rec.nation.as_deref(), Some("Netherlands"));
        assert_eq!(rec.nation_code.as_deref(), Some("NED"));
        assert_eq!(rec.nation_uid, Some(769));
        assert!(!rec.is_female);
        assert_eq!(rec.birth.unwrap().iso().as_deref(), Some("1997-04-10"));
        assert_eq!((rec.ca, rec.pa), (128, 130));
        assert_eq!(rec.height_cm, Some(183));
        assert_eq!((rec.guide_value, rec.transfer_value), (Some(158_952), None), "all ones means not set");
        assert!(!rec.not_for_sale);
        assert_eq!((rec.intl_caps, rec.intl_goals), (Some(121), Some(85)));
        assert_eq!((rec.youth_caps, rec.youth_goals), (Some(14), Some(8)));
        assert_eq!((rec.condition, rec.match_sharpness), (Some(8720), Some(6394)));
        // Named bits only, in bit order; bit 48 has no name in the layout and is skipped.
        assert_eq!(
            rec.traits,
            vec![
                (19, "comes_deep_to_get_ball".to_string()),
                (43, "tries_long_range_passes".to_string()),
                (58, "cuts_inside_from_right_wing".to_string()),
            ]
        );
    }

    /// Gives the player in `one_player` one injury: a "ruptured Achilles tendon" from 2026 day 104, back in 210 days,
    /// fully fit in 240, with a specialist. Returns the record's address.
    fn injure(f: &mut Fixture, r: &PlayerRef) -> u64 {
        let o = |f: &Fixture, s: &str, n: &str| f.layout.field(s, n).unwrap().offset.get();
        let kind = f.alloc(0x40);
        let at = kind + o(f, "injury_type", "name");
        f.indirect_string(at, "ruptured Achilles tendon");
        let rec = f.alloc(0x38);
        let at = rec + o(f, "injury", "kind");
        f.w64(at, kind);
        let at = rec + o(f, "injury", "start_date");
        f.w32(at, date(2026, 104));
        let at = rec + o(f, "injury", "days_out");
        f.w16(at, 240);
        let at = rec + o(f, "injury", "days_to_return");
        f.w16(at, 210);
        let at = rec + o(f, "injury", "treatment");
        f.w8(at, 2);
        let items = f.alloc(8);
        f.w64(items, rec);
        let list = f.alloc(0x68);
        let at = list + o(f, "injury_list", "begin");
        f.w64(at, items);
        let at = list + o(f, "injury_list", "end");
        f.w64(at, items + 8);
        let at = r.p - r.class_offset + o(f, "player", "injuries");
        f.w64(at, list);
        list
    }

    #[test]
    fn condition_or_sharpness_out_of_range_is_none() {
        let (mut f, r) = one_player();
        let at = r.p - r.class_offset + f.layout.field("player", "match_sharpness").unwrap().offset.get();
        f.w16(at, 10_001);
        let (mem, _) = f.build();
        let rec = decode_player(&mem, &f.layout, &r).unwrap();
        assert_eq!((rec.condition, rec.match_sharpness), (Some(8720), None));
    }

    #[test]
    fn reads_an_injured_players_injury() {
        let (mut f, r) = one_player();
        injure(&mut f, &r);
        let (mem, _) = f.build();
        let rec = decode_player(&mem, &f.layout, &r).unwrap();
        assert_eq!(
            rec.injuries,
            vec![Injury {
                name: "ruptured Achilles tendon".into(),
                start: Some(FmDate { year: 2026, day_of_year: 104 }),
                days_to_return: 210,
                days_out: 240,
                treatment: 2,
            }]
        );
    }

    #[test]
    fn a_fit_player_or_a_bad_injury_list_reads_no_injuries() {
        // no list at all
        let (f, r) = one_player();
        let (mem, _) = f.build();
        assert!(decode_player(&mem, &f.layout, &r).unwrap().injuries.is_empty());

        // an empty list (begin == end)
        let (mut f, r) = one_player();
        let list = injure(&mut f, &r);
        let begin = f.mem_u64(list);
        let at = list + f.layout.field("injury_list", "end").unwrap().offset.get();
        f.w64(at, begin);
        let (mem, _) = f.build();
        assert!(decode_player(&mem, &f.layout, &r).unwrap().injuries.is_empty());

        // a list far longer than any player has: a misread, not 1,000 injuries
        let (mut f, r) = one_player();
        let list = injure(&mut f, &r);
        let begin = f.mem_u64(list);
        let at = list + f.layout.field("injury_list", "end").unwrap().offset.get();
        f.w64(at, begin + 8 * 1000);
        let (mem, _) = f.build();
        assert!(decode_player(&mem, &f.layout, &r).unwrap().injuries.is_empty());

        // a layout without the injury fields
        let (mut f, r) = one_player();
        injure(&mut f, &r);
        let (mem, _) = f.build();
        let mut layout = f.layout.clone();
        layout.sections.get_mut("player").unwrap().remove("injuries");
        assert!(decode_player(&mem, &layout, &r).unwrap().injuries.is_empty());
    }

    #[test]
    fn a_layout_without_caps_or_traits_reads_none() {
        let (f, r) = one_player();
        let (mem, _) = f.build();
        let mut layout = f.layout.clone();
        let person = layout.sections.get_mut("person").unwrap();
        for k in ["intl_caps", "intl_goals", "youth_caps", "youth_goals", "traits"] {
            person.remove(k);
        }
        let rec = decode_player(&mem, &layout, &r).unwrap();
        assert_eq!((rec.intl_caps, rec.intl_goals), (None, None));
        assert_eq!((rec.youth_caps, rec.youth_goals), (None, None));
        assert!(rec.traits.is_empty());
    }

    #[test]
    fn the_not_for_sale_marker_is_not_a_value() {
        let (mut f, r) = one_player();
        let marker = f.layout.field("player", "guide_value").unwrap().extra["not_for_sale_value"]
            .as_u64()
            .unwrap() as u32;
        let at = r.p - r.class_offset + f.layout.field("player", "guide_value").unwrap().offset.get();
        f.w32(at, marker);
        let (mem, _) = f.build();
        let rec = decode_player(&mem, &f.layout, &r).unwrap();
        assert_eq!((rec.guide_value, rec.not_for_sale), (None, true));

        // Without the marker in the layout, the number is just a value.
        let mut layout = f.layout.clone();
        layout.sections.get_mut("player").unwrap().get_mut("guide_value").unwrap().extra.clear();
        let rec = decode_player(&mem, &layout, &r).unwrap();
        assert_eq!((rec.guide_value, rec.not_for_sale), (Some(marker), false));
        assert_eq!(
            (rec.home_reputation, rec.current_reputation, rec.world_reputation),
            (100, 200, 300)
        );

        assert_eq!(rec.positions.len(), 15);
        assert_eq!(rec.positions[0], ("GK".to_string(), 0));
        let pos = |n: &str| rec.positions.iter().find(|(k, _)| k == n).unwrap().1;
        assert_eq!((pos("ST"), pos("AMC")), (20, 17));

        assert_eq!(rec.attributes.len(), 54);
        let attr = |n: &str| rec.attributes.iter().find(|a| a.name == n).unwrap().clone();
        assert_eq!(attr("pace"), Attribute { name: "pace".into(), raw: 90, value: 18 });
        assert_eq!(attr("finishing"), Attribute { name: "finishing".into(), raw: 93, value: 19 });
        assert_eq!(attr("crossing").value, 0);
        // memory order: crossing (0x0) first, concentration (0x35) last
        assert_eq!(rec.attributes[0].name, "crossing");
        assert_eq!(rec.attributes[53].name, "concentration");
    }

    #[test]
    fn common_name_wins_and_missing_fields_are_none() {
        let (mut f, r) = one_player();
        let o = |f: &Fixture, s: &str, n: &str| f.layout.field(s, n).unwrap().offset.get();
        let common = r.p + o(&f, "person", "common_name");
        f.nested_string(common, "Vlapinho");
        let nation = r.p + o(&f, "person", "nation");
        f.w64(nation, 0);
        let birth = r.p + o(&f, "person", "birth_date");
        f.w32(birth, 0);
        let height = r.p - r.class_offset + o(&f, "player", "height_cm");
        f.w16(height, 139);

        let (mem, _) = f.build();
        let rec = decode_player(&mem, &f.layout, &r).unwrap();
        assert_eq!(rec.name, "Vlapinho");
        assert_eq!(rec.names.first.as_deref(), Some("Michel"));
        assert_eq!((rec.nation, rec.nation_code, rec.nation_uid), (None, None, None));
        assert_eq!(rec.birth, None);
        assert_eq!(rec.height_cm, None);
    }

    #[test]
    fn gender_is_the_female_bit_and_nothing_else() {
        let (mut f, r) = one_player();
        let flags = r.p + f.layout.field("person", "gender_flags").unwrap().offset.get();
        let mask = 0x10u8; // the layout's female_bit
        for (byte, female) in [(0x00u8, false), (mask, true), (0xFF, true), (!mask, false), (0x01, false)] {
            f.w8(flags, byte);
            let (mem, _) = f.build();
            assert_eq!(is_female(&mem, &f.layout, r.p).unwrap(), female, "flags {byte:#04X}");
            assert_eq!(decode_player(&mem, &f.layout, &r).unwrap().is_female, female);
        }
    }

    #[test]
    fn layout_without_a_usable_female_bit_is_an_error() {
        let (f, r) = one_player();
        let (mem, _) = f.build();
        let mut layout = f.layout.clone();
        layout.sections.get_mut("person").unwrap().get_mut("gender_flags").unwrap().extra.clear();
        assert!(matches!(is_female(&mem, &layout, r.p), Err(DecodeError::Layout(_))));
    }

    #[test]
    fn unreadable_player_is_an_error_not_a_guess() {
        let (f, mut r) = one_player();
        let (mem, _) = f.build();
        r.p = 0x1234_5678; // not in the fake image
        assert!(matches!(decode_player(&mem, &f.layout, &r), Err(DecodeError::Mem { .. })));
    }

    #[test]
    fn find_players_covers_both_kinds_once_per_uid() {
        let mut f = Fixture::new();
        let off = |f: &Fixture, k: &str| f.layout.class_offset(k).unwrap().get() as u32;
        let name = |f: &Fixture, k: &str| f.layout.class_names[k].clone();
        let player = f.add_class(&name(&f, "player"), off(&f, "player"));
        let both = f.add_class(&name(&f, "player_staff"), off(&f, "player_staff"));
        let staff = f.add_class(&name(&f, "staff"), off(&f, "staff"));

        f.add_person("player", player, 30, 100, 120, "C", "Three");
        f.add_person("player", player, 10, 80, 90, "A", "One");
        f.add_person("player", player, 10, 80, 90, "A", "One-Again"); // duplicate uid
        f.add_person("player", player, 11, 0, 90, "B", "BadCa");
        f.add_person("player_staff", both, 20, 70, 100, "D", "Two");
        f.add_person("staff", staff, 99, 90, 90, "S", "Taff"); // staff are not players

        let (mem, module) = f.build();
        let regions: Vec<Region> = mem.regions().unwrap().into_iter().filter(|r| r.is_game_data()).collect();
        let cands = collect_candidates(&mem, &regions, module.clone(), 1 << 16);
        let classes = classify(&mem, &f.layout, &module, &cands).unwrap().classes;
        let found = find_players(&mem, &f.layout, &cands, &classes).unwrap();

        let summary: Vec<(u32, &str, u16)> = found.iter().map(|r| (r.uid, r.kind, r.ca)).collect();
        assert_eq!(summary, vec![(10, "player", 80), (20, "player_staff", 70), (30, "player", 100)]);
        assert_eq!(found[1].class_offset, u64::from(off(&f, "player_staff")));
        // a found ref decodes
        assert_eq!(decode_player(&mem, &f.layout, &found[1]).unwrap().name, "D Two");
    }
}
