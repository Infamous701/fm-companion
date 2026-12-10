-- Schema version 37: a value for players who are not for sale, which the game does not give (its value field holds the
-- "Not For Sale" marker). `player.value` then holds either the last value the game gave him earlier in the same save,
-- with the in-game date of that scan in `value_as_of`, or the app's estimate (`models/fm27-value.json`, docs/value.md),
-- with `value_as_of` NULL; `value_is_estimate` is 1 in both cases. Filled by every scan; NULL until the next scan.
ALTER TABLE player ADD COLUMN value_as_of TEXT;
UPDATE schema_version SET version = 37;
