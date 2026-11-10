-- FM companion app: SQLite schema, version 1.
-- The scanner writes; the UI reads. Money is whole pounds (GBP) as stored by the game.
-- Attributes are stored on the 1-20 scale as the game shows them (the scanner converts).
-- Attribute rows refer to names by a small integer id (table attribute); the v_*_attribute views
-- give the names back.

PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;

-- One row per save/career the user scans. Keeps histories of different saves apart.
CREATE TABLE save (
    save_id        INTEGER PRIMARY KEY,
    manager_name   TEXT NOT NULL,
    label          TEXT,
    created_at     TEXT NOT NULL DEFAULT (datetime('now')),
    UNIQUE (manager_name)
);

-- One row per scan (F9 / "New data").
CREATE TABLE scan (
    scan_id        INTEGER PRIMARY KEY,
    save_id        INTEGER NOT NULL REFERENCES save(save_id) ON DELETE CASCADE,
    game           TEXT NOT NULL,              -- 'FM26', 'FM27'
    game_version   TEXT NOT NULL,              -- game_plugin version, e.g. '27.0.1.0'
    layout_id      TEXT NOT NULL,              -- layout file used, e.g. 'fm27-27.0'
    layout_verified INTEGER NOT NULL DEFAULT 1, -- 0 = version mismatch, data may be wrong
    game_date      TEXT,                       -- in-game date, ISO yyyy-mm-dd
    scanned_at     TEXT NOT NULL DEFAULT (datetime('now')),
    duration_ms    INTEGER,
    player_count   INTEGER,
    staff_count    INTEGER,
    club_count     INTEGER,
    my_club_uid    INTEGER,
    status         TEXT NOT NULL DEFAULT 'running' CHECK (status IN ('running','complete','failed')),
    error          TEXT
);
CREATE INDEX scan_save_date ON scan(save_id, game_date);

-- Attribute names, one id each. Kept across scans (ids stay stable for saved filters); a scan
-- adds any name it has not seen. Players and staff have separate names ('determination' exists
-- for both).
CREATE TABLE attribute (
    attribute_id   INTEGER PRIMARY KEY,
    applies_to     TEXT NOT NULL CHECK (applies_to IN ('player','staff')),
    name           TEXT NOT NULL,              -- key from the layout file, e.g. 'pace'
    UNIQUE (applies_to, name)
);

-- ---------- Reference data (replaced on every complete scan) ----------

CREATE TABLE nation (
    nation_uid     INTEGER PRIMARY KEY,
    name           TEXT NOT NULL,
    short_name     TEXT,
    is_eu          INTEGER                     -- NULL = unknown (no offset known yet)
);

CREATE TABLE competition (
    competition_uid INTEGER PRIMARY KEY,
    name           TEXT NOT NULL,
    short_name     TEXT,
    nation_uid     INTEGER REFERENCES nation(nation_uid)
);

CREATE TABLE club (
    club_uid       INTEGER PRIMARY KEY,
    name           TEXT NOT NULL,
    short_name     TEXT,
    nation_uid     INTEGER REFERENCES nation(nation_uid),
    -- Later milestones (offsets not known yet): finances and facilities.
    balance        INTEGER,
    transfer_budget INTEGER,
    wage_budget    INTEGER,
    training_facilities INTEGER,
    youth_facilities INTEGER
);
CREATE INDEX club_name ON club(name COLLATE NOCASE);

CREATE TABLE team (
    team_id        INTEGER PRIMARY KEY,        -- scanner-assigned, stable within a scan
    club_uid       INTEGER NOT NULL REFERENCES club(club_uid) ON DELETE CASCADE,
    team_type      INTEGER NOT NULL,           -- 0 first team, ~3 reserves, >=10 youth
    reputation     INTEGER,
    competition_uid INTEGER REFERENCES competition(competition_uid)
);
CREATE INDEX team_club ON team(club_uid);

-- ---------- People (current state, replaced on every complete scan) ----------

