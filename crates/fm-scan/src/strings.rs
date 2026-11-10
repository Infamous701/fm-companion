//! Reading strings from the game. FM strings are UTF-8 text that follows a small header; the
//! header size comes from the layout (`abi.string_text`).

use fm_memory::ProcessMemory;

/// Reads a NUL-terminated UTF-8 string of at most `max` bytes. Tries smaller reads if the full
/// read fails (the string may sit near the end of a region). `None` for a null address, an empty
/// string, no terminator within `max`, or invalid UTF-8.
pub fn read_cstr(mem: &dyn ProcessMemory, addr: u64, max: usize) -> Option<String> {
    if addr == 0 {
        return None;
    }
    for size in [max, 64, 16] {
        if size > max {
            continue;
        }
        if let Ok(bytes) = mem.read_vec(addr, size) {
            let end = bytes.iter().position(|&b| b == 0)?;
            if end == 0 {
                return None;
            }
            return String::from_utf8(bytes[..end].to_vec()).ok();
        }
    }
    None
}

/// `[addr]` -> string object; text at `string object + text`.
pub fn indirect(mem: &dyn ProcessMemory, addr: u64, text: u64, max: usize) -> Option<String> {
    let s = mem.read_u64(addr).ok()?;
    if s == 0 {
        return None;
    }
    read_cstr(mem, s.checked_add(text)?, max)
}

/// `[addr]` -> outer, `[outer]` -> string object; text at `string object + text`.
pub fn nested(mem: &dyn ProcessMemory, addr: u64, text: u64, max: usize) -> Option<String> {
    let outer = mem.read_u64(addr).ok()?;
    if outer == 0 {
        return None;
    }
    indirect(mem, outer, text, max)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fm_memory::FakeMemory;

    fn mem() -> FakeMemory {
        let mut b = vec![0u8; 0x200];
        // string object at 0x1100: 4-byte header then "Pelé"
        b[0x104..0x104 + 5].copy_from_slice("Pelé".as_bytes());
        // indirect pointer at 0x1000 -> 0x1100
        b[0..8].copy_from_slice(&0x1100u64.to_le_bytes());
        // nested: 0x1008 -> 0x1000 -> 0x1100
        b[8..16].copy_from_slice(&0x1000u64.to_le_bytes());
        // unterminated run at 0x1180..0x1200
        for x in &mut b[0x180..0x200] {
            *x = b'A';
        }
        FakeMemory::new().with_region(0x1000, b)
    }

    #[test]
    fn reads_strings() {
        let m = mem();
        assert_eq!(read_cstr(&m, 0x1104, 256).as_deref(), Some("Pelé"));
        assert_eq!(indirect(&m, 0x1000, 4, 256).as_deref(), Some("Pelé"));
        assert_eq!(nested(&m, 0x1008, 4, 256).as_deref(), Some("Pelé"));
    }

    #[test]
    fn rejects_bad_strings() {
        let m = mem();
        assert_eq!(read_cstr(&m, 0, 256), None);
        assert_eq!(read_cstr(&m, 0x1010, 256), None); // empty
        assert_eq!(read_cstr(&m, 0x1180, 256), None); // runs off the region unterminated
        assert_eq!(indirect(&m, 0x1010, 4, 256), None); // null pointer
        assert_eq!(read_cstr(&m, 0x9000, 256), None); // unmapped
    }
}
