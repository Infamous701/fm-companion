//! Reading the user's tactic out of a save file: the record run, its validity, and zstd frames.

use std::path::PathBuf;

use fm_save::{find_all_tactics, find_tactic, games_dirs, read_tactic, save_path, SaveError, TacticFormat};

/// The format as the layout file describes it.
fn format() -> TacticFormat {
    let set = fm_layout::LayoutSet::load_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../../layouts")).unwrap();
    TacticFormat::from_layout(set.get("fm27-27.1").unwrap()).expect("the FM27 layouts describe the tactic")
}

const BITS: [&str; 15] = ["GK", "SW", "DR", "DL", "DC", "WBR", "WBL", "DM", "MR", "ML", "MC", "AMR", "AML", "AMC", "ST"];

fn bit(position: &str) -> u16 {
    1 << BITS.iter().position(|p| *p == position).unwrap()
}

/// One slot record: marker, position, side, the fixed bytes, a role byte, and `pad` filler bytes.
fn record(position: u16, side: u8, role: u8, pad: usize) -> Vec<u8> {
    let mut r = vec![0x44, 0x00, 0x02, position as u8, (position >> 8) as u8, side, 0, 0, 1, 1, role, 0, 0, 0, 0, 0];
    r.extend(std::iter::repeat_n(0xAB, pad));
    r
}

/// A tactic: the name and style, then 11 slots of (in possession, out of possession) records. The first record's marker
/// byte is the style code's last letter, as in a real save.
fn tactic(name: &str, ip: &[&str], oop: &[&str]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&[0, 0, 0x22, 0x44, 0, 0]);
    b.extend_from_slice(name.as_bytes());
    b.extend_from_slice(&[0; 20]);
    b.extend_from_slice(&[0x22, 0x64, 0, 0, 0, 0]);
    b.extend_from_slice(b"Control PossessionTNOC"); // the style and its code, up to the marker's 'D'
    for (i, (a, o)) in ip.iter().zip(oop).enumerate() {
        b.extend(record(bit(a), if i % 2 == 0 { 0x20 } else { 0 }, 2, 30 + i * 3));
        b.extend(record(bit(o), 0, 1, 40));
    }
    b
}

const SHAPE_523: [&str; 11] = ["GK", "WBR", "DC", "DC", "WBL", "DM", "DC", "DM", "AMR", "ST", "AML"];
const SHAPE_433: [&str; 11] = ["GK", "DR", "DC", "DC", "DL", "DM", "MC", "MC", "AMR", "AML", "ST"];

fn junk(n: usize) -> Vec<u8> {
    // bytes that contain markers by accident but no run
    let mut v = vec![0x11; n];
    for i in (0..n.saturating_sub(40)).step_by(97) {
        v[i..i + 3].copy_from_slice(&[0x44, 0, 2]);
    }
    v
}

#[test]
fn finds_the_first_tactic_with_its_name_and_in_possession_shape() {
    let mut data = junk(5000);
    data.extend(tactic("Positive 5-2-3 DM Wide - Custom Control Possession", &SHAPE_523, &SHAPE_433));
    data.extend(junk(4000));
    data.extend(tactic("Control Possession 4-3-3 - 4-3-3", &SHAPE_433, &SHAPE_433));
    let t = find_tactic(&data, &format()).expect("a tactic");
    assert_eq!(t.name, "Positive 5-2-3 DM Wide - Custom Control Possession");
    assert_eq!(t.positions, SHAPE_523.map(String::from).to_vec());
}

#[test]
fn finds_every_tactic_and_skips_runs_that_fail() {
    let mut data = junk(5000);
    data.extend(tactic("Positive 5-2-3 DM Wide - Custom Control Possession", &SHAPE_523, &SHAPE_433));
    data.extend(junk(4000));
    let mut two_gk = SHAPE_433;
    two_gk[1] = "GK";
    data.extend(tactic("Broken", &two_gk, &SHAPE_433));
    data.extend(junk(4000));
    data.extend(tactic("Control Possession 4-3-3 - 4-3-3", &SHAPE_433, &SHAPE_433));
    data.extend(junk(3000));
    let all = find_all_tactics(&data, &format());
    let names: Vec<&str> = all.iter().map(|(_, t)| t.name.as_str()).collect();
    assert_eq!(names, ["Positive 5-2-3 DM Wide - Custom Control Possession", "Control Possession 4-3-3 - 4-3-3"]);
    assert!(all[0].0 > 5000 && all[1].0 > all[0].0);
    assert_eq!(&data[all[0].0..all[0].0 + 3], &[0x44, 0, 2]);
    assert!(find_all_tactics(&junk(5000), &format()).is_empty());
}

