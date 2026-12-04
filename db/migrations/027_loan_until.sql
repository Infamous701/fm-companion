-- Schema version 27: loans. A player on loan is stored at the borrowing club (contract.club_uid and team_id), with
-- the club holding his own contract in contract.loan_from_club_uid (a column since version 1, written from now on)
-- and the day the loan ends here. Read from the game's loan contracts (.?AVLOAN_CONTRACT@db@@), found 2026-12-04.
ALTER TABLE contract ADD COLUMN loan_until TEXT;
UPDATE schema_version SET version = 27;
