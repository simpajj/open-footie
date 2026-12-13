-- The football world: nations, leagues, clubs, squads, and fixtures.
--
-- Every table is scoped by world_id so one database can hold a library of
-- generated worlds or imported community packs. A save file simply contains a
-- single world. Composite natural keys preserve the ids from the world pack.

ALTER TABLE worlds ADD COLUMN season_start_year INTEGER NOT NULL DEFAULT 2025;
ALTER TABLE worlds ADD COLUMN format_version INTEGER NOT NULL DEFAULT 1;

CREATE TABLE nations (
    world_id   INTEGER NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    id         INTEGER NOT NULL,
    name       TEXT NOT NULL,
    code       TEXT NOT NULL,
    reputation INTEGER NOT NULL CHECK (reputation BETWEEN 1 AND 20),
    PRIMARY KEY (world_id, id),
    UNIQUE (world_id, code)
) STRICT;

CREATE TABLE leagues (
    world_id          INTEGER NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    id                INTEGER NOT NULL,
    nation_id         INTEGER NOT NULL,
    name              TEXT NOT NULL,
    tier              INTEGER NOT NULL CHECK (tier >= 1),
    reputation        INTEGER NOT NULL CHECK (reputation BETWEEN 1 AND 20),
    promotion_spots   INTEGER NOT NULL CHECK (promotion_spots >= 0),
    relegation_spots  INTEGER NOT NULL CHECK (relegation_spots >= 0),
    PRIMARY KEY (world_id, id),
    UNIQUE (world_id, nation_id, tier),
    FOREIGN KEY (world_id, nation_id) REFERENCES nations(world_id, id)
) STRICT;

CREATE TABLE clubs (
    world_id          INTEGER NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    id                INTEGER NOT NULL,
    nation_id         INTEGER NOT NULL,
    league_id         INTEGER NOT NULL,
    name              TEXT NOT NULL,
    short_name        TEXT NOT NULL,
    reputation        INTEGER NOT NULL CHECK (reputation BETWEEN 1 AND 20),
    balance           INTEGER NOT NULL CHECK (balance >= 0),
    wage_budget       INTEGER NOT NULL CHECK (wage_budget > 0),
    stadium_name      TEXT NOT NULL,
    stadium_capacity  INTEGER NOT NULL CHECK (stadium_capacity > 0),
    primary_color     TEXT NOT NULL,
    secondary_color   TEXT NOT NULL,
    PRIMARY KEY (world_id, id),
    FOREIGN KEY (world_id, nation_id) REFERENCES nations(world_id, id),
    FOREIGN KEY (world_id, league_id) REFERENCES leagues(world_id, id)
) STRICT;

