//! Windows implementation: an external process read with `ReadProcessMemory`.
//!
//! The process is opened with read and query rights only (`PROCESS_VM_READ |
//! PROCESS_QUERY_INFORMATION`). There is no write, no allocation and no injection anywhere here.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null_mut;

use windows_sys::Win32::Foundation::{
    CloseHandle, GetLastError, ERROR_ACCESS_DENIED, ERROR_BAD_LENGTH, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, VS_FIXEDFILEINFO,
};
use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Module32FirstW, Module32NextW, Process32FirstW, Process32NextW,
    MODULEENTRY32W, PROCESSENTRY32W, TH32CS_SNAPMODULE, TH32CS_SNAPMODULE32, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Memory::{
    VirtualQueryEx, MEMORY_BASIC_INFORMATION, MEM_COMMIT, MEM_PRIVATE, PAGE_EXECUTE_READ,
    PAGE_EXECUTE_READWRITE, PAGE_EXECUTE_WRITECOPY, PAGE_GUARD, PAGE_READONLY, PAGE_READWRITE,
    PAGE_WRITECOPY,
};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_INFORMATION, PROCESS_VM_READ};

use crate::{MemError, Module, ProcessMemory, Region, Result};

/// Top of the user-mode address space on 64-bit Windows.
const USER_SPACE_END: u64 = 0x7FFF_FFFF_FFFF;

fn os_error(call: &'static str) -> MemError {
    // SAFETY: GetLastError has no preconditions.
    MemError::Os {
        call,
        code: unsafe { GetLastError() },
    }
}

fn wide_to_string(w: &[u16]) -> String {
    let end = w.iter().position(|&c| c == 0).unwrap_or(w.len());
    String::from_utf16_lossy(&w[..end])
}

fn to_wide(s: &std::ffi::OsStr) -> Vec<u16> {
    s.encode_wide().chain(std::iter::once(0)).collect()
}

/// A ToolHelp snapshot handle, closed on drop.
struct Snapshot(HANDLE);

impl Snapshot {
    fn new(flags: u32, pid: u32, call: &'static str) -> Result<Snapshot> {
        // SAFETY: plain value arguments.
        let h = unsafe { CreateToolhelp32Snapshot(flags, pid) };
        if h == INVALID_HANDLE_VALUE {
            Err(os_error(call))
        } else {
            Ok(Snapshot(h))
        }
    }
}

impl Drop for Snapshot {
    fn drop(&mut self) {
        // SAFETY: the handle came from CreateToolhelp32Snapshot and is closed once.
        unsafe { CloseHandle(self.0) };
    }
}

/// Finds the pid of the single running process with this exe name (case-insensitive).
pub fn find_pid(exe_name: &str) -> Result<u32> {
    let snap = Snapshot::new(TH32CS_SNAPPROCESS, 0, "CreateToolhelp32Snapshot(processes)")?;
    // SAFETY: an all-zero PROCESSENTRY32W is valid; dwSize is set before use as the API requires.
    let mut entry: PROCESSENTRY32W = unsafe { zeroed() };
    entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;

    let mut pids = Vec::new();
    // SAFETY: snap.0 is a valid snapshot and entry is a properly sized, writable struct.
    let mut ok = unsafe { Process32FirstW(snap.0, &mut entry) };
    while ok != 0 {
        if wide_to_string(&entry.szExeFile).eq_ignore_ascii_case(exe_name) {
            pids.push(entry.th32ProcessID);
        }
        // SAFETY: as above.
        ok = unsafe { Process32NextW(snap.0, &mut entry) };
    }

    match pids.len() {
        0 => Err(MemError::ProcessNotFound(exe_name.to_string())),
        1 => Ok(pids[0]),
        _ => Err(MemError::MultipleProcesses {
            name: exe_name.to_string(),
            pids,
        }),
    }
}

