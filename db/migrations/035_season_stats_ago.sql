-- Schema version 35: each season line says how many seasons ago it is for its team's league (0 the season in
-- progress, 1 the one before) and whether that league plays a calendar year ("2030" rather than "2030/31"). Leagues
-- start their seasons at different times (the Brasileirao in January, the Premier League in August), so the scan
-- dates every line by its own league's season dates (layout comp_stats.season_start / season_end) instead of one
-- July start for everyone. Lines already stored are dated by the old rule (a season starts in July) until the next
-- scan refills the table.
ALTER TABLE player_season_stats ADD COLUMN ago INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_season_stats ADD COLUMN calendar INTEGER NOT NULL DEFAULT 0;
UPDATE player_season_stats SET ago = COALESCE(
    (SELECT CAST(strftime('%Y', game_date) AS INTEGER) - (strftime('%m', game_date) < '07')
     FROM scan WHERE game_date IS NOT NULL ORDER BY scan_id DESC LIMIT 1) - season, 0);
DROP INDEX IF EXISTS player_season_stats_club;
CREATE INDEX IF NOT EXISTS player_season_stats_club ON player_season_stats (club_uid, ago);
UPDATE schema_version SET version = 35;
