//! The user's own data: shortlists, notes, saved filters, settings and verification marks. A scan never
//! touches any of it (the tables are not in the write path's "replace current state" list).

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::query::{Filter, Query, Sort, Subject};
use crate::{Result, Store, StoreError};

fn invalid<T>(msg: impl Into<String>) -> Result<T> {
    Err(StoreError::Invalid(msg.into()))
}

// ---- verification marks

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VerificationResult {
    Match,
    Mismatch,
}

impl VerificationResult {
    fn as_str(self) -> &'static str {
        match self {
            VerificationResult::Match => "match",
            VerificationResult::Mismatch => "mismatch",
        }
    }
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VerificationMark {
    pub result: String,
    pub note: Option<String>,
    pub checked_at: String,
    /// The scan and layout the person was checked in.
    pub scan_id: i64,
    pub layout_id: String,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct VerificationEntry {
    pub uid: u32,
    pub name: Option<String>,
    pub kind: Option<String>,
    pub mark: VerificationMark,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct VerificationCounts {
    pub matches: i64,
    pub mismatches: i64,
}

// ---- shortlists, notes and presets

/// The longest list name, in characters.
pub const MAX_LIST_NAME: usize = 60;
/// The longest note, in characters.
pub const MAX_NOTE: usize = 2000;
/// The name of the list a person goes on when no list is named and the save has none yet.
const DEFAULT_LIST: &str = "Shortlist";

/// One of the save's shortlists.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shortlist {
    pub id: i64,
    pub name: String,
    /// People on it who are players (or player-staff) in the latest scan.
    pub players: i64,
    /// People on it who are staff in the latest scan.
    pub staff: i64,
    /// People on it who are not in the latest scan (they left the game).
    pub gone: i64,
    pub created_at: String,
    /// The save's default list, the one a star adds to. Exactly one list of a save is.
    pub is_default: bool,
}

/// One person on one list.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct ShortlistEntry {
    pub uid: u32,
    pub list: i64,
}

/// The lists one person is on, and the note on them.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct PersonLists {
    /// List ids, oldest list first.
    pub lists: Vec<i64>,
    pub note: Option<String>,
}

/// The most people one bulk change on a list may name.
pub const MAX_BULK: usize = 2000;

fn bulk_check(uids: &[u32]) -> Result<()> {
    if uids.is_empty() {
        return invalid("nobody was named");
    }
    if uids.len() > MAX_BULK {
        return invalid(format!("at most {MAX_BULK} people at a time"));
    }
    Ok(())
}

/// A list name as stored: trimmed, 1 to [`MAX_LIST_NAME`] characters.
fn list_name(name: &str) -> Result<String> {
    let n = name.trim();
    if n.is_empty() {
        return invalid("a list needs a name");
    }
    if n.chars().count() > MAX_LIST_NAME {
        return invalid(format!("a list name can be at most {MAX_LIST_NAME} characters"));
    }
    Ok(n.to_string())
}

/// A saved view: the filters, the sort, and the columns the table shows (in the order it shows them).
/// A preset saved before views had columns has none, and applying it leaves the table's columns alone.
#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PresetDef {
    #[serde(default)]
    pub filters: Vec<Filter>,
    #[serde(default)]
    pub sort: Option<Sort>,
    /// Further sorts after `sort`, in order (a view can sort by up to three columns).
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<Sort>>", optional))]
    pub then_by: Vec<Sort>,
    /// Column keys (any key a filter can use), in display order; empty: not part of the view.
    #[serde(default)]
    #[cfg_attr(feature = "ts", ts(as = "Option<Vec<String>>", optional))]
    pub columns: Vec<String>,
}

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Preset {
    pub id: i64,
    pub name: String,
    pub subject: Subject,
    pub def: PresetDef,
}

