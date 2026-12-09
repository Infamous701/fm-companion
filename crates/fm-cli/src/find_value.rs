//! `fm-cli find-value`: find every place the game stores a given date (`fm_date`: year in the
//! high 16 bits, day of the year in the low 9), and name the object each hit sits in.
//!
//! Used to find fields with no known offset, starting with the in-game date: run it with the
//! date FM shows and `--save`, advance one day in FM, run it with the new date and `--previous`.
//! The addresses left are the ones that moved by exactly one day.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{bail, Context, Result};
use fm_scan::{class_of, ClassInfo, RttiAbi};

use crate::session::Session;

const CHUNK_BYTES: usize = 1 << 20;
/// Bits of an `fm_date` that hold the day of the year.
const DAY_MASK: u32 = 0x1FF;
/// Do not classify more hits than this (each looks backwards for its object's vtable).
const MAX_CLASSIFIED: usize = 200_000;

#[derive(clap::Args)]
pub struct Args {
    /// Name of the game's process.
    #[arg(long, default_value = "fm.exe")]
    process: String,

    /// Name of the game module.
    #[arg(long, default_value = "game_plugin.dll")]
    module: String,

    /// Directory holding the layout files.
    #[arg(long, default_value = "layouts")]
    layouts: PathBuf,

    /// The date to look for, as FM shows it: yyyy-mm-dd.
    #[arg(long)]
    date: String,

    /// Write the addresses found to this file (one per line), for a later --previous run.
    #[arg(long)]
    save: Option<PathBuf>,

    /// Keep only addresses listed in this file (from an earlier --save run).
    #[arg(long)]
    previous: Option<PathBuf>,

    /// How far back (bytes) to look for the vtable of the object a hit sits in.
    #[arg(long, default_value_t = 0x800)]
    back: u64,

    /// How many groups to print.
    #[arg(long, default_value_t = 40)]
    show: usize,
}

