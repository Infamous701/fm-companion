-- Schema version 24: international caps and goals (every person; staff keep their playing record), and
-- player traits (the game's preferred moves), read from the person part (layout `person.intl_caps`,
-- `person.intl_goals`, `person.traits`). Both are filled by the next scan.

ALTER TABLE person ADD COLUMN intl_caps INTEGER;
ALTER TABLE person ADD COLUMN intl_goals INTEGER;

-- One row per trait a player has. `trait` is the layout's key name (e.g. 'cuts_inside_from_right_wing');
-- `bit` is its bit in the game's flag word, kept so a renamed key needs no rescan.
CREATE TABLE IF NOT EXISTS player_trait (
    person_uid INTEGER NOT NULL REFERENCES player(person_uid) ON DELETE CASCADE,
    bit        INTEGER NOT NULL,
    trait      TEXT NOT NULL,
    PRIMARY KEY (person_uid, bit)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS player_trait_lookup ON player_trait(trait);

UPDATE schema_version SET version = 24;
