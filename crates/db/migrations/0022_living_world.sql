-- Named AI managers, head-to-head records, rare world events, and Season
-- Wrapped recaps. The JSON career payload remains the source of truth; these
-- mirror tables make the living-world state queryable without changing saves.

CREATE TABLE ai_managers (
    owner_kind          TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id            INTEGER NOT NULL,
    manager_id          INTEGER NOT NULL,
    name                TEXT NOT NULL,
    nationality         TEXT NOT NULL,
    age                 INTEGER NOT NULL CHECK (age BETWEEN 1 AND 120),
    reputation          INTEGER NOT NULL CHECK (reputation BETWEEN 1 AND 20),
    preferred_identity  TEXT NOT NULL,
    preferred_formation TEXT NOT NULL,
    club_id             INTEGER,
    hired_date          TEXT NOT NULL,
    wins                INTEGER NOT NULL DEFAULT 0,
    draws               INTEGER NOT NULL DEFAULT 0,
    losses              INTEGER NOT NULL DEFAULT 0,
    trophies            INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (owner_kind, owner_id, manager_id)
) STRICT;

CREATE INDEX ai_managers_owner_club_idx
    ON ai_managers (owner_kind, owner_id, club_id);

CREATE TABLE manager_head_to_head (
    owner_kind        TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id          INTEGER NOT NULL,
    manager_id        INTEGER NOT NULL,
    wins              INTEGER NOT NULL DEFAULT 0,
    draws             INTEGER NOT NULL DEFAULT 0,
    losses            INTEGER NOT NULL DEFAULT 0,
    goals_for         INTEGER NOT NULL DEFAULT 0,
    goals_against     INTEGER NOT NULL DEFAULT 0,
    last_results_json TEXT NOT NULL DEFAULT '[]',
    PRIMARY KEY (owner_kind, owner_id, manager_id)
) STRICT;

CREATE TABLE world_event_history (
    owner_kind  TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id    INTEGER NOT NULL,
    event_index INTEGER NOT NULL,
    season      INTEGER NOT NULL,
    kind        TEXT NOT NULL,
    club_id     INTEGER NOT NULL,
    PRIMARY KEY (owner_kind, owner_id, event_index)
) STRICT;

CREATE INDEX world_event_history_owner_season_idx
    ON world_event_history (owner_kind, owner_id, season);

CREATE TABLE season_wrapped_summaries (
    owner_kind        TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id          INTEGER NOT NULL,
    season_start_year INTEGER NOT NULL,
    season_label      TEXT NOT NULL,
    payload_json      TEXT NOT NULL,
    PRIMARY KEY (owner_kind, owner_id, season_start_year)
) STRICT;
