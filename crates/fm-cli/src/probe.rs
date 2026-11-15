//! `fm-cli probe`: dump the memory of one object, slot by slot, and show which slots hold
//! strings. This is how unknown fields are found (compare against what the game shows).

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use fm_scan::{class_of, classify, collect_candidates, find_players, strings, Linker, RttiAbi};

use crate::session::Session;

const CHUNK_BYTES: usize = 1 << 20;
const STRING_MAX: usize = 64;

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

    /// Dump this address (hex, e.g. 0x166EB6BFAB8).
    #[arg(long, conflicts_with_all = ["uid", "club_uid"])]
    addr: Option<String>,

    /// Dump the object that this player's `--follow` pointer leads to.
    #[arg(long)]
    uid: Option<u32>,

    /// Dump the club object with this unique ID. Give it twice to compare two clubs: the bytes that
    /// differ are listed at the end (pointers are skipped).
    #[arg(long, conflicts_with = "uid")]
    club_uid: Vec<u32>,

    /// Read the byte at this offset (hex) of every club object and count the values; with `--out`, write
    /// `uid,value` for every club to that file. Used to check a field across the whole game.
    #[arg(long)]
    club_byte: Option<String>,

    /// File for `--club-byte`.
    #[arg(long)]
    out: Option<PathBuf>,

    /// Person field (a pointer in the layout's `person` section) to follow from the player.
    #[arg(long, default_value = "nation")]
    follow: String,

    /// Bytes to dump.
    #[arg(long, default_value_t = 0x80)]
    len: usize,
}

fn printable(s: &str) -> bool {
    s.chars().count() >= 2 && s.chars().all(|c| !c.is_control())
}

/// Counts the values of one byte over every club object, and optionally writes them to a file.
fn club_byte(s: &Session, layout: &fm_layout::Layout, range: &std::ops::Range<u64>, off: &str, out: Option<&std::path::Path>) -> Result<()> {
    let off = u64::from_str_radix(off.trim_start_matches("0x").trim_start_matches("0X"), 16)
        .with_context(|| format!("'{off}' is not a hex offset"))?;
    let regions = s.data_regions()?;
    let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
    let classes = classify(s.mem.as_ref(), layout, range, &cands)?.classes;
    let club_class = layout.class_names.get("club").context("the layout has no club class name")?;
    let linker = Linker::new(s.mem.as_ref(), layout, range.clone())?;
    let mut counts = std::collections::BTreeMap::<u8, usize>::new();
    let mut lines = String::from("uid,value\n");
    for c in classes.iter().filter(|c| &c.info.type_name == club_class) {
        for &p in cands.by_target.get(&c.info.vtable).into_iter().flatten() {
            let (Some(uid), Ok(b)) = (linker.uid(p), s.mem.read_vec(p + off, 1)) else {
                continue;
            };
            *counts.entry(b[0]).or_default() += 1;
            lines.push_str(&format!("{uid},{}\n", b[0]));
        }
    }
    for (v, n) in &counts {
        println!("club +0x{off:X} = {v:#04x}: {n} clubs");
    }
    if let Some(path) = out {
        std::fs::write(path, lines).with_context(|| format!("writing {}", path.display()))?;
        println!("wrote {}", path.display());
    }
    println!("(read-only; nothing was written to the game)");
    Ok(())
}

