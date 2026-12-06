-- Schema version 29: the club's weekly payroll as the game counts it (pounds, bonuses included), read from the club
-- finance object (layout `club_finance.wage_payroll`, found 2026-12-05 and checked against the user's Finances screen).
-- club.wage_budget (a column since version 1) is filled from version 29 too, from `club_finance.wage_budget`.
ALTER TABLE club ADD COLUMN wage_payroll INTEGER;
UPDATE schema_version SET version = 29;
