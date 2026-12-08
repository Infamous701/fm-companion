-- Schema version 34: the detailed season statistics on each competitive line (minutes, xG, passing, defending,
-- goalkeeping), read from the same records as the rest of the line: GAME_COMP_STATS in memory for the season in
-- progress, the statistics file for last season (layout `comp_stats_record` / `season_stats_record`, checked
-- 2026-12-08 against the game's Performance screen and by pairing memory with the file; docs/season-stats.md).
-- NULL on a line whose layout does not map them (every column of a line is NULL or none is); refilled by every scan.
ALTER TABLE player_season_stats ADD COLUMN minutes INTEGER;
ALTER TABLE player_season_stats ADD COLUMN xg INTEGER;  -- expected goals, hundredths
ALTER TABLE player_season_stats ADD COLUMN xa INTEGER;  -- expected assists, hundredths
ALTER TABLE player_season_stats ADD COLUMN passes_attempted INTEGER;
ALTER TABLE player_season_stats ADD COLUMN passes_completed INTEGER;
ALTER TABLE player_season_stats ADD COLUMN key_passes INTEGER;
ALTER TABLE player_season_stats ADD COLUMN chances_created INTEGER;
ALTER TABLE player_season_stats ADD COLUMN progressive_passes INTEGER;
ALTER TABLE player_season_stats ADD COLUMN dribbles INTEGER;
ALTER TABLE player_season_stats ADD COLUMN shots INTEGER;
ALTER TABLE player_season_stats ADD COLUMN shots_on_target INTEGER;
ALTER TABLE player_season_stats ADD COLUMN crosses_attempted INTEGER;
ALTER TABLE player_season_stats ADD COLUMN crosses_completed INTEGER;
ALTER TABLE player_season_stats ADD COLUMN offsides INTEGER;
ALTER TABLE player_season_stats ADD COLUMN tackles_attempted INTEGER;
ALTER TABLE player_season_stats ADD COLUMN tackles_won INTEGER;
ALTER TABLE player_season_stats ADD COLUMN key_tackles INTEGER;
ALTER TABLE player_season_stats ADD COLUMN interceptions INTEGER;
ALTER TABLE player_season_stats ADD COLUMN headers_attempted INTEGER;
ALTER TABLE player_season_stats ADD COLUMN headers_won INTEGER;
ALTER TABLE player_season_stats ADD COLUMN key_headers INTEGER;
ALTER TABLE player_season_stats ADD COLUMN shots_blocked INTEGER;
ALTER TABLE player_season_stats ADD COLUMN clearances INTEGER;
ALTER TABLE player_season_stats ADD COLUMN possession_won INTEGER;
ALTER TABLE player_season_stats ADD COLUMN possession_lost INTEGER;
ALTER TABLE player_season_stats ADD COLUMN sprints INTEGER;
ALTER TABLE player_season_stats ADD COLUMN distance INTEGER;  -- units of 10 m
ALTER TABLE player_season_stats ADD COLUMN goals_conceded INTEGER;  -- goalkeepers
ALTER TABLE player_season_stats ADD COLUMN clean_sheets INTEGER;  -- goalkeepers
ALTER TABLE player_season_stats ADD COLUMN saves_held INTEGER;  -- goalkeepers
ALTER TABLE player_season_stats ADD COLUMN saves_parried INTEGER;  -- goalkeepers
ALTER TABLE player_season_stats ADD COLUMN saves_tipped INTEGER;  -- goalkeepers
ALTER TABLE player_season_stats ADD COLUMN xg_faced INTEGER;  -- goalkeepers: expected goals faced, hundredths
ALTER TABLE player_season_stats ADD COLUMN xgot_faced INTEGER;  -- goalkeepers: expected goals on target faced, hundredths
UPDATE schema_version SET version = 34;
