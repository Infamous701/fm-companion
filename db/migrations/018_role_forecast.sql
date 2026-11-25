-- Schema version 18: 3-year forecast role score on player_role.
-- Computed from the 3-year forecast model and projected attributes, stored alongside score and score_at_pa
-- so Players queries can filter and sort by forecast role ratings in SQL.

ALTER TABLE player_role ADD COLUMN score_forecast REAL;
CREATE INDEX IF NOT EXISTS player_role_forecast ON player_role(role, position, score_forecast);

UPDATE schema_version SET version = 18;
