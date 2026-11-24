-- Schema version 17: save-file short person ID (`person + 0x8`) and the picked 11 starter person_uids
-- aligned with `squad_tactic.positions` (comma-separated, empty entry when a slot has no player or short_id could not be matched).

ALTER TABLE person ADD COLUMN short_id INTEGER;
ALTER TABLE squad_tactic ADD COLUMN picked_players TEXT;

UPDATE schema_version SET version = 17;
