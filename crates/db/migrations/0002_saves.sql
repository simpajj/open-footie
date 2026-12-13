-- Save slots: one world can power many saves (different managers, same history).
CREATE TABLE saves (
    id                INTEGER PRIMARY KEY,
    world_id          INTEGER NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    name              TEXT NOT NULL,
    manager_name      TEXT NOT NULL,
    season_start_year INTEGER NOT NULL,
    game_date         TEXT NOT NULL,
    engine_version    TEXT NOT NULL,
    created_at        TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at        TEXT NOT NULL DEFAULT (datetime('now'))
) STRICT;

CREATE INDEX saves_world_id_idx ON saves (world_id);
CREATE INDEX saves_updated_at_idx ON saves (updated_at);
