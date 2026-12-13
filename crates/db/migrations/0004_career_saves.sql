-- Phase 4 career saves.
--
-- The whole Game is a single JSON payload. SQLite still owns the transaction,
-- save metadata, and the auto-save slot; the blob keeps the round trip instant
-- and avoids a fragile join across a dozen mutable season tables.
CREATE TABLE game_saves (
    id                INTEGER PRIMARY KEY,
    name              TEXT NOT NULL UNIQUE COLLATE NOCASE,
    manager_name      TEXT NOT NULL,
    club_id           INTEGER NOT NULL,
    club_name         TEXT NOT NULL,
    season_label      TEXT NOT NULL,
    game_date         TEXT NOT NULL,
    format_version    INTEGER NOT NULL,
    is_auto           INTEGER NOT NULL DEFAULT 0 CHECK (is_auto IN (0, 1)),
    state_json        TEXT NOT NULL,
    created_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    updated_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE INDEX game_saves_updated_idx ON game_saves (updated_at DESC, id DESC);
