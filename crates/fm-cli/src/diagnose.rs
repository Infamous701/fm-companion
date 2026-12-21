use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{bail, Context, Result};
use fm_layout::{LayoutSet, Selection};
use fm_memory::Region;
use fm_scan::{collect_candidates, recognise, Method};

use crate::session::{attach, module_file_version};

/// Read the game's memory in chunks of this size (a multiple of 8).
const CHUNK_BYTES: usize = 1 << 20;
const TOP_TARGETS: usize = 10;
const TOP_CLASSES: usize = 30;
const SAMPLES: usize = 5;

#[derive(clap::Args)]
pub struct Args {
    /// Name of the game's process.
    #[arg(long, default_value = "fm.exe")]
    process: String,

    /// Name of the game module whose address range the pointers are counted against.
    #[arg(long, default_value = "game_plugin.dll")]
    module: String,

    /// Directory holding the layout files.
    #[arg(long, default_value = "layouts")]
    layouts: PathBuf,

    /// List every class whose name contains this text (any case), however few instances it has.
    #[arg(long, default_value = "NATION")]
    classes_matching: String,
}

fn method(m: Method) -> &'static str {
    match m {
        Method::Name => "by name",
        Method::OffsetOnly => "OFFSET ONLY",
        Method::Shape => "by shape",
    }
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn secs(d: Duration) -> String {
    format!("{:.2}s", d.as_secs_f64())
}

