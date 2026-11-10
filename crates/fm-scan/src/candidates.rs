use std::collections::HashMap;
use std::ops::Range;

use fm_memory::{ProcessMemory, Region};

/// Heap words that point into the game module, grouped by the value they hold.
#[derive(Debug, Default)]
pub struct Candidates {
    /// target value (candidate vtable) -> addresses of the words holding it (object slots)
    pub by_target: HashMap<u64, Vec<u64>>,
    pub chunks_read: u64,
    pub chunks_failed: u64,
    pub bytes_read: u64,
}

impl Candidates {
    pub fn total(&self) -> u64 {
        self.by_target.values().map(|v| v.len() as u64).sum()
    }

    pub fn distinct(&self) -> usize {
        self.by_target.len()
    }

    /// Most frequent targets as `(target, count)`, highest count first, ties by address.
    pub fn top(&self, n: usize) -> Vec<(u64, u64)> {
        let mut v: Vec<(u64, u64)> = self
            .by_target
            .iter()
            .map(|(t, slots)| (*t, slots.len() as u64))
            .collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v.truncate(n);
        v
    }
}

/// Scans `regions` for 8-byte-aligned little-endian values inside `module`.
///
/// Reads `chunk_bytes` at a time (a non-zero multiple of 8, so slots never straddle chunks).
/// An unreadable chunk is counted in `chunks_failed` and skipped: the game's memory changes
/// while we scan.
pub fn collect_candidates(
    mem: &dyn ProcessMemory,
    regions: &[Region],
    module: Range<u64>,
    chunk_bytes: usize,
) -> Candidates {
    assert!(chunk_bytes > 0 && chunk_bytes % 8 == 0);
    let mut out = Candidates::default();
    let mut buf = vec![0u8; chunk_bytes];

    for region in regions {
        let start = region.base.saturating_add(7) & !7;
        let end = region.end() & !7;
        let mut addr = start;
        while addr < end {
            let len = ((end - addr) as usize).min(chunk_bytes);
            let chunk = &mut buf[..len];
            match mem.read(addr, chunk) {
                Ok(()) => {
                    out.chunks_read += 1;
                    out.bytes_read += len as u64;
                    for (i, slot) in chunk.chunks_exact(8).enumerate() {
                        let v = u64::from_le_bytes(slot.try_into().unwrap());
                        if module.contains(&v) {
                            out.by_target.entry(v).or_default().push(addr + (i as u64) * 8);
                        }
                    }
                }
                Err(_) => out.chunks_failed += 1,
            }
            addr += len as u64;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use fm_memory::FakeMemory;

    const MOD: Range<u64> = 0x7000_0000..0x7000_1000;

    fn put(buf: &mut [u8], offset: usize, value: u64) {
        buf[offset..offset + 8].copy_from_slice(&value.to_le_bytes());
    }

    fn run_on(mem: &FakeMemory, chunk: usize) -> Candidates {
        let regions = mem.regions().unwrap();
        collect_candidates(mem, &regions, MOD, chunk)
    }

    #[test]
    fn counts_aligned_pointers_and_records_slots() {
        let mut b = vec![0u8; 64];
        put(&mut b, 0, 0x7000_0010);
        put(&mut b, 8, 0x7000_0010);
        put(&mut b, 16, 0x7000_0FF8);
        put(&mut b, 24, 0x7000_0000);
        let c = run_on(&FakeMemory::new().with_region(0x10_000, b), 1 << 20);
        assert_eq!(c.total(), 4);
        assert_eq!(c.distinct(), 3);
        assert_eq!(c.top(1), vec![(0x7000_0010, 2)]);
        assert_eq!(c.by_target[&0x7000_0010], vec![0x10_000, 0x10_008]);
        assert_eq!(c.by_target[&0x7000_0FF8], vec![0x10_010]);
        assert_eq!(c.bytes_read, 64);
    }

    #[test]
    fn values_just_outside_the_module_are_not_counted() {
        let mut b = vec![0u8; 32];
        put(&mut b, 0, 0x7000_1000);
        put(&mut b, 8, 0x6FFF_FFFF);
        put(&mut b, 16, u64::MAX);
        assert_eq!(run_on(&FakeMemory::new().with_region(0x10_000, b), 1 << 20).total(), 0);
    }

    #[test]
    fn unaligned_pointers_are_not_counted() {
        let mut b = vec![0u8; 32];
        put(&mut b, 4, 0x7000_0010);
        assert_eq!(run_on(&FakeMemory::new().with_region(0x10_000, b), 1 << 20).total(), 0);
    }

    #[test]
    fn alignment_is_of_the_address_not_the_buffer() {
        let base = 0x10_005u64;
        let mut b = vec![0u8; 40];
        put(&mut b, (0x10_008 - base) as usize, 0x7000_0020);
        let c = run_on(&FakeMemory::new().with_region(base, b), 1 << 20);
        assert_eq!(c.by_target[&0x7000_0020], vec![0x10_008]);
    }

    #[test]
    fn small_chunks_lose_nothing_across_boundaries() {
        let mut b = vec![0u8; 128];
        for i in 0..16 {
            put(&mut b, i * 8, 0x7000_0000 + (i as u64 % 4) * 8);
        }
        let small = run_on(&FakeMemory::new().with_region(0x10_000, b), 24);
        assert_eq!(small.total(), 16);
        assert_eq!(small.distinct(), 4);
        assert_eq!(small.chunks_read, 6);
        assert_eq!(small.bytes_read, 128);
    }

    #[test]
    fn unreadable_regions_are_skipped_and_counted() {
        let mut good = vec![0u8; 16];
        put(&mut good, 0, 0x7000_0010);
        let hidden = good.clone();
        let guard = Region {
            base: 0x20_000,
            size: 16,
            committed: true,
            private: true,
            readable: true,
            writable: true,
            guard: true,
        };
        let mem = FakeMemory::new()
            .with_region(0x10_000, good)
            .with_region_attrs(guard, hidden);
        let c = run_on(&mem, 1 << 20);
        assert_eq!(c.total(), 1);
        assert_eq!((c.chunks_read, c.chunks_failed), (1, 1));
    }
}
