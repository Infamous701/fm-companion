//! `fm-cli stats-hist`: research for the players' season statistics. The game keeps them in a file in its Temporary
//! folder (`player_stats_hist_dt.cmt`, 168-byte records) and holds in memory only an index: a vector with one
//! `{begin, end, capacity}` list per row, each list the file offsets (u32) of that row's records. This dumps that
//! index to a CSV (`row,offset;offset;…`) so the records can be matched to people outside the game.

use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{bail, Context, Result};

use crate::session::Session;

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

    /// Address (hex) of the `{begin, end, capacity}` triple that holds the index's vector of lists.
    #[arg(long)]
    index: String,

    /// CSV file to write.
    #[arg(long)]
    out: PathBuf,
}

fn hex(s: &str) -> Result<u64> {
    u64::from_str_radix(s.trim_start_matches("0x").trim_start_matches("0X"), 16).with_context(|| format!("'{s}' is not a hex address"))
}

pub fn run(args: &Args) -> Result<()> {
    let s = Session::open(&args.process, &args.module, Some(&args.layouts))?;
    let at = hex(&args.index)?;
    let begin = s.mem.read_u64(at)?;
    let end = s.mem.read_u64(at + 8)?;
    if end < begin || (end - begin) % 24 != 0 || end - begin > 64 << 20 {
        bail!("0x{at:X} does not hold a vector of 24-byte lists (begin 0x{begin:X}, end 0x{end:X})");
    }
    let t = Instant::now();
    let table = s.mem.read_vec(begin, (end - begin) as usize)?;
    let mut out = std::io::BufWriter::new(std::fs::File::create(&args.out)?);
    writeln!(out, "row,offsets")?;
    let (mut rows, mut records) = (0usize, 0usize);
    for (row, e) in table.chunks_exact(24).enumerate() {
        let b = u64::from_le_bytes(e[0..8].try_into().unwrap());
        let n = u64::from_le_bytes(e[8..16].try_into().unwrap()).saturating_sub(b);
        if b == 0 || n == 0 || n % 4 != 0 || n > 1 << 16 {
            continue;
        }
        let Ok(list) = s.mem.read_vec(b, n as usize) else { continue };
        let offs: Vec<String> = list.chunks_exact(4).map(|w| format!("{:X}", u32::from_le_bytes(w.try_into().unwrap()))).collect();
        records += offs.len();
        rows += 1;
        writeln!(out, "{row},{}", offs.join(";"))?;
    }
    println!("index        {} lists, {rows} with records, {records} records  [{:.1}s]", table.len() / 24, t.elapsed().as_secs_f64());
    println!("wrote        {}", args.out.display());
    println!("(read-only; nothing was written to the game)");
    Ok(())
}
