-- World-pack metadata.
--
-- The five-file JSON pack carries a manifest and optional inter-league
-- promotion/relegation links that are not part of the simulation domain. They
-- live in their own tables so importing a pack and exporting it again is
-- lossless without teaching `sim-core` about the file format.

CREATE TABLE world_pack_meta (
    world_id       INTEGER PRIMARY KEY REFERENCES worlds(id) ON DELETE CASCADE,
    schema_version INTEGER NOT NULL,
    pack_id        TEXT NOT NULL,
    author         TEXT NOT NULL,
    currency       TEXT NOT NULL,
    description    TEXT NOT NULL,
    start_date     TEXT NOT NULL
) STRICT;

CREATE TABLE world_pack_league_links (
    world_id             INTEGER NOT NULL REFERENCES worlds(id) ON DELETE CASCADE,
    league_id            INTEGER NOT NULL,
    promotion_league_id  INTEGER,
    relegation_league_id INTEGER,
    PRIMARY KEY (world_id, league_id),
    FOREIGN KEY (world_id, league_id) REFERENCES leagues(world_id, id),
    FOREIGN KEY (world_id, promotion_league_id) REFERENCES leagues(world_id, id),
    FOREIGN KEY (world_id, relegation_league_id) REFERENCES leagues(world_id, id),
    CHECK (promotion_league_id IS NULL OR promotion_league_id <> league_id),
    CHECK (relegation_league_id IS NULL OR relegation_league_id <> league_id)
) STRICT;