#[test]
fn the_out_of_possession_shape_is_not_the_one_returned() {
    let data = tactic("A", &SHAPE_433, &SHAPE_523);
    assert_eq!(find_tactic(&data, &format()).unwrap().positions, SHAPE_433.map(String::from).to_vec());
}

#[test]
fn rejects_runs_that_are_not_a_tactic() {
    let fmt = format();
    // two goalkeepers in possession
    let mut two_gk = SHAPE_433;
    two_gk[1] = "GK";
    assert!(find_tactic(&tactic("A", &two_gk, &SHAPE_433), &fmt).is_none());
    // no goalkeeper at all
    let mut none = SHAPE_433;
    none[0] = "DC";
    assert!(find_tactic(&tactic("A", &none, &SHAPE_433), &fmt).is_none());
    // 21 records
    let mut short = tactic("A", &SHAPE_433, &SHAPE_433);
    let last = short.len() - record(bit("ST"), 0, 1, 40).len();
    short.truncate(last);
    assert!(find_tactic(&short, &fmt).is_none());
    // records further apart than the limit
    let mut apart = tactic("A", &SHAPE_433, &SHAPE_433);
    let at = apart.windows(3).enumerate().filter(|(_, w)| w == &[0x44, 0, 2]).nth(10).unwrap().0;
    apart.splice(at..at, std::iter::repeat_n(0x55, 3000));
    assert!(find_tactic(&apart, &fmt).is_none());
    // a position that is not a single bit
    let mut multi = tactic("A", &SHAPE_433, &SHAPE_433);
    let at = multi.windows(3).enumerate().filter(|(_, w)| w == &[0x44, 0, 2]).nth(4).unwrap().0;
    multi[at + 3] = 0x30;
    assert!(find_tactic(&multi, &fmt).is_none());
    // nothing but junk
    assert!(find_tactic(&junk(20_000), &fmt).is_none());
}

#[test]
fn a_longer_run_is_not_taken_for_a_tactic() {
    let mut d = tactic("A", &SHAPE_433, &SHAPE_433);
    d.extend(record(bit("ST"), 0, 1, 20)); // a 23rd record close behind
    assert!(find_tactic(&d, &format()).is_none());
}

/// A valid zstd frame holding `data` in raw (uncompressed) blocks.
fn frame(data: &[u8]) -> Vec<u8> {
    let mut f = vec![0x28, 0xB5, 0x2F, 0xFD, 0xA0];
    f.extend_from_slice(&(data.len() as u32).to_le_bytes()); // single segment, 4-byte content size
    let mut chunks = data.chunks(100_000).peekable();
    if data.is_empty() {
        f.extend_from_slice(&[1, 0, 0]);
    }
    while let Some(c) = chunks.next() {
        let last = chunks.peek().is_none() as u32;
        let header = ((c.len() as u32) << 3) | last; // block type 0: raw
        f.extend_from_slice(&header.to_le_bytes()[..3]);
        f.extend_from_slice(c);
    }
    f
}

fn write_temp(name: &str, bytes: &[u8]) -> PathBuf {
    let p = std::env::temp_dir().join(format!("fm-save-test-{}-{name}.fm", std::process::id()));
    std::fs::write(&p, bytes).unwrap();
    p
}

/// A save: a header like the game's, then frames.
fn save(frames: &[Vec<u8>]) -> Vec<u8> {
    let mut s = vec![0x02, 0x01, b'f', b'm', b'f', b'.', 0x08, 0, 0, 0x06, 0xC7, 0xD5, 0x02, 0, 0, 0, 0, 0x11, 0, 0, 0, 0, 0, 0, 0, 0x03];
    for f in frames {
        s.extend_from_slice(f);
    }
    s
}

#[test]
fn reads_the_tactic_from_a_save_in_several_frames() {
    let mut all = junk(30_000);
    all.extend(tactic("Positive 4-3-3 DM Wide - Route One", &SHAPE_433, &SHAPE_433));
    all.extend(junk(30_000));
    // cut the data into frames, one of them in the middle of the tactic's records
    let mid = 30_000 + 400;
    let frames = vec![frame(&all[..10_000]), frame(&all[10_000..mid]), frame(&all[mid..60_000]), frame(&all[60_000..])];
    let path = write_temp("frames", &save(&frames));
    let t = read_tactic(&path, &format()).unwrap().expect("a tactic");
    assert_eq!(t.name, "Positive 4-3-3 DM Wide - Route One");
    assert_eq!(t.positions, SHAPE_433.map(String::from).to_vec());
    std::fs::remove_file(path).ok();
}

#[test]
fn a_save_without_a_tactic_gives_none() {
    let path = write_temp("none", &save(&[frame(&junk(50_000))]));
    assert_eq!(read_tactic(&path, &format()).unwrap(), None);
    std::fs::remove_file(path).ok();
}

