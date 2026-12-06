-- Schema version 30: players' statistics per season, read from the game's season statistics file through its index in
-- memory (layout `season_stats`, `season_stats_record`; player.stats_row; found 2026-12-05, checked against the
-- Career screen, docs/season-stats.md). Only competitive records (league, cup and the other kinds the game stores; not
-- non-competitive) of the last and the current season, with at least one appearance. Current state, refilled by every
-- scan like player_injury; empty until the next scan.
CREATE TABLE IF NOT EXISTS player_season_stats (
    person_uid      INTEGER NOT NULL REFERENCES player(person_uid) ON DELETE CASCADE,
    season          INTEGER NOT NULL,  -- the year the season starts: 2029 is 2029/30
    kind            INTEGER NOT NULL,  -- the game's code: 1 league, 2 cup (others stored as read)
    team_short_id   INTEGER NOT NULL,  -- the team the record is for (the game's short id)
    club_uid        INTEGER,           -- that team's club, when the scan read it
    starts          INTEGER NOT NULL,
    subs            INTEGER NOT NULL,  -- appearances as a substitute; apps = starts + subs
    goals           INTEGER NOT NULL,
    assists         INTEGER NOT NULL,
    player_of_match INTEGER NOT NULL,
    yellows         INTEGER NOT NULL,
    reds            INTEGER NOT NULL,
    rated_apps      INTEGER NOT NULL,  -- appearances with a rating
    rating_sum      INTEGER NOT NULL,  -- sum of match ratings x 10; average = rating_sum / (rated_apps * 10)
    fouls           INTEGER NOT NULL,
    fouls_against   INTEGER NOT NULL,
    PRIMARY KEY (person_uid, season, kind, team_short_id)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS player_season_stats_club ON player_season_stats (club_uid, season);
UPDATE schema_version SET version = 30;
