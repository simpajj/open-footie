-- Phase 9 club building: backroom staff, academy tier, and facilities.
--
-- Existing careers keep working because the career payload is still one JSON
-- blob. These tables give a freshly imported world pack a normalised home for
-- the new domain, and the defaults let a world saved before this migration load
-- without rewriting any row.

ALTER TABLE players ADD COLUMN squad_tier TEXT NOT NULL DEFAULT 'senior'
    CHECK (squad_tier IN ('senior', 'academy'));

CREATE TABLE staff (
    world_id        INTEGER NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    id              INTEGER NOT NULL,
    name            TEXT NOT NULL,
    nationality_id  INTEGER NOT NULL,
    age             INTEGER NOT NULL CHECK (age BETWEEN 18 AND 70),
    role            TEXT NOT NULL CHECK (role IN (
                        'assistant_manager', 'first_team_coach',
                        'goalkeeping_coach', 'head_of_youth'
                    )),
    rating          INTEGER NOT NULL CHECK (rating BETWEEN 1 AND 20),
    wage_weekly     INTEGER NOT NULL CHECK (wage_weekly > 0),
    contract_expiry TEXT NOT NULL,
    club_id         INTEGER,
    PRIMARY KEY (world_id, id),
    FOREIGN KEY (world_id, nationality_id) REFERENCES nations(world_id, id),
    FOREIGN KEY (world_id, club_id) REFERENCES clubs(world_id, id)
) STRICT;

CREATE UNIQUE INDEX staff_club_role_idx
    ON staff (world_id, club_id, role)
    WHERE club_id IS NOT NULL;
CREATE INDEX staff_club_idx ON staff (world_id, club_id);

CREATE TABLE club_facilities (
    world_id       INTEGER NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    club_id        INTEGER NOT NULL,
    training_level INTEGER NOT NULL DEFAULT 4 CHECK (training_level BETWEEN 1 AND 10),
    youth_level    INTEGER NOT NULL DEFAULT 4 CHECK (youth_level BETWEEN 1 AND 10),
    PRIMARY KEY (world_id, club_id),
    FOREIGN KEY (world_id, club_id) REFERENCES clubs(world_id, id)
) STRICT;

CREATE TABLE facility_projects (
    world_id        INTEGER NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    club_id         INTEGER NOT NULL,
    track           TEXT NOT NULL CHECK (track IN (
                        'training_ground', 'youth_academy', 'stadium'
                    )),
    target_level    INTEGER NOT NULL CHECK (target_level BETWEEN 1 AND 10),
    added_seats     INTEGER NOT NULL DEFAULT 0 CHECK (added_seats >= 0),
    cost            INTEGER NOT NULL CHECK (cost >= 0),
    completion_date TEXT NOT NULL,
    PRIMARY KEY (world_id, club_id, track),
    FOREIGN KEY (world_id, club_id) REFERENCES club_facilities(world_id, club_id)
) STRICT;

CREATE INDEX facility_projects_completion_idx
    ON facility_projects (world_id, completion_date);
