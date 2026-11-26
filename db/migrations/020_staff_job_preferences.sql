-- Schema version 20: full 15-entry staff job-preference (willingness) table from FM's memory.
-- Stores non-zero entries (rating 1-20) per staff member so the profile can show FM's Preferred Jobs
-- list alongside attribute-fit top jobs.

CREATE TABLE IF NOT EXISTS staff_job_preference (
    person_uid INTEGER NOT NULL REFERENCES staff(person_uid) ON DELETE CASCADE,
    job_index  INTEGER NOT NULL,
    rating     INTEGER NOT NULL,
    PRIMARY KEY (person_uid, job_index)
) WITHOUT ROWID;

UPDATE schema_version SET version = 20;