/// Like [`find_pid`], but when several processes share the name (a mod loader such as BepInEx can
/// leave a second `fm.exe`) picks the one that has `module` loaded. Still an error when none or
/// more than one of them has it.
pub fn find_pid_with_module(exe_name: &str, module: &str) -> Result<u32> {
    let pids = match find_pid(exe_name) {
        Err(MemError::MultipleProcesses { pids, .. }) => pids,
        other => return other,
    };
    let with_module: Vec<u32> = pids
        .iter()
        .copied()
        .filter(|&pid| {
            WinProcess::open(pid)
                .and_then(|p| p.modules())
                .map(|mods| mods.iter().any(|m| m.name.eq_ignore_ascii_case(module)))
                .unwrap_or(false)
        })
        .collect();
    match with_module.len() {
        1 => Ok(with_module[0]),
        _ => Err(MemError::MultipleProcesses {
            name: exe_name.to_string(),
            pids: if with_module.is_empty() { pids } else { with_module },
        }),
    }
}

/// An open, read-only handle to another process.
pub struct WinProcess {
    handle: HANDLE,
    pid: u32,
}

// SAFETY: a process handle is just a kernel object reference; the calls used on it
// (ReadProcessMemory, VirtualQueryEx) are safe to make from any thread.
unsafe impl Send for WinProcess {}
unsafe impl Sync for WinProcess {}

impl WinProcess {
    /// Finds `exe_name` and opens it; with several of that name, the one that has `module` loaded.
    pub fn attach(exe_name: &str, module: &str) -> Result<WinProcess> {
        WinProcess::open(find_pid_with_module(exe_name, module)?)
    }

    /// Opens a process with read and query rights only.
    pub fn open(pid: u32) -> Result<WinProcess> {
        // SAFETY: plain value arguments. Only VM_READ and QUERY_INFORMATION are requested.
        let handle = unsafe { OpenProcess(PROCESS_VM_READ | PROCESS_QUERY_INFORMATION, 0, pid) };
        if handle.is_null() {
            // SAFETY: no preconditions.
            let code = unsafe { GetLastError() };
            return Err(if code == ERROR_ACCESS_DENIED {
                MemError::AccessDenied
            } else {
                MemError::Os {
                    call: "OpenProcess",
                    code,
                }
            });
        }
        Ok(WinProcess { handle, pid })
    }

    pub fn pid(&self) -> u32 {
        self.pid
    }
}

impl Drop for WinProcess {
    fn drop(&mut self) {
        // SAFETY: the handle came from OpenProcess and is closed once.
        unsafe { CloseHandle(self.handle) };
    }
}

impl ProcessMemory for WinProcess {
    fn read(&self, addr: u64, buf: &mut [u8]) -> Result<()> {
        let len = buf.len();
        if len == 0 {
            return Ok(());
        }
        let mut got = 0usize;
        // SAFETY: buf is a valid writable buffer of `len` bytes in our own process. `addr` is an
        // address in the *target*; the OS validates it and returns failure if it is not readable.
        let ok = unsafe {
            ReadProcessMemory(
                self.handle,
                addr as usize as *const c_void,
                buf.as_mut_ptr() as *mut c_void,
                len,
                &mut got,
            )
        };
        if ok == 0 {
            return Err(if got == 0 {
                MemError::ReadFailed { addr, len }
            } else {
                MemError::PartialRead { addr, len, got }
            });
        }
        if got != len {
            return Err(MemError::PartialRead { addr, len, got });
        }
        Ok(())
    }

    fn regions(&self) -> Result<Vec<Region>> {
        const READABLE: u32 = PAGE_READONLY
            | PAGE_READWRITE
            | PAGE_WRITECOPY
            | PAGE_EXECUTE_READ
            | PAGE_EXECUTE_READWRITE
            | PAGE_EXECUTE_WRITECOPY;
        const WRITABLE: u32 =
            PAGE_READWRITE | PAGE_WRITECOPY | PAGE_EXECUTE_READWRITE | PAGE_EXECUTE_WRITECOPY;

        let mut out = Vec::new();
        let mut addr: u64 = 0;
        while addr <= USER_SPACE_END {
            // SAFETY: an all-zero MEMORY_BASIC_INFORMATION is valid.
            let mut mbi: MEMORY_BASIC_INFORMATION = unsafe { zeroed() };
            // SAFETY: mbi is writable and its size is passed; the OS validates the address.
            let n = unsafe {
                VirtualQueryEx(
                    self.handle,
                    addr as usize as *const c_void,
                    &mut mbi,
                    size_of::<MEMORY_BASIC_INFORMATION>(),
                )
            };
            if n == 0 {
                break; // past the last region (or the process is gone)
            }
            let base = mbi.BaseAddress as usize as u64;
            let size = mbi.RegionSize as u64;
            out.push(Region {
                base,
                size,
                committed: mbi.State == MEM_COMMIT,
                private: mbi.Type == MEM_PRIVATE,
                readable: mbi.Protect & READABLE != 0,
                writable: mbi.Protect & WRITABLE != 0,
                guard: mbi.Protect & PAGE_GUARD != 0,
            });
            match base.checked_add(size) {
                Some(next) if next > addr => addr = next,
                _ => break,
            }
        }
        Ok(out)
    }

