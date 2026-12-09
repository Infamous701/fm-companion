//! Embeds every `layouts/*.json` of the repository in the crate, so the app needs no layouts
//! folder at run time (`LayoutSet::builtin`). A layout added, removed or edited rebuilds the crate.

use std::path::PathBuf;

fn main() {
    let dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../layouts");
    assert!(dir.is_dir(), "cannot find the layouts folder {}", dir.display());
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json")))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no layout files in {}", dir.display());
    let mut out = String::from("&[\n");
    for f in &files {
        println!("cargo:rerun-if-changed={}", f.display());
        let name = f.file_name().unwrap().to_string_lossy();
        out.push_str(&format!("    ({name:?}, include_str!({:?})),\n", f.display().to_string()));
    }
    out.push_str("]\n");
    let dest = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("builtin_layouts.rs");
    std::fs::write(dest, out).unwrap();
}
