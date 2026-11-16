-- Schema version 10: every save has exactly one default shortlist, the one a star adds to.
-- User data: a scan never changes what is on a list. A scan only makes the default list when a save has none.

ALTER TABLE shortlist_list ADD COLUMN is_default INTEGER NOT NULL DEFAULT 0;

-- A save's oldest list becomes its default (before this version the star used the oldest list) ...
UPDATE shortlist_list SET is_default = 1
 WHERE list_id = (SELECT MIN(l.list_id) FROM shortlist_list l WHERE l.save_id = shortlist_list.save_id);

-- ... and a save with no list gets one, called "Shortlist".
INSERT INTO shortlist_list (save_id, name, is_default)
    SELECT save_id, 'Shortlist', 1 FROM save
     WHERE NOT EXISTS (SELECT 1 FROM shortlist_list l WHERE l.save_id = save.save_id);

-- At most one default per save (the store moves the flag in two steps, clearing it first).
CREATE UNIQUE INDEX shortlist_list_default ON shortlist_list(save_id) WHERE is_default = 1;

UPDATE schema_version SET version = 10;
