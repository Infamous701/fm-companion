-- Schema version 33: diff-only player attribute history per scan, written only when an attribute
-- changes compared to the previous scan of the same save. Storing both old_value and new_value
-- avoids writing millions of unchanged baseline rows on the first scan while allowing exact
-- net deltas over any timeframe window.
CREATE TABLE IF NOT EXISTS player_attribute_history (
    person_uid   INTEGER NOT NULL,
    scan_id      INTEGER NOT NULL REFERENCES scan(scan_id) ON DELETE CASCADE,
    attribute_id INTEGER NOT NULL REFERENCES attribute(attribute_id),
    old_value    INTEGER NOT NULL,
    new_value    INTEGER NOT NULL,
    PRIMARY KEY (person_uid, scan_id, attribute_id)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS player_attribute_history_scan ON player_attribute_history(scan_id);
UPDATE schema_version SET version = 33;