    fn modules(&self) -> Result<Vec<Module>> {
        // The module snapshot can fail with ERROR_BAD_LENGTH while the target is loading dlls.
        let mut attempts = 0;
        let snap = loop {
            match Snapshot::new(
                TH32CS_SNAPMODULE | TH32CS_SNAPMODULE32,
                self.pid,
                "CreateToolhelp32Snapshot(modules)",
            ) {
                Ok(s) => break s,
                Err(MemError::Os { code, .. }) if code == ERROR_BAD_LENGTH && attempts < 5 => {
                    attempts += 1;
                }
                Err(e) => return Err(e),
            }
        };

        // SAFETY: an all-zero MODULEENTRY32W is valid; dwSize is set before use.
        let mut entry: MODULEENTRY32W = unsafe { zeroed() };
        entry.dwSize = size_of::<MODULEENTRY32W>() as u32;

        let mut out = Vec::new();
        // SAFETY: snap.0 is a valid snapshot and entry is a properly sized, writable struct.
        let mut ok = unsafe { Module32FirstW(snap.0, &mut entry) };
        while ok != 0 {
            out.push(Module {
                name: wide_to_string(&entry.szModule),
                path: PathBuf::from(wide_to_string(&entry.szExePath)),
                base: entry.modBaseAddr as usize as u64,
                size: u64::from(entry.modBaseSize),
            });
            // SAFETY: as above.
            ok = unsafe { Module32NextW(snap.0, &mut entry) };
        }
        Ok(out)
    }
}

/// Reads the file version of a dll or exe on disk (not from the game's memory) as `"a.b.c.d"`.
pub fn file_version(path: &Path) -> Result<String> {
    let wide = to_wide(path.as_os_str());

    // SAFETY: wide is a nul-terminated UTF-16 path; the handle out-parameter may be null.
    let size = unsafe { GetFileVersionInfoSizeW(wide.as_ptr(), null_mut()) };
    if size == 0 {
        return Err(os_error("GetFileVersionInfoSizeW"));
    }
    let mut data = vec![0u8; size as usize];
    // SAFETY: data holds `size` writable bytes.
    let ok = unsafe { GetFileVersionInfoW(wide.as_ptr(), 0, size, data.as_mut_ptr() as *mut c_void) };
    if ok == 0 {
        return Err(os_error("GetFileVersionInfoW"));
    }

    let root: Vec<u16> = "\\\0".encode_utf16().collect();
    let mut ptr: *mut c_void = null_mut();
    let mut len = 0u32;
    // SAFETY: data is a version block filled above; ptr and len are valid out-parameters.
    let ok = unsafe { VerQueryValueW(data.as_ptr() as *const c_void, root.as_ptr(), &mut ptr, &mut len) };
    if ok == 0 || ptr.is_null() || (len as usize) < size_of::<VS_FIXEDFILEINFO>() {
        return Err(os_error("VerQueryValueW"));
    }
    // SAFETY: ptr points inside `data` at a VS_FIXEDFILEINFO of at least `len` bytes; the
    // read is unaligned-safe.
    let info = unsafe { std::ptr::read_unaligned(ptr as *const VS_FIXEDFILEINFO) };
    if info.dwSignature != 0xFEEF_04BD {
        return Err(MemError::Os {
            call: "VerQueryValueW (bad signature)",
            code: 0,
        });
    }
    Ok(format!(
        "{}.{}.{}.{}",
        info.dwFileVersionMS >> 16,
        info.dwFileVersionMS & 0xFFFF,
        info.dwFileVersionLS >> 16,
        info.dwFileVersionLS & 0xFFFF
    ))
}
