//! Runs the real Windows code against this test's own process, so no game is needed.
//! Read-only: it only reads memory that this process owns.
#![cfg(windows)]

use fm_memory::{file_version, find_pid, MemError, ProcessMemory, WinProcess};

fn own() -> WinProcess {
    WinProcess::open(std::process::id()).expect("open own process")
}

#[test]
fn reads_a_heap_buffer_by_address() {
    let proc = own();
    let data: Vec<u8> = (0..=255u8).collect();
    let addr = data.as_ptr() as u64;

    assert_eq!(proc.read_vec(addr, 256).unwrap(), data);
    assert_eq!(proc.read_u8(addr + 7).unwrap(), 7);
    assert_eq!(proc.read_u32(addr).unwrap(), 0x0302_0100);
    assert_eq!(proc.read_u64(addr + 1).unwrap(), 0x0807_0605_0403_0201);
}

#[test]
fn reading_bad_addresses_returns_errors() {
    let proc = own();
    assert!(proc.read_u8(0).is_err());
    assert!(proc.read_u64(0x10).is_err());
    assert!(proc.read_vec(u64::MAX - 4, 8).is_err());
    // Kernel-space address: must fail cleanly, not crash.
    assert!(proc.read_u8(0xFFFF_8000_0000_0000).is_err());
}

#[test]
fn a_read_running_off_a_region_is_an_error_not_a_short_read() {
    let proc = own();
    let regions = proc.regions().unwrap();
    // Find a readable region directly followed by an unmapped gap.
    let r = regions
        .iter()
        .find(|r| {
            r.committed
                && r.readable
                && !r.guard
                && !regions.iter().any(|o| o.base == r.end() && o.committed && o.readable && !o.guard)
        })
        .expect("a readable region ending at an unreadable one");
    let err = proc.read_vec(r.end() - 4, 16).unwrap_err();
    assert!(
        matches!(err, MemError::PartialRead { .. } | MemError::ReadFailed { .. }),
        "{err}"
    );
}

#[test]
fn regions_describe_our_own_buffer() {
    let proc = own();
    let data = vec![0x5Au8; 4096];
    let addr = data.as_ptr() as u64;
    let regions = proc.regions().unwrap();
    assert!(regions.len() > 10);
    let r = regions.iter().find(|r| r.contains(addr)).expect("region containing our buffer");
    assert!(r.committed && r.readable && r.writable && !r.guard);
    assert!(r.private, "heap memory is private");
    assert!(r.is_game_data());
    // Regions are in ascending, non-overlapping order.
    assert!(regions.windows(2).all(|w| w[0].end() <= w[1].base));
}

#[test]
fn modules_include_the_test_exe_and_kernel32() {
    let proc = own();
    let mods = proc.modules().unwrap();
    let exe = std::env::current_exe().unwrap();
    let exe_name = exe.file_name().unwrap().to_string_lossy().to_string();
    let m = mods
        .iter()
        .find(|m| m.name.eq_ignore_ascii_case(&exe_name))
        .unwrap_or_else(|| panic!("{exe_name} not in module list"));
    assert!(m.base != 0 && m.size != 0);
    // The "MZ" header of the exe image is readable at its base.
    assert_eq!(proc.read_vec(m.base, 2).unwrap(), b"MZ");
    assert!(mods.iter().any(|m| m.name.eq_ignore_ascii_case("kernel32.dll")));
}

#[test]
fn finds_our_own_pid_by_name_and_rejects_unknown_names() {
    let exe = std::env::current_exe().unwrap();
    let name = exe.file_name().unwrap().to_string_lossy().to_string();
    assert_eq!(find_pid(&name).unwrap(), std::process::id());
    assert_eq!(find_pid(&name.to_uppercase()).unwrap(), std::process::id());
    assert!(matches!(
        find_pid("definitely-not-running-12345.exe"),
        Err(MemError::ProcessNotFound(_))
    ));
}

#[test]
fn opening_a_nonexistent_pid_fails() {
    assert!(WinProcess::open(0xFFFF_FFF0).is_err());
}

#[test]
fn file_version_of_kernel32() {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let path = std::path::Path::new(&root).join("System32").join("kernel32.dll");
    let v = file_version(&path).unwrap();
    let parts: Vec<&str> = v.split('.').collect();
    assert_eq!(parts.len(), 4, "{v}");
    assert!(parts.iter().all(|p| p.parse::<u32>().is_ok()), "{v}");
    assert!(file_version(std::path::Path::new(r"C:\no\such\file.dll")).is_err());
}
