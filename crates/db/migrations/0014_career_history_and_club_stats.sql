-- Career history, honors, and season club statistics.
--
-- The JSON save stays the source of truth. These tables mirror the same data
-- for inspection and future queries, scoped by owner kind (`world` or `save`).
-- Rows written before this migration simply have no history rows; the UI
-- synthesizes the active season from the save payload.

CREATE TABLE player_career_history (
    owner_kind        TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id          INTEGER NOT NULL,
    player_id         INTEGER NOT NULL,
    season_start_year INTEGER NOT NULL,
    season_label      TEXT NOT NULL,
    stint             INTEGER NOT NULL DEFAULT 0,
    club_id           INTEGER,
    club_name         TEXT NOT NULL,
    league_id         INTEGER,
    league_name       TEXT NOT NULL,
    apps              INTEGER NOT NULL DEFAULT 0,
    starts            INTEGER NOT NULL DEFAULT 0,
    minutes           INTEGER NOT NULL DEFAULT 0,
    goals             INTEGER NOT NULL DEFAULT 0,
    assists           INTEGER NOT NULL DEFAULT 0,
    clean_sheets      INTEGER NOT NULL DEFAULT 0,
    avg_rating        REAL NOT NULL DEFAULT 0,
    transfer_fee      INTEGER,
    PRIMARY KEY (owner_kind, owner_id, player_id, season_start_year, stint)
) STRICT;

CREATE INDEX player_career_history_player_idx
    ON player_career_history (owner_kind, owner_id, player_id, season_start_year);

CREATE TABLE player_honors (
    owner_kind        TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id          INTEGER NOT NULL,
    player_id         INTEGER NOT NULL,
    honor_index       INTEGER NOT NULL,
    season_start_year INTEGER NOT NULL,
    season_label      TEXT NOT NULL,
    kind              TEXT NOT NULL,
    label             TEXT NOT NULL,
    club_name         TEXT NOT NULL,
    PRIMARY KEY (owner_kind, owner_id, player_id, honor_index)
) STRICT;

CREATE INDEX player_honors_player_idx
    ON player_honors (owner_kind, owner_id, player_id, season_start_year);

CREATE TABLE club_season_stats (
    owner_kind              TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id                INTEGER NOT NULL,
    club_id                 INTEGER NOT NULL,
    season_start_year       INTEGER NOT NULL,
    matches                 INTEGER NOT NULL DEFAULT 0,
    possession_sum          REAL NOT NULL DEFAULT 0,
    shots                   INTEGER NOT NULL DEFAULT 0,
    goals_for               INTEGER NOT NULL DEFAULT 0,
    goals_against           INTEGER NOT NULL DEFAULT 0,
    clean_sheets            INTEGER NOT NULL DEFAULT 0,
    attendance_total        INTEGER NOT NULL DEFAULT 0,
    capacity_total          INTEGER NOT NULL DEFAULT 0,
    yellow_cards            INTEGER NOT NULL DEFAULT 0,
    red_cards               INTEGER NOT NULL DEFAULT 0,
    identity_alignment_sum  INTEGER NOT NULL DEFAULT 0,
    identity_matches        INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (owner_kind, owner_id, club_id, season_start_year)
) STRICT;

CREATE INDEX club_season_stats_owner_idx
    ON club_season_stats (owner_kind, owner_id, season_start_year);
