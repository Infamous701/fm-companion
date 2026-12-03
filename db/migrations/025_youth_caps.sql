-- Schema version 25: youth international caps and goals on every person (layout `person.youth_caps`,
-- `person.youth_goals`), next to the senior record of version 24. Filled by the next scan.

ALTER TABLE person ADD COLUMN youth_caps INTEGER;
ALTER TABLE person ADD COLUMN youth_goals INTEGER;

UPDATE schema_version SET version = 25;
