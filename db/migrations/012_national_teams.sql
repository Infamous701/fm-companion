-- Schema version 12: national teams (FM27 layout, found 2026-11-18 on 27.1; see docs/national-teams.md).
-- A nation has a men's and a women's set of national teams (senior, under-21 and so on, by the same team type
-- codes club teams use). They are not clubs, so they get their own tables. Both are current state, replaced on
-- every complete scan like `team`; empty until the next scan.

CREATE TABLE IF NOT EXISTS national_team (
    national_team_id INTEGER PRIMARY KEY,      -- store-assigned, stable within a scan
    nation_uid     INTEGER NOT NULL REFERENCES nation(nation_uid) ON DELETE CASCADE,
    is_women       INTEGER,                    -- 1 women's, 0 men's, NULL unknown
    team_type      INTEGER NOT NULL,           -- the club team type code: 0 senior, 10 under-21, ...
    reputation     INTEGER,
    competition_uid INTEGER REFERENCES competition(competition_uid),
    -- person uids; no foreign key: the people are written after the teams (as on `team`)
    captain_uid    INTEGER,
    vice_captain_uid INTEGER
);
CREATE INDEX IF NOT EXISTS national_team_nation ON national_team(nation_uid);

-- Who is in each national team's squad, in the game's order.
CREATE TABLE IF NOT EXISTS national_squad (
    national_team_id INTEGER NOT NULL REFERENCES national_team(national_team_id) ON DELETE CASCADE,
    person_uid     INTEGER NOT NULL REFERENCES person(person_uid) ON DELETE CASCADE,
    position       INTEGER NOT NULL,           -- 0-based place in the game's list
    PRIMARY KEY (national_team_id, person_uid)
);
CREATE INDEX IF NOT EXISTS national_squad_person ON national_squad(person_uid);

UPDATE schema_version SET version = 12;
