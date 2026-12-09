//! `fm-cli staff`: decode staff from the running game, check the attribute encodings against
//! every staff member, and print full profiles to compare with the game (build step 7).

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{bail, Result};
use fm_layout::Keys;
use fm_scan::{classify, collect_candidates, decode_staff, find_staff, LinkStatus, Linker, StaffRecord};

use crate::pick::{pick, PickArgs};
use crate::session::Session;
use crate::show;

const CHUNK_BYTES: usize = 1 << 20;
/// Plain attributes are expected to be 1-20 as shown.
const PLAIN_MAX: u8 = 20;
/// Scaled attributes are expected on a 0-100 scale.
const SCALED_MAX: u8 = 100;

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

    /// Skip the attribute statistics over all staff.
    #[arg(long)]
    no_stats: bool,

    /// Only consider staff whose highest job-preference entry is this index (for example 4, which
    /// the field map says is Scout).
    #[arg(long)]
    job: Option<u8>,

    /// How many standout attributes to list per preferred job in the statistics.
    #[arg(long, default_value_t = 4)]
    lift_top: usize,

    #[command(flatten)]
    pick: PickArgs,
}

#[derive(Default)]
struct Stat {
    n: u64,
    min: u8,
    max: u8,
    sum: u64,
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
    for u in layout.unverified_fields().iter().filter(|f| f.starts_with("staff.") || f.starts_with("person.job")) {
        println!("WARNING      unverified in layout: {u}");
    }

    let t = Instant::now();
    let regions = s.data_regions()?;
    let range = s.module.base..s.module.base + s.module.size;
    let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
    let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
    let refs = find_staff(s.mem.as_ref(), layout, &cands, &classes)?;
    let managers = refs.iter().filter(|r| r.kind == "human_manager").count();
    println!(
        "staff        {} found ({managers} human managers)  [{:.2}s]",
        refs.len(),
        t.elapsed().as_secs_f64()
    );
    if refs.is_empty() {
        bail!("no staff recognised; is a save loaded?");
    }

    let linker = Linker::new(s.mem.as_ref(), layout, range)?;
    let t = Instant::now();
    let mut status: BTreeMap<LinkStatus, usize> = BTreeMap::new();
    for r in &refs {
        *status.entry(linker.check(r.p)).or_default() += 1;
    }
    println!("links        chain from each member of staff to club and division  [{:.2}s]", t.elapsed().as_secs_f64());
    for (st, n) in &status {
        println!("  {n:>8}  {}", st.describe());
    }

    // Names of the attributes that are stored scaled (the rest are plain).
    let scaled: HashSet<String> = match &layout.field("staff", "attributes")?.keys {
        Some(Keys::Map(m)) => m.keys().cloned().collect(),
        _ => HashSet::new(),
    };

    if !args.no_stats {
        stats(&s, layout, &refs, &scaled, args.lift_top, &linker);
    }

    let refs = match args.job {
        None => refs,
        Some(job) => {
            let kept: Vec<_> = refs
                .into_iter()
                .filter(|r| {
                    decode_staff(s.mem.as_ref(), layout, r)
                        .map(|rec| rec.preferred_job == Some(job))
                        .unwrap_or(false)
                })
                .collect();
            println!("job filter   {} staff prefer job index {job}", kept.len());
            if kept.is_empty() {
                bail!("no staff prefer job index {job}");
            }
            kept
        }
    };

    let chosen = pick(s.mem.as_ref(), layout, &refs, &args.pick)?;
    let mut decoded = 0;
    for (i, r) in chosen.iter().enumerate() {
        match decode_staff(s.mem.as_ref(), layout, r) {
            Ok(rec) => {
                print_staff(i + 1, &rec, &scaled);
                show::contract(linker.contract(r.p));
                decoded += 1;
            }
            Err(e) => println!("\n#{} uid {}: could not decode: {e}", i + 1, r.uid),
        }
    }

    println!("\ndecoded      {decoded} of {} staff  [{:.2}s total]", chosen.len(), total.elapsed().as_secs_f64());
    println!("             (read-only; nothing was written)");
    println!();
    println!("To verify: find each person in FM (Search > Staff) and compare name, nation, birth date,");
    println!("and the attributes shown on their profile. Attributes the game does not show (the tactical,");
    println!("chairman and non-tactical ones) can only be checked by their range above.");
    Ok(())
}

