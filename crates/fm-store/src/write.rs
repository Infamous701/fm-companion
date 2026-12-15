use std::collections::HashMap;
use std::time::Instant;

use rusqlite::{params, Connection, OptionalExtension, Transaction};

use crate::data::{PersonKind, ScanData, ScanSummary, SEASON_DETAIL_COLUMNS, SEASON_DETAIL_LEN};
use crate::query::is_iso_date;
use crate::{Result, StoreError};

/// Current-state tables, children before parents (the order rows are deleted in).
const CURRENT_STATE: [&str; 20] = [
    "player_season_stats",
    "player_injury",
    "player_trait",
    "national_staff",
    "national_squad",
    "national_team",
    "player_role",
    "player_attribute",
    "player_position",
    "player",
    "staff_job_score",
    "staff_job_preference",
    "staff_attribute",
    "staff",
    "contract",
    "person",
    "team",
    "club",
    "competition",
    "nation",
];

/// Large per-player detail tables that are updated incrementally when re-scanning the same save
/// and <= 30% of players changed, avoiding 15M-row deletes + index rebuilds on massive databases.
const HEAVY_PLAYER_TABLES: [&str; 3] = ["player_role", "player_attribute", "player_position"];

fn fnv1a_init() -> u64 {
    0xcbf29ce484222325
}

fn fnv1a_bytes(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn hash_player_attrs(attr_ids: &[i64], attrs: &[u8], pos_keys: &[String], positions: &[u8]) -> i64 {
    let mut h = fnv1a_init();
    for (&id, &v) in attr_ids.iter().zip(attrs) {
        h = fnv1a_bytes(h, &id.to_le_bytes());
        h = fnv1a_bytes(h, &[v]);
    }
    h = fnv1a_bytes(h, &[0xff]);
    for (k, &r) in pos_keys.iter().zip(positions) {
        h = fnv1a_bytes(h, k.as_bytes());
        h = fnv1a_bytes(h, &[0, r]);
    }
    h as i64
}

#[allow(clippy::too_many_arguments)]
/// The version of the role scoring that `hash_player_roles` mixes in.
const ROLE_SCORES_VERSION: u8 = 2;

fn hash_player_roles(
    attrs_hash: i64,
    ca: u16,
    pa: u16,
    best_pos: Option<&str>,
    age_years: Option<f64>,
    prof: Option<i64>,
    amb: Option<i64>,
    club_uid: Option<u32>,
    team_type: Option<i64>,
    tf: f64,
    yf: f64,
    club_avg_ca: Option<f64>,
) -> i64 {
    let mut h = fnv1a_init();
    // bumped when the scoring itself changes, so the next scan rescores every player once
    // (2: forecasts below CA are scored, not skipped)
    h = fnv1a_bytes(h, &[ROLE_SCORES_VERSION]);
    h = fnv1a_bytes(h, &attrs_hash.to_le_bytes());
    h = fnv1a_bytes(h, &ca.to_le_bytes());
    h = fnv1a_bytes(h, &pa.to_le_bytes());
    h = fnv1a_bytes(h, best_pos.unwrap_or("").as_bytes());
    h = fnv1a_bytes(h, &[0]);
    let age_bucket: i64 = age_years.map(|a| (a * 100.0).round() as i64).unwrap_or(-1);
    h = fnv1a_bytes(h, &age_bucket.to_le_bytes());
    h = fnv1a_bytes(h, &prof.unwrap_or(-1).to_le_bytes());
    h = fnv1a_bytes(h, &amb.unwrap_or(-1).to_le_bytes());
    h = fnv1a_bytes(h, &club_uid.map(|c| c as i64).unwrap_or(-1).to_le_bytes());
    h = fnv1a_bytes(h, &team_type.unwrap_or(-1).to_le_bytes());
    h = fnv1a_bytes(h, &(tf.round() as i64).to_le_bytes());
    h = fnv1a_bytes(h, &(yf.round() as i64).to_le_bytes());
    let avg_bucket: i64 = club_avg_ca.map(|a| (a * 10.0).round() as i64).unwrap_or(-1);
    h = fnv1a_bytes(h, &avg_bucket.to_le_bytes());
    h as i64
}

/// The highest attribute value the game shows (attributes run 0-20; 0 is real, e.g. long throws). A higher value means
/// the scan read them on the wrong scale (the game's raw 0-100), so the scan is refused rather than stored.
pub const MAX_ATTRIBUTE: u8 = 20;

/// The first attribute above [`MAX_ATTRIBUTE`], as (index, value).
fn out_of_range(values: &[u8]) -> Option<(usize, u8)> {
    values.iter().copied().enumerate().find(|&(_, v)| v > MAX_ATTRIBUTE)
}

/// The values a history row tracks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Tracked {
    ca: u16,
    pa: u16,
    value: Option<u32>,
    club: Option<u32>,
}

