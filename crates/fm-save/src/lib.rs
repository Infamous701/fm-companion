//! Reads things out of Football Manager save files, read-only. Today: the shape of the user's tactic.
//!
//! A save is a small header and then zstd frames. A tactic inside is a run of slot records; what a record looks
//! like (its marker, where the position bits are, how far apart the records are) comes from the layout file's
//! `save_file` block, not from this code (`docs/tactics.md` has the research).

pub mod fixtures;

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};

use fm_layout::Layout;
use ruzstd::StreamingDecoder;
use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SaveError {
    #[error("the save file could not be read: {0}")]
    Io(#[from] io::Error),
    #[error("this is not a save file: {0}")]
    NotASave(String),
    #[error("the save file looks damaged: {0}")]
    Damaged(String),
    /// A block that looks like a tactic did not pass its checks: better no shape than a wrong one.
    #[error("the tactic in this save did not look as expected: {0}")]
    Unrecognised(String),
}

/// How a tactic is written in a save file (the layout's `save_file.tactic` block).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TacticFormat {
    marker: Vec<u8>,
    position_at: usize,
    check_at: usize,
    check: Vec<u8>,
    slots: usize,
    records_per_slot: usize,
    max_record_gap: usize,
    position_bits: Vec<String>,
    role_bytes_before_next: Option<usize>,
    role_ignore_mask: u64,
    role_bits: HashMap<u32, String>,
    name_search_back: usize,
    name_min_run: usize,
    selection_search_back: usize,
    selection_end_marker: Option<Vec<u8>>,
    selection_prefix: Option<Vec<u8>>,
    selection_sub_slots: usize,
    header_marker: Option<Vec<u8>>,
    name_len_offset: usize,
    mentality_offset: Option<usize>,
    mentality_names: HashMap<u8, String>,
    instructions_offset: Option<usize>,
    instructions_len: usize,
    instruction_bits: HashMap<u32, String>,
}

fn hex(s: &str) -> Option<Vec<u8>> {
    let bytes: Option<Vec<u8>> = s.split_whitespace().map(|b| u8::from_str_radix(b, 16).ok()).collect();
    bytes.filter(|b| !b.is_empty())
}

impl TacticFormat {
    /// The format a layout describes; `None` when it has no `save_file.tactic` block or the block is incomplete.
    pub fn from_layout(layout: &Layout) -> Option<TacticFormat> {
        TacticFormat::from_value(layout.save_file()?.get("tactic")?)
    }

