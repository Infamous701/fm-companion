//! `fm-cli raw-attributes`: read every player from the running game and write his CA, PA, position
//! ratings and attributes *as stored* (0-100, before the game divides by five for display) to a CSV.
//! A research tool for `docs/potential.md` (CA from attributes). Reads the game only; writes only
//! the CSV, never the database.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{bail, Context, Result};
use fm_scan::{classify, collect, collect_candidates, read_clock};

use crate::session::Session;

const CHUNK_BYTES: usize = 1 << 20;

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

    /// CSV file to write.
    #[arg(long, default_value = "raw-attributes.csv")]
    out: PathBuf,
}

/// A CSV field: quoted when it holds a comma, quote or line break.
fn field(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

pub fn run(args: &Args) -> Result<()> {
    let total = Instant::now();
    let s = Session::open(&args.process, &args.module, Some(&args.layouts))?;
    let selection = s.selection()?;
    let layout = selection.layout();
    println!(
        "attached     {} (pid {}), {} {}, layout {}{}",
        args.process,
        s.pid,
        s.module.name,
        s.version,
        layout.id,
        if selection.is_exact() { "" } else { " NEAREST, UNVERIFIED" }
    );

    let regions = s.data_regions()?;
    let range = s.module.base..s.module.base + s.module.size;
    let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
    let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
    let date = read_clock(s.mem.as_ref(), layout, &cands, &classes)?.current_iso().unwrap_or_default();
    let c = collect(s.mem.as_ref(), layout, range, &cands, &classes)?;
    let Some((first, _)) = c.players.first() else {
        bail!("no players read; is a save loaded?");
    };
    let positions: Vec<&str> = first.positions.iter().map(|(k, _)| k.as_str()).collect();
    let attributes: Vec<&str> = first.attributes.iter().map(|a| a.name.as_str()).collect();

    let file = File::create(&args.out).with_context(|| format!("creating {}", args.out.display()))?;
    let mut w = BufWriter::new(file);
    let mut header = vec!["uid", "name", "birth_date", "female", "ca", "pa", "game_date"];
    header.extend(positions.iter().map(|p| *p));
    header.extend(attributes.iter().map(|a| *a));
    writeln!(w, "{}", header.join(","))?;
    let mut written = 0usize;
    for (p, _) in &c.players {
        // Every player has the same keys in the same order (they come from the layout).
        if p.positions.len() != positions.len() || p.attributes.len() != attributes.len() {
            bail!("player {} has a different set of positions or attributes", p.uid);
        }
        let mut row = vec![
            p.uid.to_string(),
            field(&p.name),
            p.birth.and_then(|b| b.iso()).unwrap_or_default(),
            u8::from(p.is_female).to_string(),
            p.ca.to_string(),
            p.pa.to_string(),
            date.clone(),
        ];
        row.extend(p.positions.iter().map(|(_, v)| v.to_string()));
        row.extend(p.attributes.iter().map(|a| a.raw.to_string()));
        writeln!(w, "{}", row.join(","))?;
        written += 1;
    }
    w.flush()?;
    println!(
        "wrote        {} players to {} (attributes as stored, 0-100)  [{:.1}s]",
        written,
        args.out.display(),
        total.elapsed().as_secs_f64()
    );
    println!("             (the game was only read)");
    Ok(())
}
