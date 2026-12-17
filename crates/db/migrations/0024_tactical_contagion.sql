-- Tactical meta history, summer identity shifts, and federation directives.
-- The JSON career payload stays the source of truth; these mirror tables keep
-- the new season-level state queryable and auditable alongside saves.

CREATE TABLE league_meta_history (
    owner_kind        TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id          INTEGER NOT NULL,
    season            INTEGER NOT NULL,
    league_id         INTEGER NOT NULL,
    champion_club_id  INTEGER NOT NULL,
    champion_preset   TEXT NOT NULL,
    preset_counts_json TEXT NOT NULL DEFAULT '{}',
    PRIMARY KEY (owner_kind, owner_id, season, league_id)
) STRICT;

CREATE INDEX league_meta_history_league_idx
    ON league_meta_history (owner_kind, owner_id, league_id, season);

CREATE TABLE league_tactical_shifts (
    owner_kind      TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id        INTEGER NOT NULL,
    season          INTEGER NOT NULL,
    league_id       INTEGER NOT NULL,
    club_id         INTEGER NOT NULL,
    from_preset     TEXT NOT NULL,
    to_preset       TEXT NOT NULL,
    dominant_preset TEXT NOT NULL,
    shift_kind      TEXT NOT NULL CHECK (shift_kind IN ('copycat', 'counter_adapter')),
    PRIMARY KEY (owner_kind, owner_id, season, league_id, club_id)
) STRICT;

CREATE INDEX league_tactical_shifts_league_idx
    ON league_tactical_shifts (owner_kind, owner_id, league_id, season);

CREATE TABLE federation_directives (
    owner_kind      TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id        INTEGER NOT NULL,
    directive_index INTEGER NOT NULL,
    kind            TEXT NOT NULL,
    start_season    INTEGER NOT NULL,
    end_season      INTEGER NOT NULL,
    headline        TEXT NOT NULL,
    effect_summary  TEXT NOT NULL,
    active          INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (owner_kind, owner_id, directive_index)
) STRICT;
