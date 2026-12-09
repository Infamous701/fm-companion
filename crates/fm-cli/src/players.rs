//! `fm-cli players`: decode players from the running game and print full profiles, so they can
//! be compared with the game's own screens (build step 5).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{bail, Result};
use fm_scan::{classify, collect_candidates, decode_player, find_players, LinkStatus, Linker, PlayerRecord};

use crate::pick::{pick, PickArgs};
use crate::session::Session;
use crate::show;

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

    #[command(flatten)]
    pick: PickArgs,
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

    let t = Instant::now();
    let regions = s.data_regions()?;
    let range = s.module.base..s.module.base + s.module.size;
    let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
    let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
    let refs = find_players(s.mem.as_ref(), layout, &cands, &classes)?;
    println!("players      {} found  [{:.2}s]", refs.len(), t.elapsed().as_secs_f64());
    if refs.is_empty() {
        bail!("no players recognised; is a save loaded?");
    }

    // How far does each player's contract -> team -> club -> competition chain resolve?
    let linker = Linker::new(s.mem.as_ref(), layout, range)?;
    let t = Instant::now();
    let mut status: BTreeMap<LinkStatus, usize> = BTreeMap::new();
    for r in &refs {
        *status.entry(linker.check(r.p)).or_default() += 1;
    }
    println!("links        chain from each player to club and division  [{:.2}s]", t.elapsed().as_secs_f64());
    for (st, n) in &status {
        println!("  {n:>8}  {}", st.describe());
    }

    let chosen = pick(s.mem.as_ref(), layout, &refs, &args.pick)?;

    let mut decoded = 0;
    for (i, r) in chosen.iter().enumerate() {
        match decode_player(s.mem.as_ref(), layout, r) {
            Ok(rec) => {
                print_player(i + 1, &rec);
                show::contract(linker.contract(r.p));
                decoded += 1;
            }
            Err(e) => println!("\n#{} uid {}: could not decode: {e}", i + 1, r.uid),
        }
    }

    println!("\ndecoded      {decoded} of {} players  [{:.2}s total]", chosen.len(), total.elapsed().as_secs_f64());
    println!("             (read-only; nothing was written)");
    println!();
    println!("To verify: find each player in FM (Search, or their club's squad) and compare name, nation,");
    println!("birth date, height, positions, and the attribute values shown in FM with the profile above.");
    println!("CA and PA are hidden in the game, so they can only be checked in the editor or by sanity.");
    Ok(())
}

fn print_player(n: usize, r: &PlayerRecord) {
    println!("\n#{n}  {}   uid {}   [{} @ 0x{:X}]", r.name, r.uid, r.kind, r.address);
    println!(
        "     {}   born {}   nation {}   height {}",
        show::gender(r.is_female),
        show::date(r.birth),
        show::nation(&r.nation, &r.nation_code),
        r.height_cm.map(|h| format!("{h} cm")).unwrap_or_else(|| "unknown".into())
    );
    println!(
        "     CA {}   PA {}   reputation home {} / current {} / world {}",
        r.ca, r.pa, r.home_reputation, r.current_reputation, r.world_reputation
    );

    let mut pos: Vec<&(String, u8)> = r.positions.iter().filter(|(_, v)| *v >= 1).collect();
    pos.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    let pos: Vec<String> = pos.iter().map(|(k, v)| format!("{k} {v}")).collect();
    println!("     positions  {}", if pos.is_empty() { "none above 0".into() } else { pos.join(", ") });

    show::attributes("attributes", &r.attributes);
}
