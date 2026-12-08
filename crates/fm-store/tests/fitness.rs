//! Player condition and match sharpness (schema version 36): written with every scan as the game stores them (0-10000),
//! not read by the app yet.

mod common;

use common::{count, sample};
use fm_store::Store;

#[test]
fn condition_and_sharpness_are_stored_and_refilled() {
    let mut data = sample();
    let pl = data.people.iter_mut().find(|p| p.uid == 1).unwrap().player.as_mut().unwrap();
    (pl.condition, pl.match_sharpness) = (Some(8720), Some(6394));
    let mut s = Store::open_in_memory().unwrap();
    s.write_scan(&data).unwrap();
    assert_eq!(count(&s, "SELECT condition FROM player WHERE person_uid = 1"), 8720);
    assert_eq!(count(&s, "SELECT match_sharpness FROM player WHERE person_uid = 1"), 6394);
    assert_eq!(count(&s, "SELECT COUNT(*) FROM player WHERE person_uid = 2 AND condition IS NULL"), 1);

    // the next scan replaces them
    let pl = data.people.iter_mut().find(|p| p.uid == 1).unwrap().player.as_mut().unwrap();
    (pl.condition, pl.match_sharpness) = (Some(10000), Some(7100));
    s.write_scan(&data).unwrap();
    assert_eq!(count(&s, "SELECT condition FROM player WHERE person_uid = 1"), 10000);
    assert_eq!(count(&s, "SELECT match_sharpness FROM player WHERE person_uid = 1"), 7100);
}