impl Store {
    /// The save the latest complete scan belongs to: the shortlist is per save.
    pub fn current_save_id(&self) -> Result<Option<i64>> {
        Ok(self
            .conn
            .query_row(
                "SELECT save_id FROM scan WHERE status = 'complete' ORDER BY scan_id DESC LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?)
    }

    fn need_save(&self) -> Result<i64> {
        match self.current_save_id()? {
            Some(id) => Ok(id),
            None => invalid("there is no scan yet, so no save"),
        }
    }

    fn need_person(&self, uid: u32) -> Result<()> {
        let exists = self
            .conn
            .query_row("SELECT 1 FROM person WHERE person_uid = ?1", params![uid], |_| Ok(()))
            .optional()?
            .is_some();
        if exists { Ok(()) } else { invalid(format!("nobody has id {uid}")) }
    }

    /// A list of the current save, by id; refused if it is another save's or does not exist.
    fn need_list(&self, save: i64, id: i64) -> Result<()> {
        let ok = self
            .conn
            .query_row("SELECT 1 FROM shortlist_list WHERE list_id = ?1 AND save_id = ?2", params![id, save], |_| Ok(()))
            .optional()?
            .is_some();
        if ok { Ok(()) } else { invalid(format!("there is no list {id}")) }
    }

    fn name_taken(&self, save: i64, name: &str, except: Option<i64>) -> Result<bool> {
        Ok(self
            .conn
            .query_row(
                "SELECT 1 FROM shortlist_list WHERE save_id = ?1 AND name = ?2 COLLATE NOCASE AND list_id IS NOT ?3",
                params![save, name, except],
                |_| Ok(()),
            )
            .optional()?
            .is_some())
    }

    /// The current save's shortlists, oldest first (the first is the default list), with how many
    /// players and staff are on each.
    pub fn shortlists(&self) -> Result<Vec<Shortlist>> {
        let Some(save) = self.current_save_id()? else { return Ok(Vec::new()) };
        let mut st = self.conn.prepare(
            "SELECT l.list_id, l.name, l.created_at,
                    (SELECT COUNT(*) FROM shortlist_entry e JOIN player p ON p.person_uid = e.person_uid
                     WHERE e.list_id = l.list_id),
                    (SELECT COUNT(*) FROM shortlist_entry e JOIN staff s ON s.person_uid = e.person_uid
                     WHERE e.list_id = l.list_id),
                    (SELECT COUNT(*) FROM shortlist_entry e
                     WHERE e.list_id = l.list_id
                       AND NOT EXISTS (SELECT 1 FROM person pe WHERE pe.person_uid = e.person_uid)),
                    l.is_default
             FROM shortlist_list l WHERE l.save_id = ?1 ORDER BY l.is_default DESC, l.list_id",
        )?;
        let rows = st
            .query_map(params![save], |r| {
                Ok(Shortlist {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    created_at: r.get(2)?,
                    players: r.get(3)?,
                    staff: r.get(4)?,
                    gone: r.get(5)?,
                    is_default: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Everyone on the current save's lists, one entry per person and list (for the stars: a few hundred at most
    /// in practice), by list then person.
    pub fn shortlist_entries(&self) -> Result<Vec<ShortlistEntry>> {
        let Some(save) = self.current_save_id()? else { return Ok(Vec::new()) };
        let mut st = self.conn.prepare(
            "SELECT e.person_uid, e.list_id FROM shortlist_entry e JOIN shortlist_list l ON l.list_id = e.list_id
             WHERE l.save_id = ?1 ORDER BY e.list_id, e.person_uid",
        )?;
        let rows = st
            .query_map(params![save], |r| Ok(ShortlistEntry { uid: r.get(0)?, list: r.get(1)? }))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Makes a list for the current save; the name must not be one of its lists already (ignoring case).
    pub fn shortlist_create(&self, name: &str) -> Result<i64> {
        let save = self.need_save()?;
        let name = list_name(name)?;
        if self.name_taken(save, &name, None)? {
            return invalid(format!("there is already a list called {name}"));
        }
        self.conn.execute("INSERT INTO shortlist_list (save_id, name) VALUES (?1, ?2)", params![save, name])?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn shortlist_rename(&self, id: i64, name: &str) -> Result<()> {
        let save = self.need_save()?;
        self.need_list(save, id)?;
        let name = list_name(name)?;
        if self.name_taken(save, &name, Some(id))? {
            return invalid(format!("there is already a list called {name}"));
        }
        self.conn.execute("UPDATE shortlist_list SET name = ?1 WHERE list_id = ?2", params![name, id])?;
        Ok(())
    }

    /// Deletes a list and its entries (people's notes stay). False if there was no such list. The default list
    /// cannot be deleted: make another list the default first.
    pub fn shortlist_delete(&self, id: i64) -> Result<bool> {
        let save = self.need_save()?;
        let is_default: Option<bool> = self
            .conn
            .query_row("SELECT is_default FROM shortlist_list WHERE list_id = ?1 AND save_id = ?2", params![id, save], |r| r.get(0))
            .optional()?;
        match is_default {
            None => Ok(false),
            Some(true) => invalid("the default list cannot be deleted: make another list the default first"),
            Some(false) => {
                self.conn.execute("DELETE FROM shortlist_list WHERE list_id = ?1 AND save_id = ?2", params![id, save])?;
                Ok(true)
            }
        }
    }

    /// The save's default list. A scan makes it with the save, so it is always there; if it is ever missing (a
    /// database edited by hand) the save's oldest list becomes the default, or one called "Shortlist" is made.
    fn default_list(&self, save: i64) -> Result<i64> {
        let found = |c: &rusqlite::Connection| -> rusqlite::Result<Option<i64>> {
            c.query_row("SELECT list_id FROM shortlist_list WHERE save_id = ?1 AND is_default = 1", params![save], |r| r.get(0)).optional()
        };
        if let Some(id) = found(&self.conn)? {
            return Ok(id);
        }
        self.conn.execute(
            "UPDATE shortlist_list SET is_default = 1 WHERE list_id = (SELECT MIN(list_id) FROM shortlist_list WHERE save_id = ?1)",
            params![save],
        )?;
        if let Some(id) = found(&self.conn)? {
            return Ok(id);
        }
        self.conn.execute("INSERT INTO shortlist_list (save_id, name, is_default) VALUES (?1, ?2, 1)", params![save, DEFAULT_LIST])?;
        Ok(self.conn.last_insert_rowid())
    }

    /// Makes another list the save's default, the one a star adds to. The old default becomes an ordinary list
    /// (which can then be deleted). Making the default the default again changes nothing.
    pub fn shortlist_set_default(&self, id: i64) -> Result<()> {
        let save = self.need_save()?;
        self.need_list(save, id)?;
        // two steps in one transaction: the unique index allows only one default per save at any moment
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("UPDATE shortlist_list SET is_default = 0 WHERE save_id = ?1 AND is_default = 1", params![save])?;
        tx.execute("UPDATE shortlist_list SET is_default = 1 WHERE list_id = ?1", params![id])?;
        tx.commit()?;
        Ok(())
    }

    /// Puts a person on a list (`on`) or takes them off. With no list, the default list. Returns the id of the list
    /// changed. Idempotent.
    pub fn shortlist_set(&self, uid: u32, list: Option<i64>, on: bool) -> Result<i64> {
        let save = self.need_save()?;
        let id = match list {
            Some(id) => {
                self.need_list(save, id)?;
                id
            }
            None => self.default_list(save)?,
        };
        if on {
            self.need_person(uid)?;
            self.conn.execute(
                "INSERT INTO shortlist_entry (list_id, person_uid) VALUES (?1, ?2) ON CONFLICT DO NOTHING",
                params![id, uid],
            )?;
        } else {
            self.conn.execute("DELETE FROM shortlist_entry WHERE list_id = ?1 AND person_uid = ?2", params![id, uid])?;
        }
        Ok(id)
    }

    /// Takes a person off every list of the current save. Returns how many lists they were on.
    pub fn shortlist_clear(&self, uid: u32) -> Result<usize> {
        let save = self.need_save()?;
        Ok(self.conn.execute(
            "DELETE FROM shortlist_entry WHERE person_uid = ?1
               AND list_id IN (SELECT list_id FROM shortlist_list WHERE save_id = ?2)",
            params![uid, save],
        )?)
    }

    /// Puts several people on a list in one step (people already on it stay as they are; anyone who is not in the
    /// database is skipped). Returns how many were newly added.
    pub fn shortlist_add_many(&self, uids: &[u32], list: i64) -> Result<usize> {
        let save = self.need_save()?;
        self.need_list(save, list)?;
        bulk_check(uids)?;
        let tx = self.conn.unchecked_transaction()?;
        let mut added = 0;
        {
            let mut st = tx.prepare(
                "INSERT INTO shortlist_entry (list_id, person_uid)
                 SELECT ?1, ?2 WHERE EXISTS (SELECT 1 FROM person WHERE person_uid = ?2)
                 ON CONFLICT DO NOTHING",
            )?;
            for &u in uids {
                added += st.execute(params![list, u])?;
            }
        }
        tx.commit()?;
        Ok(added)
    }

    /// Takes several people off one list, or (with no list) off every list of the current save, in one step.
    /// Returns how many entries were removed.
    pub fn shortlist_remove_many(&self, uids: &[u32], list: Option<i64>) -> Result<usize> {
        let save = self.need_save()?;
        if let Some(l) = list {
            self.need_list(save, l)?;
        }
        bulk_check(uids)?;
        let tx = self.conn.unchecked_transaction()?;
        let mut removed = 0;
        for &u in uids {
            removed += match list {
                Some(l) => tx.execute("DELETE FROM shortlist_entry WHERE list_id = ?1 AND person_uid = ?2", params![l, u])?,
                None => tx.execute(
                    "DELETE FROM shortlist_entry WHERE person_uid = ?1
                       AND list_id IN (SELECT list_id FROM shortlist_list WHERE save_id = ?2)",
                    params![u, save],
                )?,
            };
        }
        tx.commit()?;
        Ok(removed)
    }

    /// Moves several people from one list to another in one step: each who is on `from` comes off it and goes on `to`
    /// (people not on `from` are left alone). Returns how many were moved.
    pub fn shortlist_move(&self, uids: &[u32], from: i64, to: i64) -> Result<usize> {
        let save = self.need_save()?;
        self.need_list(save, from)?;
        self.need_list(save, to)?;
        if from == to {
            return invalid("choose a different list to move them to");
        }
        bulk_check(uids)?;
        let tx = self.conn.unchecked_transaction()?;
        let mut moved = 0;
        for &u in uids {
            let off = tx.execute("DELETE FROM shortlist_entry WHERE list_id = ?1 AND person_uid = ?2", params![from, u])?;
            if off > 0 {
                tx.execute("INSERT INTO shortlist_entry (list_id, person_uid) VALUES (?1, ?2) ON CONFLICT DO NOTHING", params![to, u])?;
                moved += 1;
            }
        }
        tx.commit()?;
        Ok(moved)
    }

    /// The current save's lists this person is on, and the note on them.
    pub fn person_lists(&self, uid: u32) -> Result<PersonLists> {
        let Some(save) = self.current_save_id()? else { return Ok(PersonLists::default()) };
        let mut st = self.conn.prepare(
            "SELECT e.list_id FROM shortlist_entry e JOIN shortlist_list l ON l.list_id = e.list_id
             WHERE e.person_uid = ?1 AND l.save_id = ?2 ORDER BY e.list_id",
        )?;
        let lists = st.query_map(params![uid, save], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>()?;
        let note = self
            .conn
            .query_row("SELECT note FROM person_note WHERE save_id = ?1 AND person_uid = ?2", params![save, uid], |r| r.get(0))
            .optional()?;
        Ok(PersonLists { lists, note })
    }

    /// Sets the note on a person for the current save; empty (or only spaces) removes it.
    pub fn note_set(&self, uid: u32, note: &str) -> Result<()> {
        let save = self.need_save()?;
        let note = note.trim_end();
        if note.trim().is_empty() {
            self.conn.execute("DELETE FROM person_note WHERE save_id = ?1 AND person_uid = ?2", params![save, uid])?;
            return Ok(());
        }
        if note.chars().count() > MAX_NOTE {
            return invalid(format!("a note can be at most {MAX_NOTE} characters"));
        }
        self.need_person(uid)?;
        self.conn.execute(
            "INSERT INTO person_note (save_id, person_uid, note) VALUES (?1, ?2, ?3)
             ON CONFLICT (save_id, person_uid) DO UPDATE SET note = excluded.note, updated_at = datetime('now')",
            params![save, uid, note],
        )?;
        Ok(())
    }

    pub fn preset_save(&self, name: &str, subject: Subject, def: &PresetDef) -> Result<i64> {
        let name = name.trim();
        if name.is_empty() {
            return invalid("a preset needs a name");
        }
        // Reject a definition that could never run, so a saved preset is always loadable.
        let q = Query { filters: def.filters.clone(), sort: def.sort.clone(), then_by: def.then_by.clone(), offset: 0, limit: 1, columns: def.columns.clone() };
        match subject {
            Subject::Player => self.list_players(&q).map(|_| ())?,
            Subject::Staff => self.list_staff(&q).map(|_| ())?,
            Subject::Club => self.list_clubs(&q).map(|_| ())?,
        }
        // Names are unique over every list: the same name on another list would replace that list's view.
        let other: Option<String> = self
            .conn
            .query_row("SELECT target FROM filter_preset WHERE name = ?1 AND target <> ?2", params![name, subject.as_str()], |r| r.get(0))
            .optional()?;
        if let Some(target) = other {
            let list = match target.as_str() {
                "player" => "Players",
                "staff" => "Staff",
                "club" => "Clubs",
                t => t,
            };
            return invalid(format!("the {list} list already has a view called \"{name}\": choose another name"));
        }
        let json = serde_json::to_string(def).map_err(|e| StoreError::Invalid(e.to_string()))?;
        self.conn.execute(
            "INSERT INTO filter_preset (name, target, definition) VALUES (?1, ?2, ?3)
             ON CONFLICT (name) DO UPDATE SET target = excluded.target, definition = excluded.definition",
            params![name, subject.as_str(), json],
        )?;
        Ok(self.conn.query_row("SELECT preset_id FROM filter_preset WHERE name = ?1", params![name], |r| r.get(0))?)
    }

    pub fn presets(&self, subject: Option<Subject>) -> Result<Vec<Preset>> {
        let mut st = self
            .conn
            .prepare("SELECT preset_id, name, target, definition FROM filter_preset ORDER BY name COLLATE NOCASE")?;
        let rows = st
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?)))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let mut out = Vec::new();
        for (id, name, target, json) in rows {
            let Some(s) = Subject::parse(&target) else { continue };
            if subject.is_some_and(|want| want != s) {
                continue;
            }
            let def: PresetDef = serde_json::from_str(&json)
                .map_err(|e| StoreError::Invalid(format!("preset '{name}' is damaged: {e}")))?;
            out.push(Preset { id, name, subject: s, def });
        }
        Ok(out)
    }

    pub fn preset_delete(&self, id: i64) -> Result<bool> {
        Ok(self.conn.execute("DELETE FROM filter_preset WHERE preset_id = ?1", params![id])? > 0)
    }

    pub fn setting_get(&self, key: &str) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT value FROM setting WHERE key = ?1", params![key], |r| r.get(0))
            .optional()?)
    }

    pub fn setting_set(&self, key: &str, value: &str) -> Result<()> {
        if key.trim().is_empty() {
            return invalid("a setting needs a key");
        }
        self.conn.execute(
            "INSERT INTO setting (key, value) VALUES (?1, ?2)
             ON CONFLICT (key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    /// Marks a person as checked against the game, in the latest scan.
    pub fn verification_set(&self, uid: u32, result: VerificationResult, note: Option<&str>) -> Result<()> {
        let scan: Option<(i64, String)> = self
            .conn
            .query_row(
                "SELECT scan_id, layout_id FROM scan WHERE status = 'complete' ORDER BY scan_id DESC LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((scan_id, layout_id)) = scan else { return invalid("there is no scan yet") };
        let exists: bool = self
            .conn
            .query_row("SELECT 1 FROM person WHERE person_uid = ?1", params![uid], |_| Ok(true))
            .optional()?
            .unwrap_or(false);
        if !exists {
            return invalid(format!("nobody has id {uid}"));
        }
        self.conn.execute(
            "INSERT INTO verification (person_uid, scan_id, layout_id, result, note)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (person_uid) DO UPDATE SET scan_id = excluded.scan_id, layout_id = excluded.layout_id,
                 result = excluded.result, note = excluded.note, checked_at = datetime('now')",
            params![uid, scan_id, layout_id, result.as_str(), note],
        )?;
        Ok(())
    }

    pub fn verification_clear(&self, uid: u32) -> Result<bool> {
        Ok(self.conn.execute("DELETE FROM verification WHERE person_uid = ?1", params![uid])? > 0)
    }

    pub(crate) fn verification_get(&self, uid: u32) -> Result<Option<VerificationMark>> {
        Ok(self
            .conn
            .query_row(
                "SELECT result, note, checked_at, scan_id, layout_id FROM verification WHERE person_uid = ?1",
                params![uid],
                |r| {
                    Ok(VerificationMark {
                        result: r.get(0)?,
                        note: r.get(1)?,
                        checked_at: r.get(2)?,
                        scan_id: r.get(3)?,
                        layout_id: r.get(4)?,
                    })
                },
            )
            .optional()?)
    }

    /// Everyone marked so far, most recent first.
    pub fn verifications(&self) -> Result<Vec<VerificationEntry>> {
        let mut st = self.conn.prepare(
            "SELECT v.person_uid, p.display_name, p.kind, v.result, v.note, v.checked_at, v.scan_id, v.layout_id
             FROM verification v LEFT JOIN person p ON p.person_uid = v.person_uid
             ORDER BY v.checked_at DESC, v.person_uid",
        )?;
        let rows = st
            .query_map([], |r| {
                Ok(VerificationEntry {
                    uid: r.get(0)?,
                    name: r.get(1)?,
                    kind: r.get(2)?,
                    mark: VerificationMark {
                        result: r.get(3)?,
                        note: r.get(4)?,
                        checked_at: r.get(5)?,
                        scan_id: r.get(6)?,
                        layout_id: r.get(7)?,
                    },
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn verification_counts(&self) -> Result<VerificationCounts> {
        let (matches, mismatches) = self.conn.query_row(
            "SELECT IFNULL(SUM(result = 'match'), 0), IFNULL(SUM(result = 'mismatch'), 0) FROM verification",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok(VerificationCounts { matches, mismatches })
    }
}
