-- Schema version 39: clear any fingerprints written by an early v38 backfill that stamped older saves with the
-- latest scan's player table; Store::open will immediately backfill only the latest scanned save.
UPDATE save SET fingerprint = NULL;
UPDATE schema_version SET version = 39;
