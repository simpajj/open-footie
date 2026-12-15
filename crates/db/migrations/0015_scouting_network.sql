-- Scouting network facility track, scout staff attributes, and scouting support.
--
-- Existing staff and facility rows receive deterministic defaults so a world
-- saved before this migration loads without rewriting any career payload.

ALTER TABLE club_facilities ADD COLUMN scouting_level INTEGER NOT NULL DEFAULT 1
    CHECK (scouting_level BETWEEN 1 AND 5);

-- Existing rows get the same reputation-scaled default as generated worlds.
UPDATE club_facilities
SET scouting_level = MIN(
    5,
    MAX(
        1,
        ((SELECT reputation FROM clubs
          WHERE clubs.world_id = club_facilities.world_id
            AND clubs.id = club_facilities.club_id) + 3) / 4
    )
);

CREATE TABLE staff_v2 (
    world_id          INTEGER NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    id                INTEGER NOT NULL,
    name              TEXT NOT NULL,
    nationality_id    INTEGER NOT NULL,
    age               INTEGER NOT NULL CHECK (age BETWEEN 18 AND 70),
    role              TEXT NOT NULL CHECK (role IN (
                          'assistant_manager', 'first_team_coach',
                          'goalkeeping_coach', 'head_of_youth', 'scout'
                      )),
    rating            INTEGER NOT NULL CHECK (rating BETWEEN 1 AND 20),
    judging_ability   INTEGER NOT NULL DEFAULT 10 CHECK (judging_ability BETWEEN 1 AND 20),
    judging_potential INTEGER NOT NULL DEFAULT 10 CHECK (judging_potential BETWEEN 1 AND 20),
    region_specialty  INTEGER,
    wage_weekly       INTEGER NOT NULL CHECK (wage_weekly > 0),
    contract_expiry   TEXT NOT NULL,
    club_id           INTEGER,
    PRIMARY KEY (world_id, id),
    FOREIGN KEY (world_id, nationality_id) REFERENCES nations(world_id, id),
    FOREIGN KEY (world_id, club_id) REFERENCES clubs(world_id, id)
) STRICT;

INSERT INTO staff_v2 (
    world_id, id, name, nationality_id, age, role, rating,
    judging_ability, judging_potential, region_specialty,
    wage_weekly, contract_expiry, club_id
)
SELECT
    world_id, id, name, nationality_id, age, role, rating,
    rating, rating, NULL,
    wage_weekly, contract_expiry, club_id
FROM staff;

DROP TABLE staff;
ALTER TABLE staff_v2 RENAME TO staff;

-- Backroom roles stay single-holder; scouts are a capped pool.
CREATE UNIQUE INDEX staff_club_role_idx
    ON staff (world_id, club_id, role)
    WHERE club_id IS NOT NULL AND role <> 'scout';
CREATE INDEX staff_club_idx ON staff (world_id, club_id);

CREATE TABLE facility_projects_v2 (
    world_id        INTEGER NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    club_id         INTEGER NOT NULL,
    track           TEXT NOT NULL CHECK (track IN (
                        'training_ground', 'youth_academy', 'scouting_network', 'stadium'
                    )),
    target_level    INTEGER NOT NULL CHECK (
                        target_level BETWEEN 1 AND 10
                        AND (track <> 'scouting_network' OR target_level BETWEEN 1 AND 5)
                    ),
    added_seats     INTEGER NOT NULL DEFAULT 0 CHECK (added_seats >= 0),
    cost            INTEGER NOT NULL CHECK (cost >= 0),
    completion_date TEXT NOT NULL,
    PRIMARY KEY (world_id, club_id, track),
    FOREIGN KEY (world_id, club_id) REFERENCES club_facilities(world_id, club_id)
) STRICT;

INSERT INTO facility_projects_v2 (
    world_id, club_id, track, target_level, added_seats, cost, completion_date
)
SELECT
    world_id, club_id, track, target_level, added_seats, cost, completion_date
FROM facility_projects;

DROP TABLE facility_projects;
ALTER TABLE facility_projects_v2 RENAME TO facility_projects;

CREATE INDEX facility_projects_completion_idx
    ON facility_projects (world_id, completion_date);