fn check(data: &ScanData) -> Result<()> {
    let bad = |msg: String| Err(StoreError::Invalid(msg));
    if data.manager_name.trim().is_empty() {
        return bad("manager_name is empty".into());
    }
    for (list, keys) in [
        ("player_attribute_keys", &data.player_attribute_keys),
        ("position_keys", &data.position_keys),
        ("staff_attribute_keys", &data.staff_attribute_keys),
    ] {
        let mut seen = std::collections::HashSet::new();
        if let Some(dup) = keys.iter().find(|k| !seen.insert(k.as_str())) {
            return bad(format!("{list} lists '{dup}' twice"));
        }
    }
    for p in &data.people {
        let needs_player = matches!(p.kind, PersonKind::Player | PersonKind::PlayerStaff);
        if needs_player != p.player.is_some() {
            return bad(format!("person {} is {} but {} a player part", p.uid, p.kind.as_str(),
                if p.player.is_some() { "has" } else { "has no" }));
        }
        if (p.kind == PersonKind::Staff) != p.staff.is_some() {
            return bad(format!("person {} is {} but {} a staff part", p.uid, p.kind.as_str(),
                if p.staff.is_some() { "has" } else { "has no" }));
        }
        if let Some(pl) = &p.player {
            if pl.attributes.len() != data.player_attribute_keys.len() {
                return bad(format!("player {} has {} attributes, expected {}", p.uid, pl.attributes.len(),
                    data.player_attribute_keys.len()));
            }
            if let Some((i, v)) = out_of_range(&pl.attributes) {
                return bad(format!("player {}'s {} is {v}, outside 0-{MAX_ATTRIBUTE}: the attributes were read on the wrong scale",
                    p.uid, data.player_attribute_keys[i]));
            }
            if pl.positions.len() != data.position_keys.len() {
                return bad(format!("player {} has {} positions, expected {}", p.uid, pl.positions.len(),
                    data.position_keys.len()));
            }
        }
        if let Some(st) = &p.staff {
            if st.attributes.len() != data.staff_attribute_keys.len() {
                return bad(format!("staff {} has {} attributes, expected {}", p.uid, st.attributes.len(),
                    data.staff_attribute_keys.len()));
            }
            if let Some((i, v)) = out_of_range(&st.attributes) {
                return bad(format!("staff {}'s {} is {v}, outside 0-{MAX_ATTRIBUTE}: the attributes were read on the wrong scale",
                    p.uid, data.staff_attribute_keys[i]));
            }
        }
    }
    if !data.national_teams.is_empty() {
        let nations: std::collections::HashSet<u32> = data.nations.iter().map(|n| n.uid).collect();
        let people: std::collections::HashSet<u32> = data.people.iter().map(|p| p.uid).collect();
        for t in &data.national_teams {
            if !nations.contains(&t.nation_uid) {
                return bad(format!("a national team names nation {}, which the scan does not have", t.nation_uid));
            }
            let mut seen = std::collections::HashSet::new();
            if let Some(p) = t.squad.iter().find(|p| !people.contains(p) || !seen.insert(**p)) {
                return bad(format!("nation {}'s team type {} lists person {} who is not in the scan, or twice", t.nation_uid, t.team_type, p));
            }
            let mut jobs = std::collections::HashSet::new();
            if let Some(s) = t.staff.iter().find(|s| !people.contains(&s.person_uid) || !jobs.insert((s.person_uid, s.job_type))) {
                return bad(format!("nation {}'s team type {} gives person {} a job, who is not in the scan, or the same job twice", t.nation_uid, t.team_type, s.person_uid));
            }
        }
    }
    Ok(())
}

/// Page cache for the duration of a write (negative = KiB). A full save is around a gigabyte;
/// SQLite's default of 2 MB turns the load into random disk reads.
const WRITE_CACHE_KIB: i64 = 256 * 1024;

/// The id of each name, in order, adding names the table has not seen. Ids are never reused or
/// removed, so they stay stable across scans.
fn attribute_ids(tx: &Transaction, applies_to: &str, names: &[String]) -> Result<Vec<i64>> {
    let mut add = tx.prepare(
        "INSERT INTO attribute (applies_to, name) VALUES (?1, ?2) ON CONFLICT (applies_to, name) DO NOTHING",
    )?;
    let mut get = tx.prepare("SELECT attribute_id FROM attribute WHERE applies_to = ?1 AND name = ?2")?;
    let mut ids = Vec::with_capacity(names.len());
    for name in names {
        add.execute(params![applies_to, name])?;
        ids.push(get.query_row(params![applies_to, name], |r| r.get(0))?);
    }
    Ok(ids)
}

/// Current-state tables whose references come from the game's data (ids the scanner read), and so
/// are checked after the bulk load. The other references are made by this code (attribute ids, the
/// person a row was written for) and hold by construction.
const CHECKED_REFERENCES: [&str; 5] = ["club", "competition", "team", "person", "contract"];

pub(crate) fn write_scan(conn: &mut Connection, data: &ScanData) -> Result<ScanSummary> {
    check(data)?;
    let normal: i64 = conn.query_row("PRAGMA cache_size", [], |r| r.get(0))?;
    let foreign_keys: i64 = conn.query_row("PRAGMA foreign_keys", [], |r| r.get(0))?;
    conn.pragma_update(None, "cache_size", -WRITE_CACHE_KIB)?;
    // Enforcing foreign keys row by row makes the bulk load several times slower: every insert looks
    // up its parent, and with enforcement on, DELETE removes rows one at a time instead of dropping
    // whole tables. It is switched off for the write (it can only be changed outside a transaction)
    // and the references are checked before commit instead.
    conn.pragma_update(None, "foreign_keys", "OFF")?;
    let result = (|| {
        // Dropping the transaction without commit (any `?` below) rolls everything back.
        let tx = conn.transaction()?;
        let mut summary = write_in(&tx, data)?;
        let t = Instant::now();
        for table in CHECKED_REFERENCES {
            let bad: Option<(String, Option<i64>, String)> = tx
                .query_row(&format!("PRAGMA foreign_key_check(\"{table}\")"), [], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })
                .optional()?;
            if let Some((tbl, rowid, parent)) = bad {
                return Err(StoreError::Invalid(format!(
                    "a {tbl} row ({}) refers to a {parent} that was not written; nothing was saved",
                    rowid.map_or("no id".to_string(), |r| format!("id {r}"))
                )));
            }
        }
        summary.phases_ms.push(("reference check", t.elapsed().as_millis() as u64));
        let t = Instant::now();
        tx.commit()?;
        summary.phases_ms.push(("commit", t.elapsed().as_millis() as u64));
        Ok(summary)
    })();
    conn.pragma_update(None, "foreign_keys", foreign_keys)?;
    conn.pragma_update(None, "cache_size", normal)?;
    result
}

/// Times the phases of a write, for logs.
struct Phases {
    at: Instant,
    done: Vec<(&'static str, u64)>,
}

impl Phases {
    fn new() -> Phases {
        Phases { at: Instant::now(), done: Vec::new() }
    }

