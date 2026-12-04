-- Schema version 28: the injuries each player has now, read from the game (layout `player.injuries` -> `injury_list`
-- -> `injury`, named by `injury_type`; found 2026-12-04, checked against the game's Medical Centre). Current state,
-- refilled by every scan like player_trait; empty until the next scan.
CREATE TABLE IF NOT EXISTS player_injury (
    person_uid     INTEGER NOT NULL REFERENCES player(person_uid) ON DELETE CASCADE,
    seq            INTEGER NOT NULL,  -- the game's order in the player's list, from 0
    name           TEXT NOT NULL,     -- the game's short name, e.g. 'ruptured Achilles tendon'
    start_date     TEXT,              -- ISO date it happened
    days_to_return INTEGER NOT NULL,  -- start_date + this: he returns from injury (training, not yet fully fit)
    days_out       INTEGER NOT NULL,  -- start_date + this: fully fit
    treatment      INTEGER NOT NULL,  -- the game's code: 1 Physio, 2 Specialist (others not named)
    PRIMARY KEY (person_uid, seq)
) WITHOUT ROWID;
UPDATE schema_version SET version = 28;
