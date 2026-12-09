//! `fm-cli probe`: dump the memory of one object, slot by slot, and show which slots hold
//! strings. This is how unknown fields are found (compare against what the game shows).

use std::path::PathBuf;

use anyhow::{bail, Context, Result};
use fm_scan::{class_of, classify, collect_candidates, find_players, find_staff, strings, Linker, RttiAbi};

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
    #[arg(long, conflicts_with_all = ["uid", "club_uid"])]
    addr: Option<String>,

    /// Dump the object that this player's `--follow` pointer leads to.
    #[arg(long)]
    uid: Option<u32>,

    /// Dump the club object with this unique ID. Give it twice to compare two clubs: the bytes that
    /// differ are listed at the end (pointers are skipped).
    #[arg(long, conflicts_with = "uid")]
    club_uid: Vec<u32>,

    /// Read the byte at this offset (hex) of every club object and count the values; with `--out`, write
    /// `uid,value` for every club to that file. Used to check a field across the whole game. A path such as
    /// `0x100>0x120` follows the pointer at club+0x100 and reads the byte at +0x120 of its target.
    #[arg(long)]
    club_byte: Option<String>,

    /// Write `kind,uid,bytes` for every player and member of staff: the bytes from this offset (hex) of the person
    /// part (the part names and the gender flags are read from), `--len` of them as hex. Needs `--out`. Used to
    /// compare a field over everyone. A leading `-` reads before the person part (e.g. `--person-bytes=-0x288` is
    /// the start of a player object).
    #[arg(long, requires = "out")]
    person_bytes: Option<String>,

    /// File for `--club-byte` or `--person-bytes`.
    #[arg(long)]
    out: Option<PathBuf>,

    /// Dump instances of the game class with this RTTI type name (e.g. `.?AVNATIONAL_TEAM@db@@`), `--count` of them from the
    /// `--nth` (counting in memory order). Prints how many there are. Used to find the fields of classes the scan does not read.
    #[arg(long, conflicts_with_all = ["uid", "club_uid", "addr"])]
    class: Option<String>,

    /// With `--class`: instead of dumping, count the values of the 4-byte word at this offset (hex) over every instance.
    /// Add `@8` for an 8-byte word. Used to see which values a field takes.
    #[arg(long, requires = "class")]
    count_at: Option<String>,

    /// With `--class`: write `address,uid,bytes` for every instance to this file: `--len` bytes from the object start,
    /// as hex, and the unique id at `object.unique_id`. Used to compare a field over every instance outside the game.
    #[arg(long, requires = "class")]
    bytes_out: Option<PathBuf>,

    /// With `--class`: find every run of at least this many consecutive pointers to instances of the class in the
    /// game's memory (a table listing them in order), and print each run's unique ids in order.
    #[arg(long, requires = "class")]
    runs_of: Option<usize>,

    /// With `--bytes-out`: dump the object the pointer at this offset (hex) of each instance leads to, instead of the instance. A path such as `0x18>0x20` follows several pointers.
    #[arg(long, requires = "bytes_out")]
    deref: Option<String>,

    /// With `--bytes-out`: instead of the instance, write one line per element of the vector of pointers (`begin`,
    /// `end`) at this offset (hex) of the instance (after `--deref`): `--len` bytes of what each element points to.
    #[arg(long, requires = "bytes_out")]
    list_at: Option<String>,

    /// With `--list-at`: the key written on each line, a u32 read at this path from the instance (`0x7B8>0xC` follows
    /// the pointer at +0x7B8 and reads at +0xC). Without it, the instance's unique id.
    #[arg(long, requires = "list_at")]
    key: Option<String>,

    /// Print the squad (names) of the national team with this ID (the nation's ID) and this team type (`--team-type`, 0 = the first).
    #[arg(long)]
    national_squad: Option<u32>,

    /// With a dump: name the slots that point at a player or member of staff (reads everyone first, a few seconds).
    #[arg(long)]
    people: bool,

    /// Tally the class of every person's contract team (person.contract -> contract.team), and list the people whose
    /// contract is with a national team.
    #[arg(long)]
    contract_classes: bool,

    /// National team staff from the contracts that name a national team: a count over all, and with a nation id (not 0) that
    /// nation's people by team.
    #[arg(long)]
    national_staff: Option<u32>,

    /// List every word in the game's data that holds this address (hex), and the person object each lies in.
    #[arg(long)]
    who_points_to: Option<String>,

    /// With `--addr`: follow pointers from that object, up to `--depth` levels and `--len` bytes of each object, and print
    /// every path that reaches an object holding this address (hex). Used to find how one object leads to another.
    #[arg(long, requires = "addr")]
    path_to: Option<String>,

    /// Every injured player: the injuries the layout's `player.injuries` list holds, with the raw record values. Research for
    /// the injury fields.
    #[arg(long)]
    injuries: bool,

    /// Levels of pointers `--path-to` follows.
    #[arg(long, default_value_t = 3)]
    depth: usize,

    /// National team type word at +0x28 for `--national-squad`.
    #[arg(long, default_value_t = 0)]
    team_type: u32,

    /// First instance to dump with `--class`.
    #[arg(long, default_value_t = 0)]
    nth: usize,

    /// How many instances to dump with `--class`.
    #[arg(long, default_value_t = 1)]
    count: usize,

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

