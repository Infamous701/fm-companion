-- Schema version 7: more of each club's first team, computed once per scan with the first-team size and
-- average CA (lib.rs CLUB_FIRST_TEAM_SQL): average potential, average age at the in-game date, and the
-- head coach (the first team's staff member whose contract job is Head Coach, code 16).

ALTER TABLE club ADD COLUMN first_team_avg_pa REAL;   -- NULL if no first-team players
ALTER TABLE club ADD COLUMN first_team_avg_age REAL;  -- years, with a fraction; NULL if no first-team players
ALTER TABLE club ADD COLUMN head_coach_uid INTEGER;   -- person_uid; NULL if none

UPDATE schema_version SET version = 7;