CREATE TABLE person (
    person_uid     INTEGER PRIMARY KEY,        -- the game's unique ID
    kind           TEXT NOT NULL CHECK (kind IN ('player','staff','player_staff')),
    first_name     TEXT,
    last_name      TEXT,
    common_name    TEXT,
    display_name   TEXT NOT NULL,              -- what the game shows; used by search and "Open in FM"
    name_is_unique INTEGER NOT NULL DEFAULT 1, -- 0 = another person has the same display name
    birth_date     TEXT,
    is_female      INTEGER NOT NULL DEFAULT 0,
    nation_uid     INTEGER REFERENCES nation(nation_uid),
    second_nation_uid INTEGER REFERENCES nation(nation_uid),
    -- Hidden personality, 1-20
    adaptability INTEGER, ambition INTEGER, loyalty INTEGER, pressure INTEGER,
    professionalism INTEGER, sportsmanship INTEGER, temperament INTEGER, controversy INTEGER
);
CREATE INDEX person_name ON person(display_name COLLATE NOCASE);
CREATE INDEX person_nation ON person(nation_uid);

CREATE TABLE contract (
    person_uid     INTEGER PRIMARY KEY REFERENCES person(person_uid) ON DELETE CASCADE,
    team_id        INTEGER REFERENCES team(team_id),
    club_uid       INTEGER REFERENCES club(club_uid),   -- denormalised for fast club filters
    loan_from_club_uid INTEGER REFERENCES club(club_uid),
    job_type       INTEGER,
    weekly_wage    INTEGER,
    expires_on     TEXT,
    squad_number   INTEGER,
    transfer_listed INTEGER NOT NULL DEFAULT 0,
    listed_by_request INTEGER NOT NULL DEFAULT 0,
    not_for_sale   INTEGER NOT NULL DEFAULT 0,
    release_clause_set INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX contract_club ON contract(club_uid);
CREATE INDEX contract_expiry ON contract(expires_on);

CREATE TABLE player (
    person_uid     INTEGER PRIMARY KEY REFERENCES person(person_uid) ON DELETE CASCADE,
    current_ability INTEGER NOT NULL,
    potential_ability INTEGER NOT NULL,
    home_reputation INTEGER, current_reputation INTEGER, world_reputation INTEGER,
    height_cm      INTEGER,
    left_foot      INTEGER, right_foot INTEGER,
    morale         INTEGER,
    value          INTEGER,                    -- read from memory; NULL when the game stores none
    value_is_estimate INTEGER NOT NULL DEFAULT 0,
    best_position  TEXT,                       -- computed by the scanner from player_position
    meta_score     REAL                        -- computed after the scan by the model library
);
CREATE INDEX player_ca ON player(current_ability);
CREATE INDEX player_pa ON player(potential_ability);
CREATE INDEX player_value ON player(value);

-- 15 rows per player: GK SW DL DC DR DM ML MC MR AML AMC AMR ST WBL WBR
CREATE TABLE player_position (
    person_uid     INTEGER NOT NULL REFERENCES player(person_uid) ON DELETE CASCADE,
    position       TEXT NOT NULL,
    rating         INTEGER NOT NULL,           -- 0-20
    PRIMARY KEY (person_uid, position)
) WITHOUT ROWID;
CREATE INDEX player_position_lookup ON player_position(position, rating);

-- Tall table: one row per player per attribute. New attributes need no schema change.
CREATE TABLE player_attribute (
    person_uid     INTEGER NOT NULL REFERENCES player(person_uid) ON DELETE CASCADE,
    attribute_id   INTEGER NOT NULL REFERENCES attribute(attribute_id),
    value          INTEGER NOT NULL,           -- 1-20
    PRIMARY KEY (person_uid, attribute_id)
) WITHOUT ROWID;
CREATE INDEX player_attribute_lookup ON player_attribute(attribute_id, value);

CREATE TABLE staff (
    person_uid     INTEGER PRIMARY KEY REFERENCES person(person_uid) ON DELETE CASCADE,
    current_ability INTEGER NOT NULL,
    potential_ability INTEGER NOT NULL,
    home_reputation INTEGER, current_reputation INTEGER, world_reputation INTEGER,
    preferred_job  INTEGER                     -- highest entry of the job-preference table
);
CREATE INDEX staff_ca ON staff(current_ability);

CREATE TABLE staff_attribute (
    person_uid     INTEGER NOT NULL REFERENCES staff(person_uid) ON DELETE CASCADE,
    attribute_id   INTEGER NOT NULL REFERENCES attribute(attribute_id),
    value          INTEGER NOT NULL,           -- as the game shows it
    PRIMARY KEY (person_uid, attribute_id)
) WITHOUT ROWID;
CREATE INDEX staff_attribute_lookup ON staff_attribute(attribute_id, value);

-- ---------- History (append-only; powers growth and "new since last scan") ----------

-- One row per person per scan, written only when something changed since the last row.
CREATE TABLE person_snapshot (
    person_uid     INTEGER NOT NULL,
    scan_id        INTEGER NOT NULL REFERENCES scan(scan_id) ON DELETE CASCADE,
    current_ability INTEGER NOT NULL,
    potential_ability INTEGER NOT NULL,
    value          INTEGER,
    club_uid       INTEGER,
    PRIMARY KEY (person_uid, scan_id)
) WITHOUT ROWID;
CREATE INDEX person_snapshot_scan ON person_snapshot(scan_id);

-- ---------- User data (never touched by a scan) ----------

CREATE TABLE shortlist (
    save_id        INTEGER NOT NULL REFERENCES save(save_id) ON DELETE CASCADE,
    person_uid     INTEGER NOT NULL,
    note           TEXT,
    added_at       TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (save_id, person_uid)
) WITHOUT ROWID;

CREATE TABLE filter_preset (
    preset_id      INTEGER PRIMARY KEY,
    name           TEXT NOT NULL UNIQUE,
    target         TEXT NOT NULL CHECK (target IN ('player','staff','club')),
    definition     TEXT NOT NULL               -- JSON list of {field, operator, value}
);

CREATE TABLE setting (
    key            TEXT PRIMARY KEY,
    value          TEXT NOT NULL
) WITHOUT ROWID;

CREATE TABLE schema_version (version INTEGER NOT NULL);
INSERT INTO schema_version VALUES (1);

-- ---------- Views the UI queries ----------

-- Attribute rows with their names: WHERE attribute = 'pace' AND value >= 15 still uses the
-- (attribute_id, value) index.
CREATE VIEW v_player_attribute AS
SELECT pa.person_uid, a.name AS attribute, pa.value
FROM player_attribute pa JOIN attribute a ON a.attribute_id = pa.attribute_id;

CREATE VIEW v_staff_attribute AS
SELECT sa.person_uid, a.name AS attribute, sa.value
FROM staff_attribute sa JOIN attribute a ON a.attribute_id = sa.attribute_id;

CREATE VIEW v_player AS
SELECT pe.person_uid, pe.display_name, pe.name_is_unique, pe.birth_date,
       n.name AS nation, pl.current_ability, pl.potential_ability, pl.best_position,
       pl.value, pl.value_is_estimate, pl.meta_score,
       co.club_uid, cl.name AS club, co.weekly_wage, co.expires_on,
       co.transfer_listed, co.not_for_sale, t.team_type, comp.name AS competition
FROM player pl
JOIN person pe         ON pe.person_uid = pl.person_uid
LEFT JOIN nation n     ON n.nation_uid = pe.nation_uid
LEFT JOIN contract co  ON co.person_uid = pl.person_uid
LEFT JOIN club cl      ON cl.club_uid = co.club_uid
LEFT JOIN team t       ON t.team_id = co.team_id
LEFT JOIN competition comp ON comp.competition_uid = t.competition_uid;

CREATE VIEW v_club AS
SELECT c.club_uid, c.name, c.short_name, n.name AS nation,
       ft.reputation, comp.name AS competition,
       (SELECT COUNT(*) FROM contract co JOIN player p ON p.person_uid = co.person_uid
         WHERE co.club_uid = c.club_uid) AS player_count,
       (SELECT ROUND(AVG(p.current_ability),1) FROM contract co JOIN player p ON p.person_uid = co.person_uid
         JOIN team t ON t.team_id = co.team_id
         WHERE co.club_uid = c.club_uid AND t.team_type = 0) AS first_team_avg_ca,
       c.balance, c.transfer_budget, c.wage_budget
FROM club c
LEFT JOIN nation n ON n.nation_uid = c.nation_uid
LEFT JOIN team ft  ON ft.club_uid = c.club_uid AND ft.team_type = 0
LEFT JOIN competition comp ON comp.competition_uid = ft.competition_uid;
