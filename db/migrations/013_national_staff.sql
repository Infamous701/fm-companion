-- Schema version 13: national team staff (FM27 layout, found 2026-11-18 on 27.1; see docs/national-teams.md).
-- A national job is a contract of its own (the game's FULL_CONTRACT or BASIC_CONTRACT naming a national team), not the
-- person's club contract, so it gets its own table. Current state, replaced on every complete scan; empty until the
-- next scan.

CREATE TABLE IF NOT EXISTS national_staff (
    national_team_id INTEGER NOT NULL REFERENCES national_team(national_team_id) ON DELETE CASCADE,
    person_uid     INTEGER NOT NULL REFERENCES person(person_uid) ON DELETE CASCADE,
    job_type       INTEGER NOT NULL,           -- the contract job code (16 head coach, 20 assistant manager, ...)
    PRIMARY KEY (national_team_id, person_uid, job_type)
);
CREATE INDEX IF NOT EXISTS national_staff_person ON national_staff(person_uid);

UPDATE schema_version SET version = 13;
