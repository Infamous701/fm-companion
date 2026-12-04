//! `fm-cli tactic-mem`: research. Look for the user's tactic in the game's memory instead of the save file, with the
//! same decoder the save file uses (`fm_save::find_all_tactics`), and print every copy found beside what the save file
//! says. Used to see whether memory holds a live copy (one that follows an edit before the game is saved), and which
//! object holds it. Needs FM running with a save loaded. Writes nothing to the game.
//!
//! The experiment: run it, change something in the tactic in FM (a role, a position, the mentality) without saving,
//! run it again with `--previous <file of the first run>`, and see which copies followed the change.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::time::Instant;

use anyhow::{bail, Context, Result};
use fm_save::{find_all_tactics, games_dirs, read_tactic, save_path, SaveTactic, TacticFormat};
use fm_scan::{class_of, classify, collect_candidates, read_save_name, ClassInfo, RttiAbi};

use crate::session::Session;

const CHUNK_BYTES: usize = 32 << 20;
/// How far back (bytes) to look for the vtable of the object a copy sits in.
const OWNER_BACK: u64 = 0x2000;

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

    /// Write one line per copy found (address and a summary) to this file, for a later `--previous` run.
    #[arg(long)]
    save: Option<PathBuf>,

    /// Also find this text (e.g. the tactic's name) in memory, as UTF-8 and UTF-16, and dump the bytes around each hit.
    #[arg(long)]
    text: Option<String>,

    /// With `--text`: how many bytes to dump after each hit (and a quarter of that before it).
    #[arg(long, default_value_t = 256)]
    dump: usize,

    /// With `--text`: dump at most this many hits.
    #[arg(long, default_value_t = 12)]
    hits: usize,

    /// Find every 8-byte-aligned pointer to these addresses (hex, comma-separated) and the object each sits in.
    #[arg(long, value_delimiter = ',')]
    refs: Vec<String>,

    /// Look for the save file's in-possession roles as 64-bit role values (one role bit and one duty bit, as in the
    /// save) and print the places where most of the tactic's roles sit close together.
    #[arg(long)]
    roles: bool,

    /// Decode in-memory tactics: runs of `--slots` slot records, `--stride` bytes apart (hex), each with a position word at
    /// +0 and a role word at `--role-at` (hex), the first a goalkeeper. Position and role bits are the save file's.
    #[arg(long, requires_all = ["role_at"])]
    stride: Option<String>,

    /// With `--stride`: where the role word sits in a slot record (hex).
    #[arg(long)]
    role_at: Option<String>,

    /// With `--stride`: slots in a tactic.
    #[arg(long, default_value_t = 11)]
    slots: usize,

    /// Follow a class's instances to their tactics: `CLASS,LIST_AT,RECORDS_AT,PICKED_AT` (offsets hex): each instance's
    /// pointer list at LIST_AT (begin, end), each element's slot records at RECORDS_AT (decoded with `--stride` /
    /// `--role-at`), and the instance's 11 picked short IDs (u32) at PICKED_AT.
    #[arg(long)]
    follow: Option<String>,

    /// Walk pointers backwards from this address (hex): who points into the 0x200 bytes before it, who points to them,
    /// and so on for `--depth` steps, stopping at any pointer that sits inside an object with an RTTI class.
    #[arg(long)]
    chain: Option<String>,

    /// With `--chain`: how far before each address a pointer may point (hex) and still count.
    #[arg(long, default_value = "200")]
    window: String,

    /// With `--chain`: how many steps back.
    #[arg(long, default_value_t = 4)]
    depth: usize,

    /// Compare with the copies an earlier run wrote with `--save`: which addresses are new, gone, or changed.
    #[arg(long)]
    previous: Option<PathBuf>,
}

