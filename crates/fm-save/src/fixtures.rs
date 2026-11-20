//! Builders for save-file bytes, for tests here and in other crates: a save with one tactic in it, in the format a
//! layout describes. Not used by the app.

use crate::TacticFormat;

/// A valid zstd frame holding `data` in raw (uncompressed) blocks, which any zstd reader decodes.
pub fn raw_frame(data: &[u8]) -> Vec<u8> {
    let mut f = vec![0x28, 0xB5, 0x2F, 0xFD, 0xA0]; // magic; single segment, 4-byte content size, no checksum
    f.extend_from_slice(&(data.len() as u32).to_le_bytes());
    if data.is_empty() {
        f.extend_from_slice(&[1, 0, 0]);
    }
    let mut chunks = data.chunks(100_000).peekable();
    while let Some(c) = chunks.next() {
        let last = chunks.peek().is_none() as u32;
        f.extend_from_slice(&(((c.len() as u32) << 3) | last).to_le_bytes()[..3]);
        f.extend_from_slice(c);
    }
    f
}

/// The bytes of one tactic (name, style, then the slot records): the first record's marker byte is the style code's
/// last letter, as in a real save. `positions` are the in-possession positions; out of possession repeats them.
pub fn tactic_bytes(fmt: &TacticFormat, name: &str, positions: &[&str]) -> Vec<u8> {
    let bit = |p: &str| -> u16 { 1 << fmt.position_bits.iter().position(|b| b == p).expect("a position the layout names") };
    let mut b = vec![0, 0, 0x22, 0x44, 0, 0];
    b.extend_from_slice(name.as_bytes());
    b.extend_from_slice(&[0; 20]);
    b.extend_from_slice(&[0x22, 0x64, 0, 0, 0, 0]);
    b.extend_from_slice(b"Control PossessionTNOC");
    let record = |p: &str, pad: usize| {
        let (lo, hi) = (bit(p) as u8, (bit(p) >> 8) as u8);
        let mut r = fmt.marker.clone();
        r.resize(fmt.position_at, 0);
        r.extend_from_slice(&[lo, hi]);
        r.resize(fmt.check_at, 0);
        r.extend_from_slice(&fmt.check);
        r.extend(std::iter::repeat_n(0xAB, pad));
        r
    };
    for (i, p) in positions.iter().enumerate() {
        for _ in 0..fmt.records_per_slot {
            b.extend(record(p, 20 + i));
        }
    }
    b
}

/// A save file: the header, then frames holding some other data, the tactic, and more other data.
pub fn save_with_tactic(fmt: &TacticFormat, name: &str, positions: &[&str]) -> Vec<u8> {
    let mut s = vec![0x02, 0x01, b'f', b'm', b'f', b'.', 0x08, 0, 0, 0x06, 0xC7, 0xD5, 0x02, 0, 0, 0, 0, 0x11, 0, 0, 0, 0, 0, 0, 0, 0x03];
    s.extend(raw_frame(&vec![0x11; 3_000]));
    s.extend(raw_frame(&tactic_bytes(fmt, name, positions)));
    s.extend(raw_frame(&vec![0x11; 3_000]));
    s
}

/// A save file with no tactic in it.
pub fn save_without_tactic() -> Vec<u8> {
    let mut s = vec![0x02, 0x01, b'f', b'm', b'f', b'.', 0x08, 0, 0, 0x06, 0xC7, 0xD5, 0x02, 0, 0, 0, 0, 0x11, 0, 0, 0, 0, 0, 0, 0, 0x03];
    s.extend(raw_frame(&vec![0x11; 5_000]));
    s
}
