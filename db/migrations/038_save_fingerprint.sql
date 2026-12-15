-- Schema version 38: world fingerprint on each save (active young players & regens' [person_uid, pa] pairs,
-- refreshed on each scan) so renamed or Cloud/Local-moved saves can be detected and linked back to their original
-- career, plus dismissed-match records when the user chooses to keep a forked save separate.
ALTER TABLE save ADD COLUMN fingerprint TEXT;

CREATE TABLE IF NOT EXISTS save_dismissed_match (
    save_id       INTEGER NOT NULL REFERENCES save(save_id) ON DELETE CASCADE,
    other_save_id INTEGER NOT NULL REFERENCES save(save_id) ON DELETE CASCADE,
    PRIMARY KEY (save_id, other_save_id)
) WITHOUT ROWID;

UPDATE schema_version SET version = 38;
