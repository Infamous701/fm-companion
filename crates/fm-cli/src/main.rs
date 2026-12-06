mod db;
mod diagnose;
mod find_fields;
mod find_seq;
mod find_value;
mod pick;
mod players;
mod probe;
mod raw_attributes;
mod scan;
mod session {
    pub use fm_sync::session::*;
}
mod show;
mod staff;
mod stats_hist;
mod tactic_mem;

use std::process::ExitCode;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "fm-cli", about = "FM companion command-line scanner (read-only)")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Attach to the running game and print module version, region counts and how many values
    /// point into the game module. Needs FM running with a save loaded. Writes nothing.
    Diagnose(diagnose::Args),

    /// Read the whole save from the running game and write it to the database in one
    /// transaction. Needs FM running with a save loaded. Writes nothing to the game.
    Scan(scan::Args),

    /// Read the database back: the latest scan, and what was stored for given people. Does not
    /// need the game.
    Db(db::Args),

    /// Decode players from the running game and print full profiles to compare with the game's
    /// screens. Needs FM running with a save loaded. Writes nothing.
    Players(players::Args),

    /// Decode staff from the running game, check the attribute encodings against every member of
    /// staff, and print full profiles. Needs FM running with a save loaded. Writes nothing.
    Staff(staff::Args),

    /// Find every place the game stores a given date, and the object each sits in. Used to find
    /// the in-game date. Needs FM running. Writes nothing to the game.
    FindValue(find_value::Args),

    /// Research: find every place the game stores a run of numbers at one fixed stride (as a screen lists them, in
    /// order or reversed) and the object each sits in. Needs FM running. Writes nothing to the game.
    FindSeq(find_seq::Args),

    /// Research: find every place several values sit at fixed distances from one another (a guessed record layout)
    /// and dump the bytes around each. Needs FM running. Writes nothing to the game.
    FindFields(find_fields::Args),

    /// Research: dump the in-memory index of the players' season statistics file (row -> record offsets) to a CSV.
    /// Needs FM running. Writes nothing to the game.
    StatsHist(stats_hist::Args),

    /// Dump the memory of one object, slot by slot, showing which slots hold strings. Used to
    /// find unknown fields. Needs FM running. Writes nothing.
    Probe(probe::Args),

    /// Write every player's CA, PA, position ratings and attributes as stored (0-100) to a CSV,
    /// for research. Needs FM running with a save loaded. Writes nothing to the game or the
    /// database.
    RawAttributes(raw_attributes::Args),

    /// Research: look for the user's tactic in the game's memory with the save file's decoder, and print every copy
    /// beside the save file's tactic. Needs FM running with a save loaded. Writes nothing to the game.
    TacticMem(tactic_mem::Args),
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Diagnose(args) => diagnose::run(&args),
        Command::Scan(args) => scan::run(&args),
        Command::Db(args) => db::run(&args),
        Command::Players(args) => players::run(&args),
        Command::Staff(args) => staff::run(&args),
        Command::Probe(args) => probe::run(&args),
        Command::FindValue(args) => find_value::run(&args),
        Command::FindSeq(args) => find_seq::run(&args),
        Command::FindFields(args) => find_fields::run(&args),
        Command::StatsHist(args) => stats_hist::run(&args),
        Command::RawAttributes(args) => raw_attributes::run(&args),
        Command::TacticMem(args) => tactic_mem::run(&args),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}
