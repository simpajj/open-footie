-- Phase 10 club identity and style map.
--
-- A career still stores its full world as one JSON payload, but these tables
-- keep the identity map, per-match pulses, and season archive queryable in
-- SQLite for both stored worlds (`world`) and career saves (`save`). Pre-Phase-10
-- rows are upgraded deterministically on load.

CREATE TABLE club_identities (
    owner_kind      TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id        INTEGER NOT NULL,
    club_id         INTEGER NOT NULL,
    preset          TEXT NOT NULL CHECK (preset IN (
                        'full_pitch_domination', 'vertical_gegenpress',
                        'controlled_possession', 'absorb_and_ambush',
                        'relentless_attack', 'pragmatic_grind', 'custom'
                    )),
    possession      INTEGER NOT NULL CHECK (possession BETWEEN 0 AND 100),
    pressing        INTEGER NOT NULL CHECK (pressing BETWEEN 0 AND 100),
    tempo           INTEGER NOT NULL CHECK (tempo BETWEEN 0 AND 100),
    attacking_risk  INTEGER NOT NULL CHECK (attacking_risk BETWEEN 0 AND 100),
    squad_ethos     TEXT NOT NULL CHECK (squad_ethos IN (
                        'youth_first', 'balanced_core', 'win_now'
                    )),
    updated_at      TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (owner_kind, owner_id, club_id)
) STRICT;

CREATE INDEX club_identities_owner_idx
    ON club_identities (owner_kind, owner_id);

CREATE TABLE match_identity_pulses (
    owner_kind        TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id          INTEGER NOT NULL,
    fixture_id        INTEGER NOT NULL,
    club_id           INTEGER NOT NULL,
    season_start_year INTEGER NOT NULL,
    matchday          INTEGER NOT NULL DEFAULT 0,
    alignment_score   INTEGER NOT NULL CHECK (alignment_score BETWEEN 0 AND 100),
    possession        INTEGER NOT NULL CHECK (possession BETWEEN 0 AND 100),
    pressing          INTEGER NOT NULL CHECK (pressing BETWEEN 0 AND 100),
    tempo             INTEGER NOT NULL CHECK (tempo BETWEEN 0 AND 100),
    attacking_risk    INTEGER NOT NULL CHECK (attacking_risk BETWEEN 0 AND 100),
    tags_json         TEXT NOT NULL,
    created_at        TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (owner_kind, owner_id, fixture_id, club_id)
) STRICT;

CREATE INDEX match_identity_pulses_club_idx
    ON match_identity_pulses (owner_kind, owner_id, club_id, season_start_year);

CREATE TABLE club_identity_history (
    owner_kind            TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id              INTEGER NOT NULL,
    club_id               INTEGER NOT NULL,
    season_start_year     INTEGER NOT NULL,
    season_label          TEXT NOT NULL,
    preset                TEXT NOT NULL CHECK (preset IN (
                              'full_pitch_domination', 'vertical_gegenpress',
                              'controlled_possession', 'absorb_and_ambush',
                              'relentless_attack', 'pragmatic_grind', 'custom'
                          )),
    target_possession     INTEGER NOT NULL CHECK (target_possession BETWEEN 0 AND 100),
    target_pressing       INTEGER NOT NULL CHECK (target_pressing BETWEEN 0 AND 100),
    target_tempo          INTEGER NOT NULL CHECK (target_tempo BETWEEN 0 AND 100),
    target_attacking_risk INTEGER NOT NULL CHECK (target_attacking_risk BETWEEN 0 AND 100),
    actual_possession     INTEGER NOT NULL CHECK (actual_possession BETWEEN 0 AND 100),
    actual_pressing       INTEGER NOT NULL CHECK (actual_pressing BETWEEN 0 AND 100),
    actual_tempo          INTEGER NOT NULL CHECK (actual_tempo BETWEEN 0 AND 100),
    actual_attacking_risk INTEGER NOT NULL CHECK (actual_attacking_risk BETWEEN 0 AND 100),
    squad_ethos           TEXT NOT NULL CHECK (squad_ethos IN (
                              'youth_first', 'balanced_core', 'win_now'
                          )),
    alignment_score       INTEGER NOT NULL CHECK (alignment_score BETWEEN 0 AND 100),
    league_position       INTEGER,
    created_at            TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now')),
    PRIMARY KEY (owner_kind, owner_id, club_id, season_start_year)
) STRICT;

CREATE INDEX club_identity_history_owner_idx
    ON club_identity_history (owner_kind, owner_id, season_start_year);
