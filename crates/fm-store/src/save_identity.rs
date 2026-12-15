//! World-fingerprint save identity matching and transactional save merging.
//!
//! Football Manager has no random career GUID in its singleton memory objects, so saves are keyed by
//! `(save_name, cloud)`. When a user renames a save, uses "Save As", or moves a save between Cloud and Local,
//! FM Companion records a new `save` row. To avoid "missing shortlists/notes" surprises without breaking
//! intentional Save As forks, every scan refreshes a compact PA fingerprint of active young players & regens on
//! `save.fingerprint`. If a new save matches an older save's fingerprint (>= 95% exact PA match), the UI offers
//! a one-click banner to continue the old save or keep them separate.

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;

use crate::{Result, StoreError};

/// Maximum number of non-regen youngsters sampled for a save's world fingerprint.
const MAX_YOUNGSTERS: i64 = 48;
/// Maximum number of generated/regen players sampled for a save's world fingerprint.
const MAX_REGENS: i64 = 16;
/// Minimum overlapping UIDs required for a fingerprint comparison on full-size saves.
const MIN_OVERLAP_REAL: usize = 20;
/// Hard floor for small synthetic databases in tests.
const MIN_OVERLAP_FLOOR: usize = 8;
/// Minimum exact PA match percentage (95%) to consider two saves the same career world.
const MATCH_PERCENT: usize = 95;
/// Threshold above which FM assigns generated/regen person UIDs.
const REGEN_UID_MIN: i64 = 2_000_000_000;

/// A detected likely-renamed save: the currently active save matches an older save's PA world fingerprint.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SaveRenameMatch {
    pub current_save_id: i64,
    pub current_name: Option<String>,
    pub current_cloud: Option<bool>,
    pub matched_save_id: i64,
    pub matched_name: Option<String>,
    pub matched_cloud: Option<bool>,
    pub matched_manager: String,
    pub matched_last_date: Option<String>,
    pub matched_scans: i64,
    pub matched_shortlists: i64,
    pub matched_notes: i64,
    pub overlap: usize,
    pub exact: usize,
}

/// Summary of one career save in the database, for the Database screen's Saves card & manual merge.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
pub struct SaveOverview {
    pub save_id: i64,
    pub save_name: Option<String>,
    pub cloud: Option<bool>,
    pub manager_name: String,
    pub scan_count: i64,
    pub last_game_date: Option<String>,
    pub last_scanned_at: Option<String>,
    pub shortlist_entries: i64,
    pub notes_count: i64,
    pub is_current: bool,
}

/// Computes a compact `[[person_uid, pa], ...]` world fingerprint from the current `person`/`player` tables
/// and stores it on `save.fingerprint`. Leaves any existing fingerprint intact if no eligible players exist.
pub(crate) fn refresh_save_fingerprint(tx: &Transaction, save_id: i64, game_date: Option<&str>) -> Result<()> {
    let mut sample: Vec<(i64, i64)> = Vec::with_capacity((MAX_YOUNGSTERS + MAX_REGENS) as usize);

    // 1. Active non-regen youngsters (age ~16..=20, PA 115..=180 — overwhelmingly negative-PA random rolls in FM).
    if let Some(gd) = game_date.filter(|d| d.len() >= 10) {
        if let Ok(year) = gd[..4].parse::<i32>() {
            let min_birth = format!("{:04}-01-01", year - 21);
            let max_birth = format!("{:04}-12-31", year - 15);
            let mut stmt = tx.prepare(
                "SELECT p.person_uid, pl.potential_ability
                   FROM person p
                   JOIN player pl ON pl.person_uid = p.person_uid
                  WHERE p.kind = 'player'
                    AND p.person_uid < ?1
                    AND pl.potential_ability BETWEEN 115 AND 180
                    AND p.birth_date BETWEEN ?2 AND ?3
                  ORDER BY p.person_uid
                  LIMIT ?4",
            )?;
            let rows = stmt.query_map(params![REGEN_UID_MIN, min_birth, max_birth, MAX_YOUNGSTERS], |r| {
                Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
            })?;
            for row in rows {
                sample.push(row?);
            }
        }
    }

    // 2. Active generated/regen players (100% unique to this career once youth intakes occur).
    {
        let mut stmt = tx.prepare(
            "SELECT p.person_uid, pl.potential_ability
               FROM person p
               JOIN player pl ON pl.person_uid = p.person_uid
              WHERE p.kind = 'player'
                AND p.person_uid >= ?1
                AND pl.potential_ability > 0
              ORDER BY p.person_uid
              LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![REGEN_UID_MIN, MAX_REGENS], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })?;
        for row in rows {
            sample.push(row?);
        }
    }

    // Fallback when game_date is absent or the database is tiny (e.g. unit-test fixtures).
    if sample.len() < MIN_OVERLAP_FLOOR {
        sample.clear();
        let mut stmt = tx.prepare(
            "SELECT p.person_uid, pl.potential_ability
               FROM person p
               JOIN player pl ON pl.person_uid = p.person_uid
              WHERE p.kind = 'player'
                AND pl.potential_ability BETWEEN 115 AND 180
              ORDER BY p.person_uid
              LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![MAX_YOUNGSTERS + MAX_REGENS], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })?;
        for row in rows {
            sample.push(row?);
        }
    }

    if sample.is_empty() {
        return Ok(());
    }

    let json = serde_json::to_string(&sample).map_err(|e| StoreError::Invalid(e.to_string()))?;
    tx.execute("UPDATE save SET fingerprint = ?1 WHERE save_id = ?2", params![json, save_id])?;
    Ok(())
}

