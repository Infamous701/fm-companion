//! Prints what the window receives for the development database (`fm-companion.db` in the
//! repository root, or `FM_DB`). Ignored by default: it needs that file.
//!
//!     cargo test -p fm-app --test real_db -- --ignored --nocapture

use std::path::PathBuf;

use fm_app_lib::{app_summary, find_db, DB_FILE};
use fm_store::Store;

#[test]
#[ignore = "needs the development database"]
fn summary_of_the_real_database() {
    let cwd = std::env::current_dir().unwrap();
    // The same lookup the app does at start-up, from the crate folder (two levels below the root).
    let path = find_db(std::env::var("FM_DB").ok().as_deref(), &cwd, &PathBuf::from("no-such-folder"));
    println!("found: {} (looked for {DB_FILE} upwards from {})", path.display(), cwd.display());
    assert!(path.is_file(), "no database found; run fm-cli scan first");

    let store = Store::open(&path).unwrap();
    let s = app_summary(&store, &path, &path.with_file_name("app.log")).unwrap();
    println!("{}", serde_json::to_string_pretty(&s).unwrap());
    assert!(s.summary.players > 0);
}
