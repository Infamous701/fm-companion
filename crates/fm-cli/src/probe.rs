//! `fm-cli probe`: dump the memory of one object, slot by slot, and show which slots hold
//! strings. This is how unknown fields are found (compare against what the game shows).

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use fm_scan::{class_of, classify, collect_candidates, find_players, strings, RttiAbi};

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
    #[arg(long, conflicts_with = "uid")]
    addr: Option<String>,

    /// Dump the object that this player's `--follow` pointer leads to.
    #[arg(long)]
    uid: Option<u32>,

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

pub fn run(args: &Args) -> Result<()> {
    let s = Session::open(&args.process, &args.module, &args.layouts)?;
    let selection = s.selection()?;
    let layout = selection.layout();
    let range = s.module.base..s.module.base + s.module.size;
    let text = layout.abi("string_text")?.get();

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
            println!("player       uid {uid} at 0x{:X}; person.{} at 0x{at:X}", r.p, args.follow);
            let target = s.mem.read_u64(at).with_context(|| format!("reading person.{}", args.follow))?;
            if target == 0 {
                bail!("person.{} is a null pointer", args.follow);
            }
            target
        }
        (None, None) => bail!("give --addr or --uid"),
    };

    let abi = RttiAbi::from_layout(layout)?;
    match s.mem.read_u64(addr).ok().and_then(|vt| class_of(s.mem.as_ref(), &range, &abi, vt)) {
        Some(c) => println!("object       0x{addr:X}  class {} (part at 0x{:X})", c.type_name, c.class_offset),
        None => println!("object       0x{addr:X}  (no RTTI class at +0)"),
    }

    let bytes = s.mem.read_vec(addr, args.len).context("reading the object")?;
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
            if let Some(t) = strings::indirect(s.mem.as_ref(), addr + off, text, STRING_MAX).filter(|t| printable(t)) {
                notes.push(format!("indirect string {t:?}"));
            }
            if let Some(t) = strings::nested(s.mem.as_ref(), addr + off, text, STRING_MAX).filter(|t| printable(t)) {
                notes.push(format!("nested string {t:?}"));
            }
        } else if v != 0 {
            notes.push(format!("small value: u32 {} / {}", v as u32, (v >> 32) as u32));
        }
        println!("  +0x{off:<5X} 0x{v:016X}  {}", notes.join("; "));
    }
    println!("(read-only; nothing was written)");
    Ok(())
}
