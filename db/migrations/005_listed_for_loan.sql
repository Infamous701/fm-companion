-- Schema version 5: whether a player is listed for loan (bit 1 of the contract's status flags, found
-- by comparing Hamzad Rockall, who is listed for loan in FM27, with players who are not).
-- Existing rows start as 0; the next scan fills the column.

ALTER TABLE contract ADD COLUMN listed_for_loan INTEGER NOT NULL DEFAULT 0;

UPDATE schema_version SET version = 5;