    pub fn from_value(v: &Value) -> Option<TacticFormat> {
        let num = |k: &str| v.get(k)?.as_u64().map(|n| n as usize);
        let role_bytes_before_next = num("role_bytes_before_next");
        let role_ignore_mask = v
            .get("role_ignore_bits")
            .and_then(|a| a.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_u64())
                    .filter(|&b| b < 64)
                    .fold(0u64, |m, b| m | (1u64 << b))
            })
            .unwrap_or(0);
        let role_bits: HashMap<u32, String> = v
            .get("role_bits")
            .and_then(|o| o.as_object())
            .map(|obj| {
                obj.iter()
                    .filter_map(|(k, val)| Some((k.parse::<u32>().ok().filter(|&b| b < 64)?, val.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        let mentality_names: HashMap<u8, String> = v
            .get("mentality_names")
            .and_then(|o| o.as_object())
            .map(|obj| {
                obj.iter()
                    .filter_map(|(k, val)| Some((k.parse::<u8>().ok()?, val.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        let instruction_bits: HashMap<u32, String> = v
            .get("instruction_bits")
            .and_then(|o| o.as_object())
            .map(|obj| {
                obj.iter()
                    .filter_map(|(k, val)| Some((k.parse::<u32>().ok()?, val.as_str()?.to_string())))
                    .collect()
            })
            .unwrap_or_default();
        let fmt = TacticFormat {
            marker: hex(v.get("record_marker")?.as_str()?)?,
            position_at: num("position_at")?,
            check_at: num("check_at")?,
            check: hex(v.get("check")?.as_str()?)?,
            slots: num("slots")?,
            records_per_slot: num("records_per_slot")?,
            max_record_gap: num("max_record_gap")?,
            position_bits: v.get("position_bits")?.as_array()?.iter().map(|p| p.as_str().map(String::from)).collect::<Option<_>>()?,
            role_bytes_before_next,
            role_ignore_mask,
            role_bits,
            name_search_back: num("name_search_back")?,
            name_min_run: num("name_min_run")?,
            selection_search_back: num("selection_search_back").unwrap_or(0),
            selection_end_marker: v.get("selection_end_marker").and_then(|s| s.as_str()).and_then(hex),
            selection_prefix: v.get("selection_prefix").and_then(|s| s.as_str()).and_then(hex),
            selection_sub_slots: num("selection_sub_slots").unwrap_or(0),
            header_marker: v.get("header_marker").and_then(|s| s.as_str()).and_then(hex),
            name_len_offset: num("name_len_offset").unwrap_or(8),
            mentality_offset: num("mentality_offset"),
            mentality_names,
            instructions_offset: num("instructions_offset"),
            instructions_len: num("instructions_len").unwrap_or(0),
            instruction_bits,
        };
        let sane = fmt.slots > 0 && fmt.records_per_slot > 0 && !fmt.position_bits.is_empty() && fmt.position_bits.len() <= 16;
        sane.then_some(fmt)
    }

    /// The bit index for a role name in this format, if the layout maps it.
    pub fn role_bit(&self, role: &str) -> Option<u32> {
        self.role_bits.iter().find_map(|(&bit, name)| (name == role).then_some(bit))
    }

    /// The position names, by bit of the position word.
    pub fn position_names(&self) -> &[String] {
        &self.position_bits
    }

    /// The bits of a role bitfield that are not the role (the duty or tier bits).
    pub fn role_ignore_mask(&self) -> u64 {
        self.role_ignore_mask
    }

    /// All `(bit, role_name)` mappings in this format.
    pub fn role_bits(&self) -> &HashMap<u32, String> {
        &self.role_bits
    }

    /// Slots in one tactic (11).
    pub fn slots(&self) -> usize {
        self.slots
    }

    /// The position a position word names (one bit set, `GK`..`ST`), or `None`.
    pub fn position_name(&self, word: u64) -> Option<&str> {
        (word.count_ones() == 1).then(|| self.position_bits.get(word.trailing_zeros() as usize)).flatten().map(String::as_str)
    }

    /// The role a 64-bit role word names (one role bit once the duty bits are ignored), or `None`.
    pub fn role_name(&self, word: u64) -> Option<&str> {
        let mask = word & !self.role_ignore_mask;
        (mask.count_ones() == 1).then(|| self.role_bits.get(&mask.trailing_zeros())).flatten().map(String::as_str)
    }

    /// The team instructions set in an instruction bitfield, in bit order. Bits the layout does not name are skipped.
    pub fn instruction_names(&self, bits: &[u8]) -> Vec<String> {
        let mut out = Vec::new();
        for (byte_i, &b) in bits.iter().enumerate() {
            for bit_i in 0..8u32 {
                if b & (1 << bit_i) != 0 {
                    if let Some(label) = self.instruction_bits.get(&((byte_i as u32) * 8 + bit_i)) {
                        out.push(label.clone());
                    }
                }
            }
        }
        out
    }

    /// Records in one tactic.
    fn records(&self) -> usize {
        self.slots * self.records_per_slot
    }

    /// How far before the first record to keep when carrying across zstd frames.
    fn search_back(&self) -> usize {
        self.name_search_back.max(self.selection_search_back)
    }

    /// Bytes to carry from one frame (or memory chunk) to the next: enough for a whole run and the name/selection
    /// before it.
    pub fn carry(&self) -> usize {
        self.records() * self.max_record_gap + self.search_back()
    }
}

/// A tactic read from a save.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SaveTactic {
    /// The tactic's name as the game shows it ("Positive 5-2-3 DM Wide - Custom Control Possession"); empty when it
    /// could not be told.
    pub name: String,
    /// The in-possession position of each slot, in the order the save holds them (as the layout names them, so a
    /// sweeper is "SW").
    pub positions: Vec<String>,
    /// The in-possession role of each slot, aligned with `positions` (`None` when the layout has no role map or the
    /// bit is not recognised).
    pub roles: Vec<Option<String>>,
    /// The short person ID (`person + 0x8`) picked in each starter slot, aligned with `positions`; empty when the
    /// layout or save has no selection block, or `None` for an unpicked slot (`0xFFFFFFFF`).
    pub picked_short_ids: Vec<Option<u32>>,
    /// The tactic's team mentality (e.g. "Balanced", "Positive"), when decoded from the tactic header.
    pub mentality: Option<String>,
    /// Active team instructions decoded from the tactic header's bitfield (e.g. "High Press", "Shorter Passing").
    pub instructions: Vec<String>,
}

/// Is there a slot record at `i`? The marker, a single-bit position the layout names, and the fixed check bytes.
fn is_record(data: &[u8], i: usize, f: &TacticFormat) -> bool {
    let end = (i + f.marker.len()).max(i + f.position_at + 2).max(i + f.check_at + f.check.len());
    if end > data.len() || data[i..i + f.marker.len()] != f.marker[..] {
        return false;
    }
    let p = u16::from_le_bytes([data[i + f.position_at], data[i + f.position_at + 1]]);
    p.count_ones() == 1 && (p.trailing_zeros() as usize) < f.position_bits.len() && data[i + f.check_at..i + f.check_at + f.check.len()] == f.check[..]
}

/// The tactic a complete run of records makes, if it is one: exactly one goalkeeper in possession.
fn tactic_of(data: &[u8], run: &[usize], f: &TacticFormat) -> Option<SaveTactic> {
    if run.len() != f.records() {
        return None;
    }
    let positions: Vec<String> = run
        .iter()
        .step_by(f.records_per_slot)
        .map(|&i| {
            let p = u16::from_le_bytes([data[i + f.position_at], data[i + f.position_at + 1]]);
            f.position_bits[p.trailing_zeros() as usize].clone()
        })
        .collect();
    if positions.iter().filter(|p| *p == "GK").count() != 1 {
        return None;
    }
    let roles: Vec<Option<String>> = (0..f.slots)
        .map(|s| {
            let role_len = f.role_bytes_before_next?;
            if role_len != 8 || f.records_per_slot < 2 || f.role_bits.is_empty() {
                return None;
            }
            let ip = run[s * f.records_per_slot];
            let next = run[s * f.records_per_slot + 1];
            if next < ip + role_len || next > data.len() {
                return None;
            }
            let raw = u64::from_le_bytes(data[next - role_len..next].try_into().ok()?);
            f.role_name(raw).map(String::from)
        })
        .collect();
    // the name: the second-to-last printable run before the first record (the last is the style and its code)
    let first = run[0];
    let from = first.saturating_sub(f.name_search_back);
    let window = &data[from..(first + 1).min(data.len())];
    let mut runs: Vec<&[u8]> = Vec::new();
    let mut start = None;
    for (k, b) in window.iter().enumerate() {
        match (start, (0x20..=0x7e).contains(b)) {
            (None, true) => start = Some(k),
            (Some(s), false) => {
                runs.push(&window[s..k]);
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        runs.push(&window[s..]);
    }
    runs.retain(|r| r.len() >= f.name_min_run);
    let name = runs.len().checked_sub(2).map(|k| String::from_utf8_lossy(runs[k]).trim().to_string()).unwrap_or_default();
    let picked_short_ids = find_picked_short_ids(data, first, f);
    let (mentality, instructions) = find_header_instructions(data, first, f);
    Some(SaveTactic { name, positions, roles, picked_short_ids, mentality, instructions })
}

/// Decodes mentality and team instruction names from the tactic header preceding `first_record`.
fn find_header_instructions(data: &[u8], first_record: usize, f: &TacticFormat) -> (Option<String>, Vec<String>) {
    let Some(hdr_marker) = f.header_marker.as_deref().filter(|m| !m.is_empty()) else {
        return (None, Vec::new());
    };
    let from = first_record.saturating_sub(f.name_search_back);
    let window = &data[from..first_record.min(data.len())];
    // Search backwards for the header marker closest to the slot records.
    let Some(hdr) = window.windows(hdr_marker.len()).rposition(|w| w == hdr_marker) else {
        return (None, Vec::new());
    };
    let len_at = hdr + f.name_len_offset;
    if len_at + 4 > window.len() {
        return (None, Vec::new());
    }
    let name_len = u32::from_le_bytes(window[len_at..len_at + 4].try_into().unwrap()) as usize;
    let mid_start = len_at + 4 + name_len;
    if mid_start > window.len() {
        return (None, Vec::new());
    }
    let mid = &window[mid_start..];
    let mentality = f
        .mentality_offset
        .and_then(|off| mid.get(off))
        .and_then(|code| f.mentality_names.get(code))
        .cloned();
    let mut instructions = Vec::new();
    if let Some(off) = f.instructions_offset {
        if f.instructions_len > 0 && off + f.instructions_len <= mid.len() {
            instructions = f.instruction_names(&mid[off..off + f.instructions_len]);
        }
    }
    (mentality, instructions)
}

/// Reads the `slots` starter short IDs (`person + 0x8`) from the team-selection block preceding `first_record`.
fn find_picked_short_ids(data: &[u8], first_record: usize, f: &TacticFormat) -> Vec<Option<u32>> {
    let (Some(end_marker), Some(prefix)) = (&f.selection_end_marker, &f.selection_prefix) else {
        return Vec::new();
    };
    if f.selection_search_back == 0 || end_marker.is_empty() {
        return Vec::new();
    }
    let total_slots = f.slots + f.selection_sub_slots;
    let block_bytes = total_slots * 4;
    let from = first_record.saturating_sub(f.selection_search_back);
    let window = &data[from..first_record.min(data.len())];
    if window.len() < prefix.len() + block_bytes + end_marker.len() {
        return Vec::new();
    }
    for m in (prefix.len() + block_bytes..=window.len() - end_marker.len()).rev() {
        if &window[m..m + end_marker.len()] != end_marker.as_slice() {
            continue;
        }
        let slots_start = m - block_bytes;
        if &window[slots_start - prefix.len()..slots_start] != prefix.as_slice() {
            continue;
        }
        let ids: Vec<Option<u32>> = (0..f.slots)
            .map(|s| {
                let off = slots_start + s * 4;
                let raw = u32::from_le_bytes(window[off..off + 4].try_into().unwrap());
                (raw != u32::MAX).then_some(raw)
            })
            .collect();
        let plausible = ids.iter().all(|id| id.is_none_or(|v| (1..=10_000_000).contains(&v)));
        if plausible && ids.iter().any(Option::is_some) {
            return ids;
        }
    }
    Vec::new()
}

/// What a search of some decompressed data found.
enum Scan {
    /// A tactic.
    Found(SaveTactic),
    /// A run of records that looks like a tactic (as many records as one, or more) but fails its checks. The search
    /// stops there: a later block is a preset, not the user's tactic.
    Rejected,
    /// Nothing yet. `keep_from` is where the next search must start so that a run cut by the end of the data is whole.
    More { keep_from: usize },
}

/// Searches `data` for the first run of exactly as many records as a tactic has, none further apart than the layout
/// allows. `at_end` says no more data follows: otherwise a run that reaches the end of `data` may continue in the next
/// frame, so it is left undecided.
fn scan(data: &[u8], f: &TacticFormat, at_end: bool) -> Scan {
    let n = f.records();
    let decide = |run: &[usize]| -> Option<Scan> {
        match run.len() {
            len if len < n => None, // too short to be a tactic: stray records
            len if len == n => Some(tactic_of(data, run, f).map_or(Scan::Rejected, Scan::Found)),
            _ => Some(Scan::Rejected),
        }
    };
    let mut run: Vec<usize> = Vec::new();
    let mut i = 0;
    while let Some(off) = data[i..].iter().position(|b| *b == f.marker[0]) {
        i += off;
        if is_record(data, i, f) {
            if run.last().is_some_and(|last| i - last > f.max_record_gap) {
                if let Some(result) = decide(&run) {
                    return result;
                }
                run.clear();
            }
            run.push(i);
            if run.len() > n {
                return Scan::Rejected; // never a tactic, however long it goes on
            }
        }
        i += 1;
    }
    if let Some(&last) = run.last() {
        // another record could follow in the next frame if it may start within the gap (or its bytes are cut off)
        let may_continue = !at_end && last + f.max_record_gap + f.check_at + f.check.len() >= data.len();
        if may_continue {
            return Scan::More { keep_from: run[0].saturating_sub(f.search_back()) };
        }
        if let Some(result) = decide(&run) {
            return result;
        }
    }
    Scan::More { keep_from: data.len().saturating_sub(f.carry()) }
}

/// The first tactic in `data` (already decompressed): the first run of exactly as many records as a tactic has, none
/// further apart than the layout allows. A run that looks like a tactic but fails its checks ends the search.
pub fn find_tactic(data: &[u8], f: &TacticFormat) -> Option<SaveTactic> {
    match scan(data, f, true) {
        Scan::Found(t) => Some(t),
        _ => None,
    }
}

/// Every tactic in `data`, with the offset of its first slot record: each run of exactly as many records as a tactic
/// has that passes its checks. Unlike [`find_tactic`] it does not stop at the first, or at a run that fails. Used on
/// the game's memory, where the same tactic can sit in several copies.
pub fn find_all_tactics(data: &[u8], f: &TacticFormat) -> Vec<(usize, SaveTactic)> {
    let n = f.records();
    let mut out = Vec::new();
    let mut run: Vec<usize> = Vec::new();
    let mut flush = |run: &mut Vec<usize>| {
        if run.len() == n {
            if let Some(t) = tactic_of(data, run, f) {
                out.push((run[0], t));
            }
        }
        run.clear();
    };
    let mut i = 0;
    while let Some(off) = data[i..].iter().position(|b| *b == f.marker[0]) {
        i += off;
        if is_record(data, i, f) {
            if run.last().is_some_and(|last| i - last > f.max_record_gap) {
                flush(&mut run);
            }
            run.push(i);
        }
        i += 1;
    }
    flush(&mut run);
    out
}

const ZSTD_MAGIC: [u8; 4] = [0x28, 0xB5, 0x2F, 0xFD];

const UNRECOGNISED: &str = "a block that looks like a tactic did not pass its checks (the wrong number of records, or not exactly one goalkeeper)";

/// Reads the first tactic of the save at `path`. The file is read in one pass, a frame at a time, and never written to.
/// `Ok(None)` when the save has no tactic; an error when it is not a save, is damaged, or its tactic does not look as
/// expected.
pub fn read_tactic(path: &Path, f: &TacticFormat) -> Result<Option<SaveTactic>, SaveError> {
    let mut file = BufReader::with_capacity(1 << 20, File::open(path)?);
    let mut head = [0u8; 256];
    let mut got = 0;
    while got < head.len() {
        let n = file.read(&mut head[got..])?;
        if n == 0 {
            break;
        }
        got += n;
    }
    let at = head[..got]
        .windows(ZSTD_MAGIC.len())
        .position(|w| w == ZSTD_MAGIC)
        .ok_or_else(|| SaveError::NotASave("no compressed data after the header".into()))?;
    file.seek(SeekFrom::Start(at as u64))?;

    let mut window: Vec<u8> = Vec::new();
    while !file.fill_buf()?.is_empty() {
        let mut frame = Vec::new();
        StreamingDecoder::new(&mut file)
            .map_err(|e| SaveError::Damaged(e.to_string()))?
            .read_to_end(&mut frame)
            .map_err(|e| SaveError::Damaged(e.to_string()))?;
        window.extend_from_slice(&frame);
        match scan(&window, f, false) {
            Scan::Found(t) => return Ok(Some(t)),
            Scan::Rejected => return Err(SaveError::Unrecognised(UNRECOGNISED.into())),
            Scan::More { keep_from } => {
                window.drain(..keep_from);
            }
        }
    }
    match scan(&window, f, true) {
        Scan::Found(t) => Ok(Some(t)),
        Scan::Rejected => Err(SaveError::Unrecognised(UNRECOGNISED.into())),
        Scan::More { .. } => Ok(None),
    }
}

/// The save file for a save name in `games_dir`; `None` for a name that is not a plain file name (it must never lead
/// out of the folder).
pub fn save_path(games_dir: &Path, save_name: &str) -> Option<PathBuf> {
    let plain = !save_name.is_empty() && save_name != "." && save_name != ".." && !save_name.contains(['/', '\\', ':', '\0']);
    plain.then(|| games_dir.join(format!("{save_name}.fm")))
}

/// Where the game keeps its saves: `Documents` and `OneDrive\Documents` under `home`, in
/// `Sports Interactive\Football Manager NN\games` (NN is the number in `game`, "FM27" for 27). A folder given by the
/// user (`FM_GAMES`) is the only one.
pub fn games_dirs(home: &Path, game: &str, chosen: Option<&str>) -> Vec<PathBuf> {
    if let Some(dir) = chosen.filter(|d| !d.is_empty()) {
        return vec![PathBuf::from(dir)];
    }
    let number: String = game.chars().filter(|c| c.is_ascii_digit()).collect();
    if number.is_empty() {
        return Vec::new();
    }
    let rest = Path::new("Sports Interactive").join(format!("Football Manager {number}")).join("games");
    vec![home.join("Documents").join(&rest), home.join("OneDrive").join("Documents").join(&rest)]
}