/// Populates `save.fingerprint` for the latest scanned save ONLY if that latest save does not have one yet
/// (e.g. after upgrading to v38). Older saves are never touched because `player` only holds the latest scan's world.
pub(crate) fn backfill_latest_fingerprint(conn: &mut Connection) -> Result<()> {
    let latest: Option<(i64, Option<String>, bool)> = conn
        .query_row(
            "SELECT sv.save_id, sc.game_date, sv.fingerprint IS NULL
               FROM scan sc
               JOIN save sv ON sv.save_id = sc.save_id
              WHERE sc.status = 'complete'
              ORDER BY sc.scan_id DESC
              LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    if let Some((save_id, game_date, needs_fp)) = latest {
        if needs_fp {
            let tx = conn.transaction()?;
            refresh_save_fingerprint(&tx, save_id, game_date.as_deref())?;
            tx.commit()?;
        }
    }
    Ok(())
}

/// Evaluates how well a stored fingerprint matches the current `player` table (`person_uid -> pa`).
/// Returns `Some((exact, overlap))` if it meets both the overlap floor and >= 95% exact PA match threshold.
pub(crate) fn match_fingerprint(current: &HashMap<i64, i64>, stored: &[(i64, i64)]) -> Option<(usize, usize)> {
    let min_overlap = if stored.len() >= MIN_OVERLAP_REAL {
        MIN_OVERLAP_REAL
    } else if stored.len() >= MIN_OVERLAP_FLOOR {
        stored.len()
    } else {
        return None;
    };

    let mut overlap = 0usize;
    let mut exact = 0usize;
    for &(uid, pa) in stored {
        if let Some(&cur_pa) = current.get(&uid) {
            overlap += 1;
            if cur_pa == pa {
                exact += 1;
            }
        }
    }

    if overlap >= min_overlap && exact * 100 >= overlap * MATCH_PERCENT {
        Some((exact, overlap))
    } else {
        None
    }
}

/// Checks whether the latest scan's save matches an older, non-dismissed save's PA world fingerprint.
pub(crate) fn detect_rename_match(conn: &Connection) -> Result<Option<SaveRenameMatch>> {
    let latest: Option<(i64, Option<String>, Option<i64>)> = conn
        .query_row(
            "SELECT sv.save_id, sv.save_name, sv.cloud
               FROM scan sc
               JOIN save sv ON sv.save_id = sc.save_id
              WHERE sc.status = 'complete'
              ORDER BY sc.scan_id DESC
              LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;

    let Some((current_save_id, current_name, current_cloud_raw)) = latest else {
        return Ok(None);
    };
    let current_cloud = current_cloud_raw.map(|c| c != 0);

    // Fetch candidate older saves that have a stored fingerprint and are not dismissed.
    let mut stmt = conn.prepare(
        "SELECT sv.save_id, sv.save_name, sv.cloud, sv.manager_name, sv.fingerprint,
                (SELECT COUNT(*) FROM scan sc WHERE sc.save_id = sv.save_id AND sc.status = 'complete'),
                (SELECT MAX(sc.game_date) FROM scan sc WHERE sc.save_id = sv.save_id AND sc.status = 'complete'),
                (SELECT COUNT(*) FROM shortlist_entry se
                   JOIN shortlist_list sl ON sl.list_id = se.list_id
                  WHERE sl.save_id = sv.save_id),
                (SELECT COUNT(*) FROM person_note pn WHERE pn.save_id = sv.save_id)
           FROM save sv
          WHERE sv.save_id <> ?1
            AND sv.fingerprint IS NOT NULL
            AND NOT EXISTS (
                SELECT 1 FROM save_dismissed_match d
                 WHERE (d.save_id = ?1 AND d.other_save_id = sv.save_id)
                    OR (d.save_id = sv.save_id AND d.other_save_id = ?1)
            )
          ORDER BY sv.save_id ASC",
    )?;

    struct Candidate {
        save_id: i64,
        save_name: Option<String>,
        cloud: Option<bool>,
        manager_name: String,
        fingerprint: Vec<(i64, i64)>,
        scans: i64,
        last_date: Option<String>,
        shortlists: i64,
        notes: i64,
    }

    let mut candidates = Vec::new();
    let rows = stmt.query_map(params![current_save_id], |r| {
        Ok((
            r.get::<_, i64>(0)?,
            r.get::<_, Option<String>>(1)?,
            r.get::<_, Option<i64>>(2)?,
            r.get::<_, String>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, i64>(5)?,
            r.get::<_, Option<String>>(6)?,
            r.get::<_, i64>(7)?,
            r.get::<_, i64>(8)?,
        ))
    })?;
    for row in rows {
        let (save_id, save_name, cloud_raw, manager_name, fp_json, scans, last_date, shortlists, notes) = row?;
        if let Ok(fingerprint) = serde_json::from_str::<Vec<(i64, i64)>>(&fp_json) {
            candidates.push(Candidate {
                save_id,
                save_name,
                cloud: cloud_raw.map(|c| c != 0),
                manager_name,
                fingerprint,
                scans,
                last_date,
                shortlists,
                notes,
            });
        }
    }

    if candidates.is_empty() {
        return Ok(None);
    }

    // Look up PAs only for the union of candidate UIDs (fast primary-key lookups).
    let mut current_pa: HashMap<i64, i64> = HashMap::new();
    let mut lookup = conn.prepare("SELECT potential_ability FROM player WHERE person_uid = ?1")?;
    for c in &candidates {
        for &(uid, _) in &c.fingerprint {
            if let std::collections::hash_map::Entry::Vacant(e) = current_pa.entry(uid) {
                if let Some(pa) = lookup.query_row(params![uid], |r| r.get::<_, Option<i64>>(0)).optional()?.flatten() {
                    e.insert(pa);
                }
            }
        }
    }

    // Pick the strongest matching candidate (prefer highest exact count, then most shortlists/notes/scans).
    let mut best: Option<(Candidate, usize, usize)> = None;
    for c in candidates {
        if let Some((exact, overlap)) = match_fingerprint(&current_pa, &c.fingerprint) {
            let better = match &best {
                None => true,
                Some((prev, prev_exact, _)) => {
                    (exact, c.shortlists + c.notes, c.scans) > (*prev_exact, prev.shortlists + prev.notes, prev.scans)
                }
            };
            if better {
                best = Some((c, exact, overlap));
            }
        }
    }

    Ok(best.map(|(c, exact, overlap)| SaveRenameMatch {
        current_save_id,
        current_name,
        current_cloud,
        matched_save_id: c.save_id,
        matched_name: c.save_name,
        matched_cloud: c.cloud,
        matched_manager: c.manager_name,
        matched_last_date: c.last_date,
        matched_scans: c.scans,
        matched_shortlists: c.shortlists,
        matched_notes: c.notes,
        overlap,
        exact,
    }))
}

/// Lists every save in the database, newest scanned first, with scan/shortlist/note counts.
pub(crate) fn list_saves(conn: &Connection) -> Result<Vec<SaveOverview>> {
    let current_id: Option<i64> = conn
        .query_row(
            "SELECT save_id FROM scan WHERE status = 'complete' ORDER BY scan_id DESC LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?;

    let mut stmt = conn.prepare(
        "SELECT sv.save_id, sv.save_name, sv.cloud, sv.manager_name,
                (SELECT COUNT(*) FROM scan sc WHERE sc.save_id = sv.save_id AND sc.status = 'complete') AS scan_count,
                (SELECT MAX(sc.game_date) FROM scan sc WHERE sc.save_id = sv.save_id AND sc.status = 'complete') AS last_game_date,
                (SELECT MAX(sc.scanned_at) FROM scan sc WHERE sc.save_id = sv.save_id AND sc.status = 'complete') AS last_scanned_at,
                (SELECT COUNT(*) FROM shortlist_entry se
                   JOIN shortlist_list sl ON sl.list_id = se.list_id
                  WHERE sl.save_id = sv.save_id) AS shortlist_entries,
                (SELECT COUNT(*) FROM person_note pn WHERE pn.save_id = sv.save_id) AS notes_count
           FROM save sv
          ORDER BY COALESCE((SELECT MAX(sc.scan_id) FROM scan sc WHERE sc.save_id = sv.save_id), 0) DESC, sv.save_id DESC",
    )?;

    let rows = stmt.query_map([], |r| {
        let save_id: i64 = r.get(0)?;
        let cloud_raw: Option<i64> = r.get(2)?;
        Ok(SaveOverview {
            save_id,
            save_name: r.get(1)?,
            cloud: cloud_raw.map(|c| c != 0),
            manager_name: r.get(3)?,
            scan_count: r.get(4)?,
            last_game_date: r.get(5)?,
            last_scanned_at: r.get(6)?,
            shortlist_entries: r.get(7)?,
            notes_count: r.get(8)?,
            is_current: current_id == Some(save_id),
        })
    })?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r?);
    }
    Ok(out)
}

/// Records that the user chose to keep two saves separate so the rename banner won't reappear for them.
pub(crate) fn dismiss_save_match(conn: &Connection, save_id: i64, other_save_id: i64) -> Result<()> {
    if save_id == other_save_id {
        return Ok(());
    }
    conn.execute(
        "INSERT OR IGNORE INTO save_dismissed_match (save_id, other_save_id) VALUES (?1, ?2)",
        params![save_id, other_save_id],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO save_dismissed_match (save_id, other_save_id) VALUES (?1, ?2)",
        params![other_save_id, save_id],
    )?;
    Ok(())
}

/// Transactionally merges `from_save_id` (typically the newly-scanned renamed save) into `into_save_id`
/// (the existing career with the user's shortlists, notes, and history), updating `into_save_id`'s
/// `(save_name, cloud, manager_name, fingerprint)` to `from_save_id`'s identity and deleting `from_save_id`.
pub(crate) fn merge_saves(conn: &mut Connection, from_save_id: i64, into_save_id: i64) -> Result<()> {
    if from_save_id == into_save_id {
        return Err(StoreError::Invalid("cannot merge a save into itself".into()));
    }
    let tx = conn.transaction()?;

    let from_meta: Option<(Option<String>, Option<i64>, String, Option<String>)> = tx
        .query_row(
            "SELECT save_name, cloud, manager_name, fingerprint FROM save WHERE save_id = ?1",
            params![from_save_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?;
    let Some((from_name, from_cloud, from_manager, from_fp)) = from_meta else {
        return Err(StoreError::Invalid(format!("source save {from_save_id} not found")));
    };

    let into_exists: bool = tx
        .query_row("SELECT 1 FROM save WHERE save_id = ?1", params![into_save_id], |_| Ok(true))
        .optional()?
        .unwrap_or(false);
    if !into_exists {
        return Err(StoreError::Invalid(format!("target save {into_save_id} not found")));
    }

    // 1. Move scans (person_snapshot and attribute_snapshot hang off scan_id, so they follow automatically).
    tx.execute("UPDATE scan SET save_id = ?1 WHERE save_id = ?2", params![into_save_id, from_save_id])?;

    // 2. Merge shortlists: combine entries into same-named lists in `into`, otherwise re-parent the list.
    let from_lists: Vec<(i64, String)> = {
        let mut stmt = tx.prepare("SELECT list_id, name FROM shortlist_list WHERE save_id = ?1")?;
        let rows = stmt.query_map(params![from_save_id], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    for (from_list_id, name) in from_lists {
        let existing_into_list: Option<i64> = tx
            .query_row(
                "SELECT list_id FROM shortlist_list WHERE save_id = ?1 AND name = ?2 COLLATE NOCASE",
                params![into_save_id, name],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(target_list_id) = existing_into_list {
            tx.execute(
                "INSERT OR IGNORE INTO shortlist_entry (list_id, person_uid, added_at)
                 SELECT ?1, person_uid, added_at FROM shortlist_entry WHERE list_id = ?2",
                params![target_list_id, from_list_id],
            )?;
            tx.execute("DELETE FROM shortlist_list WHERE list_id = ?1", params![from_list_id])?;
        } else {
            tx.execute(
                "UPDATE shortlist_list SET is_default = 0, save_id = ?1 WHERE list_id = ?2",
                params![into_save_id, from_list_id],
            )?;
        }
    }

    // 3. Merge notes (preserve existing notes in `into`; bring over any new notes from `from`).
    tx.execute(
        "INSERT OR IGNORE INTO person_note (save_id, person_uid, note, updated_at)
         SELECT ?1, person_uid, note, updated_at FROM person_note WHERE save_id = ?2",
        params![into_save_id, from_save_id],
    )?;

    // 4. Move squad_tactic if `from` has one (it reflects the most recent scan).
    let has_from_tactic: bool = tx
        .query_row("SELECT 1 FROM squad_tactic WHERE save_id = ?1", params![from_save_id], |_| Ok(true))
        .optional()?
        .unwrap_or(false);
    if has_from_tactic {
        tx.execute("DELETE FROM squad_tactic WHERE save_id = ?1", params![into_save_id])?;
        tx.execute("UPDATE squad_tactic SET save_id = ?1 WHERE save_id = ?2", params![into_save_id, from_save_id])?;
    }

    // 5. Delete `from` so its unique (save_name, cloud) slot is freed, then assign its identity to `into`.
    tx.execute("DELETE FROM save WHERE save_id = ?1", params![from_save_id])?;
    tx.execute(
        "UPDATE save
            SET save_name = ?1,
                cloud = ?2,
                manager_name = ?3,
                fingerprint = COALESCE(?4, fingerprint)
          WHERE save_id = ?5",
        params![from_name, from_cloud, from_manager, from_fp, into_save_id],
    )?;

    tx.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Store;

    fn make_players(offset_pa: i64) -> Vec<(i64, i64)> {
        (1..=25).map(|i| (1000 + i, 125 + ((i * 3 + offset_pa) % 45))).collect()
    }

    #[test]
    fn match_fingerprint_requires_high_exact_pa_match() {
        let world_a = make_players(0);
        let current_same: HashMap<i64, i64> = world_a.iter().copied().collect();
        assert_eq!(match_fingerprint(&current_same, &world_a), Some((25, 25)));

        // Different career: completely different PA rolls
        let world_b = make_players(7);
        let current_other: HashMap<i64, i64> = world_b.iter().copied().collect();
        assert_eq!(match_fingerprint(&current_other, &world_a), None);

        // One single mismatch out of 25 (96%) still matches
        let mut almost_same = current_same.clone();
        almost_same.insert(1001, 199);
        assert_eq!(match_fingerprint(&almost_same, &world_a), Some((24, 25)));

        // Too few overlapping players (< 20) does not match
        let too_small: HashMap<i64, i64> = world_a.iter().take(15).copied().collect();
        assert_eq!(match_fingerprint(&too_small, &world_a), None);
    }

    #[test]
    fn detect_dismiss_and_merge_saves_end_to_end() {
        let mut store = Store::open_in_memory().unwrap();
        let fp_json = serde_json::to_string(&make_players(0)).unwrap();

        // Seed save 1 (old name) with a scan, shortlist entry, and note; and save 2 (renamed) with matching players.
        store
            .conn_mut()
            .execute_batch(&format!(
                "INSERT INTO save (save_id, manager_name, save_name, cloud, fingerprint)
                 VALUES (1, 'Boss', 'United S1', 0, '{fp_json}'),
                        (2, 'Boss', 'United S2', 1, '{fp_json}');
                 INSERT INTO scan (scan_id, save_id, game, game_version, layout_id, game_date, status)
                 VALUES (1, 1, 'FM27', '27.1', 'fm27-27.1', '2026-09-01', 'complete'),
                        (2, 2, 'FM27', '27.1', 'fm27-27.1', '2026-09-15', 'complete');
                 INSERT INTO shortlist_list (list_id, save_id, name, is_default)
                 VALUES (1, 1, 'Shortlist', 1), (2, 1, 'Strikers', 0), (3, 2, 'Shortlist', 1), (4, 2, 'Keepers', 0);
                 INSERT INTO shortlist_entry (list_id, person_uid) VALUES (1, 1001), (2, 1002), (3, 1003), (4, 1004);
                 INSERT INTO person_note (save_id, person_uid, note) VALUES (1, 1001, 'old note'), (2, 1005, 'new note');"
            ))
            .unwrap();

        for (uid, pa) in make_players(0) {
            store
                .conn_mut()
                .execute(
                    "INSERT INTO person (person_uid, kind, display_name) VALUES (?1, 'player', 'P')",
                    params![uid],
                )
                .unwrap();
            store
                .conn_mut()
                .execute(
                    "INSERT INTO player (person_uid, current_ability, potential_ability) VALUES (?1, ?2, ?3)",
                    params![uid, pa - 20, pa],
                )
                .unwrap();
        }

        // 1. Rename match should be detected: current save 2 matches save 1.
        let m = store.save_rename_match().unwrap().expect("expected rename match");
        assert_eq!(m.current_save_id, 2);
        assert_eq!(m.matched_save_id, 1);
        assert_eq!(m.matched_shortlists, 2);
        assert_eq!(m.matched_notes, 1);

        // 2. Dismissing hides the match.
        store.dismiss_save_match(2, 1).unwrap();
        assert!(store.save_rename_match().unwrap().is_none());

        // 3. Merging save 2 into save 1 moves everything cleanly and adopts 'United S2' (Cloud).
        store.merge_saves(2, 1).unwrap();
        let saves = store.list_saves().unwrap();
        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].save_id, 1);
        assert_eq!(saves[0].save_name.as_deref(), Some("United S2"));
        assert_eq!(saves[0].cloud, Some(true));
        assert_eq!(saves[0].scan_count, 2);
        assert_eq!(saves[0].shortlist_entries, 4);
        assert_eq!(saves[0].notes_count, 2);
        assert!(saves[0].is_current);
    }

    #[test]
    fn backfill_never_stamps_older_saves_with_latest_world() {
        let mut store = Store::open_in_memory().unwrap();
        store
            .conn_mut()
            .execute_batch(
                "INSERT INTO save (save_id, manager_name, save_name, cloud)
                 VALUES (1, 'Test G', 'Test G - PSG', 0),
                        (2, 'Boss', 'Manchester United', 0);
                 INSERT INTO scan (scan_id, save_id, game, game_version, layout_id, game_date, status)
                 VALUES (1, 1, 'FM27', '27.1', 'fm27-27.1', '2026-07-20', 'complete'),
                        (2, 2, 'FM27', '27.1', 'fm27-27.1', '2026-09-13', 'complete');",
            )
            .unwrap();
        for (uid, pa) in make_players(0) {
            store
                .conn_mut()
                .execute("INSERT INTO person (person_uid, kind, display_name) VALUES (?1, 'player', 'P')", params![uid])
                .unwrap();
            store
                .conn_mut()
                .execute("INSERT INTO player (person_uid, current_ability, potential_ability) VALUES (?1, ?2, ?3)", params![uid, pa - 20, pa])
                .unwrap();
        }

        // Calling backfill multiple times (as happens across app restarts) must ONLY fingerprint save 2, never save 1.
        backfill_latest_fingerprint(store.conn_mut()).unwrap();
        backfill_latest_fingerprint(store.conn_mut()).unwrap();

        let fp1: Option<String> = store
            .conn_mut()
            .query_row("SELECT fingerprint FROM save WHERE save_id = 1", [], |r| r.get(0))
            .unwrap();
        let fp2: Option<String> = store
            .conn_mut()
            .query_row("SELECT fingerprint FROM save WHERE save_id = 2", [], |r| r.get(0))
            .unwrap();
        assert!(fp1.is_none(), "older save must not receive the latest save's fingerprint");
        assert!(fp2.is_some(), "latest save should receive a fingerprint");
        assert!(store.save_rename_match().unwrap().is_none(), "unrelated older save must not trigger rename banner");
    }
}
