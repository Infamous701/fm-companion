-- Schema version 14: every player's role scores (milestone 4, docs/superpowers/specs/2026-11-19-milestone-4-squad-design.md).
-- One row per player, per position rated 12+ and per role the game offers there, computed from the attributes and
-- position ratings by fm-store's role_scores (the same function the profile uses) and replaced by every scan.
-- score_at_pa is the same role with his attributes at PA (null when PA is not above CA or there is no birth date).
-- Current state only, no history. Empty until the next scan.

CREATE TABLE IF NOT EXISTS player_role (
    person_uid     INTEGER NOT NULL REFERENCES player(person_uid) ON DELETE CASCADE,
    position       TEXT NOT NULL,
    role           TEXT NOT NULL,
    score          REAL NOT NULL,
    score_at_pa    REAL,
    PRIMARY KEY (person_uid, position, role)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS player_role_score ON player_role(role, position, score);
CREATE INDEX IF NOT EXISTS player_role_at_pa ON player_role(role, position, score_at_pa);

UPDATE schema_version SET version = 14;
