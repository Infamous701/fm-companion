-- Schema version 36: each player's condition and match sharpness as the game stores them, 0-10000 (FM shows them as a
-- percentage), read from player + 0x25C (layout player.condition, checked against the game 2026-12-06) and + 0x258
-- (player.match_sharpness). Not shown in the app yet. NULL until the next scan.
ALTER TABLE player ADD COLUMN condition INTEGER;
ALTER TABLE player ADD COLUMN match_sharpness INTEGER;
UPDATE schema_version SET version = 36;