/// `yyyy-mm-dd` to (year, day of year).
fn parse_date(s: &str) -> Result<(u32, u32)> {
    let parts: Vec<u32> = s
        .split('-')
        .map(|p| p.parse::<u32>())
        .collect::<std::result::Result<_, _>>()
        .with_context(|| format!("'{s}' is not a date like 2026-07-01"))?;
    let [y, m, d] = parts[..] else { bail!("'{s}' is not a date like 2026-07-01") };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let months = [31, if leap { 29 } else { 28 }, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if !(1..=12).contains(&m) || d == 0 || d > months[(m - 1) as usize] {
        bail!("'{s}' is not a valid date");
    }
    let day = months[..(m - 1) as usize].iter().sum::<u32>() + d;
    Ok((y, day))
}

fn is_date(v: u32, year: u32, day: u32) -> bool {
    v >> 16 == year && v & DAY_MASK == day
}

struct Owner {
    class: String,
    /// Bytes from the start of the complete object to the hit.
    offset_in_object: u64,
}

pub fn run(args: &Args) -> Result<()> {
    let (year, day) = parse_date(&args.date)?;
    let s = Session::open(&args.process, &args.module, Some(&args.layouts))?;
    let selection = s.selection()?;
    let layout = selection.layout();
    let range = s.module.base..s.module.base + s.module.size;
    println!(
        "looking for  {} = year {year}, day {day} (fm_date {:#010X} with any of bits 9-15)",
        args.date,
        (year << 16) | day
    );

    // ---- every 4-byte-aligned u32 in game data that decodes to the date
    let t = Instant::now();
    let regions = s.data_regions()?;
    let mut hits: Vec<(u64, u32)> = Vec::new();
    let mut buf = vec![0u8; CHUNK_BYTES];
    for r in &regions {
        let mut addr = r.base;
        while addr < r.end() {
            let len = ((r.end() - addr) as usize).min(CHUNK_BYTES);
            let chunk = &mut buf[..len];
            if s.mem.read(addr, chunk).is_ok() {
                for (i, w) in chunk.chunks_exact(4).enumerate() {
                    let v = u32::from_le_bytes(w.try_into().unwrap());
                    if is_date(v, year, day) {
                        hits.push((addr + (i as u64) * 4, v));
                    }
                }
            }
            addr += len as u64;
        }
    }
    println!("found        {} places  [{:.1}s]", hits.len(), t.elapsed().as_secs_f64());

    if let Some(prev) = &args.previous {
        let text = std::fs::read_to_string(prev).with_context(|| format!("reading {}", prev.display()))?;
        let earlier: HashSet<u64> = text
            .lines()
            .filter_map(|l| u64::from_str_radix(l.trim().trim_start_matches("0x"), 16).ok())
            .collect();
        hits.retain(|(a, _)| earlier.contains(a));
        println!("kept         {} that were also in {} ({} there)", hits.len(), prev.display(), earlier.len());
    }

    if let Some(path) = &args.save {
        let text: String = hits.iter().map(|(a, _)| format!("{a:X}\n")).collect();
        std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))?;
        println!("saved        {} addresses to {}", hits.len(), path.display());
    }

    // ---- which object does each hit sit in?
    let t = Instant::now();
    let abi = RttiAbi::from_layout(layout)?;
    let mut cache: HashMap<u64, Option<ClassInfo>> = HashMap::new();
    let owner = |h: u64, cache: &mut HashMap<u64, Option<ClassInfo>>| -> Option<Owner> {
        let start = h & !7;
        let mut k = 0;
        while k <= args.back {
            let slot = start.checked_sub(k)?;
            if let Ok(v) = s.mem.read_u64(slot) {
                if range.contains(&v) {
                    let info = cache
                        .entry(v)
                        .or_insert_with(|| class_of(s.mem.as_ref(), &range, &abi, v))
                        .clone();
                    if let Some(c) = info {
                        let object = slot.checked_sub(u64::from(c.class_offset))?;
                        return Some(Owner { class: c.type_name, offset_in_object: h - object });
                    }
                }
            }
            k += 8;
        }
        None
    };

    // Group by (class, offset in object, raw value): a field that is the game's current date
    // should be a small group, often a single object.
    let mut groups: BTreeMap<(String, u64, u32), (usize, u64)> = BTreeMap::new();
    let mut unclassified = 0;
    for &(h, v) in hits.iter().take(MAX_CLASSIFIED) {
        match owner(h, &mut cache) {
            Some(o) => {
                let e = groups.entry((o.class, o.offset_in_object, v)).or_insert((0, h));
                e.0 += 1;
            }
            None => unclassified += 1,
        }
    }
    let mut list: Vec<_> = groups.into_iter().collect();
    list.sort_by(|a, b| a.1 .0.cmp(&b.1 .0).then(a.0.cmp(&b.0)));
    println!(
        "classified   {} groups; {} hits with no object vtable within {:#X} bytes  [{:.1}s]",
        list.len(),
        unclassified,
        args.back,
        t.elapsed().as_secs_f64()
    );
    println!("  {:>7}  {:<44} {:>8}  {:>10}  example address", "count", "object class", "offset", "raw");
    for ((class, off, raw), (count, example)) in list.iter().take(args.show) {
        println!("  {count:>7}  {class:<44} {:>8}  {raw:#010X}  0x{example:X}", format!("+{off:#X}"));
    }
    if list.len() > args.show {
        println!("  ... {} more groups (largest last; raise --show to see them)", list.len() - args.show);
    }
    if hits.len() > MAX_CLASSIFIED {
        println!("  (only the first {MAX_CLASSIFIED} hits were classified)");
    }
    println!("(read-only; nothing was written to the game)");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_parse_to_day_of_year() {
        assert_eq!(parse_date("2026-01-01").unwrap(), (2026, 1));
        assert_eq!(parse_date("2026-07-01").unwrap(), (2026, 182));
        assert_eq!(parse_date("2028-03-01").unwrap(), (2028, 61)); // leap year
        assert_eq!(parse_date("2026-12-31").unwrap(), (2026, 365));
        for bad in ["2026-13-01", "2026-02-29", "2026-00-10", "26-7-1x", "2026/07/01"] {
            assert!(parse_date(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn matching_ignores_bits_between_day_and_year() {
        let d = (2026 << 16) | 182;
        assert!(is_date(d, 2026, 182));
        assert!(is_date(d | 0x0600, 2026, 182)); // extra bits 9-15
        assert!(!is_date(d, 2026, 183));
        assert!(!is_date(d, 2027, 182));
    }
}