#[test]
fn a_file_that_is_not_a_save_or_is_cut_short_is_an_error_not_a_panic() {
    let fmt = format();
    let not_zstd = write_temp("text", b"this is not a save file at all, just words");
    assert!(read_tactic(&not_zstd, &fmt).is_err());
    std::fs::remove_file(not_zstd).ok();

    let full = save(&[frame(&tactic("A", &SHAPE_433, &SHAPE_433))]);
    let cut = write_temp("cut", &full[..full.len() - 40]);
    assert!(read_tactic(&cut, &fmt).is_err());
    std::fs::remove_file(cut).ok();

    let missing = std::env::temp_dir().join("fm-save-test-no-such-file.fm");
    assert!(matches!(read_tactic(&missing, &fmt), Err(SaveError::Io(_))));
}

#[test]
fn a_save_name_cannot_leave_the_folder() {
    let dir = PathBuf::from("games");
    assert_eq!(save_path(&dir, "Test G - PSG"), Some(dir.join("Test G - PSG.fm")));
    assert_eq!(save_path(&dir, "..\\x"), None);
    assert_eq!(save_path(&dir, "a/b"), None);
    assert_eq!(save_path(&dir, ".."), None);
    assert_eq!(save_path(&dir, ""), None);
}

#[test]
fn the_games_folders_are_under_documents_and_onedrive() {
    let home = PathBuf::from("home");
    let d = games_dirs(&home, "FM27", None);
    assert_eq!(
        d,
        vec![
            home.join("Documents").join("Sports Interactive").join("Football Manager 27").join("games"),
            home.join("OneDrive").join("Documents").join("Sports Interactive").join("Football Manager 27").join("games"),
        ]
    );
    // a folder given by the user wins
    assert_eq!(games_dirs(&home, "FM27", Some("D:\\saves")), vec![PathBuf::from("D:\\saves")]);
    assert!(games_dirs(&home, "Mystery", None).is_empty(), "no number in the game's name");
}

/// Reads a real save: `FM_SAVE=<path to a .fm file>`. Prints what it finds.
///
///     FM_SAVE="C:\Users\...\games\Test G - PSG.fm" cargo test -p fm-save --release --test tactic real_save -- --ignored --nocapture
#[test]
#[ignore = "needs a real save file (FM_SAVE)"]
fn real_save() {
    let Ok(path) = std::env::var("FM_SAVE") else {
        eprintln!("FM_SAVE is not set: skipped");
        return;
    };
    let t = std::time::Instant::now();
    let found = read_tactic(std::path::Path::new(&path), &format()).unwrap();
    println!("read in {:.2} s: {found:?}", t.elapsed().as_secs_f64());
    assert!(found.is_some(), "no tactic found");
}

#[test]
fn a_run_that_continues_into_the_next_frame_is_not_a_tactic() {
    // 22 records at the end of one frame and a 23rd close behind at the start of the next: one run of 23, not a tactic
    let mut all = tactic("A", &SHAPE_433, &SHAPE_433);
    let cut = all.len();
    all.extend(record(bit("ST"), 0, 1, 20));
    let path = write_temp("continues", &save(&[frame(&all[..cut]), frame(&all[cut..])]));
    assert!(matches!(read_tactic(&path, &format()), Err(SaveError::Unrecognised(_))), "taken for a tactic");
    std::fs::remove_file(path).ok();
}

#[test]
fn a_tactic_that_fails_its_checks_is_not_replaced_by_a_later_preset() {
    let mut two_gk = SHAPE_433;
    two_gk[1] = "GK";
    let mut all = tactic("The user's, but odd", &two_gk, &SHAPE_433);
    all.extend(junk(6_000));
    all.extend(tactic("Control Possession 4-3-3 - 4-3-3", &SHAPE_433, &SHAPE_433));
    let path = write_temp("preset", &save(&[frame(&all)]));
    assert!(matches!(read_tactic(&path, &format()), Err(SaveError::Unrecognised(_))), "fell through to the preset");
    // and the pure search does not either
    assert_eq!(find_tactic(&all, &format()), None);
    std::fs::remove_file(path).ok();
}

#[test]
fn a_tactic_at_the_very_end_of_the_file_or_of_a_frame_is_found() {
    let all = tactic("Last", &SHAPE_433, &SHAPE_433);
    let end_of_file = write_temp("eof", &save(&[frame(&junk(5_000)), frame(&all)]));
    assert_eq!(read_tactic(&end_of_file, &format()).unwrap().unwrap().name, "Last");
    std::fs::remove_file(end_of_file).ok();
    let end_of_frame = write_temp("eof-frame", &save(&[frame(&all), frame(&junk(5_000))]));
    assert_eq!(read_tactic(&end_of_frame, &format()).unwrap().unwrap().name, "Last");
    std::fs::remove_file(end_of_frame).ok();
}

