-- Schema version 11: a save is identified by the game's save name and its Cloud/Local flag, not by the manager's name.
-- Two careers may have a manager with the same name. `manager_name` stays as a label; `save_name` (the
-- loaded save's file name, read from the game) is the identity. A scan adopts the existing save with its
-- manager name and no save name yet (see write.rs), so every save keeps its lists, notes and history.
--
-- SQLite cannot drop a UNIQUE constraint in place, so `save` is rebuilt (SQLite's documented steps).
-- Every row keeps its save_id, so the tables that point at `save` are untouched. The runner turns foreign
-- keys off for this migration (the PRAGMA does nothing inside a transaction), because dropping `save` with
-- them on would cascade-delete scans, lists and notes, and checks them before it commits.

CREATE TABLE save_new (
    save_id        INTEGER PRIMARY KEY,
    manager_name   TEXT NOT NULL,
    label          TEXT,
    created_at     TEXT NOT NULL DEFAULT (datetime('now')),
    save_name      TEXT,                       -- the game's save name; NULL until a scan has read it
    cloud          INTEGER                     -- 1 Cloud save, 0 Local save; NULL until a scan has read it
);

INSERT INTO save_new (save_id, manager_name, label, created_at)
    SELECT save_id, manager_name, label, created_at FROM save;

DROP TABLE save;
ALTER TABLE save_new RENAME TO save;

-- One save per save name, ignoring case (Windows file names are case-insensitive). Any number have none.
-- The game allows one save name in Cloud and one in Local, so the flag is part of the identity: a name may appear
-- once per flag value, with "unknown" counting as a value of its own.
CREATE UNIQUE INDEX save_name_unique ON save(save_name COLLATE NOCASE, COALESCE(cloud, -1)) WHERE save_name IS NOT NULL;
CREATE INDEX save_manager ON save(manager_name);

UPDATE schema_version SET version = 11;
