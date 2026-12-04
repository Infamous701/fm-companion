-- Schema version 26: where the stored tactic came from. 'game' = read from the running game's memory (live: edits
-- show before the game is saved, and Cloud saves work); 'save' = read from the Local .fm save file (as of its last
-- save). Rows from before this version were all read from the save file.

ALTER TABLE squad_tactic ADD COLUMN source TEXT;
UPDATE squad_tactic SET source = 'save' WHERE name IS NOT NULL;

UPDATE schema_version SET version = 26;
