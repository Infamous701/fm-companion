-- Schema version 22: team mentality and active team instructions decoded from the tactic header in the save file.
-- `mentality` is a plain label ("Balanced", "Positive", ...); `instructions` is a JSON array of instruction labels.
-- Both are NULL on rows written before schema 22.

ALTER TABLE squad_tactic ADD COLUMN mentality TEXT;
ALTER TABLE squad_tactic ADD COLUMN instructions TEXT;

UPDATE schema_version SET version = 22;
