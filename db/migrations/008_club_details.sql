-- Schema version 8: club details read from the game (FM27 layout, 2026-11-15): the nation whose league the club
-- plays in, professional status (1 professional, 2 semi-professional, 3 amateur), two more facility levels, and
-- each team's captain and vice captain.
-- club.nation_uid, training_facilities, youth_facilities and balance were in the schema from version 1; the scan
-- fills them from now on. Existing rows stay NULL until the next scan.

ALTER TABLE club ADD COLUMN league_nation_uid INTEGER REFERENCES nation(nation_uid);
ALTER TABLE club ADD COLUMN professional_status INTEGER;
ALTER TABLE club ADD COLUMN academy_coaching INTEGER;   -- 1-20, 0 = None
ALTER TABLE club ADD COLUMN youth_recruitment INTEGER;  -- 1-20, 0 = None
-- The reputation level the game shows for the club (0 Obscure, 1 Local, 2 Regional, 3 National, 4 Continental,
-- 5 Worldwide), computed per scan in lib.rs CLUB_FIRST_TEAM_SQL from the first team's reputation and the
-- competition reputation below; NULL until a scan has read competition reputations.
ALTER TABLE club ADD COLUMN reputation_level INTEGER;
ALTER TABLE competition ADD COLUMN reputation INTEGER;  -- 0-10,000
-- A team's captain and vice captain (person uids; no foreign key: the people are written after the teams).
ALTER TABLE team ADD COLUMN captain_uid INTEGER;
ALTER TABLE team ADD COLUMN vice_captain_uid INTEGER;

UPDATE schema_version SET version = 8;
