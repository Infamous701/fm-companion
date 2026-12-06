-- Schema version 31: what a scan could not read, as the plain sentences the app shows (one per line; NULL when the
-- scan read everything). Written at the end of the scan, shown on the Database screen with the latest scan.
ALTER TABLE scan ADD COLUMN warnings TEXT;
UPDATE schema_version SET version = 31;
