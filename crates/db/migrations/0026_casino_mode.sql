-- Casino Mode persistent profile, Codex, Challenges, Hall of Fame, and active run.
-- The sim-core payloads own the schema; these tables store them as validated JSON
-- documents (single active meta row and single active in-progress run row).
CREATE TABLE casino_meta (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    meta_json   TEXT NOT NULL,
    updated_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;

CREATE TABLE casino_active_run (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    run_json    TEXT NOT NULL,
    updated_at  TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