/// Decodes every member of staff and summarises each attribute's stored range and the job table.
fn stats(
    s: &Session,
    layout: &fm_layout::Layout,
    refs: &[fm_scan::StaffRef],
    scaled: &HashSet<String>,
    lift_top: usize,
    linker: &Linker,
) {
    let t = Instant::now();
    let mut by_attr: BTreeMap<String, (u64, Stat)> = BTreeMap::new(); // name -> (memory order, stat)
    let mut jobs: BTreeMap<Option<u8>, u64> = BTreeMap::new();
    // Per preferred job: staff count and the sum of each attribute on the displayed scale.
    let mut per_job: BTreeMap<u8, (u64, BTreeMap<String, f64>)> = BTreeMap::new();
    // Contract job type byte -> how many staff with that type prefer each job.
    let mut contract_jobs: BTreeMap<u8, BTreeMap<Option<u8>, u64>> = BTreeMap::new();
    let mut failed = 0;
    for r in refs {
        let Ok(rec) = decode_staff(s.mem.as_ref(), layout, r) else {
            failed += 1;
            continue;
        };
        *jobs.entry(rec.preferred_job).or_default() += 1;
        if let Ok(Some(c)) = linker.contract(r.p) {
            *contract_jobs.entry(c.job_type).or_default().entry(rec.preferred_job).or_default() += 1;
        }
        if let Some(job) = rec.preferred_job {
            let (n, sums) = per_job.entry(job).or_default();
            *n += 1;
            for a in &rec.attributes {
                let shown = if scaled.contains(&a.name) { f64::from(a.raw) / 5.0 } else { f64::from(a.raw) };
                *sums.entry(a.name.clone()).or_default() += shown;
            }
        }
        for (i, a) in rec.attributes.iter().enumerate() {
            let (_, st) = by_attr.entry(a.name.clone()).or_insert_with(|| {
                (i as u64, Stat { min: u8::MAX, ..Stat::default() })
            });
            st.n += 1;
            st.min = st.min.min(a.raw);
            st.max = st.max.max(a.raw);
            st.sum += u64::from(a.raw);
        }
    }
    println!(
        "stats        every staff member decoded, {failed} failed  [{:.2}s]",
        t.elapsed().as_secs_f64()
    );
    println!("  stored byte per attribute across all staff (scaled: expect 0-{SCALED_MAX}; plain: expect 0-{PLAIN_MAX})");
    println!("  {:<26} {:<7} {:>8} {:>5} {:>5} {:>7}", "attribute", "kind", "staff", "min", "max", "mean");
    let mut rows: Vec<(&String, &(u64, Stat))> = by_attr.iter().collect();
    rows.sort_by_key(|(_, (order, _))| *order);
    for (name, (_, st)) in rows {
        let is_scaled = scaled.contains(name);
        let limit = if is_scaled { SCALED_MAX } else { PLAIN_MAX };
        println!(
            "  {:<26} {:<7} {:>8} {:>5} {:>5} {:>7.1}{}",
            name,
            if is_scaled { "scaled" } else { "plain" },
            st.n,
            st.min,
            st.max,
            st.sum as f64 / st.n.max(1) as f64,
            if st.max > limit { "   OUT OF RANGE" } else { "" }
        );
    }
    println!("  preferred job (index of the highest job-preference entry):");
    for (job, n) in &jobs {
        match job {
            Some(i) => println!("    {n:>8}  index {i}"),
            None => println!("    {n:>8}  none (no table, or all zero)"),
        }
    }

    println!("  contract job type (raw byte) vs preferred job index, staff with a contract:");
    for (jt, prefs) in &contract_jobs {
        let total: u64 = prefs.values().sum();
        let mut top: Vec<(&Option<u8>, &u64)> = prefs.iter().collect();
        top.sort_by(|a, b| b.1.cmp(a.1));
        let top: Vec<String> = top
            .iter()
            .take(3)
            .map(|(p, n)| {
                let label = p.map(|i| format!("index {i}")).unwrap_or_else(|| "none".into());
                format!("{label} {:.0}%", **n as f64 * 100.0 / total as f64)
            })
            .collect();
        println!("    job type {jt:>3} ({total:>6} staff)  prefer: {}", top.join(", "));
    }

    // If attribute labels and job indexes are right, people who prefer a job should stand out on
    // that job's attributes. Lift = mean among them minus the mean over everyone, on the 1-20 scale.
    let overall: BTreeMap<&String, f64> = by_attr
        .iter()
        .map(|(name, (_, st))| {
            let mean = st.sum as f64 / st.n.max(1) as f64;
            (name, if scaled.contains(name) { mean / 5.0 } else { mean })
        })
        .collect();
    println!("  attributes that stand out for each preferred job (mean among them minus mean overall, 1-20 scale):");
    for (job, (n, sums)) in &per_job {
        if *n < 50 {
            continue;
        }
        let mut lifts: Vec<(&String, f64)> = sums
            .iter()
            .map(|(name, sum)| (name, sum / *n as f64 - overall[name]))
            .collect();
        lifts.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        let top: Vec<String> = lifts.iter().take(lift_top).map(|(name, l)| format!("{name} {l:+.1}")).collect();
        println!("    index {job:>2} ({n:>6} staff)  {}", top.join(", "));
    }
}

fn print_staff(n: usize, r: &StaffRecord, scaled: &HashSet<String>) {
    println!("\n#{n}  {}   uid {}   [{} @ 0x{:X}]", r.name, r.uid, r.kind, r.address);
    println!(
        "     {}   born {}   nation {}",
        show::gender(r.is_female),
        show::date(r.birth),
        show::nation(&r.nation, &r.nation_code)
    );
    println!(
        "     CA {}   PA {}   reputation home {} / current {} / world {}",
        r.ca, r.pa, r.home_reputation, r.current_reputation, r.world_reputation
    );
    let table: Vec<String> = r.job_preferences.iter().map(|v| v.to_string()).collect();
    println!(
        "     preferred job index {}   job table [{}]",
        r.preferred_job.map(|i| i.to_string()).unwrap_or_else(|| "none".into()),
        table.join(" ")
    );
    let (sc, pl): (Vec<_>, Vec<_>) = r.attributes.iter().cloned().partition(|a| scaled.contains(&a.name));
    show::attributes("scaled attributes", &sc);
    show::attributes("plain attributes", &pl);
}