pub fn run(args: &Args) -> Result<()> {
    let s = Session::open(&args.process, &args.module, &args.layouts)?;
    let selection = s.selection()?;
    let layout = selection.layout();
    let range = s.module.base..s.module.base + s.module.size;
    let text = layout.abi("string_text")?.get();

    if let Some(off) = &args.club_byte {
        return club_byte(&s, layout, &range, off, args.out.as_deref());
    }

    let mut targets: Vec<u64> = Vec::new();
    let addr = match (&args.addr, args.uid) {
        (Some(a), _) => {
            u64::from_str_radix(a.trim_start_matches("0x").trim_start_matches("0X"), 16)
                .with_context(|| format!("'{a}' is not a hex address"))?
        }
        (None, Some(uid)) => {
            let regions = s.data_regions()?;
            let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
            let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
            let refs = find_players(s.mem.as_ref(), layout, &cands, &classes)?;
            let r = refs
                .iter()
                .find(|r| r.uid == uid)
                .with_context(|| format!("no player with uid {uid}"))?;
            let field = layout.field("person", &args.follow)?;
            let at = r.p + field.offset.get();
            println!(
                "player       uid {uid} at 0x{:X}; person.{} at 0x{at:X}",
                r.p, args.follow
            );
            let target = s
                .mem
                .read_u64(at)
                .with_context(|| format!("reading person.{}", args.follow))?;
            if target == 0 {
                bail!("person.{} is a null pointer", args.follow);
            }
            target
        }
        (None, None) if !args.club_uid.is_empty() => {
            let regions = s.data_regions()?;
            let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
            let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
            let club_class = layout
                .class_names
                .get("club")
                .context("the layout has no club class name")?;
            let linker = Linker::new(s.mem.as_ref(), layout, range.clone())?;
            for want in &args.club_uid {
                let found = classes
                    .iter()
                    .filter(|c| &c.info.type_name == club_class)
                    .flat_map(|c| cands.by_target.get(&c.info.vtable).into_iter().flatten())
                    .copied()
                    .find(|&p| linker.uid(p) == Some(*want));
                match found {
                    Some(p) => {
                        println!("club         uid {want} at 0x{p:X}");
                        targets.push(p);
                    }
                    None => bail!("no club object with uid {want}"),
                }
            }
            targets[0]
        }
        (None, None) => bail!("give --addr, --uid or --club-uid"),
    };
    if targets.is_empty() {
        targets.push(addr);
    }

    let abi = RttiAbi::from_layout(layout)?;
    let mut dumped: Vec<Vec<u8>> = Vec::new();
    for &addr in &targets {
        match s
            .mem
            .read_u64(addr)
            .ok()
            .and_then(|vt| class_of(s.mem.as_ref(), &range, &abi, vt))
        {
            Some(c) => println!(
                "object       0x{addr:X}  class {} (part at 0x{:X})",
                c.type_name, c.class_offset
            ),
            None => println!("object       0x{addr:X}  (no RTTI class at +0)"),
        }

        let bytes = s
            .mem
            .read_vec(addr, args.len)
            .context("reading the object")?;
        dumped.push(bytes.clone());
        println!("  offset  value             notes");
        for (i, slot) in bytes.chunks_exact(8).enumerate() {
            let off = (i * 8) as u64;
            let v = u64::from_le_bytes(slot.try_into().unwrap());
            let mut notes = Vec::new();
            if range.contains(&v) {
                notes.push("-> game_plugin".to_string());
            } else if v > 0x10000 && s.mem.read_u64(v).is_ok() {
                notes.push("-> readable".into());
            }
            if v > 0x10000 {
                if let Some(t) = strings::indirect(s.mem.as_ref(), addr + off, text, STRING_MAX)
                    .filter(|t| printable(t))
                {
                    notes.push(format!("indirect string {t:?}"));
                }
                if let Some(t) = strings::nested(s.mem.as_ref(), addr + off, text, STRING_MAX)
                    .filter(|t| printable(t))
                {
                    notes.push(format!("nested string {t:?}"));
                }
            } else if v != 0 {
                notes.push(format!(
                    "small value: u32 {} / {}",
                    v as u32,
                    (v >> 32) as u32
                ));
            }
            println!("  +0x{off:<5X} 0x{v:016X}  {}", notes.join("; "));
        }
    }

    if dumped.len() >= 2 {
        // bytes that differ between the first two objects, leaving out slots that look like pointers
        let is_ptr = |v: u64| v > 0x10000 && s.mem.read_u64(v).is_ok();
        println!(
            "
bytes that differ between 0x{:X} and 0x{:X} (pointer slots skipped):",
            targets[0], targets[1]
        );
        let mut any = false;
        for (i, (a, b)) in dumped[0]
            .chunks_exact(8)
            .zip(dumped[1].chunks_exact(8))
            .enumerate()
        {
            let (va, vb) = (
                u64::from_le_bytes(a.try_into().unwrap()),
                u64::from_le_bytes(b.try_into().unwrap()),
            );
            if va == vb || is_ptr(va) || is_ptr(vb) {
                continue;
            }
            for j in 0..8 {
                if a[j] != b[j] {
                    any = true;
                    println!("  +0x{:X}  {:#04x} vs {:#04x}", i * 8 + j, a[j], b[j]);
                }
            }
        }
        if !any {
            println!("  none");
        }
    }
    println!("(read-only; nothing was written)");
    Ok(())
}
