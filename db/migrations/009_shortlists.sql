-- Schema version 9: several named shortlists per save, and one note per person.
-- User data: a scan never touches it. The single shortlist of version 1 (unused by the app) is moved
-- into a list called "Shortlist", its notes into person_note, and dropped.

CREATE TABLE shortlist_list (
    list_id        INTEGER PRIMARY KEY,
    save_id        INTEGER NOT NULL REFERENCES save(save_id) ON DELETE CASCADE,
    name           TEXT NOT NULL,
    created_at     TEXT NOT NULL DEFAULT (datetime('now'))
);
-- A save's list names are unique, ignoring case.
CREATE UNIQUE INDEX shortlist_list_name ON shortlist_list(save_id, name COLLATE NOCASE);

-- Who is on which list. No foreign key to person: people are replaced by every scan, and someone who
-- has left the game stays on the list.
CREATE TABLE shortlist_entry (
    list_id        INTEGER NOT NULL REFERENCES shortlist_list(list_id) ON DELETE CASCADE,
    person_uid     INTEGER NOT NULL,
    added_at       TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (list_id, person_uid)
) WITHOUT ROWID;
CREATE INDEX shortlist_entry_person ON shortlist_entry(person_uid);

-- The user's note on a person, one per save (about the person, whichever lists they are on).
CREATE TABLE person_note (
    save_id        INTEGER NOT NULL REFERENCES save(save_id) ON DELETE CASCADE,
    person_uid     INTEGER NOT NULL,
    note           TEXT NOT NULL,
    updated_at     TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (save_id, person_uid)
) WITHOUT ROWID;

INSERT INTO shortlist_list (save_id, name, created_at)
    SELECT save_id, 'Shortlist', MIN(added_at) FROM shortlist GROUP BY save_id;
INSERT INTO shortlist_entry (list_id, person_uid, added_at)
    SELECT l.list_id, s.person_uid, s.added_at FROM shortlist s JOIN shortlist_list l ON l.save_id = s.save_id;
INSERT INTO person_note (save_id, person_uid, note, updated_at)
    SELECT save_id, person_uid, note, added_at FROM shortlist WHERE note IS NOT NULL AND trim(note) <> '';
DROP TABLE shortlist;

UPDATE schema_version SET version = 9;
