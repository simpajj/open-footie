-- Monthly award history and rolling per-player attribute snapshots.
--
-- The JSON career payload remains the source of truth. These tables mirror the
-- current monthly award log and every player's attribute baseline so audits and
-- tests can query them directly.

CREATE TABLE monthly_awards (
    owner_kind        TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id          INTEGER NOT NULL,
    season_start_year INTEGER NOT NULL,
    award_year        INTEGER NOT NULL,
    award_month       INTEGER NOT NULL,
    league_id         INTEGER NOT NULL,
    league_name       TEXT NOT NULL,
    player_id         INTEGER,
    player_name       TEXT,
    player_club_id    INTEGER,
    player_club_name  TEXT,
    player_detail     TEXT,
    manager_club_id   INTEGER,
    manager_club_name TEXT,
    manager_detail    TEXT,
    runner_up_club_id INTEGER,
    runner_up_club_name TEXT,
    runner_up_detail  TEXT,
    shortlist_json    TEXT NOT NULL DEFAULT '[]',
    PRIMARY KEY (owner_kind, owner_id, season_start_year, award_year, award_month)
) STRICT;

CREATE INDEX monthly_awards_league_idx
    ON monthly_awards (owner_kind, owner_id, league_id, award_year, award_month);

CREATE TABLE player_attribute_baselines (
    owner_kind   TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id     INTEGER NOT NULL,
    player_id    INTEGER NOT NULL,
    finishing    INTEGER NOT NULL,
    passing      INTEGER NOT NULL,
    dribbling    INTEGER NOT NULL,
    tackling     INTEGER NOT NULL,
    marking      INTEGER NOT NULL,
    crossing     INTEGER NOT NULL,
    goalkeeping  INTEGER NOT NULL,
    decisions    INTEGER NOT NULL,
    vision       INTEGER NOT NULL,
    composure    INTEGER NOT NULL,
    work_rate    INTEGER NOT NULL,
    leadership   INTEGER NOT NULL,
    pace         INTEGER NOT NULL,
    stamina      INTEGER NOT NULL,
    strength     INTEGER NOT NULL,
    PRIMARY KEY (owner_kind, owner_id, player_id)
) STRICT;

CREATE INDEX player_attribute_baselines_player_idx
    ON player_attribute_baselines (owner_kind, owner_id, player_id);
