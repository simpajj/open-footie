-- Club record books, cumulative player-club totals, and seeded rivalries.
--
-- The JSON career payload remains the source of truth. These tables mirror the
-- current record book and rivalry graph for queries and audits.

CREATE TABLE club_records (
    owner_kind                     TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id                       INTEGER NOT NULL,
    club_id                        INTEGER NOT NULL,
    top_scorer_player_id           INTEGER,
    top_scorer_name                TEXT,
    top_scorer_goals               INTEGER NOT NULL DEFAULT 0,
    appearance_leader_player_id    INTEGER,
    appearance_leader_name         TEXT,
    appearance_leader_apps         INTEGER NOT NULL DEFAULT 0,
    most_goals_player_id           INTEGER,
    most_goals_player_name         TEXT,
    most_goals_goals               INTEGER NOT NULL DEFAULT 0,
    most_goals_season              TEXT,
    record_paid_player_id          INTEGER,
    record_paid_player_name        TEXT,
    record_paid_fee                INTEGER NOT NULL DEFAULT 0,
    record_paid_season             TEXT,
    record_paid_counterparty_id    INTEGER,
    record_paid_counterparty_name  TEXT,
    record_received_player_id      INTEGER,
    record_received_player_name    TEXT,
    record_received_fee            INTEGER NOT NULL DEFAULT 0,
    record_received_season         TEXT,
    record_received_counterparty_id   INTEGER,
    record_received_counterparty_name TEXT,
    biggest_win_scoreline          TEXT,
    biggest_win_goals_for          INTEGER NOT NULL DEFAULT 0,
    biggest_win_goals_against      INTEGER NOT NULL DEFAULT 0,
    biggest_win_opponent_id        INTEGER,
    biggest_win_opponent_name      TEXT,
    biggest_win_competition        TEXT,
    biggest_win_date               TEXT,
    heaviest_defeat_scoreline      TEXT,
    heaviest_defeat_goals_for      INTEGER NOT NULL DEFAULT 0,
    heaviest_defeat_goals_against  INTEGER NOT NULL DEFAULT 0,
    heaviest_defeat_opponent_id    INTEGER,
    heaviest_defeat_opponent_name  TEXT,
    heaviest_defeat_competition    TEXT,
    heaviest_defeat_date           TEXT,
    highest_finish_tier            INTEGER,
    highest_finish_position        INTEGER,
    highest_finish_season          TEXT,
    league_titles                  INTEGER NOT NULL DEFAULT 0,
    domestic_cups                  INTEGER NOT NULL DEFAULT 0,
    continental_cups               INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (owner_kind, owner_id, club_id)
) STRICT;

CREATE INDEX club_records_club_idx
    ON club_records (owner_kind, owner_id, club_id);

CREATE TABLE club_player_totals (
    owner_kind   TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id     INTEGER NOT NULL,
    club_id      INTEGER NOT NULL,
    player_id    INTEGER NOT NULL,
    player_name  TEXT NOT NULL,
    apps         INTEGER NOT NULL DEFAULT 0,
    goals        INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (owner_kind, owner_id, club_id, player_id)
) STRICT;

CREATE INDEX club_player_totals_player_idx
    ON club_player_totals (owner_kind, owner_id, player_id);

CREATE TABLE club_rivalries (
    owner_kind TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id   INTEGER NOT NULL,
    club_a     INTEGER NOT NULL,
    club_b     INTEGER NOT NULL,
    kind       TEXT NOT NULL CHECK (kind IN ('derby', 'rivalry')),
    CHECK (club_a < club_b),
    PRIMARY KEY (owner_kind, owner_id, club_a, club_b)
) STRICT;

CREATE INDEX club_rivalries_club_idx
    ON club_rivalries (owner_kind, owner_id, club_a, club_b);
