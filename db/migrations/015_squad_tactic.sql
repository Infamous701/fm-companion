-- Schema version 15: the shape of the user's tactic, read from the save file by the scan (docs/tactics.md).
-- One row per save: the last tactic read (name, the 11 in-possession positions comma-separated, when the save file was
-- written, when it was read) and a note about the latest attempt (null after a good read). Not replaced by a scan:
-- a failed read keeps the last good tactic and only sets the note.

CREATE TABLE IF NOT EXISTS squad_tactic (
    save_id        INTEGER PRIMARY KEY REFERENCES save(save_id) ON DELETE CASCADE,
    name           TEXT,
    positions      TEXT,
    saved_at       TEXT,
    read_at        TEXT,
    note           TEXT
);

UPDATE schema_version SET version = 15;
