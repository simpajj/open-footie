-- Optional badge extras: established year and short inscription.
--
-- NULL means the row predates badge details (or deliberately has no value).
-- load_world backfills deterministic defaults for legacy rows using each
-- club's id, home colours, and name.

ALTER TABLE clubs ADD COLUMN badge_established INTEGER;
ALTER TABLE clubs ADD COLUMN badge_text TEXT;