/// Counts the values of one byte over every club object, and optionally writes them to a file.
fn club_byte(s: &Session, layout: &fm_layout::Layout, range: &std::ops::Range<u64>, off: &str, out: Option<&std::path::Path>) -> Result<()> {
    let label = off.to_string();
    // a ":2" or ":4" suffix reads a little-endian u16 or u32 instead of a byte
    let (off, width) = match off.rsplit_once(':') {
        Some((path, w)) => (path, w.trim().parse::<usize>().ok().filter(|w| [1, 2, 4].contains(w)).context("the width after ':' must be 1, 2 or 4")?),
        None => (off, 1),
    };
    let hops = off
        .split('>')
        .map(|h| {
            let h = h.trim();
            u64::from_str_radix(h.trim_start_matches("0x").trim_start_matches("0X"), 16).with_context(|| format!("'{h}' is not a hex offset"))
        })
        .collect::<Result<Vec<u64>>>()?;
    let (last, pointers) = hops.split_last().context("no offset given")?;
    // follow each pointer in turn (an unreadable or null one skips the club), then read the byte
    let at = |p: u64| -> Option<u64> {
        let mut a = p;
        for &h in pointers {
            a = s.mem.read_u64(a + h).ok().filter(|&v| v != 0)?;
        }
        Some(a + last)
    };
    let regions = s.data_regions()?;
    let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
    let classes = classify(s.mem.as_ref(), layout, range, &cands)?.classes;
    let club_class = layout.class_names.get("club").context("the layout has no club class name")?;
    let linker = Linker::new(s.mem.as_ref(), layout, range.clone())?;
    let mut counts = std::collections::BTreeMap::<u32, usize>::new();
    let mut lines = String::from("uid,value\n");
    for c in classes.iter().filter(|c| &c.info.type_name == club_class) {
        for &p in cands.by_target.get(&c.info.vtable).into_iter().flatten() {
            let Some(uid) = linker.uid(p) else { continue };
            let Some(Ok(b)) = at(p).map(|a| s.mem.read_vec(a, width)) else { continue };
            let v = b.iter().rev().fold(0u32, |acc, &x| (acc << 8) | u32::from(x));
            *counts.entry(v).or_default() += 1;
            lines.push_str(&format!("{uid},{v}\n"));
        }
    }
    // a wide value has too many distinct values to list one by one
    if width == 1 || counts.len() <= 40 {
        for (v, n) in &counts {
            println!("club {label} = {v:#04x} ({v}): {n} clubs");
        }
    } else {
        println!("club {label}: {} distinct values over {} clubs", counts.len(), counts.values().sum::<usize>());
    }
    if let Some(path) = out {
        std::fs::write(path, lines).with_context(|| format!("writing {}", path.display()))?;
        println!("wrote {}", path.display());
    }
    println!("(read-only; nothing was written to the game)");
    Ok(())
}

