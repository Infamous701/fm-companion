-- Schema version 32: what is left of the club's transfer budget and what it has spent this season (pounds), the
-- game's "Available Budget" and "Spent This Season" (layout `club_finance.transfer_available` / `transfer_spent`,
-- found 2026-12-05 and checked against the user's Finances screen). Filled from the next scan.
ALTER TABLE club ADD COLUMN transfer_available INTEGER;
ALTER TABLE club ADD COLUMN transfer_spent INTEGER;
UPDATE schema_version SET version = 32;