    /// Ends the phase called `name` (it ran since the previous call).
    fn end(&mut self, name: &'static str) {
        self.done.push((name, self.at.elapsed().as_millis() as u64));
        self.at = Instant::now();
    }
}

/// Which save a scan belongs to, and two things the caller needs to know about how it was reached.
struct Resolved {
    save_id: i64,
    /// The save had no name and was given this scan's (its lists and history now belong to that career).
    adopted: bool,
    /// The scan could not tell which career it belongs to (no save name, or a name with no readable Cloud/Local flag
    /// landing in a save that has a flag or among several saves of that name), so it must not rewind the save's history.
    uncertain: bool,
}

/// The save a scan belongs to, made if there is none yet.
///
/// With a save name: the save with that name (ignoring case) and Cloud/Local flag (the game allows one name in each,
/// so the two are different careers); with a known flag, a save with that name and no flag yet is completed with it;
/// with an unknown flag, the newest save with that name. Else the newest save with this manager name and no save
/// name yet, which is adopted (given the name and flag, once); else a new save. A save that already has a different
/// name is another career and is never adopted. Without a name: the newest save with this manager name, whatever its
/// name; else a new save with no name. A stored name or flag is never overwritten with nothing. The manager name is
/// refreshed as the save's label.

fn resolve_save(tx: &Transaction, manager_name: &str, save_name: Option<&str>, cloud: Option<bool>) -> Result<Resolved> {
    // Newest scan first, then the lowest id.
    const NEWEST: &str = "ORDER BY COALESCE((SELECT MAX(scan_id) FROM scan WHERE scan.save_id = save.save_id), 0) DESC, save_id LIMIT 1";
    let cloud_value: Option<i64> = cloud.map(i64::from);
    let mut adopted = false;
    let found: Option<i64> = match save_name {
        Some(name) => {
            let named: Option<i64> = match cloud_value {
                // A known flag: the save with that name and flag; else one with that name and no flag yet,
                // which gets the flag.
                Some(c) => {
                    let exact = tx
                        .query_row(
                            "SELECT save_id FROM save WHERE save_name = ?1 COLLATE NOCASE AND cloud = ?2",
                            params![name, c],
                            |r| r.get(0),
                        )
                        .optional()?;
                    match exact {
                        Some(id) => Some(id),
                        None => {
                            let unflagged: Option<i64> = tx
                                .query_row(
                                    "SELECT save_id FROM save WHERE save_name = ?1 COLLATE NOCASE AND cloud IS NULL",
                                    params![name],
                                    |r| r.get(0),
                                )
                                .optional()?;
                            if let Some(id) = unflagged {
                                tx.execute("UPDATE save SET cloud = ?1 WHERE save_id = ?2", params![c, id])?;
                            }
                            unflagged
                        }
                    }
                }
                // An unknown flag: the newest save with that name, whatever its flag.
                None => tx
                    .query_row(
                        &format!("SELECT save_id FROM save WHERE save_name = ?1 COLLATE NOCASE {NEWEST}"),
                        params![name],
                        |r| r.get(0),
                    )
                    .optional()?,
            };
            match named {
                Some(id) => Some(id),
                None => {
                    let unclaimed: Option<i64> = tx
                        .query_row(
                            &format!("SELECT save_id FROM save WHERE manager_name = ?1 AND save_name IS NULL {NEWEST}"),
                            params![manager_name],
                            |r| r.get(0),
                        )
                        .optional()?;
                    if let Some(id) = unclaimed {
                        tx.execute("UPDATE save SET save_name = ?1, cloud = ?2 WHERE save_id = ?3", params![name, cloud_value, id])?;
                        adopted = true;
                    }
                    unclaimed
                }
            }
        }
        None => tx
            .query_row(
                &format!("SELECT save_id FROM save WHERE manager_name = ?1 {NEWEST}"),
                params![manager_name],
                |r| r.get(0),
            )
            .optional()?,
    };
    let id = match found {
        Some(id) => id,
        None => {
            tx.execute(
                "INSERT INTO save (manager_name, save_name, cloud) VALUES (?1, ?2, ?3)",
                params![manager_name, save_name, cloud_value],
            )?;
            tx.last_insert_rowid()
        }
    };
    tx.execute("UPDATE save SET manager_name = ?1 WHERE save_id = ?2 AND manager_name <> ?1", params![manager_name, id])?;
    let (has_name, has_flag): (bool, bool) = tx.query_row(
        "SELECT save_name IS NOT NULL, cloud IS NOT NULL FROM save WHERE save_id = ?1",
        params![id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    // A name with no readable flag cannot say which of a Cloud and a Local career of that name this is.
    let same_name: i64 = match save_name {
        Some(name) if cloud.is_none() => {
            tx.query_row("SELECT COUNT(*) FROM save WHERE save_name = ?1 COLLATE NOCASE", params![name], |r| r.get(0))?
        }
        _ => 0,
    };
    let uncertain = (save_name.is_none() && has_name) || (save_name.is_some() && cloud.is_none() && (has_flag || same_name > 1));
    Ok(Resolved { save_id: id, adopted, uncertain })
}

fn write_in(tx: &Transaction, data: &ScanData) -> Result<ScanSummary> {
    let mut ph = Phases::new();
    // ---- save and scan rows
    let save_name = data.save_name.as_deref().map(str::trim).filter(|n| !n.is_empty());
    let resolved = resolve_save(tx, &data.manager_name, save_name, data.save_cloud)?;
    let save_id = resolved.save_id;
    // Every save has a default shortlist, the one a star adds to: made with the save, and again if it is ever missing.
    // (Nothing on any list is touched.)
    tx.execute(
        "INSERT INTO shortlist_list (save_id, name, is_default)
         SELECT ?1, 'Shortlist', 1
         WHERE NOT EXISTS (SELECT 1 FROM shortlist_list WHERE save_id = ?1 AND is_default = 1)
           AND NOT EXISTS (SELECT 1 FROM shortlist_list WHERE save_id = ?1 AND name = 'Shortlist' COLLATE NOCASE)",
        params![save_id],
    )?;
    tx.execute(
        "UPDATE shortlist_list SET is_default = 1
         WHERE list_id = (SELECT MIN(list_id) FROM shortlist_list WHERE save_id = ?1)
           AND NOT EXISTS (SELECT 1 FROM shortlist_list WHERE save_id = ?1 AND is_default = 1)",
        params![save_id],
    )?;

    // A save loaded from an earlier point: history after this in-game date no longer happened. Not when the scan
    // could not tell which career it belongs to: it may be another career or game version.
    let (snapshots_rewound, attrs_rewound) = match (&data.game_date, resolved.uncertain) {
        (Some(date), false) => {
            let s = tx.execute(
                "DELETE FROM person_snapshot WHERE scan_id IN
                   (SELECT scan_id FROM scan WHERE save_id = ?1 AND game_date > ?2)",
                params![save_id, date],
            )?;
            let a = tx.execute(
                "DELETE FROM player_attribute_history WHERE scan_id IN
                   (SELECT scan_id FROM scan WHERE save_id = ?1 AND game_date > ?2)",
                params![save_id, date],
            )?;
            (s, a)
        }
        _ => (0, 0),
    };

    // Each person's latest history row for this save, to write only what changed.
    let mut previous: HashMap<u32, Tracked> = HashMap::new();
    {
        let mut stmt = tx.prepare(
            "SELECT person_uid, current_ability, potential_ability, value, club_uid FROM (
                SELECT ps.*, ROW_NUMBER() OVER (PARTITION BY ps.person_uid ORDER BY ps.scan_id DESC) AS rn
                FROM person_snapshot ps JOIN scan s ON s.scan_id = ps.scan_id
                WHERE s.save_id = ?1)
             WHERE rn = 1",
        )?;
        let rows = stmt.query_map(params![save_id], |r| {
            Ok((
                r.get::<_, u32>(0)?,
                Tracked { ca: r.get(1)?, pa: r.get(2)?, value: r.get(3)?, club: r.get(4)? },
            ))
        })?;
        for row in rows {
            let (uid, t) = row?;
            previous.insert(uid, t);
        }
    }

    let players = data.people.iter().filter(|p| p.player.is_some()).count();
    let staff = data.people.iter().filter(|p| p.staff.is_some()).count();
    tx.execute(
        "INSERT INTO scan (save_id, game, game_version, layout_id, layout_verified, game_date, duration_ms,
                           player_count, staff_count, club_count, my_club_uid, status)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, 'complete')",
        params![
            save_id,
            data.game,
            data.game_version,
            data.layout_id,
            data.layout_verified,
            data.game_date.as_deref().filter(|d| is_iso_date(d) && *d >= "1990-01-01"),
            data.duration_ms,
            players as i64,
            staff as i64,
            data.clubs.len() as i64,
            data.my_club_uid,
        ],
    )?;
    let scan_id = tx.last_insert_rowid();
    let player_ids = attribute_ids(tx, "player", &data.player_attribute_keys)?;
    let staff_ids = attribute_ids(tx, "staff", &data.staff_attribute_keys)?;

