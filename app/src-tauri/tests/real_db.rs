//! Prints what the window receives for the development database (`fm-companion.db` in the
//! repository root, or `FM_DB`). Ignored by default: it needs that file.
//!
//!     cargo test -p fm-app --test real_db -- --ignored --nocapture

use std::path::PathBuf;

use fm_app_lib::{app_summary, find_db, find_layouts, layout_status, DB_FILE};
use fm_store::Store;

#[test]
#[ignore = "needs the development database"]
fn what_the_verify_screen_receives() {
    let cwd = std::env::current_dir().unwrap();
    let path = find_db(std::env::var("FM_DB").ok().as_deref(), &cwd, &PathBuf::from("no-such-folder"));
    let store = Store::open(&path).unwrap();

    let by_name = store.search_people("Sharman", 5).unwrap();
    println!("search 'Sharman': {:?}", by_name.iter().map(|h| (h.uid, &h.name, &h.kind, h.age, &h.club)).collect::<Vec<_>>());
    let by_id = store.search_people("85139014", 5).unwrap();
    println!("search '85139014': {:?}", by_id.iter().map(|h| (h.uid, &h.name, &h.club, h.ca)).collect::<Vec<_>>());
    assert_eq!(by_name[0].uid, 28123158);
    assert_eq!(by_id[0].name, "Kylian Mbappé");

    let p = store.player_profile(85139014).unwrap().unwrap();
    println!(
        "player: {} age {:?} {:?} wage {:?} expires {:?} value {:?} attributes {} positions(10+) {:?} personality {:?}",
        p.person.name,
        p.person.age,
        p.person.contract.as_ref().map(|c| (&c.club, &c.division)),
        p.person.contract.as_ref().and_then(|c| c.wage),
        p.person.contract.as_ref().and_then(|c| c.expires.clone()),
        p.value,
        p.attributes.len(),
        p.positions.iter().filter(|x| x.value >= 10).map(|x| (&x.name, x.value)).collect::<Vec<_>>(),
        p.person.personality.iter().map(|x| x.value).collect::<Vec<_>>(),
    );
    let s = store.staff_profile(28123158).unwrap().unwrap();
    println!("staff: {} age {:?} attributes {} preferred job {:?}", s.person.name, s.person.age, s.attributes.len(), s.preferred_job);
    assert_eq!((p.attributes.len(), s.attributes.len()), (54, 49));

    let layouts = find_layouts(None, &cwd);
    let st = layout_status(&store, layouts.as_deref()).unwrap();
    println!("layout {:?} in {:?}: {} unverified, problem {:?}", st.layout_id, st.layouts_dir, st.unverified.len(), st.problem);
    assert!(st.problem.is_none() && !st.unverified.is_empty());
}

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
