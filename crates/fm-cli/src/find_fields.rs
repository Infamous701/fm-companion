//! `fm-cli find-fields`: find every place several values sit at fixed distances from one another, and dump the bytes
//! around each.
//!
//! Research for records with a guessed layout, such as a season statistics record that names a team and a season:
//! `--field 0x09:4:7842 --field 0x13:2:2030` finds each spot where a 4-byte 7842 sits 0x09 bytes past the spot and a
//! 2-byte 2030 sits 0x13 bytes past it. The distances are given on the command line for the search; nothing here is a
//! layout offset. Reads only.

use std::path::PathBuf;
use std::time::Instant;

use anyhow::{bail, Context, Result};

use crate::session::Session;

const CHUNK_BYTES: usize = 1 << 20;
/// Overlap kept between chunks, so a match that crosses a chunk boundary is still found.
const OVERLAP: usize = 4096;
/// Stop after this many matches.
const MAX_HITS: usize = 5_000;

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

    /// A value to find: `distance:width:value` (distance in bytes from the match's start, decimal or 0x hex; width 1,
    /// 2 or 4; the value unsigned). Give one or more.
    #[arg(long = "field")]
    fields: Vec<String>,

    /// How many bytes to dump from the match's start (0 for none).
    #[arg(long, default_value_t = 0xA8)]
    dump: usize,

    /// How many matches to print.
    #[arg(long, default_value_t = 40)]
    show: usize,

    /// Only the first field's distance counts: every other value may sit anywhere within this many bytes of the first
    /// (before or after), at any distance. For values whose layout is not known.
    #[arg(long)]
    within: Option<usize>,
}

/// One value to find: `width` bytes, little-endian, `distance` bytes past the match's start.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Field {
    pub distance: usize,
    pub width: usize,
    pub value: u32,
}

fn number(s: &str) -> Result<u64> {
    let s = s.trim();
    Ok(match s.strip_prefix("0x") {
        Some(hex) => u64::from_str_radix(hex, 16)?,
        None => s.parse()?,
    })
}

/// `distance:width:value`, e.g. `0x13:2:2030`.
pub fn parse_field(s: &str) -> Result<Field> {
    let parts: Vec<&str> = s.split(':').collect();
    let [d, w, v] = parts[..] else { bail!("a field is distance:width:value, got {s}") };
    let width = number(w)? as usize;
    if ![1, 2, 4].contains(&width) {
        bail!("width {width} is not 1, 2 or 4");
    }
    Ok(Field { distance: number(d)? as usize, width, value: number(v).with_context(|| format!("value in {s}"))? as u32 })
}

fn read(buf: &[u8], at: usize, width: usize) -> Option<u32> {
    let b = buf.get(at..at + width)?;
    Some(match width {
        1 => u32::from(b[0]),
        2 => u32::from(u16::from_le_bytes([b[0], b[1]])),
        _ => u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
    })
}

/// Every start in `buf` before `limit` where all `fields` hold their values.
pub fn find_matches(buf: &[u8], limit: usize, fields: &[Field]) -> Vec<usize> {
    let Some((first, rest)) = fields.split_first() else { return Vec::new() };
    let mut out = Vec::new();
    for start in 0..limit.min(buf.len()) {
        if read(buf, start + first.distance, first.width) != Some(first.value) {
            continue;
        }
        if rest.iter().all(|f| read(buf, start + f.distance, f.width) == Some(f.value)) {
            out.push(start);
        }
    }
    out
}

/// Every start in `buf` before `limit` where the first field holds its value and each other field's value sits within
/// `within` bytes of it, at any distance (its own `distance` is ignored).
pub fn find_matches_near(buf: &[u8], limit: usize, fields: &[Field], within: usize) -> Vec<usize> {
    let Some((first, rest)) = fields.split_first() else { return Vec::new() };
    let mut out = Vec::new();
    for start in 0..limit.min(buf.len()) {
        let at = start + first.distance;
        if read(buf, at, first.width) != Some(first.value) {
            continue;
        }
        let lo = at.saturating_sub(within);
        let near = |f: &Field| (lo..=at + within).any(|q| q != at && read(buf, q, f.width) == Some(f.value));
        if rest.iter().all(near) {
            out.push(start);
        }
    }
    out
}

pub fn run(args: &Args) -> Result<()> {
    if args.fields.is_empty() {
        bail!("give at least one --field distance:width:value");
    }
    let fields: Vec<Field> = args.fields.iter().map(|f| parse_field(f)).collect::<Result<_>>()?;
    let s = Session::open(&args.process, &args.module, Some(&args.layouts))?;
    let t = Instant::now();
    let regions = s.data_regions()?;
    let mut hits: Vec<u64> = Vec::new();
    let mut buf = vec![0u8; CHUNK_BYTES + OVERLAP];
    'regions: for r in &regions {
        let mut addr = r.base;
        while addr < r.end() {
            let step = ((r.end() - addr) as usize).min(CHUNK_BYTES);
            let len = ((r.end() - addr) as usize).min(CHUNK_BYTES + OVERLAP);
            let chunk = &mut buf[..len];
            if s.mem.read(addr, chunk).is_ok() {
                let found = match args.within {
                    Some(w) => find_matches_near(chunk, step, &fields, w),
                    None => find_matches(chunk, step, &fields),
                };
                for off in found {
                    hits.push(addr + off as u64);
                    if hits.len() >= MAX_HITS {
                        break 'regions;
                    }
                }
            }
            addr += step as u64;
        }
    }
    println!("found        {} matches  [{:.1}s]", hits.len(), t.elapsed().as_secs_f64());
    let mut bytes = vec![0u8; args.dump];
    for &h in hits.iter().take(args.show) {
        println!("  0x{h:X}");
        if args.dump > 0 && s.mem.read(h, &mut bytes).is_ok() {
            for (i, row) in bytes.chunks(16).enumerate() {
                let hex: Vec<String> = row.iter().map(|b| format!("{b:02X}")).collect();
                println!("    +{:03X}  {}", i * 16, hex.join(" "));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_and_decimal() {
        assert_eq!(parse_field("0x13:2:2030").unwrap(), Field { distance: 0x13, width: 2, value: 2030 });
        assert_eq!(parse_field("9:4:7842").unwrap(), Field { distance: 9, width: 4, value: 7842 });
        assert!(parse_field("9:3:1").is_err());
        assert!(parse_field("9:4").is_err());
    }

    #[test]
    fn finds_every_start_where_all_fields_hold() {
        let mut buf = vec![0u8; 64];
        // a match at 10: 7842 (4 bytes) at +9, 2030 (2 bytes) at +0x13
        buf[19..23].copy_from_slice(&7842u32.to_le_bytes());
        buf[29..31].copy_from_slice(&2030u16.to_le_bytes());
        // only one of the two at 40
        buf[49..53].copy_from_slice(&7842u32.to_le_bytes());
        let fields = [parse_field("9:4:7842").unwrap(), parse_field("0x13:2:2030").unwrap()];
        assert_eq!(find_matches(&buf, buf.len(), &fields), vec![10]);
    }

    #[test]
    fn near_finds_the_other_values_at_any_distance_within_the_window() {
        let mut buf = vec![0u8; 64];
        buf[20..22].copy_from_slice(&450u16.to_le_bytes());
        buf[13] = 5; // 7 bytes before
        let fields = [parse_field("0:2:450").unwrap(), parse_field("0:1:5").unwrap()];
        assert_eq!(find_matches_near(&buf, buf.len(), &fields, 8), vec![20]);
        assert!(find_matches_near(&buf, buf.len(), &fields, 6).is_empty());
    }
}