    // Check whether we can take the incremental diff path for the 3 large player tables
    // (player_attribute, player_position, player_role): same save_id as the previous scan,
    // hashes already stored, and <= 30% of players added/removed/changed.
    let prev_scan_save: Option<i64> = tx
        .query_row("SELECT save_id FROM scan WHERE scan_id < ?1 ORDER BY scan_id DESC LIMIT 1", params![scan_id], |r| r.get(0))
        .optional()?;
    let prev_players: HashMap<u32, (i64, i64, Option<i64>)> = if prev_scan_save == Some(save_id) {
        let mut st = tx.prepare(
            "SELECT person_uid, attrs_hash, roles_hash, forecast_ca
             FROM player
             WHERE attrs_hash IS NOT NULL AND roles_hash IS NOT NULL",
        )?;
        let rows = st.query_map([], |r| Ok((r.get::<_, u32>(0)?, (r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, Option<i64>>(3)?))))?;
        let mut m = HashMap::new();
        for r in rows {
            let (uid, vals) = r?;
            m.insert(uid, vals);
        }
        m
    } else {
        HashMap::new()
    };

    let mut new_attrs_hash: HashMap<u32, i64> = HashMap::with_capacity(players);
    for p in &data.people {
        if let Some(pl) = &p.player {
            new_attrs_hash.insert(p.uid, hash_player_attrs(&player_ids, &pl.attributes, &data.position_keys, &pl.positions));
        }
    }