/// One line per copy: what it says, in a form two runs can compare.
fn summary(t: &SaveTactic) -> String {
    let slots: Vec<String> = t
        .positions
        .iter()
        .zip(t.roles.iter().map(Some).chain(std::iter::repeat(None)))
        .map(|(p, r)| match r.and_then(|r| r.as_deref()) {
            Some(r) => format!("{p}={r}"),
            None => p.clone(),
        })
        .collect();
    let picked: Vec<String> = t.picked_short_ids.iter().map(|id| id.map_or("-".into(), |v| v.to_string())).collect();
    format!(
        "{} | {} | mentality {} | {} instructions [{}] | picked [{}]",
        t.name,
        slots.join(" "),
        t.mentality.as_deref().unwrap_or("?"),
        t.instructions.len(),
        t.instructions.join(", "),
        picked.join(" ")
    )
}

pub fn run(args: &Args) -> Result<()> {
    let s = Session::open(&args.process, &args.module, &args.layouts)?;
    let selection = s.selection()?;
    let layout = selection.layout();
    let Some(format) = TacticFormat::from_layout(layout) else {
        bail!("layout {} does not describe the tactic format", layout.id);
    };
    let range = s.module.base..s.module.base + s.module.size;
    println!("attached     {} {}, layout {}", s.module.name, s.version, layout.id);

    // ---- the save file, for comparison
    let regions = s.data_regions()?;
    let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), 1 << 20);
    let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
    let save = read_save_name(s.mem.as_ref(), layout, &cands, &classes)?;
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
    let mut file_tactic: Option<SaveTactic> = None;
    match (&save.name, &home) {
        (Some(name), Some(home)) if save.cloud != Some(true) => {
            let path = games_dirs(home, &layout.game, std::env::var("FM_GAMES").ok().as_deref())
                .into_iter()
                .filter_map(|d| save_path(&d, name))
                .find(|p| p.is_file());
            match path.map(|p| (read_tactic(&p, &format), p)) {
                Some((Ok(Some(t)), p)) => {
                    println!("save file    {}\n             {}", p.display(), summary(&t));
                    file_tactic = Some(t);
                }
                Some((Ok(None), p)) => println!("save file    {}: no tactic", p.display()),
                Some((Err(e), p)) => println!("save file    {}: {e}", p.display()),
                None => println!("save file    \"{name}.fm\" not found"),
            }
        }
        (Some(name), _) => println!("save file    \"{name}\" is a Cloud save (not read)"),
        _ => println!("save file    the save's name could not be read"),
    }

    // ---- every copy in memory: each region read in chunks that overlap by a whole tactic
    let t = Instant::now();
    let overlap = format.carry();
    let mut found: BTreeMap<u64, SaveTactic> = BTreeMap::new();
    let mut buf = Vec::with_capacity(CHUNK_BYTES + overlap);
    let mut scanned: u64 = 0;
    for r in &regions {
        let mut addr = r.base;
        while addr < r.end() {
            let len = ((r.end() - addr) as usize).min(CHUNK_BYTES + overlap);
            buf.resize(len, 0);
            if s.mem.read(addr, &mut buf).is_ok() {
                scanned += len as u64;
                for (off, tactic) in find_all_tactics(&buf, &format) {
                    found.entry(addr + off as u64).or_insert(tactic);
                }
            }
            if addr + len as u64 >= r.end() {
                break;
            }
            addr += CHUNK_BYTES as u64;
        }
    }
    println!(
        "memory       {} copies in {} MB of game data  [{:.1}s]",
        found.len(),
        scanned >> 20,
        t.elapsed().as_secs_f64()
    );

    // ---- the text, as UTF-8 and UTF-16
    if let Some(text) = &args.text {
        let utf8 = text.as_bytes().to_vec();
        let utf16: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let mut hits: Vec<(u64, &str)> = Vec::new();
        for r in &regions {
            let mut addr = r.base;
            while addr < r.end() {
                let len = ((r.end() - addr) as usize).min(CHUNK_BYTES + utf16.len());
                buf.resize(len, 0);
                if s.mem.read(addr, &mut buf).is_ok() {
                    for (needle, kind) in [(&utf8, "utf8"), (&utf16, "utf16")] {
                        let mut i = 0;
                        while let Some(k) = buf[i..].windows(needle.len()).position(|w| w == needle.as_slice()) {
                            let at = addr + (i + k) as u64;
                            if !hits.iter().any(|(a, _)| *a == at) {
                                hits.push((at, kind));
                            }
                            i += k + 1;
                        }
                    }
                }
                if addr + len as u64 >= r.end() {
                    break;
                }
                addr += CHUNK_BYTES as u64;
            }
        }
        println!("text         \"{text}\": {} hits ({} UTF-8, {} UTF-16)", hits.len(), hits.iter().filter(|h| h.1 == "utf8").count(), hits.iter().filter(|h| h.1 == "utf16").count());
        let abi = RttiAbi::from_layout(layout)?;
        let mut cache: HashMap<u64, Option<ClassInfo>> = HashMap::new();
        for &(at, kind) in hits.iter().take(args.hits) {
            let before = (args.dump / 4) as u64;
            let start = at - before;
            let mut bytes = vec![0u8; args.dump + before as usize];
            let owner = nearest_owner(s.mem.as_ref(), &range, &abi, &mut cache, at);
            println!("
  {at:#014X} {kind}  {}", owner.unwrap_or_else(|| "no object vtable nearby".into()));
            if s.mem.read(start, &mut bytes).is_err() {
                println!("    (unreadable)");
                continue;
            }
            for (row, chunk) in bytes.chunks(16).enumerate() {
                let a = start + (row * 16) as u64;
                let hex: Vec<String> = chunk.iter().map(|b| format!("{b:02x}")).collect();
                let txt: String = chunk.iter().map(|&b| if (0x20..0x7f).contains(&b) { b as char } else { '.' }).collect();
                let mark = if a <= at && at < a + 16 { ">" } else { " " };
                println!("   {mark}{:+06X}  {:<47}  {txt}", a as i64 - at as i64, hex.join(" "));
            }
        }
    }

    // ---- in-memory slot records (research: the record shape comes from the command line)
    if let (Some(stride), Some(role_at)) = (&args.stride, &args.role_at) {
        let hex = |v: &str| u64::from_str_radix(v.trim_start_matches("0x"), 16).with_context(|| format!("'{v}' is not hex"));
        let (stride, role_at) = (hex(stride)? as usize, hex(role_at)? as usize);
        let positions = format.position_names();
        let ignore = format.role_ignore_mask();
        let pos_of = |w: u64| -> Option<(String, &'static str)> {
            let p = (w & 0xFFFF) as u16;
            if p.count_ones() != 1 || (p.trailing_zeros() as usize) >= positions.len() {
                return None;
            }
            let side = match (w >> 20) & 3 {
                0 => "",
                1 => "(L)",
                2 => "(R)",
                _ => return None,
            };
            Some((positions[p.trailing_zeros() as usize].clone(), side))
        };
        let role_of = |w: u64| -> Option<String> {
            let m = w & !ignore;
            if w.count_ones() != 2 || (w & ignore).count_ones() != 1 || m.count_ones() != 1 {
                return None;
            }
            Some(format.role_bits().get(&m.trailing_zeros()).cloned().unwrap_or_else(|| format!("bit {}", m.trailing_zeros())))
        };
        let span = stride * args.slots;
        let mut tactics: BTreeMap<u64, String> = BTreeMap::new();
        for r in &regions {
            let mut addr = r.base;
            while addr < r.end() {
                let len = ((r.end() - addr) as usize).min(CHUNK_BYTES + span);
                buf.resize(len, 0);
                if s.mem.read(addr, &mut buf).is_ok() {
                    let word = |o: usize| u64::from_le_bytes(buf[o..o + 8].try_into().unwrap());
                    let mut o = 0;
                    while o + span + 8 <= len && o < CHUNK_BYTES {
                        // a goalkeeper slot starts a run
                        if word(o) == 1 && role_of(word(o + role_at)).is_some() {
                            let slots: Option<Vec<String>> = (0..args.slots)
                                .map(|k| {
                                    let (p, side) = pos_of(word(o + k * stride))?;
                                    let role = role_of(word(o + k * stride + role_at))?;
                                    Some(format!("{p}{side}={role}"))
                                })
                                .collect();
                            if let Some(slots) = slots.filter(|s| s.iter().filter(|x| x.starts_with("GK")).count() == 1) {
                                tactics.insert(addr + o as u64, slots.join(" "));
                            }
                        }
                        o += 8;
                    }
                }
                if addr + len as u64 >= r.end() {
                    break;
                }
                addr += CHUNK_BYTES as u64;
            }
        }
        let mut groups: BTreeMap<&String, Vec<u64>> = BTreeMap::new();
        for (a, t) in &tactics {
            groups.entry(t).or_default().push(*a);
        }
        println!("decoded      {} in-memory tactics, {} different", tactics.len(), groups.len());
        for (t, addrs) in &groups {
            let list: Vec<String> = addrs.iter().map(|a| format!("{a:#X}")).collect();
            println!("\n  {} cop{}: {t}\n    at {}", addrs.len(), if addrs.len() == 1 { "y" } else { "ies" }, list.join(", "));
        }
        // the copies, one line each, for --save / --previous
        found.clear();
        if args.save.is_some() || args.previous.is_some() {
            for (a, t) in &tactics {
                found.insert(*a, SaveTactic { name: t.clone(), positions: Vec::new(), roles: Vec::new(), picked_short_ids: Vec::new(), mentality: None, instructions: Vec::new() });
            }
        }
    }

    // ---- the save's roles as 64-bit values, clustered
    if args.roles {
        let Some(ft) = &file_tactic else { bail!("--roles needs the save file's tactic") };
        let wanted: HashMap<u32, String> =
            ft.roles.iter().flatten().filter_map(|r| format.role_bit(r).map(|b| (b, r.clone()))).collect();
        let ignore = format.role_ignore_mask();
        let mut hits: Vec<(u64, u32, u64)> = Vec::new();
        for r in &regions {
            let mut addr = r.base;
            while addr < r.end() {
                let len = ((r.end() - addr) as usize).min(CHUNK_BYTES);
                buf.resize(len, 0);
                if s.mem.read(addr, &mut buf).is_ok() {
                    for (i, w) in buf.chunks_exact(8).enumerate() {
                        let v = u64::from_le_bytes(w.try_into().unwrap());
                        if v.count_ones() != 2 || (v & ignore).count_ones() != 1 {
                            continue;
                        }
                        let role = (v & !ignore).trailing_zeros();
                        if wanted.contains_key(&role) {
                            hits.push((addr + (i * 8) as u64, role, v));
                        }
                    }
                }
                addr += len as u64;
            }
        }
        // clusters: values no more than 0x400 apart; keep those holding most of the tactic's distinct roles
        let need = wanted.len().saturating_sub(2).max(3);
        let mut clusters: Vec<Vec<(u64, u32, u64)>> = Vec::new();
        for h in hits.iter().copied() {
            match clusters.last_mut() {
                Some(c) if h.0 - c.last().unwrap().0 <= 0x400 => c.push(h),
                _ => clusters.push(vec![h]),
            }
        }
        clusters.retain(|c| c.iter().map(|h| h.1).collect::<std::collections::HashSet<_>>().len() >= need);
        println!(
            "roles        {} role-like values for the tactic's {} roles; {} clusters with {need}+ of them",
            hits.len(),
            wanted.len(),
            clusters.len()
        );
        let abi = RttiAbi::from_layout(layout)?;
        let mut cache: HashMap<u64, Option<ClassInfo>> = HashMap::new();
        for c in clusters.iter().take(30) {
            let first = c[0].0;
            println!(
                "\n  cluster at {first:#014X} ({} values)  {}",
                c.len(),
                nearest_owner(s.mem.as_ref(), &range, &abi, &mut cache, first).unwrap_or_else(|| "no object vtable nearby".into())
            );
            for (a, role, v) in c {
                println!("    +{:#06X}  {v:#018X}  {}", a - first, wanted[role]);
            }
        }
    }

    // ---- a class's instances -> their tactics
    if let Some(spec) = &args.follow {
        let parts: Vec<&str> = spec.split(',').collect();
        let [class, list_at, records_at, picked_at] = parts[..] else { bail!("--follow takes CLASS,LIST_AT,RECORDS_AT,PICKED_AT") };
        let hex = |v: &str| u64::from_str_radix(v.trim_start_matches("0x"), 16).with_context(|| format!("'{v}' is not hex"));
        let (list_at, records_at, picked_at) = (hex(list_at)?, hex(records_at)?, hex(picked_at)?);
        let (Some(stride), Some(role_at)) = (&args.stride, &args.role_at) else { bail!("--follow needs --stride and --role-at") };
        let (stride, role_at) = (hex(stride)?, hex(role_at)?);
        let positions = format.position_names();
        let ignore = format.role_ignore_mask();
        let slot = |pos: u64, role: u64| -> String {
            let p = (pos & 0xFFFF) as u16;
            let name = if p.count_ones() == 1 { positions.get(p.trailing_zeros() as usize).cloned().unwrap_or("?".into()) } else { format!("?{pos:#X}") };
            let side = match (pos >> 20) & 3 { 1 => "(L)", 2 => "(R)", _ => "" };
            let m = role & !ignore;
            let role = if m.count_ones() == 1 { format.role_bits().get(&m.trailing_zeros()).cloned().unwrap_or(format!("bit {}", m.trailing_zeros())) } else { format!("?{role:#X}") };
            format!("{name}{side}={role}")
        };
        let instances: Vec<u64> = classes
            .iter()
            .filter(|c| c.info.type_name == class && c.info.class_offset == 0)
            .flat_map(|c| cands.by_target[&c.info.vtable].iter().copied())
            .collect();
        println!("follow       {} instances of {class}", instances.len());
        for inst in instances {
            let mut picked = [0u8; 44];
            let ids: String = if s.mem.read(inst + picked_at, &mut picked).is_ok() {
                picked.chunks_exact(4).map(|w| u32::from_le_bytes(w.try_into().unwrap()).to_string()).collect::<Vec<_>>().join(" ")
            } else {
                "?".into()
            };
            let (begin, end) = (s.mem.read_u64(inst + list_at).unwrap_or(0), s.mem.read_u64(inst + list_at + 8).unwrap_or(0));
            let n = if end >= begin && begin != 0 { ((end - begin) / 8).min(8) } else { 0 };
            let abi = RttiAbi::from_layout(layout)?;
            let mut cache: HashMap<u64, Option<ClassInfo>> = HashMap::new();
            let owner = nearest_owner(s.mem.as_ref(), &range, &abi, &mut cache, inst - 8).unwrap_or_else(|| "-".into());
            println!("\n  {inst:#X}  in {owner}\n    picked [{ids}]  {n} tactic(s)");
            for k in 0..n {
                let Ok(obj) = s.mem.read_u64(begin + k * 8) else { continue };
                let slots: Vec<String> = (0..args.slots as u64)
                    .map(|i| {
                        let at = obj + records_at + i * stride;
                        slot(s.mem.read_u64(at).unwrap_or(0), s.mem.read_u64(at + role_at).unwrap_or(0))
                    })
                    .collect();
                println!("    [{k}] {obj:#X}: {}", slots.join(" "));
            }
        }
    }

    // ---- pointer chains backwards to a class
    if let Some(start) = &args.chain {
        let start = u64::from_str_radix(start.trim_start_matches("0x"), 16).context("--chain takes a hex address")?;
        let abi = RttiAbi::from_layout(layout)?;
        let mut cache: HashMap<u64, Option<ClassInfo>> = HashMap::new();
        // each node: (address pointed into, path so far)
        let mut frontier: Vec<(u64, String)> = vec![(start, format!("{start:#X}"))];
        let mut seen: std::collections::HashSet<u64> = std::collections::HashSet::new();
        let window = u64::from_str_radix(args.window.trim_start_matches("0x"), 16).context("--window takes hex")?;
        for step in 1..=args.depth {
            let ranges: Vec<(std::ops::Range<u64>, usize)> =
                frontier.iter().enumerate().map(|(i, (a, _))| (a.saturating_sub(window)..a + 1, i)).collect();
            let mut hits: Vec<(u64, u64, usize)> = Vec::new();
            for r in &regions {
                let mut addr = r.base;
                while addr < r.end() {
                    let len = ((r.end() - addr) as usize).min(CHUNK_BYTES);
                    buf.resize(len, 0);
                    if s.mem.read(addr, &mut buf).is_ok() {
                        for (i, w) in buf.chunks_exact(8).enumerate() {
                            let v = u64::from_le_bytes(w.try_into().unwrap());
                            if v < 0x10000 {
                                continue;
                            }
                            for (rg, k) in &ranges {
                                if rg.contains(&v) {
                                    hits.push((addr + (i * 8) as u64, v, *k));
                                }
                            }
                        }
                    }
                    addr += len as u64;
                }
            }
            println!("chain step {step}: {} pointers into {} places", hits.len(), frontier.len());
            let mut next = Vec::new();
            for (at, to, k) in hits {
                if !seen.insert(at) {
                    continue;
                }
                let path = format!("{} <- {at:#X}(+{:#X})", frontier[k].1, frontier[k].0 as i64 - to as i64);
                match nearest_owner(s.mem.as_ref(), &range, &abi, &mut cache, at).filter(|o| o.ends_with(&format!("-{:#X}", 0)) || true) {
                    Some(owner) if owner_distance(&owner) <= 0x600 => println!("  CLASS  {path}  in {owner}"),
                    _ => next.push((at, path)),
                }
            }
            if next.len() > 60 {
                println!("  {} open paths; keeping the first 60", next.len());
                next.truncate(60);
            }
            for (_, p) in next.iter().take(12) {
                println!("  open   {p}");
            }
            frontier = next;
            if frontier.is_empty() {
                break;
            }
        }
    }

    // ---- pointers to given addresses
    if !args.refs.is_empty() {
        // an address, or a range written start-end (every pointer into it)
        let parse = |a: &str| u64::from_str_radix(a.trim().trim_start_matches("0x").trim_start_matches("0X"), 16).with_context(|| format!("'{a}' is not a hex address"));
        let mut ranges: Vec<std::ops::Range<u64>> = Vec::new();
        for a in &args.refs {
            match a.split_once('-') {
                Some((lo, hi)) => ranges.push(parse(lo)?..parse(hi)?),
                None => {
                    let v = parse(a)?;
                    ranges.push(v..v + 1);
                }
            }
        }
        let targets = ranges.clone();
        let abi = RttiAbi::from_layout(layout)?;
        let mut cache: HashMap<u64, Option<ClassInfo>> = HashMap::new();
        let mut refs: Vec<(u64, u64)> = Vec::new();
        for r in &regions {
            let mut addr = r.base;
            while addr < r.end() {
                let len = ((r.end() - addr) as usize).min(CHUNK_BYTES);
                buf.resize(len, 0);
                if s.mem.read(addr, &mut buf).is_ok() {
                    for (i, w) in buf.chunks_exact(8).enumerate() {
                        let v = u64::from_le_bytes(w.try_into().unwrap());
                        if targets.iter().any(|t| t.contains(&v)) {
                            refs.push((addr + (i * 8) as u64, v));
                        }
                    }
                }
                addr += len as u64;
            }
        }
        println!("refs         {} pointers to {} addresses", refs.len(), targets.len());
        for (at, to) in refs {
            println!("  {at:#014X} -> {to:#014X}  {}", nearest_owner(s.mem.as_ref(), &range, &abi, &mut cache, at).unwrap_or_else(|| "no object vtable nearby".into()));
        }
    }

    // ---- which object each copy sits in (the nearest vtable before it), and identical copies grouped
    let abi = RttiAbi::from_layout(layout)?;
    let mut cache: HashMap<u64, Option<ClassInfo>> = HashMap::new();
    let mut lines: BTreeMap<u64, String> = BTreeMap::new();
    let mut groups: BTreeMap<String, Vec<u64>> = BTreeMap::new();
    for (&at, tactic) in &found {
        let line = summary(tactic);
        groups.entry(line.clone()).or_default().push(at);
        lines.insert(at, line);
    }
    for (line, addrs) in &groups {
        println!("\n{} cop{}: {line}", addrs.len(), if addrs.len() == 1 { "y" } else { "ies" });
        for &a in addrs {
            let region = regions.iter().find(|r| r.contains(a)).map(|r| format!("region {:#X}+{:#X}", r.base, a - r.base)).unwrap_or_default();
            println!("  {a:#014X}  {region}  {}", nearest_owner(s.mem.as_ref(), &range, &abi, &mut cache, a).unwrap_or_else(|| "no object vtable nearby".into()));
        }
    }

    if let Some(prev) = &args.previous {
        let text = std::fs::read_to_string(prev).with_context(|| format!("reading {}", prev.display()))?;
        let earlier: BTreeMap<u64, String> = text
            .lines()
            .filter_map(|l| {
                let (a, rest) = l.split_once('\t')?;
                Some((u64::from_str_radix(a.trim_start_matches("0x"), 16).ok()?, rest.to_string()))
            })
            .collect();
        println!("\ncompared with {} ({} copies then, {} now):", prev.display(), earlier.len(), lines.len());
        for (a, now) in &lines {
            match earlier.get(a) {
                None => println!("  new      {a:#014X}  {now}"),
                Some(then) if then != now => println!("  CHANGED  {a:#014X}\n    then   {then}\n    now    {now}"),
                Some(_) => {}
            }
        }
        for (a, then) in &earlier {
            if !lines.contains_key(a) {
                println!("  gone     {a:#014X}  {then}");
            }
        }
        let same = lines.iter().filter(|(a, now)| earlier.get(*a) == Some(*now)).count();
        println!("  unchanged at the same address: {same}");
    }
    if let Some(path) = &args.save {
        let text: String = lines.iter().map(|(a, l)| format!("{a:X}\t{l}\n")).collect();
        std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))?;
        println!("\nsaved        {} copies to {}", lines.len(), path.display());
    }
    println!("(read-only; nothing was written to the game)");
    Ok(())
}

/// How far back the vtable was, from an owner line made by [`nearest_owner`] ("... at -0x48").
fn owner_distance(owner: &str) -> u64 {
    owner.rsplit("-0x").next().and_then(|h| u64::from_str_radix(h, 16).ok()).unwrap_or(u64::MAX)
}

/// The class of the nearest object vtable at or before `at` (within `OWNER_BACK` bytes), and how far back it is.
fn nearest_owner(
    mem: &dyn fm_memory::ProcessMemory,
    range: &std::ops::Range<u64>,
    abi: &RttiAbi,
    cache: &mut HashMap<u64, Option<ClassInfo>>,
    at: u64,
) -> Option<String> {
    let mut k = 0;
    while k <= OWNER_BACK {
        let slot = (at & !7).checked_sub(k)?;
        if let Ok(v) = mem.read_u64(slot) {
            if range.contains(&v) {
                let info = cache.entry(v).or_insert_with(|| class_of(mem, range, abi, v)).clone();
                if let Some(c) = info {
                    return Some(format!("{} at -{:#X}", c.type_name, at - slot));
                }
            }
        }
        k += 8;
    }
    None
}
