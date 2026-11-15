-- Schema version 6: whether the game marks a club as a women's club (the byte at club+0xB9 in FM27).
-- NULL means the scan did not read it, so existing rows stay NULL until the next scan fills the column.

ALTER TABLE club ADD COLUMN is_women INTEGER;

UPDATE schema_version SET version = 6;