    let mut removed_player_uids: Vec<u32> = Vec::new();
    let mut attrs_changed_uids: Vec<u32> = Vec::new();
    let mut attrs_changed_set: std::collections::HashSet<u32> = std::collections::HashSet::new();
    let use_incremental = if !prev_players.is_empty() && !new_attrs_hash.is_empty() {
        for &uid in prev_players.keys() {
            if !new_attrs_hash.contains_key(&uid) {
                removed_player_uids.push(uid);
            }
        }
        let mut added_or_changed = removed_player_uids.len();
        for (&uid, &ah) in &new_attrs_hash {
            match prev_players.get(&uid) {
                Some(&(prev_ah, _, _)) if prev_ah == ah => {}
                Some(_) => {
                    attrs_changed_uids.push(uid);
                    attrs_changed_set.insert(uid);
                    added_or_changed += 1;
                }
                None => {
                    attrs_changed_set.insert(uid);
                    added_or_changed += 1;
                }
            }
        }
        added_or_changed * 100 <= new_attrs_hash.len().max(1) * 30
    } else {
        false
    };
    // Read previous attributes for players that may have changed on the same save (skipping when
    // history was rewound, since current `player_attribute` holds the discarded future scan).
    let prev_attrs: HashMap<u32, Vec<(i64, i64)>> =
        if prev_scan_save == Some(save_id) && snapshots_rewound == 0 && attrs_rewound == 0 {
            let mut map: HashMap<u32, Vec<(i64, i64)>> = HashMap::new();
            if use_incremental {
                if !attrs_changed_uids.is_empty() {
                    let mut st = tx.prepare(
                        "SELECT attribute_id, value FROM player_attribute WHERE person_uid = ?1",
                    )?;
                    for &uid in &attrs_changed_uids {
                        let pairs = st
                            .query_map(params![uid], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?
                            .collect::<rusqlite::Result<Vec<_>>>()?;
                        if !pairs.is_empty() {
                            map.insert(uid, pairs);
                        }
                    }
                }
            } else {
                let mut st = tx.prepare("SELECT person_uid, attribute_id, value FROM player_attribute")?;
                let rows = st.query_map([], |r| {
                    Ok((r.get::<_, u32>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?))
                })?;
                for r in rows {
                    let (uid, aid, val) = r?;
                    map.entry(uid).or_default().push((aid, val));
                }
            }
            map
        } else {
            HashMap::new()
        };
    ph.end("history read");

    // ---- replace current state
    // Bulk load: drop the secondary indexes of the tables we are replacing, load, then rebuild them.
    // On the incremental path we keep player_attribute, player_position, and player_role (plus their
    // indexes) intact and only touch changed/removed players.
    let replaced_tables: Vec<&str> = CURRENT_STATE
        .iter()
        .copied()
        .filter(|t| !use_incremental || !HEAVY_PLAYER_TABLES.contains(t))
        .collect();
    let indexes: Vec<(String, String)> = {
        let tables = replaced_tables.iter().map(|t| format!("'{t}'")).collect::<Vec<_>>().join(", ");
        let mut st = tx.prepare(&format!(
            "SELECT name, sql FROM sqlite_master
             WHERE type = 'index' AND sql IS NOT NULL AND tbl_name IN ({tables})"
        ))?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    for (name, _) in &indexes {
        tx.execute(&format!("DROP INDEX \"{name}\""), [])?;
    }
    for table in &replaced_tables {
        tx.execute(&format!("DELETE FROM {table}"), [])?;
    }
    if use_incremental {
        let mut del_attr = tx.prepare("DELETE FROM player_attribute WHERE person_uid = ?1")?;
        let mut del_pos = tx.prepare("DELETE FROM player_position WHERE person_uid = ?1")?;
        let mut del_role = tx.prepare("DELETE FROM player_role WHERE person_uid = ?1")?;
        for &uid in &removed_player_uids {
            del_attr.execute(params![uid])?;
            del_pos.execute(params![uid])?;
            del_role.execute(params![uid])?;
        }
        for &uid in &attrs_changed_uids {
            del_attr.execute(params![uid])?;
            del_pos.execute(params![uid])?;
        }
    }
    ph.end("delete");

    {
        let mut st = tx.prepare("INSERT INTO nation (nation_uid, name, short_name, is_eu) VALUES (?1, ?2, ?3, ?4)")?;
        for n in &data.nations {
            st.execute(params![n.uid, n.name, n.short_name, n.is_eu])?;
        }
        let mut st = tx.prepare(
            "INSERT INTO competition (competition_uid, name, short_name, nation_uid, reputation) VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;
        for c in &data.competitions {
            st.execute(params![c.uid, c.name, c.short_name, c.nation_uid, c.reputation])?;
        }
        let mut st = tx.prepare(
            "INSERT INTO club (club_uid, name, short_name, nation_uid, is_women, league_nation_uid, professional_status,
                               training_facilities, youth_facilities, academy_coaching, youth_recruitment, balance,
                               transfer_budget, wage_budget, wage_payroll, transfer_available, transfer_spent)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17)",
        )?;
        for c in &data.clubs {
            st.execute(params![
                c.uid,
                c.name,
                c.short_name,
                c.nation_uid,
                c.is_women,
                c.league_nation_uid,
                c.professional_status,
                c.training_facilities,
                c.youth_facilities,
                c.academy_coaching,
                c.youth_recruitment,
                c.balance,
                c.transfer_budget,
                c.wage_budget,
                c.wage_payroll,
                c.transfer_available,
                c.transfer_spent
            ])?;
        }
    }

    // Teams: the store numbers them; contracts find them by the scanner's key.
    let mut team_ids: HashMap<u64, (i64, u32)> = HashMap::with_capacity(data.teams.len());
    {
        let mut st = tx.prepare(
            "INSERT INTO team (team_id, club_uid, team_type, reputation, competition_uid, captain_uid, vice_captain_uid)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        for (i, t) in data.teams.iter().enumerate() {
            let id = i as i64 + 1;
            if team_ids.insert(t.key, (id, t.club_uid)).is_some() {
                return Err(StoreError::Invalid(format!("team key {:#x} appears twice", t.key)));
            }
            st.execute(params![id, t.club_uid, t.team_type, t.reputation, t.competition_uid, t.captain_uid, t.vice_captain_uid])?;
        }
    }
    {
        let mut st = tx.prepare(
            "INSERT INTO national_team (national_team_id, nation_uid, is_women, team_type, reputation, competition_uid,
                                        captain_uid, vice_captain_uid)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?;
        for (i, t) in data.national_teams.iter().enumerate() {
            st.execute(params![i as i64 + 1, t.nation_uid, t.is_women, t.team_type, t.reputation, t.competition_uid,
                               t.captain_uid, t.vice_captain_uid])?;
        }
    }

    let mut snapshots_written = 0;
    {
        let mut person = tx.prepare(
            "INSERT INTO person (person_uid, short_id, kind, first_name, last_name, common_name, display_name, birth_date,
                                 is_female, nation_uid, adaptability, ambition, loyalty, pressure,
                                 professionalism, sportsmanship, temperament, controversy, intl_caps, intl_goals,
              youth_caps, youth_goals)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22)",
        )?;
        let mut contract = tx.prepare(
            "INSERT INTO contract (person_uid, team_id, club_uid, job_type, weekly_wage, expires_on, squad_number,
                                   transfer_listed, listed_by_request, not_for_sale, release_clause_set,
                                   listed_for_loan, loan_from_club_uid, loan_until)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        )?;
        let mut player = tx.prepare(
            "INSERT INTO player (person_uid, current_ability, potential_ability, home_reputation,
                                 current_reputation, world_reputation, height_cm, left_foot, right_foot, morale,
                                 value, value_is_estimate, best_position, forecast_ca, attrs_hash, roles_hash,
                                 condition, match_sharpness)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)",
        )?;
        let mut p_trait = tx.prepare("INSERT INTO player_trait (person_uid, bit, trait) VALUES (?1, ?2, ?3)")?;
        let mut p_injury = tx.prepare(
            "INSERT INTO player_injury (person_uid, seq, name, start_date, days_to_return, days_out, treatment)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        let season_sql = format!(
            "INSERT INTO player_season_stats (person_uid, season, kind, team_short_id, club_uid, starts, subs, goals,
                                              assists, player_of_match, yellows, reds, rated_apps, rating_sum, fouls,
                                              fouls_against, ago, calendar, {})
             VALUES ({})",
            SEASON_DETAIL_COLUMNS.join(", "),
            (1..=18 + SEASON_DETAIL_LEN).map(|i| format!("?{i}")).collect::<Vec<_>>().join(", ")
        );
        let mut p_season = tx.prepare(&season_sql)?;
        let mut position = tx.prepare("INSERT INTO player_position (person_uid, position, rating) VALUES (?1, ?2, ?3)")?;
        let mut p_attr =
            tx.prepare("INSERT INTO player_attribute (person_uid, attribute_id, value) VALUES (?1, ?2, ?3)")?;
        let mut staff_st = tx.prepare(
            "INSERT INTO staff (person_uid, current_ability, potential_ability, home_reputation, current_reputation,
                                world_reputation, preferred_job)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        )?;
        let mut s_attr =
            tx.prepare("INSERT INTO staff_attribute (person_uid, attribute_id, value) VALUES (?1, ?2, ?3)")?;
        let mut s_job_pref =
            tx.prepare("INSERT INTO staff_job_preference (person_uid, job_index, rating) VALUES (?1, ?2, ?3)")?;
        let mut snapshot = tx.prepare(
            "INSERT INTO person_snapshot (person_uid, scan_id, current_ability, potential_ability, value, club_uid)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        let mut attr_hist = tx.prepare(
            "INSERT INTO player_attribute_history (person_uid, scan_id, attribute_id, old_value, new_value)
             VALUES (?1, ?2, ?3, ?4, ?5)",
        )?;

        // In id order, so every primary key is appended to instead of split at random pages.
        let mut in_order: Vec<&crate::data::Person> = data.people.iter().collect();
        in_order.sort_unstable_by_key(|p| p.uid);
        for p in in_order {
            let pers = p.personality.map(|a| a.map(Some)).unwrap_or([None; 8]);
            person.execute(params![
                p.uid,
                p.short_id,
                p.kind.as_str(),
                p.first_name,
                p.last_name,
                p.common_name,
                p.display_name,
                p.birth_date,
                p.is_female,
                p.nation_uid,
                pers[0], pers[1], pers[2], pers[3], pers[4], pers[5], pers[6], pers[7],
                p.intl_caps,
                p.intl_goals,
                p.youth_caps,
                p.youth_goals,
            ])?;

            let mut club_uid = None;
            if let Some(c) = &p.contract {
                let team = match c.team_key {
                    None => None,
                    Some(k) => Some(*team_ids.get(&k).ok_or_else(|| {
                        StoreError::Invalid(format!("contract of person {} refers to an unknown team {k:#x}", p.uid))
                    })?),
                };
                club_uid = c.club_uid.or(team.map(|(_, club)| club));
                contract.execute(params![
                    p.uid,
                    team.map(|(id, _)| id),
                    club_uid,
                    c.job_type,
                    c.weekly_wage,
                    c.expires_on,
                    c.squad_number,
                    c.transfer_listed,
                    c.listed_by_request,
                    c.not_for_sale,
                    c.release_clause_set,
                    c.listed_for_loan,
                    c.loan_from_club_uid,
                    c.loan_until,
                ])?;
            }

            let tracked = if let Some(pl) = &p.player {
                let ah = new_attrs_hash.get(&p.uid).copied();
                let (prev_rh, prev_fca) = if use_incremental {
                    prev_players.get(&p.uid).map(|&(_, rh, fca)| (Some(rh), fca)).unwrap_or((None, None))
                } else {
                    (None, None)
                };
                player.execute(params![
                    p.uid,
                    pl.current_ability,
                    pl.potential_ability,
                    pl.home_reputation,
                    pl.current_reputation,
                    pl.world_reputation,
                    pl.height_cm,
                    pl.left_foot,
                    pl.right_foot,
                    pl.morale,
                    pl.value,
                    pl.value_is_estimate,
                    pl.best_position,
                    prev_fca,
                    ah,
                    prev_rh,
                    pl.condition,
                    pl.match_sharpness,
                ])?;
                for (bit, name) in &pl.traits {
                    p_trait.execute(params![p.uid, bit, name])?;
                }
                for (seq, inj) in pl.injuries.iter().enumerate() {
                    p_injury.execute(params![
                        p.uid,
                        seq as i64,
                        inj.name,
                        inj.start_date,
                        inj.days_to_return,
                        inj.days_out,
                        inj.treatment
                    ])?;
                }
                for s in &pl.season_stats {
                    let detail: [Option<u32>; SEASON_DETAIL_LEN] = match s.detail {
                        Some(d) => d.map(Some),
                        None => [None; SEASON_DETAIL_LEN],
                    };
                    let mut args: Vec<&dyn rusqlite::ToSql> = vec![
                        &p.uid,
                        &s.season,
                        &s.kind,
                        &s.team_short_id,
                        &s.club_uid,
                        &s.starts,
                        &s.subs,
                        &s.goals,
                        &s.assists,
                        &s.player_of_match,
                        &s.yellows,
                        &s.reds,
                        &s.rated_apps,
                        &s.rating_sum,
                        &s.fouls,
                        &s.fouls_against,
                        &s.ago,
                        &s.calendar,
                    ];
                    args.extend(detail.iter().map(|d| d as &dyn rusqlite::ToSql));
                    p_season.execute(rusqlite::params_from_iter(args))?;
                }
                if !use_incremental || attrs_changed_set.contains(&p.uid) {
                    for (key, rating) in data.position_keys.iter().zip(&pl.positions) {
                        position.execute(params![p.uid, key, rating])?;
                    }
                    for (id, value) in player_ids.iter().zip(&pl.attributes) {
                        p_attr.execute(params![p.uid, id, value])?;
                    }
                    if let Some(old_pairs) = prev_attrs.get(&p.uid) {
                        for (&id, &new_val) in player_ids.iter().zip(&pl.attributes) {
                            if let Some(&(_, old_val)) = old_pairs.iter().find(|&&(oid, _)| oid == id) {
                                let new_i = i64::from(new_val);
                                if old_val != new_i {
                                    attr_hist.execute(params![p.uid, scan_id, id, old_val, new_i])?;
                                }
                            }
                        }
                    }
                }
                Tracked { ca: pl.current_ability, pa: pl.potential_ability, value: pl.value, club: club_uid }
            } else if let Some(stf) = &p.staff {
                staff_st.execute(params![
                    p.uid,
                    stf.current_ability,
                    stf.potential_ability,
                    stf.home_reputation,
                    stf.current_reputation,
                    stf.world_reputation,
                    stf.preferred_job,
                ])?;
                for (id, value) in staff_ids.iter().zip(&stf.attributes) {
                    s_attr.execute(params![p.uid, id, value])?;
                }
                for (job_index, &rating) in stf.job_preferences.iter().enumerate() {
                    if rating > 0 {
                        s_job_pref.execute(params![p.uid, job_index as i64, rating])?;
                    }
                }
                Tracked { ca: stf.current_ability, pa: stf.potential_ability, value: None, club: club_uid }
            } else {
                unreachable!("checked above");
            };

            if previous.get(&p.uid) != Some(&tracked) {
                snapshot.execute(params![p.uid, scan_id, tracked.ca, tracked.pa, tracked.value, tracked.club])?;
                snapshots_written += 1;
            }
        }
    }

    // role scores of every player, from the attributes and position ratings just written (the age is taken from the
    // database as the profile takes it, so a stored score equals the profile's)
    {
        let today: String = match data.game_date.as_deref().filter(|d| is_iso_date(d) && *d >= "1990-01-01") {
            Some(d) => d.to_string(),
            // as the profile does: the day this scan was written
            None => tx.query_row("SELECT date(scanned_at) FROM scan WHERE scan_id = ?1", params![scan_id], |r| r.get(0))?,
        };
        struct PlayerForecastCtx {
            age_years: Option<f64>,
            prof: Option<i64>,
            amb: Option<i64>,
            club_uid: Option<u32>,
            team_type: Option<i64>,
        }
        let club_dev: HashMap<u32, (f64, f64, Option<f64>)> = {
            let mut st = tx.prepare(
                "SELECT c.club_uid, c.training_facilities, c.youth_facilities, a.avg_ca
                 FROM club c
                 LEFT JOIN (
                     SELECT ct.club_uid, AVG(pl.current_ability) AS avg_ca
                     FROM contract ct
                     JOIN team t ON t.team_id = ct.team_id AND t.team_type = 0
                     JOIN player pl ON pl.person_uid = ct.person_uid
                     GROUP BY ct.club_uid
                 ) a ON a.club_uid = c.club_uid",
            )?;
            let rows = st.query_map([], |r| {
                Ok((
                    r.get::<_, u32>(0)?,
                    r.get::<_, Option<i64>>(1)?,
                    r.get::<_, Option<i64>>(2)?,
                    r.get::<_, Option<f64>>(3)?,
                ))
            })?;
            let mut m = HashMap::new();
            for r in rows {
                let (cid, tf, yf, avg) = r?;
                m.insert(cid, (tf.unwrap_or(10) as f64, yf.unwrap_or(10) as f64, avg));
            }
            m
        };
        let player_ctx: HashMap<u32, PlayerForecastCtx> = {
            let mut st = tx.prepare(
                "SELECT pe.person_uid,
                        CASE WHEN pe.birth_date IS NOT NULL THEN (julianday(?1) - julianday(pe.birth_date)) / 365.25 ELSE NULL END,
                        pe.professionalism, pe.ambition, c.club_uid, t.team_type
                 FROM person pe
                 JOIN player pl ON pl.person_uid = pe.person_uid
                 LEFT JOIN contract c ON c.person_uid = pe.person_uid
                 LEFT JOIN team t ON t.team_id = c.team_id",
            )?;
            let rows = st.query_map(params![today], |r| {
                Ok((
                    r.get::<_, u32>(0)?,
                    PlayerForecastCtx {
                        age_years: r.get(1)?,
                        prof: r.get(2)?,
                        amb: r.get(3)?,
                        club_uid: r.get(4)?,
                        team_type: r.get(5)?,
                    },
                ))
            })?;
            let mut m = HashMap::new();
            for r in rows {
                let (uid, ctx) = r?;
                m.insert(uid, ctx);
            }
            m
        };
        let mut st = tx.prepare(
            "INSERT INTO player_role (person_uid, position, role, score, score_at_pa, score_forecast) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        )?;
        let mut del_role = tx.prepare("DELETE FROM player_role WHERE person_uid = ?1")?;
        let mut upd_forecast_ca = tx.prepare("UPDATE player SET forecast_ca = ?2, roles_hash = ?3 WHERE person_uid = ?1")?;
        let mut players: Vec<&crate::data::Person> = data.people.iter().filter(|p| p.player.is_some()).collect();
        players.sort_unstable_by_key(|p| p.uid);

        // Compute new roles_hash for every player and filter down to only those whose role/forecast
        // inputs actually changed when taking the incremental path.
        let mut work_players: Vec<(&crate::data::Person, i64, bool)> = Vec::new();
        for &p in &players {
            let pl = p.player.as_ref().expect("filtered above");
            let ah = new_attrs_hash.get(&p.uid).copied().unwrap_or(0);
            let ctx = player_ctx.get(&p.uid);
            let age_years = ctx.and_then(|c| c.age_years);
            let (tf, yf, club_avg_ca) = ctx
                .and_then(|c| c.club_uid)
                .and_then(|cid| club_dev.get(&cid).copied())
                .unwrap_or((10.0, 10.0, None));
            let rh = hash_player_roles(
                ah,
                pl.current_ability,
                pl.potential_ability,
                pl.best_position.as_deref(),
                age_years,
                ctx.and_then(|c| c.prof),
                ctx.and_then(|c| c.amb),
                ctx.and_then(|c| c.club_uid),
                ctx.and_then(|c| c.team_type),
                tf,
                yf,
                club_avg_ca,
            );
            let existed = prev_players.contains_key(&p.uid);
            if use_incremental && prev_players.get(&p.uid).map(|x| x.1) == Some(rh) {
                continue;
            }
            work_players.push((p, rh, existed));
        }

        // Compute 3-year forecasts and role scores in parallel across CPU cores, then insert in
        // sorted uid order for optimal SQLite B-tree locality.
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(16);
        let chunk_size = (work_players.len() / threads).max(256);
        let computed_chunks: Vec<_> = if work_players.is_empty() {
            Vec::new()
        } else {
            std::thread::scope(|scope| {
                let mut handles = Vec::new();
                for chunk in work_players.chunks(chunk_size) {
                    let attr_keys = &data.player_attribute_keys;
                    let pos_keys = &data.position_keys;
                    let player_ctx = &player_ctx;
                    let club_dev = &club_dev;
                    handles.push(scope.spawn(move || {
                        let mut out = Vec::with_capacity(chunk.len());
                        for &(p, rh, existed) in chunk {
                            let pl = p.player.as_ref().expect("filtered above");
                            let attributes: HashMap<String, f64> =
                                attr_keys.iter().cloned().zip(pl.attributes.iter().map(|v| *v as f64)).collect();
                            let ratings: HashMap<String, i64> =
                                pos_keys.iter().cloned().zip(pl.positions.iter().map(|v| *v as i64)).collect();
                            let ctx = player_ctx.get(&p.uid);
                            let age_years = ctx.and_then(|c| c.age_years);
                            let forecast_ca = age_years.filter(|&a| a >= 14.0).and_then(|age| {
                                let c = ctx?;
                                let (tf, yf, club_avg_ca) = c
                                    .club_uid
                                    .and_then(|cid| club_dev.get(&cid).copied())
                                    .unwrap_or((10.0, 10.0, None));
                                let ca_rel_club = club_avg_ca
                                    .map(|avg| ((pl.current_ability as f64 - avg) / 20.0).clamp(-2.5, 2.5))
                                    .unwrap_or(0.0);
                                let attr = |name: &str| *attributes.get(name).unwrap_or(&10.0);
                                let inp = crate::forecast::ForecastInput {
                                    age_years: age,
                                    ca: pl.current_ability as i64,
                                    pa: pl.potential_ability as i64,
                                    is_gk: pl.best_position.as_deref() == Some("GK"),
                                    professionalism: c.prof.unwrap_or(10) as f64,
                                    ambition: c.amb.unwrap_or(10) as f64,
                                    determination: attr("determination"),
                                    work_rate: attr("work_rate"),
                                    injury_proneness: attr("injury_proneness"),
                                    training_facilities: tf,
                                    youth_facilities: yf,
                                    free_agent: c.club_uid.is_none(),
                                    in_first_team: c.team_type == Some(0),
                                    ca_rel_club,
                                };
                                crate::forecast::predict_in_years(&inp, 3)
                            });
                            let scores = crate::role_scores::role_scores_with_forecast(
                                &attributes,
                                &ratings,
                                pl.best_position.as_deref(),
                                pl.current_ability as i64,
                                pl.potential_ability as i64,
                                age_years,
                                forecast_ca,
                            );
                            out.push((p.uid, forecast_ca, rh, existed, scores));
                        }
                        out
                    }));
                }
                handles.into_iter().map(|h| h.join().expect("role scoring worker panicked")).collect()
            })
        };

        for chunk in computed_chunks {
            for (uid, forecast_ca, rh, existed, scores) in chunk {
                if use_incremental && existed {
                    del_role.execute(params![uid])?;
                }
                upd_forecast_ca.execute(params![uid, forecast_ca, rh])?;
                for s in scores {
                    st.execute(params![uid, s.position, s.role, s.score, s.score_at_pa, s.score_forecast])?;
                }
            }
        }

        // staff job suitability scores (CA and PA) + best_job on staff
        let staff_ages: HashMap<u32, Option<f64>> = {
            let mut st = tx.prepare(
                "SELECT pe.person_uid,
                        CASE WHEN pe.birth_date IS NOT NULL THEN (julianday(?1) - julianday(pe.birth_date)) / 365.25 ELSE NULL END
                 FROM person pe JOIN staff st ON st.person_uid = pe.person_uid",
            )?;
            let rows = st.query_map(params![today], |r| Ok((r.get::<_, u32>(0)?, r.get::<_, Option<f64>>(1)?)))?;
            let mut m = HashMap::new();
            for r in rows {
                let (uid, age) = r?;
                m.insert(uid, age);
            }
            m
        };
        let mut s_job_st = tx.prepare(
            "INSERT INTO staff_job_score (person_uid, job_id, score, score_at_pa) VALUES (?1, ?2, ?3, ?4)",
        )?;
        let mut upd_best_job = tx.prepare("UPDATE staff SET best_job = ?2, best_job_score = ?3 WHERE person_uid = ?1")?;
        let mut staff_people: Vec<&crate::data::Person> = data.people.iter().filter(|p| p.staff.is_some()).collect();
        staff_people.sort_unstable_by_key(|p| p.uid);
        for p in staff_people {
            let stf = p.staff.as_ref().expect("filtered above");
            let attributes: HashMap<String, f64> =
                data.staff_attribute_keys.iter().cloned().zip(stf.attributes.iter().map(|v| *v as f64)).collect();
            let age_years = staff_ages.get(&p.uid).copied().flatten();
            let rated = crate::staff_jobs::rate_with_pa(
                &attributes,
                stf.preferred_job.map(i64::from),
                age_years,
                stf.current_ability as i64,
                stf.potential_ability as i64,
            );
            if let Some((best, _)) = rated.first() {
                upd_best_job.execute(params![p.uid, best.name, best.score])?;
            }
            for (r, score_pa) in rated {
                s_job_st.execute(params![p.uid, r.id, r.score, score_pa])?;
            }
        }
    }

    // national squads, now that the people are in
    {
        let mut st = tx.prepare("INSERT INTO national_squad (national_team_id, person_uid, position) VALUES (?1, ?2, ?3)")?;
        for (i, t) in data.national_teams.iter().enumerate() {
            for (pos, uid) in t.squad.iter().enumerate() {
                st.execute(params![i as i64 + 1, uid, pos as i64])?;
            }
        }
        let mut st = tx.prepare("INSERT INTO national_staff (national_team_id, person_uid, job_type) VALUES (?1, ?2, ?3)")?;
        for (i, t) in data.national_teams.iter().enumerate() {
            for s in &t.staff {
                st.execute(params![i as i64 + 1, s.person_uid, s.job_type])?;
            }
        }
    }

    ph.end("insert");
    for (_, sql) in &indexes {
        tx.execute(sql, [])?;
    }
    ph.end("indexes");
    // Each club's first-team size and strength, from the contracts just loaded (it needs the
    // contract indexes rebuilt above).
    tx.execute_batch(crate::CLUB_FIRST_TEAM_SQL)?;
    ph.end("club stats");
    // A value for players who are not for sale: the app's estimate (it reads the club stats just computed). After the
    // history rows, so the history keeps only the game's own values.
    {
        let today: String = match data.game_date.as_deref().filter(|d| is_iso_date(d) && *d >= "1990-01-01") {
            Some(d) => d.to_string(),
            None => tx.query_row("SELECT date(scanned_at) FROM scan WHERE scan_id = ?1", params![scan_id], |r| r.get(0))?,
        };
        crate::value::fill(tx, &today)?;
    }
    ph.end("value estimates");
    // Fresh statistics, so queries pick the index that fits the filter (sampled: a full ANALYZE
    // of 20 million attribute rows would take far longer than it saves).
    tx.execute_batch("PRAGMA analysis_limit = 1000; ANALYZE;")?;
    ph.end("analyze");

    // "Open in FM" jumps straight to a name only when no one else has it (case-insensitive).
    tx.execute(
        "UPDATE person SET name_is_unique = 0
         WHERE display_name COLLATE NOCASE IN
           (SELECT display_name FROM person GROUP BY display_name COLLATE NOCASE HAVING COUNT(*) > 1)",
        [],
    )?;
    ph.end("unique names");

    crate::save_identity::refresh_save_fingerprint(tx, save_id, data.game_date.as_deref())?;
    ph.end("save fingerprint");

    Ok(ScanSummary {
        scan_id,
        save_id,
        people: data.people.len(),
        players,
        staff,
        clubs: data.clubs.len(),
        teams: data.teams.len(),
        national_teams: data.national_teams.len(),
        snapshots_written,
        snapshots_rewound,
        adopted_save: resolved.adopted,
        phases_ms: ph.done,
    })
}
