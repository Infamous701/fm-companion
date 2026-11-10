-- Schema version 4: the size and strength of each club's first team, computed once per scan
-- (like player.best_position) instead of on every query. A scan fills these after loading the
-- people; the store fills them when it upgrades a database that already holds a scan.

ALTER TABLE club ADD COLUMN first_team_players INTEGER NOT NULL DEFAULT 0;  -- people with a first-team contract
ALTER TABLE club ADD COLUMN first_team_avg_ca REAL;                          -- their average current ability; NULL if none

UPDATE schema_version SET version = 4;
