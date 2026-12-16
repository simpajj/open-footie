-- Player personality traits and club captaincy.
--
-- The career JSON payload remains the source of truth. World tables persist the
-- new fields so generated worlds round-trip losslessly; legacy rows default to
-- no traits and no captain, then load_world backfills them deterministically.

ALTER TABLE clubs ADD COLUMN captain_id INTEGER;
ALTER TABLE clubs ADD COLUMN vice_captain_id INTEGER;
ALTER TABLE players ADD COLUMN traits TEXT NOT NULL DEFAULT '';
