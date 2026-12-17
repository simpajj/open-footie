-- Dynamism mirrors: board chapters, club charters, nation coefficients, and
-- dynamic nation state. The JSON career payload remains the source of truth;
-- these columns/tables keep the new state queryable and auditable.

ALTER TABLE nations ADD COLUMN regen_quality INTEGER NOT NULL DEFAULT 0;
ALTER TABLE clubs ADD COLUMN charter TEXT;
ALTER TABLE world_event_history ADD COLUMN nation_id INTEGER;

CREATE TABLE board_chapters (
    owner_kind      TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id        INTEGER NOT NULL,
    record_kind     TEXT NOT NULL CHECK (record_kind IN ('active', 'completed')),
    record_index    INTEGER NOT NULL,
    kind            TEXT NOT NULL,
    title           TEXT NOT NULL,
    start_season    INTEGER NOT NULL,
    end_season      INTEGER NOT NULL,
    target_summary  TEXT NOT NULL DEFAULT '',
    progress_pct    INTEGER NOT NULL DEFAULT 0 CHECK (progress_pct BETWEEN 0 AND 100),
    reward_summary  TEXT NOT NULL DEFAULT '',
    completed       INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0, 1)),
    PRIMARY KEY (owner_kind, owner_id, record_kind, record_index)
) STRICT;

CREATE INDEX board_chapters_owner_season_idx
    ON board_chapters (owner_kind, owner_id, start_season);

CREATE TABLE nation_coefficients (
    owner_kind  TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id    INTEGER NOT NULL,
    season      INTEGER NOT NULL,
    nation_id   INTEGER NOT NULL,
    points      REAL NOT NULL CHECK (points >= 0),
    PRIMARY KEY (owner_kind, owner_id, season, nation_id)
) STRICT;

CREATE INDEX nation_coefficients_owner_nation_idx
    ON nation_coefficients (owner_kind, owner_id, nation_id, season);

CREATE TABLE nation_dynamics (
    owner_kind              TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id                INTEGER NOT NULL,
    nation_id               INTEGER NOT NULL,
    rank                    INTEGER NOT NULL CHECK (rank >= 1),
    previous_rank           INTEGER NOT NULL CHECK (previous_rank >= 1),
    reputation              INTEGER NOT NULL CHECK (reputation BETWEEN 1 AND 20),
    regen_quality           INTEGER NOT NULL CHECK (regen_quality BETWEEN 1 AND 20),
    broadcast_multiplier_bp INTEGER NOT NULL CHECK (broadcast_multiplier_bp BETWEEN 8800 AND 11200),
    PRIMARY KEY (owner_kind, owner_id, nation_id)
) STRICT;

CREATE TABLE club_charters (
    owner_kind  TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id    INTEGER NOT NULL,
    club_id     INTEGER NOT NULL,
    charter     TEXT NOT NULL,
    PRIMARY KEY (owner_kind, owner_id, club_id)
) STRICT;

CREATE INDEX club_charters_owner_kind_idx
    ON club_charters (owner_kind, owner_id, charter);
