//! `fm-cli scan`: read the whole save from the running game and write it to the database
//! (build step 9). The work is in `fm-sync`, shared with the app; this prints its progress.

use std::path::PathBuf;

use anyhow::Result;
use fm_sync::{run_scan, Progress, ScanOptions};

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

    /// Database file to write (created if missing).
    #[arg(long, default_value = "fm-companion.db")]
    db: PathBuf,

    /// Name of your manager. Needed when the game holds more than one human manager with a job.
    #[arg(long)]
    save: Option<String>,

    /// Abort, writing nothing, if more than this percentage of people cannot be read.
    #[arg(long, default_value_t = 1.0)]
    max_failed_percent: f64,
}

pub fn run(args: &Args) -> Result<()> {
    let opts = ScanOptions {
        process: args.process.clone(),
        module: args.module.clone(),
        layouts: Some(args.layouts.clone()),
        db: args.db.clone(),
        save: args.save.clone(),
        managers: Default::default(),
        max_failed_percent: args.max_failed_percent,
        skip_if_save_unchanged: false,
    };
    run_scan(&opts, &mut |p| match p {
        Progress::Stage(_) => {}
        Progress::Line(l) => println!("{l}"),
        Progress::Warning(w) => println!("WARNING      {}", w.log_line()),
    })?;
    println!("             (the game was only read)");
    Ok(())
}
