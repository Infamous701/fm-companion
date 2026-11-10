-- Schema version 3: indexes for filtering by division and by team.
-- "Players in the Premier League" goes division -> teams -> contracts -> people; without these
-- the last two steps scan every team and every contract. (A scan drops and rebuilds all indexes
-- of these tables around its bulk load, so they are kept up to date automatically.)

CREATE INDEX team_competition ON team(competition_uid);
CREATE INDEX contract_team ON contract(team_id);

UPDATE schema_version SET version = 3;
