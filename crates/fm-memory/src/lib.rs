//! Read-only access to another process's memory.
//!
//! Everything the scanner reads goes through the [`ProcessMemory`] trait, so `fm-scan` can be
//! tested against [`FakeMemory`] with no game running. Every read can fail and returns an error;
//! game addresses are never dereferenced in this process.

mod fake;
#[cfg(windows)]
mod windows;

use std::path::PathBuf;

pub use fake::FakeMemory;
#[cfg(windows)]
pub use windows::{file_version, find_pid, find_pid_with_module, WinProcess};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MemError {
    #[error("process '{0}' is not running")]
    ProcessNotFound(String),

    #[error("more than one process named '{name}' is running (pids {pids:?})")]
    MultipleProcesses { name: String, pids: Vec<u32> },

    #[error("access denied opening the process; the game may be running as administrator (run this tool as administrator too)")]
    AccessDenied,

    #[error("cannot read {len} bytes at 0x{addr:X}")]
    ReadFailed { addr: u64, len: usize },

    #[error("short read at 0x{addr:X}: wanted {len} bytes, got {got}")]
    PartialRead { addr: u64, len: usize, got: usize },

    #[error("{call} failed with Windows error {code}")]
    Os { call: &'static str, code: u32 },
}

pub type Result<T> = std::result::Result<T, MemError>;

/// One contiguous range of the target's address space with the same attributes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub base: u64,
    pub size: u64,
    pub committed: bool,
    /// Private memory (heap-like), as opposed to image or mapped-file memory.
    pub private: bool,
    pub readable: bool,
    pub writable: bool,
    pub guard: bool,
}

impl Region {
    /// A committed, private, read-write, non-guard region: where the game database lives.
    pub fn is_game_data(&self) -> bool {
        self.committed && self.private && self.readable && self.writable && !self.guard
    }

    /// One past the last byte, saturating at `u64::MAX`.
    pub fn end(&self) -> u64 {
        self.base.saturating_add(self.size)
    }

    pub fn contains(&self, addr: u64) -> bool {
        addr >= self.base && addr < self.end()
    }
}

/// A module (exe or dll) loaded in the target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Module {
    pub name: String,
    pub path: PathBuf,
    pub base: u64,
    pub size: u64,
}

impl Module {
    pub fn contains(&self, addr: u64) -> bool {
        addr >= self.base && addr - self.base < self.size
    }
}

pub trait ProcessMemory: Send + Sync {
    /// Fills `buf` from `addr`. Either the whole buffer is filled or an error is returned.
    fn read(&self, addr: u64, buf: &mut [u8]) -> Result<()>;

    fn regions(&self) -> Result<Vec<Region>>;

    fn modules(&self) -> Result<Vec<Module>>;

    fn read_vec(&self, addr: u64, len: usize) -> Result<Vec<u8>> {
        let mut buf = vec![0u8; len];
        self.read(addr, &mut buf)?;
        Ok(buf)
    }

    fn read_u8(&self, addr: u64) -> Result<u8> {
        let mut b = [0u8; 1];
        self.read(addr, &mut b)?;
        Ok(b[0])
    }

    fn read_u16(&self, addr: u64) -> Result<u16> {
        let mut b = [0u8; 2];
        self.read(addr, &mut b)?;
        Ok(u16::from_le_bytes(b))
    }

    fn read_u32(&self, addr: u64) -> Result<u32> {
        let mut b = [0u8; 4];
        self.read(addr, &mut b)?;
        Ok(u32::from_le_bytes(b))
    }

    fn read_u64(&self, addr: u64) -> Result<u64> {
        let mut b = [0u8; 8];
        self.read(addr, &mut b)?;
        Ok(u64::from_le_bytes(b))
    }
}
