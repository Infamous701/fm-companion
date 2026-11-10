-- Schema version 2: the user's record of what they have checked against the game.
-- User data: a scan never touches it (like shortlist, filter_preset and setting).

CREATE TABLE verification (
    person_uid     INTEGER PRIMARY KEY,         -- one current mark per person; marking again replaces it
    scan_id        INTEGER NOT NULL REFERENCES scan(scan_id) ON DELETE CASCADE,
    layout_id      TEXT NOT NULL,               -- the layout the checked scan was read with
    result         TEXT NOT NULL CHECK (result IN ('match', 'mismatch')),
    note           TEXT,
    checked_at     TEXT NOT NULL DEFAULT (datetime('now'))
) WITHOUT ROWID;

UPDATE schema_version SET version = 2;
