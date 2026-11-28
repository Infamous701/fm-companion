-- Schema version 21: staff job suitability scores (`staff_job_score`) and `best_job` / `best_job_score` on `staff`.
-- Computed from `fm-store::staff_jobs` during scans and upgrades so Staff queries can filter and sort
-- by job rating (CA and PA) alongside willingness (`staff_job_preference`).

ALTER TABLE staff ADD COLUMN best_job TEXT;
ALTER TABLE staff ADD COLUMN best_job_score REAL;

CREATE TABLE IF NOT EXISTS staff_job_score (
    person_uid  INTEGER NOT NULL REFERENCES staff(person_uid) ON DELETE CASCADE,
    job_id      TEXT NOT NULL,
    score       REAL NOT NULL,
    score_at_pa REAL,
    PRIMARY KEY (person_uid, job_id)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS staff_job_score_lookup ON staff_job_score(job_id, score);
CREATE INDEX IF NOT EXISTS staff_job_score_pa ON staff_job_score(job_id, score_at_pa);

UPDATE schema_version SET version = 21;
