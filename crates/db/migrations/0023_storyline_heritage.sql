-- Generational lineage, iconic shirt numbers, former-player museum index, and
-- storyline job offers. The JSON career payload stays the source of truth;
-- these columns and tables mirror the new state for queries and audits.

ALTER TABLE ai_managers ADD COLUMN former_player_id INTEGER;
ALTER TABLE ai_managers ADD COLUMN mentor_club_id INTEGER;
ALTER TABLE ai_managers ADD COLUMN former_player_of_user INTEGER NOT NULL DEFAULT 0;
ALTER TABLE ai_managers ADD COLUMN career_apps_for_user INTEGER NOT NULL DEFAULT 0;

ALTER TABLE staff ADD COLUMN former_player_id INTEGER;
ALTER TABLE staff ADD COLUMN mentor_club_id INTEGER;
ALTER TABLE staff ADD COLUMN former_player_of_user INTEGER NOT NULL DEFAULT 0;
ALTER TABLE staff ADD COLUMN career_apps_for_user INTEGER NOT NULL DEFAULT 0;

ALTER TABLE clubs ADD COLUMN iconic_numbers_json TEXT NOT NULL DEFAULT '[]';

ALTER TABLE season_wrapped_summaries ADD COLUMN club_id INTEGER;

CREATE TABLE iconic_numbers (
    owner_kind       TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id         INTEGER NOT NULL,
    club_id          INTEGER NOT NULL,
    number           INTEGER NOT NULL CHECK (number BETWEEN 1 AND 99),
    legend_name      TEXT NOT NULL,
    legend_player_id INTEGER NOT NULL,
    retired_season   INTEGER NOT NULL,
    holder_player_id INTEGER,
    PRIMARY KEY (owner_kind, owner_id, club_id, number)
) STRICT;

CREATE TABLE former_club_players (
    owner_kind      TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id        INTEGER NOT NULL,
    club_id         INTEGER NOT NULL,
    player_id       INTEGER NOT NULL,
    player_name     TEXT NOT NULL,
    position        TEXT NOT NULL,
    departed_season INTEGER NOT NULL,
    apps            INTEGER NOT NULL DEFAULT 0,
    goals           INTEGER NOT NULL DEFAULT 0,
    assists         INTEGER NOT NULL DEFAULT 0,
    clean_sheets    INTEGER NOT NULL DEFAULT 0,
    avg_rating      REAL NOT NULL DEFAULT 0,
    transfer_fee    INTEGER NOT NULL DEFAULT 0,
    retired         INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (owner_kind, owner_id, club_id, player_id)
) STRICT;

CREATE INDEX former_club_players_club_idx
    ON former_club_players (owner_kind, owner_id, club_id);

CREATE TABLE job_offers (
    owner_kind      TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id        INTEGER NOT NULL,
    offer_id        INTEGER NOT NULL,
    club_id         INTEGER NOT NULL,
    offered_on      TEXT NOT NULL,
    expires_on      TEXT NOT NULL,
    window          TEXT NOT NULL CHECK (window IN ('january', 'summer')),
    storyline_hook  TEXT NOT NULL,
    narrative       TEXT NOT NULL,
    former_club_id  INTEGER,
    PRIMARY KEY (owner_kind, owner_id, offer_id)
) STRICT;

CREATE INDEX job_offers_club_idx
    ON job_offers (owner_kind, owner_id, club_id);