#[test]
fn decodes_in_possession_roles_from_the_8_byte_tail() {
    let fmt = format();
    assert_eq!(fmt.role_bits().len(), 40, "FM27 has 40 in-possession roles");
    let roles = [
        Some("Ball-Playing Goalkeeper"),
        Some("Full-Back"),
        Some("Centre-Back"),
        Some("Ball-Playing Centre-Back"),
        Some("Wing-Back"),
        Some("Deep-Lying Playmaker"),
        Some("Central Midfielder"),
        Some("Advanced Playmaker"),
        Some("Inside Forward"),
        Some("Winger"),
        Some("Centre Forward"),
    ];
    let bytes = fm_save::fixtures::tactic_bytes_with_roles(&fmt, "PSG 4-3-3", &SHAPE_433, &roles);
    let found = find_tactic(&bytes, &fmt).expect("tactic with roles");
    assert_eq!(found.roles, roles.map(|r| r.map(String::from)).to_vec());

    // Without role tails (random 0xAB padding has multiple bits set), roles fall back to None.
    let no_roles = fm_save::fixtures::tactic_bytes(&fmt, "PSG 4-3-3", &SHAPE_433);
    let found_none = find_tactic(&no_roles, &fmt).expect("tactic without roles");
    assert_eq!(found_none.roles, vec![None; 11]);
}

#[test]
fn decodes_picked_short_ids_before_tactic() {
    let fmt = format();
    let mut b = Vec::new();
    // Selection block: 00 00 prefix, 11 starters (one empty 0xFFFFFFFF), 15 subs, 44 00 02 end marker.
    b.extend_from_slice(&[0x09, 0x03, 0x00, 0x00, 0x00, 0x00]);
    let starters = [17863u32, 22206, 7749, 25795, 24694, 24602, 27658, 21968, 30229, 19603, u32::MAX];
    for id in starters {
        b.extend_from_slice(&id.to_le_bytes());
    }
    for s in 0..15u32 {
        b.extend_from_slice(&(19515 + s).to_le_bytes());
    }
    b.extend_from_slice(&[0x44, 0x00, 0x02, 0x00, 0x00, 0x00]);
    // Variable-length set-piece/captain gap, then the tactic block.
    b.extend_from_slice(&[0xAA; 120]);
    b.extend_from_slice(&tactic("Positive 4-3-3", &SHAPE_433, &SHAPE_433));

    let found = find_tactic(&b, &fmt).expect("tactic with picked XI");
    let expected: Vec<Option<u32>> = starters.iter().map(|&id| (id != u32::MAX).then_some(id)).collect();
    assert_eq!(found.picked_short_ids, expected);
}

#[test]
fn decodes_mentality_and_team_instructions_from_tactic_header() {
    let fmt = format();
    let name = "Positive 4-3-3 DM Wide - Control Possession";
    let mut b = vec![0x00, 0x00, 0x22, 0x44, 0x00, 0x1b, 0x01, 0x00, 0x01, 0x00];
    b.extend_from_slice(&(name.len() as u32).to_le_bytes());
    b.extend_from_slice(name.as_bytes());
    // 12 zero bytes + 6 bytes (mentality at +14 = 0x05 Positive) + 12 bytes team instruction bitfield
    b.extend_from_slice(&[0u8; 12]);
    b.extend_from_slice(&[0x04, 0x02, 0x05, 0x07, 0x02, 0x03]);
    // Set bits 3 (Shorter Passing), 48 (Lower Tempo), 57 (Higher Defensive Line), 61 (High Press), 66 (Trigger Press More Often), 70 (Counter-Press)
    let mut ti = [0u8; 12];
    for bit in [3usize, 48, 57, 61, 66, 70] {
        ti[bit / 8] |= 1 << (bit % 8);
    }
    b.extend_from_slice(&ti);
    b.extend_from_slice(&[0xff, 0x12, 0x00, 0x00, 0x00]);
    b.extend_from_slice(b"Control PossessionTNOC");
    for (i, p) in SHAPE_433.iter().enumerate() {
        b.extend(record(bit(p), if i % 2 == 0 { 0x20 } else { 0 }, 2, 30));
        b.extend(record(bit(p), 0, 1, 40));
    }
    let found = find_tactic(&b, &fmt).expect("tactic with instructions");
    assert_eq!(found.mentality.as_deref(), Some("Positive"));
    assert_eq!(
        found.instructions,
        vec![
            "Shorter Passing",
            "Lower Tempo",
            "Higher Defensive Line",
            "High Press",
            "Trigger Press More Often",
            "Counter-Press",
        ]
    );
}
