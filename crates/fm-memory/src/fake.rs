use crate::{MemError, Module, ProcessMemory, Region, Result};

/// An in-memory image of a process, for tests. A read must fall completely inside one readable
/// region, otherwise it fails, like a read of unmapped memory in a real process.
#[derive(Debug, Default, Clone)]
pub struct FakeMemory {
    regions: Vec<(Region, Vec<u8>)>,
    modules: Vec<Module>,
}

impl FakeMemory {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a committed, private, read-write region (the kind the scanner looks at).
    pub fn with_region(self, base: u64, bytes: Vec<u8>) -> Self {
        let region = Region {
            base,
            size: bytes.len() as u64,
            committed: true,
            private: true,
            readable: true,
            writable: true,
            guard: false,
        };
        self.with_region_attrs(region, bytes)
    }

    /// Adds a region with explicit attributes. `region.size` is set from `bytes`.
    pub fn with_region_attrs(mut self, mut region: Region, bytes: Vec<u8>) -> Self {
        region.size = bytes.len() as u64;
        self.regions.push((region, bytes));
        self
    }

    pub fn with_module(mut self, module: Module) -> Self {
        self.modules.push(module);
        self
    }
}

impl ProcessMemory for FakeMemory {
    fn read(&self, addr: u64, buf: &mut [u8]) -> Result<()> {
        let len = buf.len();
        let fail = MemError::ReadFailed { addr, len };
        if len == 0 {
            return Ok(());
        }
        let end = addr.checked_add(len as u64).ok_or_else(|| fail.clone())?;
        let (region, bytes) = self
            .regions
            .iter()
            .find(|(r, _)| r.contains(addr))
            .ok_or_else(|| fail.clone())?;
        if !region.committed || !region.readable || region.guard || end > region.end() {
            return Err(fail);
        }
        let start = (addr - region.base) as usize;
        buf.copy_from_slice(&bytes[start..start + len]);
        Ok(())
    }

    fn regions(&self) -> Result<Vec<Region>> {
        let mut out: Vec<Region> = self.regions.iter().map(|(r, _)| *r).collect();
        out.sort_by_key(|r| r.base);
        Ok(out)
    }

    fn modules(&self) -> Result<Vec<Module>> {
        Ok(self.modules.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> FakeMemory {
        let a: Vec<u8> = (0..=255).collect();
        FakeMemory::new()
            .with_region(0x1000, a)
            .with_region_attrs(
                Region {
                    base: 0x9000,
                    size: 0,
                    committed: true,
                    private: true,
                    readable: true,
                    writable: true,
                    guard: true,
                },
                vec![0xAA; 16],
            )
            .with_region_attrs(
                Region {
                    base: 0xA000,
                    size: 0,
                    committed: true,
                    private: false,
                    readable: true,
                    writable: false,
                    guard: false,
                },
                vec![0xBB; 16],
            )
    }

    #[test]
    fn aligned_and_unaligned_reads() {
        let m = sample();
        assert_eq!(m.read_u8(0x1000).unwrap(), 0);
        assert_eq!(m.read_u8(0x10FF).unwrap(), 255);
        assert_eq!(m.read_vec(0x1003, 4).unwrap(), vec![3, 4, 5, 6]);
    }

    #[test]
    fn little_endian_decoding() {
        let m = sample();
        assert_eq!(m.read_u16(0x1001).unwrap(), 0x0201);
        assert_eq!(m.read_u32(0x1000).unwrap(), 0x0302_0100);
        assert_eq!(m.read_u64(0x1000).unwrap(), 0x0706_0504_0302_0100);
    }

    #[test]
    fn read_past_region_end_fails() {
        let m = sample();
        assert!(m.read_u8(0x1100).is_err());
        // Straddles the end: must fail, not return a short read.
        assert!(matches!(
            m.read_vec(0x10FC, 8),
            Err(MemError::ReadFailed { addr: 0x10FC, len: 8 })
        ));
    }

    #[test]
    fn unmapped_and_overflowing_addresses_fail() {
        let m = sample();
        assert!(m.read_u8(0).is_err());
        assert!(m.read_u8(0xFFF).is_err());
        assert!(m.read_vec(u64::MAX - 2, 8).is_err());
    }

    #[test]
    fn guard_regions_are_unreadable() {
        let m = sample();
        assert!(m.read_u8(0x9000).is_err());
    }

    #[test]
    fn empty_read_is_ok() {
        assert!(sample().read(0, &mut []).is_ok());
    }

    #[test]
    fn game_data_filter() {
        let regions = sample().regions().unwrap();
        let data: Vec<u64> = regions.iter().filter(|r| r.is_game_data()).map(|r| r.base).collect();
        assert_eq!(data, vec![0x1000]);
        // Regions are returned sorted by base address.
        let bases: Vec<u64> = regions.iter().map(|r| r.base).collect();
        assert_eq!(bases, vec![0x1000, 0x9000, 0xA000]);
    }

    #[test]
    fn module_contains() {
        let m = Module {
            name: "x.dll".into(),
            path: "x.dll".into(),
            base: 0x1000,
            size: 0x100,
        };
        assert!(m.contains(0x1000));
        assert!(m.contains(0x10FF));
        assert!(!m.contains(0x1100));
        assert!(!m.contains(0xFFF));
    }
}
