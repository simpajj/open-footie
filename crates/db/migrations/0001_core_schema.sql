-- Core schema: metadata, migration audit trail, and world definitions.
CREATE TABLE meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
) STRICT;

CREATE TABLE schema_history (
    version    INTEGER PRIMARY KEY,
    name       TEXT NOT NULL,
    applied_at TEXT NOT NULL DEFAULT (datetime('now'))
) STRICT;

CREATE TABLE worlds (
    id         INTEGER PRIMARY KEY,
    name       TEXT NOT NULL UNIQUE,
    seed       INTEGER NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
) STRICT;

INSERT INTO meta (key, value) VALUES ('schema_origin', 'openfootie');
