-- Schema version 19: 3-year forecast CA on player.
-- Computed from the 3-year forecast model (predict_in_years(&inp, 3)) during scans and upgrades,
-- so Players queries can filter and sort by forecast ability alongside CA and PA.

ALTER TABLE player ADD COLUMN forecast_ca INTEGER;
CREATE INDEX IF NOT EXISTS player_forecast_ca ON player(forecast_ca);

UPDATE schema_version SET version = 19;
