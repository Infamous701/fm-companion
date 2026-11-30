-- Schema version 23: per-player content hashes for incremental scan writes.
-- `attrs_hash` hashes attributes + position ratings; `roles_hash` hashes inputs to role scores & 3Y forecast.
-- Both are NULL on rows written before schema 23 (the next scan populates them and subsequent scans diff against them).

ALTER TABLE player ADD COLUMN attrs_hash INTEGER;
ALTER TABLE player ADD COLUMN roles_hash INTEGER;

UPDATE schema_version SET version = 23;