CREATE TABLE players (
    world_id           INTEGER NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    id                 INTEGER NOT NULL,
    club_id            INTEGER,
    nation_id          INTEGER NOT NULL,
    name               TEXT NOT NULL,
    position           TEXT NOT NULL CHECK (position IN (
                           'GK', 'DC', 'DL', 'DR', 'DM', 'MC', 'AM', 'AML', 'AMR', 'ST'
                       )),
    age                INTEGER NOT NULL CHECK (age BETWEEN 14 AND 50),
    squad_number       INTEGER CHECK (squad_number BETWEEN 1 AND 99),
    finishing          INTEGER NOT NULL CHECK (finishing BETWEEN 1 AND 20),
    passing            INTEGER NOT NULL CHECK (passing BETWEEN 1 AND 20),
    dribbling          INTEGER NOT NULL CHECK (dribbling BETWEEN 1 AND 20),
    tackling           INTEGER NOT NULL CHECK (tackling BETWEEN 1 AND 20),
    marking            INTEGER NOT NULL CHECK (marking BETWEEN 1 AND 20),
    crossing           INTEGER NOT NULL CHECK (crossing BETWEEN 1 AND 20),
    goalkeeping        INTEGER NOT NULL CHECK (goalkeeping BETWEEN 1 AND 20),
    decisions          INTEGER NOT NULL CHECK (decisions BETWEEN 1 AND 20),
    vision             INTEGER NOT NULL CHECK (vision BETWEEN 1 AND 20),
    composure          INTEGER NOT NULL CHECK (composure BETWEEN 1 AND 20),
    work_rate          INTEGER NOT NULL CHECK (work_rate BETWEEN 1 AND 20),
    leadership         INTEGER NOT NULL CHECK (leadership BETWEEN 1 AND 20),
    pace               INTEGER NOT NULL CHECK (pace BETWEEN 1 AND 20),
    stamina            INTEGER NOT NULL CHECK (stamina BETWEEN 1 AND 20),
    strength           INTEGER NOT NULL CHECK (strength BETWEEN 1 AND 20),
    current_ability    INTEGER NOT NULL CHECK (current_ability BETWEEN 1 AND 200),
    potential          INTEGER NOT NULL CHECK (potential BETWEEN 1 AND 200),
    consistency        INTEGER NOT NULL CHECK (consistency BETWEEN 1 AND 20),
    injury_proneness   INTEGER NOT NULL CHECK (injury_proneness BETWEEN 1 AND 20),
    morale             INTEGER NOT NULL CHECK (morale BETWEEN 1 AND 20),
    form               INTEGER NOT NULL CHECK (form BETWEEN 1 AND 20),
    fitness            INTEGER NOT NULL CHECK (fitness BETWEEN 0 AND 100),
    wage               INTEGER NOT NULL CHECK (wage > 0),
    contract_expires   TEXT NOT NULL,
    archetype          TEXT NOT NULL CHECK (archetype IN (
                           'wonderkid', 'cult_hero', 'poacher', 'free_agent_bargain',
                           'academy_graduate', 'star', 'squad_player'
                       )),
    PRIMARY KEY (world_id, id),
    CHECK (potential >= current_ability),
    FOREIGN KEY (world_id, nation_id) REFERENCES nations(world_id, id),
    FOREIGN KEY (world_id, club_id) REFERENCES clubs(world_id, id)
) STRICT;

CREATE TABLE fixtures (
    world_id          INTEGER NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    id                INTEGER NOT NULL,
    league_id         INTEGER NOT NULL,
    season_start_year INTEGER NOT NULL,
    matchday          INTEGER NOT NULL CHECK (matchday >= 1),
    kickoff_date      TEXT NOT NULL,
    home_club_id      INTEGER NOT NULL,
    away_club_id      INTEGER NOT NULL,
    home_goals        INTEGER CHECK (home_goals BETWEEN 0 AND 99),
    away_goals        INTEGER CHECK (away_goals BETWEEN 0 AND 99),
    PRIMARY KEY (world_id, id),
    UNIQUE (world_id, league_id, season_start_year, home_club_id, away_club_id),
    CHECK (home_club_id <> away_club_id),
    CHECK ((home_goals IS NULL) = (away_goals IS NULL)),
    FOREIGN KEY (world_id, league_id) REFERENCES leagues(world_id, id),
    FOREIGN KEY (world_id, home_club_id) REFERENCES clubs(world_id, id),
    FOREIGN KEY (world_id, away_club_id) REFERENCES clubs(world_id, id)
) STRICT;

CREATE INDEX leagues_nation_idx ON leagues (world_id, nation_id);
CREATE INDEX clubs_league_idx ON clubs (world_id, league_id);
CREATE INDEX clubs_nation_idx ON clubs (world_id, nation_id);
CREATE INDEX players_club_idx ON players (world_id, club_id);
CREATE INDEX players_nation_idx ON players (world_id, nation_id);
CREATE UNIQUE INDEX players_squad_number_idx
    ON players (world_id, club_id, squad_number)
    WHERE club_id IS NOT NULL AND squad_number IS NOT NULL;
CREATE INDEX players_free_agent_idx
    ON players (world_id, current_ability DESC)
    WHERE club_id IS NULL;
CREATE INDEX fixtures_league_matchday_idx ON fixtures (world_id, league_id, matchday);
CREATE INDEX fixtures_date_idx ON fixtures (world_id, kickoff_date);
CREATE INDEX fixtures_home_idx ON fixtures (world_id, home_club_id);
CREATE INDEX fixtures_away_idx ON fixtures (world_id, away_club_id);