pub fn run(args: &Args) -> Result<()> {
    let total = Instant::now();

    // Layouts first: a broken layout directory should fail before touching the game.
    let layouts = LayoutSet::load_dir(&args.layouts)
        .with_context(|| format!("loading layouts from {}", args.layouts.display()))?;

    // 1. Attach (read and query rights only).
    let t = Instant::now();
    let (mem, pid) = attach(&args.process, &args.module)?;
    println!("process      {} (pid {pid}), opened read-only  [{}]", args.process, secs(t.elapsed()));

    // 2. Module and its file version.
    let modules = mem.modules().context("listing modules")?;
    let module = modules
        .iter()
        .find(|m| m.name.eq_ignore_ascii_case(&args.module))
        .with_context(|| {
            format!(
                "{} is not loaded in {} (is a save loaded? {} modules are present)",
                args.module,
                args.process,
                modules.len()
            )
        })?;
    println!(
        "module       {} base 0x{:X} size 0x{:X} ({:.1} MB)",
        module.name,
        module.base,
        module.size,
        mb(module.size)
    );
    println!("             {}", module.path.display());
    let version = module_file_version(&module.path)
        .with_context(|| format!("reading the file version of {}", module.path.display()))?;
    println!("version      {version} (file on disk)");

    // 3. Layout.
    let selection = layouts.select(&version)?;
    let layout = selection.layout();
    match selection {
        Selection::Exact(_) => println!("layout       {} (exact match)", layout.id),
        Selection::Nearest(_) => println!(
            "layout       {} NEAREST, UNVERIFIED: no layout matches version {version}",
            layout.id
        ),
    }
    if !layout.module.eq_ignore_ascii_case(&args.module) {
        println!("WARNING      layout expects module {} but --module is {}", layout.module, args.module);
    }
    for w in &layout.warnings {
        println!("WARNING      layout: {w}");
    }
    let unverified = layout.unverified_fields();
    if !unverified.is_empty() {
        println!("WARNING      unverified fields in layout: {}", unverified.join(", "));
    }

    // 4. Regions.
    let t = Instant::now();
    let regions = mem.regions().context("listing memory regions")?;
    let committed = regions.iter().filter(|r| r.committed).count();
    let data: Vec<Region> = regions.iter().copied().filter(Region::is_game_data).collect();
    let data_bytes: u64 = data.iter().map(|r| r.size).sum();
    println!(
        "regions      {} total, {committed} committed, {} committed+private+read-write = {:.0} MB  [{}]",
        regions.len(),
        data.len(),
        mb(data_bytes),
        secs(t.elapsed())
    );

    // 5. Pointers into the module.
    println!("scanning     {:.0} MB for values pointing into {} ...", mb(data_bytes), module.name);
    let t = Instant::now();
    let range = module.base..module.base + module.size;
    let cands = collect_candidates(mem.as_ref(), &data, range.clone(), CHUNK_BYTES);
    println!(
        "pointers     {} values point into {} ({} distinct targets)  [{}]",
        cands.total(),
        module.name,
        cands.distinct(),
        secs(t.elapsed())
    );
    println!(
        "reads        {} chunks ok ({:.0} MB), {} chunks unreadable and skipped",
        cands.chunks_read,
        mb(cands.bytes_read),
        cands.chunks_failed
    );
    if cands.total() == 0 {
        bail!("no values point into {}; the game may not have a save loaded yet", module.name);
    }
    println!("top {TOP_TARGETS} targets (module + RVA, count):");
    for (addr, count) in cands.top(TOP_TARGETS) {
        println!("  +0x{:<9X} {count}", addr - module.base);
    }

    // 6. Object recognition through RTTI.
    let t = Instant::now();
    let report = recognise(mem.as_ref(), layout, range, &cands, SAMPLES)?;
    let class_slots: usize = report.classes.iter().map(|c| c.slots).sum();
    println!(
        "classes      {} targets are vtables with valid RTTI ({} objects); {} targets ({} values) are not  [{}]",
        report.classes.len(),
        class_slots,
        report.rejected_targets,
        report.rejected_slots,
        secs(t.elapsed())
    );
    println!("top {TOP_CLASSES} classes by instance count:");
    println!("  {:>9}  {:>9}  {:>11}  type", "objects", "class_off", "vtable_rva");
    for c in report.classes.iter().take(TOP_CLASSES) {
        println!(
            "  {:>9}  {:>9}  {:>11}  {}",
            c.slots,
            format!("0x{:X}", c.info.class_offset),
            format!("0x{:X}", c.info.vtable - module.base),
            c.info.type_name
        );
    }
    // Every class whose name contains the text (NATION by default: where national teams live), however few instances.
    let want = args.classes_matching.to_uppercase();
    println!("classes with {want} in the name:");
    for c in report.classes.iter().filter(|c| c.info.type_name.to_uppercase().contains(&want)) {
        println!(
            "  {:>9}  {:>9}  {:>11}  {}",
            c.slots,
            format!("0x{:X}", c.info.class_offset),
            format!("0x{:X}", c.info.vtable - module.base),
            c.info.type_name
        );
    }

    let clock = fm_scan::read_clock(mem.as_ref(), layout, &cands, &report.classes)?;
    match clock.current_iso() {
        Some(d) => println!(
            "date         {d} in game{}",
            clock.start.and_then(|s| s.iso()).map(|s| format!(" (save started {s})")).unwrap_or_default()
        ),
        None => println!("date         unknown"),
    }
    for p in &clock.problems {
        println!("      PROBLEM: {p}");
    }

    println!("people       (from layout {}; valid = plausible UID and CA/PA in 1..200)", layout.id);
    for p in &report.people {
        let off = p.class_offset.map(|o| format!("0x{o:X}")).unwrap_or_else(|| "-".into());
        println!(
            "  {:<14} {:<11} {:<6} objects {:>7}  valid {:>7}  distinct UIDs {:>7}  types: {}",
            p.kind,
            method(p.method),
            off,
            p.slots,
            p.valid,
            p.distinct_uids,
            if p.type_names.is_empty() { "(none)".to_string() } else { p.type_names.join(", ") }
        );
        if p.method == Method::Name && p.offsets_found.len() > 1 {
            let parts: Vec<String> = p.offsets_found.iter().map(|o| format!("0x{o:X}")).collect();
            println!("      class parts at {}", parts.join(", "));
        }
        if let Some(problem) = &p.problem {
            println!("      PROBLEM: {problem}");
        }
        for s in &p.samples {
            println!(
                "      uid {:<10} CA {:>3} PA {:>3}  {}",
                s.uid,
                s.ca,
                s.pa,
                s.name.as_deref().unwrap_or("(no name)")
            );
        }
    }

    let c = &report.clubs;
    println!(
        "clubs        {} {} objects, {} pass the shape check (team vector + name); types: {}",
        method(c.method),
        c.club_objects,
        c.clubs,
        if c.club_types.is_empty() { "(none)".to_string() } else { c.club_types.join(", ") }
    );
    if let Some(problem) = &c.problem {
        println!("      PROBLEM: {problem}");
    }
    for name in &c.samples {
        println!("      {name}");
    }
    let named = c
        .team_objects
        .map(|n| format!("{n} objects of the named team class; "))
        .unwrap_or_default();
    println!(
        "teams        {named}{} reached via club vectors; {} point back to their club",
        c.teams, c.team_backlinks
    );
    if let Some(problem) = &c.team_problem {
        println!("      PROBLEM: {problem}");
    }
    for (ty, n) in c.team_types.iter().take(5) {
        println!("      {n:>7}  {ty}");
    }

    if !c.rejected.is_empty() {
        println!("rejected club objects ({}): name | team count", c.rejected.len());
        for line in &c.rejected {
            println!("      {line}");
        }
    }

    println!("total time   {}", secs(total.elapsed()));
    println!("             (read-only; nothing was written. Field offsets are not verified until build step 5.)");
    Ok(())
}
