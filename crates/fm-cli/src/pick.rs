//! Choosing which people to show: shared by `players` and `staff`.

use std::collections::{BTreeSet, HashSet};
use std::time::Instant;

use anyhow::{bail, Result};
use fm_layout::Layout;
use fm_memory::ProcessMemory;
use fm_scan::{is_female, read_names, PersonRef};

#[derive(clap::Args)]
pub struct PickArgs {
    /// Show people whose name contains this text (case-insensitive).
    #[arg(long)]
    pub name: Option<String>,

    /// Show the person with this unique ID. Can be repeated.
    #[arg(long)]
    pub uid: Vec<u32>,

    /// Only consider female or male people (with --name, or in the default sample).
    #[arg(long, value_enum)]
    pub gender: Option<Gender>,

    /// How many people to show. Without --name or --uid: half the highest CA, half spread evenly
    /// across everyone.
    #[arg(long, default_value_t = 20)]
    pub count: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Gender {
    Female,
    Male,
}

/// Prints the gender split of `refs`, then picks the people to show according to `args`.
pub fn pick(
    mem: &dyn ProcessMemory,
    layout: &Layout,
    refs: &[PersonRef],
    args: &PickArgs,
) -> Result<Vec<PersonRef>> {
    let t = Instant::now();
    let mut female = HashSet::new();
    let mut unreadable = 0;
    for r in refs {
        match is_female(mem, layout, r.p) {
            Ok(true) => {
                female.insert(r.uid);
            }
            Ok(false) => {}
            Err(_) => unreadable += 1,
        }
    }
    println!(
        "gender       {} female, {} male, {unreadable} unreadable  [{:.2}s]",
        female.len(),
        refs.len() - female.len() - unreadable,
        t.elapsed().as_secs_f64()
    );
    let pool: Vec<PersonRef> = match args.gender {
        None => refs.to_vec(),
        Some(g) => refs
            .iter()
            .filter(|r| female.contains(&r.uid) == (g == Gender::Female))
            .cloned()
            .collect(),
    };

    let chosen = choose(mem, layout, &pool, args);
    if chosen.is_empty() {
        bail!("nobody matched");
    }
    Ok(chosen)
}

fn choose(mem: &dyn ProcessMemory, layout: &Layout, refs: &[PersonRef], args: &PickArgs) -> Vec<PersonRef> {
    if !args.uid.is_empty() {
        let wanted: BTreeSet<u32> = args.uid.iter().copied().collect();
        return refs.iter().filter(|r| wanted.contains(&r.uid)).cloned().collect();
    }

    if let Some(text) = &args.name {
        let needle = text.to_lowercase();
        let t = Instant::now();
        let mut hits: Vec<PersonRef> = Vec::new();
        for r in refs {
            let Ok(names) = read_names(mem, layout, r.p) else {
                continue;
            };
            let all = [&names.first, &names.last, &names.common]
                .into_iter()
                .flatten()
                .map(|n| n.to_lowercase())
                .chain(names.display().map(|d| d.to_lowercase()));
            if all.into_iter().any(|n| n.contains(&needle)) {
                hits.push(r.clone());
            }
        }
        println!("search       {} matches for '{text}'  [{:.2}s]", hits.len(), t.elapsed().as_secs_f64());
        hits.sort_by(|a, b| b.ca.cmp(&a.ca).then(a.uid.cmp(&b.uid)));
        hits.truncate(args.count);
        return hits;
    }

    // Default: the highest CA (easy to recognise) plus an even spread (typical people).
    let top = args.count.div_ceil(2).min(refs.len());
    let mut by_ca: Vec<&PersonRef> = refs.iter().collect();
    by_ca.sort_by(|a, b| b.ca.cmp(&a.ca).then(a.uid.cmp(&b.uid)));
    let mut picked: Vec<PersonRef> = by_ca.into_iter().take(top).cloned().collect();
    let spread = args.count.saturating_sub(top);
    if spread > 0 {
        let step = (refs.len() / spread).max(1);
        for r in refs.iter().skip(step / 2).step_by(step) {
            if picked.len() >= args.count {
                break;
            }
            if !picked.iter().any(|p| p.uid == r.uid) {
                picked.push(r.clone());
            }
        }
    }
    picked
}
