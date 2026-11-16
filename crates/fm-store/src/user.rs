//! The user's own data: shortlist, saved filters, settings and verification marks. A scan never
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

// ---- shortlist and presets

#[cfg_attr(feature = "ts", derive(ts_rs::TS))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ShortlistEntry {
    pub uid: u32,
    /// `None` when the person is no longer in the latest scan.
    pub name: Option<String>,
    pub kind: Option<String>,
    pub club: Option<String>,
    pub note: Option<String>,
    pub added_at: String,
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

    pub fn shortlist_add(&self, uid: u32, note: Option<&str>) -> Result<()> {
        let save = self.need_save()?;
        let exists: bool = self
            .conn
            .query_row("SELECT 1 FROM person WHERE person_uid = ?1", params![uid], |_| Ok(true))
            .optional()?
            .unwrap_or(false);
        if !exists {
            return invalid(format!("nobody has id {uid}"));
        }
        self.conn.execute(
            "INSERT INTO shortlist (save_id, person_uid, note) VALUES (?1, ?2, ?3)
             ON CONFLICT (save_id, person_uid) DO UPDATE SET note = excluded.note",
            params![save, uid, note],
        )?;
        Ok(())
    }

    pub fn shortlist_remove(&self, uid: u32) -> Result<bool> {
        let save = self.need_save()?;
        let n = self.conn.execute(
            "DELETE FROM shortlist WHERE save_id = ?1 AND person_uid = ?2",
            params![save, uid],
        )?;
        Ok(n > 0)
    }

    pub fn shortlist(&self) -> Result<Vec<ShortlistEntry>> {
        let Some(save) = self.current_save_id()? else { return Ok(Vec::new()) };
        let mut st = self.conn.prepare(
            "SELECT s.person_uid, p.display_name, p.kind, cl.name, s.note, s.added_at
             FROM shortlist s
             LEFT JOIN person p ON p.person_uid = s.person_uid
             LEFT JOIN contract co ON co.person_uid = s.person_uid
             LEFT JOIN club cl ON cl.club_uid = co.club_uid
             WHERE s.save_id = ?1 ORDER BY s.added_at DESC, s.person_uid",
        )?;
        let rows = st
            .query_map(params![save], |r| {
                Ok(ShortlistEntry {
                    uid: r.get(0)?,
                    name: r.get(1)?,
                    kind: r.get(2)?,
                    club: r.get(3)?,
                    note: r.get(4)?,
                    added_at: r.get(5)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Which of `uids` are on the shortlist (for the stars in a list).
    pub fn shortlisted(&self, uids: &[u32]) -> Result<Vec<u32>> {
        let Some(save) = self.current_save_id()? else { return Ok(Vec::new()) };
        let mut st = self
            .conn
            .prepare("SELECT 1 FROM shortlist WHERE save_id = ?1 AND person_uid = ?2")?;
        let mut out = Vec::new();
        for &u in uids {
            if st.query_row(params![save, u], |_| Ok(())).optional()?.is_some() {
                out.push(u);
            }
        }
        Ok(out)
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
