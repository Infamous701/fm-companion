//! `fm-cli find-seq`: find every place the game stores a run of numbers at one fixed stride, and name the object
//! each run sits in.
//!
//! Used to find records with no known layout, such as a player's season-by-season history: give the values a
//! screen shows in order (`--values 38,37,36,32,34`), and every place where they sit `stride` bytes apart, as 1-, 2-
//! or 4-byte unsigned numbers, in that order or reversed, is printed with the stride and the owning object.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{bail, Result};
use fm_scan::{class_of, ClassInfo, RttiAbi};

use crate::session::Session;

const CHUNK_BYTES: usize = 1 << 20;
/// Overlap kept between chunks, so a run that crosses a chunk boundary is still found.
const OVERLAP: usize = 4096;
/// Stop after this many runs (a common pattern would otherwise flood the output).
const MAX_HITS: usize = 2_000;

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

    /// The values, in the order a screen lists them, comma separated (at least 3).
    #[arg(long, value_delimiter = ',')]
    values: Vec<u32>,

    /// Byte widths to try (1, 2, 4).
    #[arg(long, value_delimiter = ',', default_value = "1,2,4")]
    widths: Vec<usize>,

    /// Largest stride (bytes between one value and the next) to try.
    #[arg(long, default_value_t = 256)]
    max_stride: usize,

    /// How far back (bytes) to look for the vtable of the object a run sits in.
    #[arg(long, default_value_t = 0x800)]
    back: u64,
}

/// Every `(offset, stride, reversed)` in `buf` where `values` (or `values` reversed) sit as little-endian `width`-byte
/// numbers `stride` bytes apart, starting before `limit` (runs that start in the overlap are left to the next chunk).
/// A stride is never smaller than the width.
pub fn find_runs(buf: &[u8], limit: usize, values: &[u32], width: usize, max_stride: usize) -> Vec<(usize, usize, bool)> {
    let read = |at: usize| -> Option<u32> {
        let b = buf.get(at..at + width)?;
        Some(match width {
            1 => u32::from(b[0]),
            2 => u32::from(u16::from_le_bytes([b[0], b[1]])),
            _ => u32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        })
    };
    let rev: Vec<u32> = values.iter().rev().copied().collect();
    let mut out = Vec::new();
    for start in 0..limit.min(buf.len()) {
        let Some(first) = read(start) else { break };
        for (seq, reversed) in [(values, false), (&rev[..], true)] {
            if first != seq[0] {
                continue;
            }
            for stride in (width..=max_stride).step_by(width) {
                if seq[1..].iter().enumerate().all(|(i, &v)| read(start + (i + 1) * stride) == Some(v)) {
                    out.push((start, stride, reversed));
                }
            }
        }
    }
    out
}

pub fn run(args: &Args) -> Result<()> {
    if args.values.len() < 3 {
        bail!("give at least 3 values, e.g. --values 38,37,36,32");
    }
    if let Some(w) = args.widths.iter().find(|w| ![1, 2, 4].contains(w)) {
        bail!("width {w} is not 1, 2 or 4");
    }
    let s = Session::open(&args.process, &args.module, Some(&args.layouts))?;
    let selection = s.selection()?;
    let layout = selection.layout();
    let range = s.module.base..s.module.base + s.module.size;
    let abi = RttiAbi::from_layout(layout)?;

    let t = Instant::now();
    let regions = s.data_regions()?;
    let mut hits: Vec<(u64, usize, usize, bool)> = Vec::new();
    let mut buf = vec![0u8; CHUNK_BYTES + OVERLAP];
    'regions: for r in &regions {
        let mut addr = r.base;
        while addr < r.end() {
            let step = ((r.end() - addr) as usize).min(CHUNK_BYTES);
            let len = ((r.end() - addr) as usize).min(CHUNK_BYTES + OVERLAP);
            let chunk = &mut buf[..len];
            if s.mem.read(addr, chunk).is_ok() {
                for &w in &args.widths {
                    for (off, stride, rev) in find_runs(chunk, step, &args.values, w, args.max_stride) {
                        hits.push((addr + off as u64, w, stride, rev));
                        if hits.len() >= MAX_HITS {
                            break 'regions;
                        }
                    }
                }
            }
            addr += step as u64;
        }
    }
    println!("found        {} runs of {:?}  [{:.1}s]", hits.len(), args.values, t.elapsed().as_secs_f64());

    let mut cache: HashMap<u64, Option<ClassInfo>> = HashMap::new();
    for (h, w, stride, rev) in &hits {
        let mut owner = String::from("(no object vtable found)");
        let mut k = 0;
        while k <= args.back {
            let Some(slot) = (h & !7).checked_sub(k) else { break };
            if let Ok(v) = s.mem.read_u64(slot) {
                if range.contains(&v) {
                    let info = cache.entry(v).or_insert_with(|| class_of(s.mem.as_ref(), &range, &abi, v)).clone();
                    if let Some(c) = info {
                        let object = slot.saturating_sub(u64::from(c.class_offset));
                        owner = format!("{} @ 0x{object:X} +{:#X}", c.type_name, h - object);
                        break;
                    }
                }
            }
            k += 8;
        }
        println!("  0x{h:X}  width {w}  stride {stride:>3}  {}  {owner}", if *rev { "reversed" } else { "in order" });
    }
    if hits.len() >= MAX_HITS {
        println!("  (stopped at {MAX_HITS} runs; give more values)");
    }
    println!("(read-only; nothing was written to the game)");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_run_at_a_stride_in_order_and_reversed() {
        let mut buf = vec![0u8; 64];
        // u16 values 38, 37, 36 every 6 bytes from offset 4
        for (i, v) in [38u16, 37, 36].iter().enumerate() {
            buf[4 + i * 6..6 + i * 6].copy_from_slice(&v.to_le_bytes());
        }
        assert_eq!(find_runs(&buf, 64, &[38, 37, 36], 2, 16), vec![(4, 6, false)]);
        assert_eq!(find_runs(&buf, 64, &[36, 37, 38], 2, 16), vec![(4, 6, true)]);
        assert!(find_runs(&buf, 64, &[38, 37, 35], 2, 16).is_empty());
    }

    #[test]
    fn runs_starting_past_the_limit_are_left_to_the_next_chunk() {
        let buf = [9u8, 8, 7, 0, 9, 8, 7];
        assert_eq!(find_runs(&buf, 4, &[9, 8, 7], 1, 1), vec![(0, 1, false)]);
        assert_eq!(find_runs(&buf, 5, &[9, 8, 7], 1, 1), vec![(0, 1, false), (4, 1, false)]);
    }
}
