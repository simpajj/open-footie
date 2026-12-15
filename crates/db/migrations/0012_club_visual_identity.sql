-- Deterministic club badge and kit visual identity.
--
-- Columns default to the legacy sentinel so pre-Phase-12 worlds migrate without
-- a destructive rewrite. load_world seeds the real values deterministically
-- from each club's id and primary/secondary colours when it sees the sentinel.

ALTER TABLE clubs ADD COLUMN badge_shape TEXT NOT NULL DEFAULT 'heater';
ALTER TABLE clubs ADD COLUMN badge_pattern TEXT NOT NULL DEFAULT 'solid';
ALTER TABLE clubs ADD COLUMN badge_motif TEXT NOT NULL DEFAULT 'monogram';
ALTER TABLE clubs ADD COLUMN home_kit_pattern TEXT NOT NULL DEFAULT 'solid';
ALTER TABLE clubs ADD COLUMN away_primary_color TEXT NOT NULL DEFAULT '#000000';
ALTER TABLE clubs ADD COLUMN away_secondary_color TEXT NOT NULL DEFAULT '#000000';
ALTER TABLE clubs ADD COLUMN away_kit_pattern TEXT NOT NULL DEFAULT 'solid';