pub fn run(args: &Args) -> Result<()> {
    let s = Session::open(&args.process, &args.module, Some(&args.layouts))?;
    let selection = s.selection()?;
    let layout = selection.layout();
    let range = s.module.base..s.module.base + s.module.size;
    let text = layout.abi("string_text")?.get();

    if args.injuries {
        let regions = s.data_regions()?;
        let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
        let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
        let off = |sec: &str, f: &str| layout.field(sec, f).map(|x| x.offset.get());
        let list_at = off("player", "injuries")?;
        let (begin_at, end_at) = (off("injury_list", "begin")?, off("injury_list", "end")?);
        let (kind_at, team_at, date_at) = (off("injury", "kind")?, off("injury", "team")?, off("injury", "start_date")?);
        let (a_at, b_at, flags_at, status_at) = (off("injury", "days_out")?, off("injury", "days_to_return")?, off("injury", "flags")?, off("injury", "treatment")?);
        let name_at = off("injury_type", "name")?;
        let mut n = 0;
        for r in find_players(s.mem.as_ref(), layout, &cands, &classes)? {
            let block = r.p - r.class_offset;
            let list = s.mem.read_u64(block + list_at).unwrap_or(0);
            if list == 0 {
                continue;
            }
            let (b, e) = (s.mem.read_u64(list + begin_at).unwrap_or(0), s.mem.read_u64(list + end_at).unwrap_or(0));
            if b == 0 || e <= b || e - b > 0x100 {
                continue;
            }
            let name = fm_scan::read_names(s.mem.as_ref(), layout, r.p).ok().and_then(|n| n.display()).unwrap_or_default();
            for i in 0..(e - b) / 8 {
                let Ok(rec) = s.mem.read_u64(b + i * 8) else { continue };
                let kind = s.mem.read_u64(rec + kind_at).unwrap_or(0);
                let injury = strings::indirect(s.mem.as_ref(), kind + name_at, text, STRING_MAX).unwrap_or_default();
                let date = s.mem.read_u32(rec + date_at).unwrap_or(0);
                let team = s.mem.read_u64(rec + team_at).unwrap_or(0);
                let team_uid = if team == 0 { 0 } else { s.mem.read_u32(team + layout.field("object", "unique_id")?.offset.get()).unwrap_or(0) };
                let u16_at = |o: u64| s.mem.read_vec(rec + o, 2).map(|v| u16::from_le_bytes([v[0], v[1]])).unwrap_or(0);
                println!(
                    "{:>10} {:<28} {:<34} {} day {:>3} (+flags 0x{:X})  out {:>4}  return {:>4}  flags 0x{:08X}  treatment {}  team {}",
                    r.uid, name, injury, date >> 16, date & 0x1FF, (date & 0xFFFF) >> 9, u16_at(a_at), u16_at(b_at),
                    s.mem.read_u32(rec + flags_at).unwrap_or(0), s.mem.read_u8(rec + status_at).unwrap_or(0), team_uid
                );
                // the whole record and its injury type, as hex, to look for fields the layout does not name yet
                let hex = |at: u64, len: usize| s.mem.read_vec(at, len).map(|v| v.iter().map(|b| format!("{b:02x}")).collect::<Vec<_>>().join(" ")).unwrap_or_default();
                println!("           record 0x{rec:X}: {}", hex(rec, 0x40));
                println!("           type   0x{kind:X}: {}", hex(kind, 0x40));
                n += 1;
            }
        }
        println!("{n} injuries (read-only; nothing was written)");
        return Ok(());
    }

    if let (Some(target), Some(start)) = (&args.path_to, &args.addr) {
        let hex = |v: &str| u64::from_str_radix(v.trim_start_matches("0x"), 16).with_context(|| format!("'{v}' is not a hex address"));
        let (target, start) = (hex(target)?, hex(start)?);
        let words = args.len / 8;
        let mut seen = std::collections::HashSet::from([start]);
        let mut level = vec![(start, String::new())];
        let (mut found, mut read) = (0usize, 0usize);
        for depth in 0..=args.depth {
            let mut next = Vec::new();
            for (at, path) in &level {
                let Ok(buf) = s.mem.read_vec(*at, words * 8) else { continue };
                read += 1;
                for i in 0..words {
                    let w = u64::from_le_bytes(buf[i * 8..i * 8 + 8].try_into().unwrap());
                    let here = format!("{path}+0x{:X}", i * 8);
                    if w == target {
                        found += 1;
                        println!("found        {here}  (object 0x{at:X})");
                    }
                    // follow heap pointers only: not the game module (vtables), not small values
                    if depth < args.depth && w > 0x10000 && w % 8 == 0 && !range.contains(&w) && seen.insert(w) && s.mem.read_u64(w).is_ok() {
                        next.push((w, format!("{here} -> ")));
                    }
                }
            }
            level = next;
        }
        println!("{found} paths, {read} objects read (read-only; nothing was written)");
        return Ok(());
    }

    if let Some(target) = &args.who_points_to {
        // every 8-byte word in the game's data that holds this address, and the person object it lies in (if any),
        // with its offset from the person's slot: how to find a field that refers to an object
        let target = u64::from_str_radix(target.trim_start_matches("0x"), 16).with_context(|| format!("'{target}' is not a hex address"))?;
        let regions = s.data_regions()?;
        let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
        let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
        // person objects by start: (start, slot, label); a person object is taken to be at most 0x800 bytes
        let mut people: Vec<(u64, u64, String)> = Vec::new();
        for (kind, refs) in [("player", find_players(s.mem.as_ref(), layout, &cands, &classes)?), ("staff", find_staff(s.mem.as_ref(), layout, &cands, &classes)?)] {
            for r in refs {
                let n = fm_scan::read_names(s.mem.as_ref(), layout, r.p).ok();
                let name = n.map(|n| n.common.unwrap_or_else(|| format!("{} {}", n.first.unwrap_or_default(), n.last.unwrap_or_default()))).unwrap_or_default();
                people.push((r.p - r.class_offset, r.p, format!("{kind} {} {name}", r.uid)));
            }
        }
        people.sort_by_key(|p| p.0);
        let mut hits = 0;
        for r in &regions {
            let mut off = 0u64;
            while off < r.size {
                let n = (r.size - off).min(CHUNK_BYTES as u64) as usize;
                let Ok(buf) = s.mem.read_vec(r.base + off, n) else { off += n as u64; continue };
                for (i, w) in buf.chunks_exact(8).enumerate() {
                    if u64::from_le_bytes(w.try_into().unwrap()) != target {
                        continue;
                    }
                    hits += 1;
                    let at = r.base + off + i as u64 * 8;
                    let owner = match people.partition_point(|p| p.0 <= at) {
                        0 => None,
                        k => Some(&people[k - 1]).filter(|p| at - p.0 < 0x800),
                    };
                    // the nearest object start at or before the hit (up to 0x200 back) that has an RTTI vtable: its class and our offset in it
                    let abi = RttiAbi::from_layout(layout)?;
                    let class = (0..=64u64).find_map(|k| {
                        let start = at.checked_sub(k * 8)?;
                        let c = class_of(s.mem.as_ref(), &range, &abi, s.mem.read_u64(start).ok()?)?;
                        let job = if c.type_name.contains("CONTRACT") { s.mem.read_u8(start + 0x26).ok().map(|j| format!(" job {j}")).unwrap_or_default() } else { String::new() };
                        let person = s.mem.read_u64(start + 8).ok().and_then(|p| people.iter().find(|q| q.1 == p)).map(|q| format!(" person {}", q.2)).unwrap_or_default();
                        Some(format!("{}+0x{:X}{job}{person}", c.type_name, k * 8))
                    });
                    match owner {
                        Some((_, slot, label)) => println!("  0x{at:X}  in {label}, slot{:+#x}", at as i64 - *slot as i64),
                        None => println!("  0x{at:X}  {}", class.unwrap_or_default()),
                    }
                    if hits >= 200 {
                        break;
                    }
                }
                off += n as u64;
            }
        }
        println!("{hits} words point at 0x{target:X} (read-only; nothing was written)");
        return Ok(());
    }
    if let Some(want) = args.national_staff {
        // every contract (full or basic) whose +0x10 or +0x18 is a national team: the person at +0x8, the job at
        // +0x26; with a nation id, that nation's people by team, else a count per field and job
        let regions = s.data_regions()?;
        let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
        let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
        let slots_of = |name: &str| -> Vec<u64> {
            classes.iter().filter(|c| c.info.type_name == name && c.info.class_offset == 0).flat_map(|c| cands.by_target.get(&c.info.vtable).into_iter().flatten()).copied().collect()
        };
        let uid_at = layout.field("object", "unique_id")?.offset.get();
        // national team -> (nation id, women, type)
        let mut teams = std::collections::HashMap::new();
        for t in slots_of(".?AVNATIONAL_TEAM@db@@") {
            let c = s.mem.read_u64(t + 0x30).unwrap_or(0);
            let nation = s.mem.read_u64(c + 0x170).ok().and_then(|n| s.mem.read_u32(n + uid_at).ok()).unwrap_or(0);
            teams.insert(t, (nation, s.mem.read_u8(c + 0xB9).unwrap_or(9), s.mem.read_u8(t + 0x28).unwrap_or(255)));
        }
        let mut people: std::collections::HashMap<u64, String> = std::collections::HashMap::new();
        for (kind, refs) in [("player", find_players(s.mem.as_ref(), layout, &cands, &classes)?), ("staff", find_staff(s.mem.as_ref(), layout, &cands, &classes)?)] {
            for r in refs {
                let n = fm_scan::read_names(s.mem.as_ref(), layout, r.p).ok();
                let name = n.map(|n| n.common.unwrap_or_else(|| format!("{} {}", n.first.unwrap_or_default(), n.last.unwrap_or_default()))).unwrap_or_default();
                people.insert(r.p, format!("{kind} {} {name}", r.uid));
            }
        }
        let mut tally = std::collections::BTreeMap::<String, usize>::new();
        let mut lines = Vec::new();
        for class in [".?AVFULL_CONTRACT@db@@", ".?AVBASIC_CONTRACT@db@@"] {
            for c in slots_of(class) {
                for field in [0x10u64, 0x18] {
                    let t = s.mem.read_u64(c + field).unwrap_or(0);
                    let Some(&(nation, women, ty)) = teams.get(&t) else { continue };
                    let job = s.mem.read_u8(c + 0x26).unwrap_or(0);
                    let person = s.mem.read_u64(c + 8).ok().and_then(|p| people.get(&p).cloned()).unwrap_or_else(|| "(not a person read)".into());
                    let short = if class.contains("FULL") { "full" } else { "basic" };
                    *tally.entry(format!("{short} +0x{field:X}{}", if person.starts_with('(') { " not a person" } else { "" })).or_default() += 1;
                    if want == 0 || nation == want {
                        lines.push(format!("  nation {nation} women {women} type {ty:>2} | {short:5} +0x{field:X} job {job:>3} | {person}"));
                    }
                }
            }
        }
        for (k, n) in &tally {
            println!("{n:>6}  {k}");
        }
        lines.sort();
        if want != 0 {
            for l in &lines {
                println!("{l}");
            }
        }
        println!("(read-only; nothing was written)");
        return Ok(());
    }
    if args.contract_classes {
        // what every person's contract team pointer leads to (person.contract -> contract.team), by class; and the
        // people whose contract leads to a national team, with their job
        let regions = s.data_regions()?;
        let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
        let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
        let abi = RttiAbi::from_layout(layout)?;
        let (contract_at, team_at, job_at) = (
            layout.field("person", "contract")?.offset.get(),
            layout.field("contract", "team")?.offset.get(),
            layout.field("contract", "job_type")?.offset.get(),
        );
        let mut tally = std::collections::BTreeMap::<String, usize>::new();
        let mut national = Vec::new();
        for (kind, refs) in [("player", find_players(s.mem.as_ref(), layout, &cands, &classes)?), ("staff", find_staff(s.mem.as_ref(), layout, &cands, &classes)?)] {
            for r in refs {
                let c = s.mem.read_u64(r.p + contract_at).unwrap_or(0);
                let t = if c == 0 { 0 } else { s.mem.read_u64(c + team_at).unwrap_or(0) };
                let class = if c == 0 {
                    "(no contract)".to_string()
                } else if t == 0 {
                    "(contract, no team)".to_string()
                } else {
                    class_of(s.mem.as_ref(), &range, &abi, s.mem.read_u64(t).unwrap_or(0)).map(|k| k.type_name).unwrap_or_else(|| "(no RTTI)".into())
                };
                *tally.entry(format!("{kind:6} {class}")).or_default() += 1;
                if class.contains("NATIONAL_TEAM") {
                    let job = s.mem.read_u8(c + job_at).unwrap_or(0);
                    let n = fm_scan::read_names(s.mem.as_ref(), layout, r.p).ok();
                    let name = n.map(|n| n.common.unwrap_or_else(|| format!("{} {}", n.first.unwrap_or_default(), n.last.unwrap_or_default()))).unwrap_or_default();
                    national.push(format!("{kind} {} {name} job {job} team 0x{t:X}", r.uid));
                }
            }
        }
        for (k, n) in &tally {
            println!("{n:>7}  {k}");
        }
        println!("{} people whose contract is with a national team:", national.len());
        for l in national.iter().take(40) {
            println!("  {l}");
        }
        println!("(read-only; nothing was written)");
        return Ok(());
    }
    if let Some(id) = args.national_squad {
        let regions = s.data_regions()?;
        let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
        let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
        // players and staff by their slot and by the start of their object: (kind, uid, slot)
        let mut everyone: std::collections::HashMap<u64, (&str, u32, u64)> = std::collections::HashMap::new();
        for (kind, refs) in [("player", find_players(s.mem.as_ref(), layout, &cands, &classes)?), ("staff", find_staff(s.mem.as_ref(), layout, &cands, &classes)?)] {
            for r in refs {
                everyone.insert(r.p, (kind, r.uid, r.p));
                everyone.insert(r.p - r.class_offset, (kind, r.uid, r.p));
            }
        }
        let people: std::collections::HashMap<u64, (u32, u64)> = find_players(s.mem.as_ref(), layout, &cands, &classes)?
            .iter()
            .map(|r| (r.p - r.class_offset, (r.uid, r.p)))
            .collect();
        let want = ".?AVNATIONAL_TEAM@db@@";
        let word = |p: u64, off: u64| s.mem.read_vec(p + off, 4).ok().map(|b| u32::from_le_bytes(b.try_into().unwrap()));
        let teams: Vec<u64> = classes
            .iter()
            .filter(|c| c.info.type_name == want && c.info.class_offset == 0)
            .flat_map(|c| cands.by_target.get(&c.info.vtable).into_iter().flatten())
            .copied()
            .filter(|&p| {
                // the team's container (+0x30) carries the nation's ID at +0x10
                let container = s.mem.read_u64(p + 0x30).unwrap_or(0);
                container != 0 && word(container, 0x10) == Some(id) && word(p, 0x28) == Some(args.team_type)
            })
            .collect();
        println!("{} national team(s) with id {id} and type word {}", teams.len(), args.team_type);
        for t in teams {
            let (b, e) = (s.mem.read_u64(t + 0x38).unwrap_or(0), s.mem.read_u64(t + 0x40).unwrap_or(0));
            let n = if e >= b { (e - b) / 8 } else { 0 };
            println!("team at 0x{t:X}: squad vector 0x{b:X}..0x{e:X} = {n} entries");
            let ptrs = s.mem.read_vec(b, (n.min(200) * 8) as usize).unwrap_or_default();
            for q in ptrs.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())) {
                match people.get(&q) {
                    Some(&(uid, p)) => {
                        let name = fm_scan::read_names(s.mem.as_ref(), layout, p)
                            .ok()
                            .and_then(|n| n.common.or_else(|| Some(format!("{} {}", n.first.unwrap_or_default(), n.last.unwrap_or_default()))))
                            .unwrap_or_default();
                        println!("  player uid {uid}  {name}");
                    }
                    None => println!("  0x{q:X} (not a known player)"),
                }
            }
            let cap = s.mem.read_u64(t + 0x88).unwrap_or(0);
            println!("  captain slot: {}", people.get(&cap).map(|x| x.0.to_string()).unwrap_or_else(|| format!("0x{cap:X}")));
            // every pointer slot after the squad, resolved to a person (by slot or object start) where it is one
            for off in (0x48..=0xA0u64).step_by(8) {
                let v = s.mem.read_u64(t + off).unwrap_or(0);
                if v == 0 {
                    continue;
                }
                let who = everyone.get(&v).map(|(kind, uid, p)| {
                    let n = fm_scan::read_names(s.mem.as_ref(), layout, *p).ok();
                    let name = n.map(|n| n.common.unwrap_or_else(|| format!("{} {}", n.first.unwrap_or_default(), n.last.unwrap_or_default()))).unwrap_or_default();
                    format!("{kind} {uid} {name}")
                });
                let class = class_of(s.mem.as_ref(), &range, &RttiAbi::from_layout(layout)?, s.mem.read_u64(v).unwrap_or(0)).map(|c| c.type_name);
                println!("  +0x{off:X} 0x{v:X}  {}", who.or(class).unwrap_or_default());
            }
        }
        println!("(read-only; nothing was written)");
        return Ok(());
    }

    if let Some(off) = &args.club_byte {
        return club_byte(&s, layout, &range, off, args.out.as_deref());
    }
    if let (Some(off), Some(out)) = (&args.person_bytes, &args.out) {
        // A leading '-' reads before the person part (the player part sits just before it).
        let (neg, hex) = match off.strip_prefix('-') { Some(h) => (true, h), None => (false, off.as_str()) };
        let mag = u64::from_str_radix(hex.trim_start_matches("0x").trim_start_matches("0X"), 16).with_context(|| format!("'{off}' is not a hex offset"))?;
        let off = if neg { 0u64.wrapping_sub(mag) } else { mag };
        let regions = s.data_regions()?;
        let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
        let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
        let mut lines = String::from("kind,uid,bytes
");
        let mut n = 0;
        for (kind, refs) in [("player", find_players(s.mem.as_ref(), layout, &cands, &classes)?), ("staff", find_staff(s.mem.as_ref(), layout, &cands, &classes)?)] {
            for r in refs {
                let Ok(b) = s.mem.read_vec(r.p.wrapping_add(off), args.len) else { continue };
                let hex: Vec<String> = b.iter().map(|x| format!("{x:02x}")).collect();
                lines.push_str(&format!("{kind},{},{}
", r.uid, hex.join(" ")));
                n += 1;
            }
        }
        std::fs::write(out, lines).with_context(|| format!("writing {}", out.display()))?;
        println!("wrote {n} people to {}
(read-only; nothing was written to the game)", out.display());
        return Ok(());
    }

    let mut targets: Vec<u64> = Vec::new();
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
            println!(
                "player       uid {uid} at 0x{:X}; person.{} at 0x{at:X}",
                r.p, args.follow
            );
            let target = s
                .mem
                .read_u64(at)
                .with_context(|| format!("reading person.{}", args.follow))?;
            if target == 0 {
                bail!("person.{} is a null pointer", args.follow);
            }
            target
        }
        (None, None) if !args.club_uid.is_empty() => {
            let regions = s.data_regions()?;
            let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
            let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
            let club_class = layout
                .class_names
                .get("club")
                .context("the layout has no club class name")?;
            let linker = Linker::new(s.mem.as_ref(), layout, range.clone())?;
            for want in &args.club_uid {
                let found = classes
                    .iter()
                    .filter(|c| &c.info.type_name == club_class)
                    .flat_map(|c| cands.by_target.get(&c.info.vtable).into_iter().flatten())
                    .copied()
                    .find(|&p| linker.uid(p) == Some(*want));
                match found {
                    Some(p) => {
                        println!("club         uid {want} at 0x{p:X}");
                        targets.push(p);
                    }
                    None => bail!("no club object with uid {want}"),
                }
            }
            targets[0]
        }
        (None, None) if args.class.is_some() => {
            let want = args.class.as_deref().unwrap_or_default();
            let regions = s.data_regions()?;
            let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
            let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
            let slots: Vec<u64> = classes
                .iter()
                .filter(|c| c.info.type_name == want && c.info.class_offset == 0)
                .flat_map(|c| cands.by_target.get(&c.info.vtable).into_iter().flatten())
                .copied()
                .collect();
            println!("class        {want}: {} instances (class offset 0)", slots.len());
            if slots.is_empty() {
                bail!("no instances of {want}");
            }
            if let Some(min) = args.runs_of {
                // every run of at least `min` consecutive 8-byte words that each point at an instance of the class
                // (a table that lists them in some order, a ranking say), with the unique ids in that order
                let set: std::collections::HashSet<u64> = slots.iter().copied().collect();
                let uid_at = layout.field("object", "unique_id")?.offset.get();
                let mut found = 0;
                for r in s.data_regions()? {
                    let mut off = 0u64;
                    while off < r.size {
                        let n = (r.size - off).min(CHUNK_BYTES as u64) as usize;
                        let Ok(buf) = s.mem.read_vec(r.base + off, n) else { off += n as u64; continue };
                        let words: Vec<u64> = buf.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect();
                        let mut i = 0;
                        while i < words.len() {
                            let start = i;
                            while i < words.len() && set.contains(&words[i]) {
                                i += 1;
                            }
                            if i - start >= min {
                                found += 1;
                                let uids: Vec<String> = words[start..i]
                                    .iter()
                                    .take(12)
                                    .map(|&p| s.mem.read_u32(p + uid_at).map(|u| u.to_string()).unwrap_or_else(|_| "?".into()))
                                    .collect();
                                println!("run at 0x{:X}: {} entries; first ids {}", r.base + off + start as u64 * 8, i - start, uids.join(" "));
                            }
                            i = i.max(start + 1);
                        }
                        off += n as u64;
                    }
                }
                println!("{found} runs of {min}+ (read-only; nothing was written)");
                return Ok(());
            }
            if let Some(path) = &args.bytes_out {
                let uid_at = layout.field("object", "unique_id")?.offset.get();
                let mut lines = String::from("address,uid,bytes\n");
                let mut n = 0;
                // `0x18>0x20` follows the pointer at +0x18, then the one at +0x20 of its target
                let hops = match &args.deref {
                    Some(path) => path
                        .split('>')
                        .map(|h| u64::from_str_radix(h.trim().trim_start_matches("0x"), 16).with_context(|| format!("'{h}' is not a hex offset")))
                        .collect::<Result<Vec<u64>>>()?,
                    None => Vec::new(),
                };
                let parse_path = |path: &str| -> Result<Vec<u64>> {
                    path.split('>')
                        .map(|h| u64::from_str_radix(h.trim().trim_start_matches("0x"), 16).with_context(|| format!("'{h}' is not a hex offset")))
                        .collect()
                };
                let list_at = match &args.list_at {
                    Some(o) => Some(*parse_path(o)?.first().context("no offset given")?),
                    None => None,
                };
                let key_hops = match &args.key {
                    Some(k) => {
                        let v = parse_path(k)?;
                        let (last, ptrs) = v.split_last().context("no offset given")?;
                        Some((*last, ptrs.to_vec()))
                    }
                    None => None,
                };
                if list_at.is_some() {
                    lines = String::from("address,key,element,bytes\n");
                }
                for &p in &slots {
                    // the instance's own id, and the bytes of the instance or of what its pointers lead to
                    let Ok(uid) = s.mem.read_u32(p + uid_at) else { continue };
                    let mut at = Some(p);
                    for &h in &hops {
                        at = at.and_then(|a| s.mem.read_u64(a + h).ok()).filter(|&v| v != 0);
                    }
                    let Some(at) = at else { continue };
                    if let Some(list_at) = list_at {
                        // one line per element of the vector of pointers at `--list-at`, keyed by `--key`
                        let key = match &key_hops {
                            Some((last, ptrs)) => {
                                let mut a = Some(p);
                                for &h in ptrs {
                                    a = a.and_then(|a| s.mem.read_u64(a + h).ok()).filter(|&v| v != 0);
                                }
                                a.and_then(|a| s.mem.read_u32(a + last).ok())
                            }
                            None => Some(uid),
                        };
                        let Some(key) = key else { continue };
                        let (Ok(begin), Ok(end)) = (s.mem.read_u64(at + list_at), s.mem.read_u64(at + list_at + 8)) else { continue };
                        if end < begin || end - begin > 8 << 20 || (end - begin) % 8 != 0 {
                            continue;
                        }
                        let Ok(ptrs) = s.mem.read_vec(begin, (end - begin) as usize) else { continue };
                        for e in ptrs.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())) {
                            let Ok(b) = s.mem.read_vec(e, args.len) else { continue };
                            let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
                            lines.push_str(&format!("{p:#x},{key},{e:#x},{hex}\n"));
                            n += 1;
                        }
                        continue;
                    }
                    let Ok(b) = s.mem.read_vec(at, args.len) else { continue };
                    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
                    lines.push_str(&format!("{p:#x},{uid},{hex}\n"));
                    n += 1;
                }
                std::fs::write(path, lines).with_context(|| format!("writing {}", path.display()))?;
                println!("wrote {n} instances to {}\n(read-only; nothing was written to the game)", path.display());
                return Ok(());
            }
            if let Some(spec) = &args.count_at {
                // `0x170>0xC` follows the pointer at +0x170 and reads at +0xC of its target
                let (path, wide) = match spec.split_once('@') { Some((o, _)) => (o, true), None => (spec.as_str(), false) };
                let hops = path
                    .split('>')
                    .map(|h| u64::from_str_radix(h.trim().trim_start_matches("0x"), 16).with_context(|| format!("'{h}' is not a hex offset")))
                    .collect::<Result<Vec<u64>>>()?;
                let (last, pointers) = hops.split_last().context("no offset given")?;
                let mut counts = std::collections::BTreeMap::<u64, usize>::new();
                for &p in &slots {
                    let mut a = Some(p);
                    for &h in pointers {
                        a = a.and_then(|a| s.mem.read_u64(a + h).ok()).filter(|&v| v != 0);
                    }
                    let Some(a) = a else { continue };
                    let v = if wide { s.mem.read_u64(a + last).ok() } else { s.mem.read_vec(a + last, 4).ok().map(|b| u64::from(u32::from_le_bytes(b.try_into().unwrap()))) };
                    if let Some(v) = v { *counts.entry(v).or_default() += 1; }
                }
                let mut by_n: Vec<_> = counts.iter().collect();
                by_n.sort_by(|a, b| b.1.cmp(a.1));
                println!("{} distinct values at {path} over {} instances; most common:", counts.len(), counts.values().sum::<usize>());
                for (v, n) in by_n.into_iter().take(40) { println!("  {v:#x} ({v}): {n}"); }
                println!("(read-only; nothing was written)");
                return Ok(());
            }
            targets.extend(slots.iter().skip(args.nth).take(args.count));
            if targets.is_empty() {
                bail!("--nth {} is past the last instance", args.nth);
            }
            targets[0]
        }
        (None, None) => bail!("give --addr, --uid, --club-uid or --class"),
    };
    if targets.is_empty() {
        targets.push(addr);
    }

    let abi = RttiAbi::from_layout(layout)?;
    let mut dumped: Vec<Vec<u8>> = Vec::new();
    // with --people: every player and member of staff, by slot and by object start, to name the slots that point at one
    let mut who: std::collections::HashMap<u64, String> = std::collections::HashMap::new();
    if args.people {
        let regions = s.data_regions()?;
        let cands = collect_candidates(s.mem.as_ref(), &regions, range.clone(), CHUNK_BYTES);
        let classes = classify(s.mem.as_ref(), layout, &range, &cands)?.classes;
        for (kind, refs) in [("player", find_players(s.mem.as_ref(), layout, &cands, &classes)?), ("staff", find_staff(s.mem.as_ref(), layout, &cands, &classes)?)] {
            for r in refs {
                let n = fm_scan::read_names(s.mem.as_ref(), layout, r.p).ok();
                let name = n.map(|n| n.common.unwrap_or_else(|| format!("{} {}", n.first.unwrap_or_default(), n.last.unwrap_or_default()))).unwrap_or_default();
                who.insert(r.p, format!("{kind} {} {name}", r.uid));
                who.insert(r.p - r.class_offset, format!("{kind} {} {name} (object start)", r.uid));
            }
        }
    }
    for &addr in &targets {
        match s
            .mem
            .read_u64(addr)
            .ok()
            .and_then(|vt| class_of(s.mem.as_ref(), &range, &abi, vt))
        {
            Some(c) => println!(
                "object       0x{addr:X}  class {} (part at 0x{:X})",
                c.type_name, c.class_offset
            ),
            None => println!("object       0x{addr:X}  (no RTTI class at +0)"),
        }

        let bytes = s
            .mem
            .read_vec(addr, args.len)
            .context("reading the object")?;
        dumped.push(bytes.clone());
        println!("  offset  value             notes");
        for (i, slot) in bytes.chunks_exact(8).enumerate() {
            let off = (i * 8) as u64;
            let v = u64::from_le_bytes(slot.try_into().unwrap());
            let mut notes = Vec::new();
            if let Some(w) = who.get(&v) {
                notes.push(format!("PERSON {w}"));
            }
            if range.contains(&v) {
                notes.push("-> game_plugin".to_string());
            } else if v > 0x10000 && s.mem.read_u64(v).is_ok() {
                notes.push("-> readable".into());
            }
            if v > 0x10000 {
                if let Some(t) = strings::indirect(s.mem.as_ref(), addr + off, text, STRING_MAX)
                    .filter(|t| printable(t))
                {
                    notes.push(format!("indirect string {t:?}"));
                }
                if let Some(t) = strings::nested(s.mem.as_ref(), addr + off, text, STRING_MAX)
                    .filter(|t| printable(t))
                {
                    notes.push(format!("nested string {t:?}"));
                }
            } else if v != 0 {
                notes.push(format!(
                    "small value: u32 {} / {}",
                    v as u32,
                    (v >> 32) as u32
                ));
            }
            println!("  +0x{off:<5X} 0x{v:016X}  {}", notes.join("; "));
        }
    }

    if dumped.len() >= 2 {
        // bytes that differ between the first two objects, leaving out slots that look like pointers
        let is_ptr = |v: u64| v > 0x10000 && s.mem.read_u64(v).is_ok();
        println!(
            "
bytes that differ between 0x{:X} and 0x{:X} (pointer slots skipped):",
            targets[0], targets[1]
        );
        let mut any = false;
        for (i, (a, b)) in dumped[0]
            .chunks_exact(8)
            .zip(dumped[1].chunks_exact(8))
            .enumerate()
        {
            let (va, vb) = (
                u64::from_le_bytes(a.try_into().unwrap()),
                u64::from_le_bytes(b.try_into().unwrap()),
            );
            if va == vb || is_ptr(va) || is_ptr(vb) {
                continue;
            }
            for j in 0..8 {
                if a[j] != b[j] {
                    any = true;
                    println!("  +0x{:X}  {:#04x} vs {:#04x}", i * 8 + j, a[j], b[j]);
                }
            }
        }
        if !any {
            println!("  none");
        }
    }
    println!("(read-only; nothing was written)");
    Ok(())
}
