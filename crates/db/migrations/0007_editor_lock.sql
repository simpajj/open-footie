-- In-game editor lock ("Ironman").
--
-- The career payload still carries the flag so a save exports and imports as a
-- unit. The column exists for list screens and for a second, database-level
-- guard that can never be flipped back on by a later save.
ALTER TABLE game_saves ADD COLUMN editor_enabled INTEGER NOT NULL DEFAULT 1
    CHECK (editor_enabled IN (0, 1));
