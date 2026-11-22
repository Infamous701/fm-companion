-- Schema version 16: the 11 in-possession role names of the user's tactic, comma-separated (empty entry when unknown),
-- aligned with `positions`. NULL on rows written before schema 16 (those fall back to each player's best role).

ALTER TABLE squad_tactic ADD COLUMN roles TEXT;

UPDATE schema_version SET version = 16;
