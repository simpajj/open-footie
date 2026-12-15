-- Club finance ledgers and cup competition mirrors.
--
-- The JSON career payload remains the source of truth. These tables make the
-- current-season P&L and cup brackets queryable for audits and tests without
-- changing how a save is validated or upgraded.

CREATE TABLE club_finance_ledgers (
    owner_kind            TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id              INTEGER NOT NULL,
    club_id               INTEGER NOT NULL,
    season_start_year     INTEGER NOT NULL,
    matchday              INTEGER NOT NULL DEFAULT 0,
    commercial            INTEGER NOT NULL DEFAULT 0,
    broadcast             INTEGER NOT NULL DEFAULT 0,
    prize_money           INTEGER NOT NULL DEFAULT 0,
    cup_gates             INTEGER NOT NULL DEFAULT 0,
    transfer_income       INTEGER NOT NULL DEFAULT 0,
    player_wages          INTEGER NOT NULL DEFAULT 0,
    staff_wages           INTEGER NOT NULL DEFAULT 0,
    facility_upkeep       INTEGER NOT NULL DEFAULT 0,
    matchday_costs        INTEGER NOT NULL DEFAULT 0,
    operations            INTEGER NOT NULL DEFAULT 0,
    board_dividends       INTEGER NOT NULL DEFAULT 0,
    transfer_spend        INTEGER NOT NULL DEFAULT 0,
    facility_investment   INTEGER NOT NULL DEFAULT 0,
    PRIMARY KEY (owner_kind, owner_id, club_id, season_start_year)
) STRICT;

CREATE INDEX club_finance_ledgers_owner_idx
    ON club_finance_ledgers (owner_kind, owner_id, season_start_year);

CREATE TABLE cup_competitions (
    owner_kind        TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id          INTEGER NOT NULL,
    season_start_year INTEGER NOT NULL,
    cup_id            INTEGER NOT NULL,
    kind              TEXT NOT NULL CHECK (kind IN ('domestic', 'continental')),
    name              TEXT NOT NULL,
    nation_id         INTEGER,
    winner_club_id    INTEGER,
    runner_up_club_id INTEGER,
    PRIMARY KEY (owner_kind, owner_id, season_start_year, cup_id)
) STRICT;

CREATE TABLE cup_rounds (
    owner_kind        TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id          INTEGER NOT NULL,
    season_start_year INTEGER NOT NULL,
    cup_id            INTEGER NOT NULL,
    round_index       INTEGER NOT NULL,
    stage             TEXT NOT NULL,
    date_iso          TEXT NOT NULL,
    drawn             INTEGER NOT NULL DEFAULT 0 CHECK (drawn IN (0, 1)),
    completed         INTEGER NOT NULL DEFAULT 0 CHECK (completed IN (0, 1)),
    fixture_ids_json  TEXT NOT NULL DEFAULT '[]',
    PRIMARY KEY (owner_kind, owner_id, season_start_year, cup_id, round_index)
) STRICT;

CREATE TABLE cup_groups (
    owner_kind        TEXT NOT NULL CHECK (owner_kind IN ('world', 'save')),
    owner_id          INTEGER NOT NULL,
    season_start_year INTEGER NOT NULL,
    cup_id            INTEGER NOT NULL,
    group_index       INTEGER NOT NULL,
    name              TEXT NOT NULL,
    club_ids_json     TEXT NOT NULL,
    fixture_ids_json  TEXT NOT NULL,
    PRIMARY KEY (owner_kind, owner_id, season_start_year, cup_id, group_index)
) STRICT;
