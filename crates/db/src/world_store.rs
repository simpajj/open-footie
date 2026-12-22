//! Persistence for the full generated world.
//!
//! Saving is a single transaction with one prepared statement per table. That
//! keeps a 120-club / 2,600-player world comfortably under the one-second
//! interactive budget, even in debug builds.

use std::path::Path;

use rusqlite::{params, OptionalExtension, Row};
use sim_core::{
    default_formation_for_club, ensure_world_identities, ensure_world_visual_identities,
    seed_ai_identity, BadgeMotif, BadgePattern, BadgeShape, Club, ClubCharter, ClubColors,
    ClubFacilities, ClubIdentity, Color, FacilityProject, FacilityTrack, Fixture, IdentityPreset,
    KitPattern, League, MatchResult, Nation, Player, SquadEthos, Stadium, Staff, StaffRole,
    TacticalAxes, World, WORLD_FORMAT_VERSION,
};

use crate::{Database, DbError};

/// World-pack manifest fields that are not part of the simulation domain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PackMetaRecord {
    pub schema_version: u32,
    pub pack_id: String,
    pub author: String,
    pub currency: String,
    pub description: String,
    pub start_date: String,
}

/// Optional promotion/relegation links from one imported pack league to another.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LeagueLinkRecord {
    pub league_id: u32,
    pub promotion_league_id: Option<u32>,
    pub relegation_league_id: Option<u32>,
}

impl Database {
    /// Save one validated world and return its database id.
    ///
    /// The caller owns the transaction boundary: either every entity is stored
    /// or nothing is, so a failed save never leaves a half-imported world.
    pub fn save_world(&mut self, world: &World) -> Result<i64, DbError> {
        self.save_world_with_pack_meta(world, None, &[])
    }

    /// Save a world together with world-pack metadata in one transaction.
    ///
    /// The metadata only exists so an imported five-file pack can be exported
    /// again byte-for-byte. Normal generated worlds pass `None` and an empty
    /// link list and still save exactly as before.
    pub(crate) fn save_world_with_pack_meta(
        &mut self,
        world: &World,
        meta: Option<&PackMetaRecord>,
        links: &[LeagueLinkRecord],
    ) -> Result<i64, DbError> {
        world
            .validate()
            .map_err(|error| DbError::InvalidWorld(error.to_string()))?;

        let transaction = self.connection.transaction()?;
        transaction.execute(
            "INSERT INTO worlds (name, seed, season_start_year, format_version)
             VALUES (?1, ?2, ?3, ?4)",
            params![
                &world.name,
                world.seed as i64,
                i64::from(world.season_start_year),
                i64::from(WORLD_FORMAT_VERSION)
            ],
        )?;
        let world_id = transaction.last_insert_rowid();

        {
            let mut insert = transaction.prepare(
                "INSERT INTO nations (world_id, id, name, code, reputation, regen_quality)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )?;
            for nation in &world.nations {
                insert.execute(params![
                    world_id,
                    i64::from(nation.id),
                    &nation.name,
                    &nation.code,
                    i64::from(nation.reputation),
                    i64::from(nation.regen_quality)
                ])?;
            }
        }

        {
            let mut insert = transaction.prepare(
                "INSERT INTO leagues (
                     world_id, id, nation_id, name, tier, reputation,
                     promotion_spots, relegation_spots
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for league in &world.leagues {
                insert.execute(params![
                    world_id,
                    i64::from(league.id),
                    i64::from(league.nation_id),
                    &league.name,
                    i64::from(league.tier),
                    i64::from(league.reputation),
                    i64::from(league.promotion_spots),
                    i64::from(league.relegation_spots)
                ])?;
            }
        }

        {
            let mut insert = transaction.prepare(
                "INSERT INTO clubs (
                     world_id, id, nation_id, league_id, name, short_name, reputation,
                     balance, wage_budget, stadium_name, stadium_capacity,
                     primary_color, secondary_color, badge_shape, badge_pattern,
                     badge_motif, home_kit_pattern, away_primary_color,
                     away_secondary_color, away_kit_pattern, badge_established, badge_text,
                     captain_id, vice_captain_id, iconic_numbers_json, charter
                 ) VALUES (
                     ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10,
                     ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22,
                     ?23, ?24, ?25, ?26
                 )",
            )?;
            for club in &world.clubs {
                insert.execute(params![
                    world_id,
                    i64::from(club.id),
                    i64::from(club.nation_id),
                    i64::from(club.league_id),
                    &club.name,
                    &club.short_name,
                    i64::from(club.reputation),
                    club.balance,
                    i64::from(club.wage_budget),
                    &club.stadium.name,
                    i64::from(club.stadium.capacity),
                    club.colors.primary.to_hex(),
                    club.colors.secondary.to_hex(),
                    club.badge_shape.code(),
                    club.badge_pattern.code(),
                    club.badge_motif.code(),
                    club.home_kit_pattern.code(),
                    club.away_primary_color.to_hex(),
                    club.away_secondary_color.to_hex(),
                    club.away_kit_pattern.code(),
                    club.badge_established.map(i64::from),
                    club.badge_text.as_deref(),
                    club.captain_id.map(i64::from),
                    club.vice_captain_id.map(i64::from),
                    if club.iconic_numbers.is_empty() {
                        std::borrow::Cow::Borrowed("[]")
                    } else {
                        std::borrow::Cow::Owned(
                            serde_json::to_string(&club.iconic_numbers)
                                .map_err(|error| DbError::CorruptWorld(error.to_string()))?,
                        )
                    },
                    club.charter.map(ClubCharter::code)
                ])?;
            }
        }

        {
            let mut insert = transaction.prepare(
                "INSERT INTO club_identities (
                     owner_kind, owner_id, club_id, preset, possession, pressing,
                     tempo, attacking_risk, squad_ethos
                 ) VALUES ('world', ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for club in &world.clubs {
                let identity = club.identity.clone().unwrap_or_else(|| {
                    let code = world
                        .nation(club.nation_id)
                        .map_or("", |nation| nation.code.as_str());
                    seed_ai_identity(
                        club.id,
                        club.reputation,
                        code,
                        default_formation_for_club(club.id),
                    )
                });
                insert.execute(params![
                    world_id,
                    i64::from(club.id),
                    identity.preset.code(),
                    i64::from(identity.axes.possession),
                    i64::from(identity.axes.pressing),
                    i64::from(identity.axes.tempo),
                    i64::from(identity.axes.attacking_risk),
                    identity.squad_ethos.code()
                ])?;
            }
        }

        {
            let mut insert = transaction.prepare(
                "INSERT INTO players (
                     world_id, id, club_id, nation_id, name, position, age, squad_number,
                     finishing, passing, dribbling, tackling, marking, crossing, goalkeeping,
                     decisions, vision, composure, work_rate, leadership, pace, stamina, strength,
                     current_ability, potential, consistency, injury_proneness,
                     morale, form, fitness, wage, contract_expires, archetype, squad_tier, traits,
                     release_clause, sell_on_beneficiary_club_id, sell_on_percentage
                 ) VALUES (
                     ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8,
                     ?9, ?10, ?11, ?12, ?13, ?14, ?15,
                     ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23,
                     ?24, ?25, ?26, ?27,
                     ?28, ?29, ?30, ?31, ?32, ?33, ?34, ?35,
                     ?36, ?37, ?38
                 )",
            )?;
            for player in &world.players {
                let attributes = player.attributes;
                let hidden = player.hidden;
                insert.execute(params![
                    world_id,
                    i64::from(player.id),
                    player.club_id.map(i64::from),
                    i64::from(player.nation_id),
                    &player.name,
                    player.position.code(),
                    i64::from(player.age),
                    player.squad_number.map(i64::from),
                    i64::from(attributes.finishing),
                    i64::from(attributes.passing),
                    i64::from(attributes.dribbling),
                    i64::from(attributes.tackling),
                    i64::from(attributes.marking),
                    i64::from(attributes.crossing),
                    i64::from(attributes.goalkeeping),
                    i64::from(attributes.decisions),
                    i64::from(attributes.vision),
                    i64::from(attributes.composure),
                    i64::from(attributes.work_rate),
                    i64::from(attributes.leadership),
                    i64::from(attributes.pace),
                    i64::from(attributes.stamina),
                    i64::from(attributes.strength),
                    i64::from(hidden.current_ability),
                    i64::from(hidden.potential),
                    i64::from(hidden.consistency),
                    i64::from(hidden.injury_proneness),
                    i64::from(player.morale),
                    i64::from(player.form),
                    i64::from(player.fitness),
                    i64::from(player.wage),
                    player.contract_expires.to_iso(),
                    player.archetype.code(),
                    player.squad_tier.code(),
                    traits_to_db(&player.traits),
                    player.release_clause,
                    player
                        .sell_on_clause
                        .as_ref()
                        .map(|clause| i64::from(clause.beneficiary_club_id)),
                    player
                        .sell_on_clause
                        .as_ref()
                        .map_or(0i64, |clause| i64::from(clause.percentage))
                ])?;
            }
        }

        {
            let mut insert = transaction.prepare(
                "INSERT INTO fixtures (
                     world_id, id, league_id, season_start_year, matchday, kickoff_date,
                     home_club_id, away_club_id, home_goals, away_goals
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            )?;
            for fixture in &world.fixtures {
                insert.execute(params![
                    world_id,
                    i64::from(fixture.id),
                    i64::from(fixture.league_id),
                    i64::from(fixture.season_start_year),
                    i64::from(fixture.matchday),
                    fixture.date.to_iso(),
                    i64::from(fixture.home_club_id),
                    i64::from(fixture.away_club_id),
                    fixture.result.map(|result| i64::from(result.home_goals)),
                    fixture.result.map(|result| i64::from(result.away_goals))
                ])?;
            }
        }

        {
            let mut insert = transaction.prepare(
                "INSERT INTO staff (
                     world_id, id, name, nationality_id, age, role, rating,
                     judging_ability, judging_potential, region_specialty,
                     wage_weekly, contract_expiry, club_id,
                     former_player_id, mentor_club_id, former_player_of_user,
                     career_apps_for_user
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13,
                           ?14, ?15, ?16, ?17)",
            )?;
            for member in &world.staff {
                insert.execute(params![
                    world_id,
                    i64::from(member.id),
                    &member.name,
                    i64::from(member.nationality_id),
                    i64::from(member.age),
                    member.role.code(),
                    i64::from(member.rating),
                    i64::from(member.judging_ability),
                    i64::from(member.judging_potential),
                    member.region_specialty.map(i64::from),
                    i64::from(member.wage_weekly),
                    member.contract_expiry.to_iso(),
                    member.club_id.map(i64::from),
                    member.former_player_id.map(i64::from),
                    member.mentor_club_id.map(i64::from),
                    i64::from(member.former_player_of_user),
                    i64::from(member.career_apps_for_user)
                ])?;
            }
        }

        {
            let mut insert = transaction.prepare(
                "INSERT INTO club_facilities (
                     world_id, club_id, training_level, youth_level, scouting_level
                 ) VALUES (?1, ?2, ?3, ?4, ?5)",
            )?;
            for facilities in &world.facilities {
                insert.execute(params![
                    world_id,
                    i64::from(facilities.club_id),
                    i64::from(facilities.training_level),
                    i64::from(facilities.youth_level),
                    i64::from(facilities.scouting_level)
                ])?;
            }
        }

        {
            let mut insert = transaction.prepare(
                "INSERT INTO facility_projects (
                     world_id, club_id, track, target_level, added_seats, cost, completion_date
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?;
            for facilities in &world.facilities {
                for project in &facilities.projects {
                    insert.execute(params![
                        world_id,
                        i64::from(facilities.club_id),
                        project.track.code(),
                        i64::from(project.target_level),
                        i64::from(project.added_seats),
                        project.cost,
                        project.completion_date.to_iso()
                    ])?;
                }
            }
        }

        if let Some(meta) = meta {
            transaction.execute(
                "INSERT INTO world_pack_meta (
                     world_id, schema_version, pack_id, author, currency, description, start_date
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    world_id,
                    i64::from(meta.schema_version),
                    &meta.pack_id,
                    &meta.author,
                    &meta.currency,
                    &meta.description,
                    &meta.start_date
                ],
            )?;
        }

        {
            let mut insert = transaction.prepare(
                "INSERT INTO world_pack_league_links (
                     world_id, league_id, promotion_league_id, relegation_league_id
                 ) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for link in links {
                insert.execute(params![
                    world_id,
                    i64::from(link.league_id),
                    link.promotion_league_id.map(i64::from),
                    link.relegation_league_id.map(i64::from)
                ])?;
            }
        }

        transaction.commit()?;
        Ok(world_id)
    }

    /// World-pack manifest metadata for an imported world, if it has any.
    pub(crate) fn load_pack_meta(&self, world_id: i64) -> Result<Option<PackMetaRecord>, DbError> {
        let row = self
            .connection
            .query_row(
                "SELECT schema_version, pack_id, author, currency, description, start_date
                 FROM world_pack_meta WHERE world_id = ?1",
                [world_id],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, String>(4)?,
                        row.get::<_, String>(5)?,
                    ))
                },
            )
            .optional()?;
        let Some((schema_version, pack_id, author, currency, description, start_date)) = row else {
            return Ok(None);
        };
        let schema_version = u32::try_from(schema_version).map_err(|_| {
            DbError::CorruptWorld(format!(
                "world {world_id} has an invalid pack schema version {schema_version}"
            ))
        })?;
        Ok(Some(PackMetaRecord {
            schema_version,
            pack_id,
            author,
            currency,
            description,
            start_date,
        }))
    }

    /// Promotion/relegation links persisted by an import.
    pub(crate) fn load_pack_links(&self, world_id: i64) -> Result<Vec<LeagueLinkRecord>, DbError> {
        let mut statement = self.connection.prepare(
            "SELECT league_id, promotion_league_id, relegation_league_id
             FROM world_pack_league_links WHERE world_id = ?1 ORDER BY league_id",
        )?;
        let mut rows = statement.query([world_id])?;
        let mut links = Vec::new();
        while let Some(row) = rows.next()? {
            links.push(LeagueLinkRecord {
                league_id: u32_column(row, 0)?,
                promotion_league_id: optional_u32_column(row, 1)?,
                relegation_league_id: optional_u32_column(row, 2)?,
            });
        }
        Ok(links)
    }

    /// Rebuild a complete world from its database rows.
    ///
    /// Rows are read back in id order, so export remains deterministic and a
    /// save/load round trip is byte-for-byte comparable in memory.
    pub fn load_world(&self, world_id: i64) -> Result<World, DbError> {
        let header = self
            .connection
            .query_row(
                "SELECT name, seed, season_start_year, format_version
                 FROM worlds WHERE id = ?1",
                [world_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                    ))
                },
            )
            .optional()?;

        let Some((name, seed, season_start_year, format_version)) = header else {
            return Err(DbError::WorldNotFound(world_id));
        };
        let format_version = u32::try_from(format_version).map_err(|_| {
            DbError::CorruptWorld(format!("world {world_id} has an invalid format version"))
        })?;
        if format_version == 0 || format_version > WORLD_FORMAT_VERSION {
            return Err(DbError::CorruptWorld(format!(
                "world {world_id} uses format version {format_version}, this build reads {WORLD_FORMAT_VERSION}"
            )));
        }
        let season_start_year = u16::try_from(season_start_year).map_err(|_| {
            DbError::CorruptWorld(format!("world {world_id} has an invalid season start year"))
        })?;

        let mut nations = Vec::new();
        {
            let mut statement = self.connection.prepare(
                "SELECT id, name, code, reputation, regen_quality
                 FROM nations WHERE world_id = ?1 ORDER BY id",
            )?;
            let mut rows = statement.query([world_id])?;
            while let Some(row) = rows.next()? {
                nations.push(Nation {
                    id: u32_column(row, 0)?,
                    name: row.get(1)?,
                    code: row.get(2)?,
                    reputation: u8_column(row, 3)?,
                    regen_quality: u8_column(row, 4)?,
                });
            }
        }

        let mut leagues = Vec::new();
        {
            let mut statement = self.connection.prepare(
                "SELECT id, nation_id, name, tier, reputation, promotion_spots, relegation_spots
                 FROM leagues WHERE world_id = ?1 ORDER BY id",
            )?;
            let mut rows = statement.query([world_id])?;
            while let Some(row) = rows.next()? {
                leagues.push(League {
                    id: u32_column(row, 0)?,
                    nation_id: u32_column(row, 1)?,
                    name: row.get(2)?,
                    tier: u8_column(row, 3)?,
                    reputation: u8_column(row, 4)?,
                    promotion_spots: u8_column(row, 5)?,
                    relegation_spots: u8_column(row, 6)?,
                });
            }
        }

        let mut clubs = Vec::new();
        {
            let mut statement = self.connection.prepare(
                "SELECT id, nation_id, league_id, name, short_name, reputation, balance,
                        wage_budget, stadium_name, stadium_capacity, primary_color, secondary_color,
                        badge_shape, badge_pattern, badge_motif, home_kit_pattern,
                        away_primary_color, away_secondary_color, away_kit_pattern,
                        badge_established, badge_text, captain_id, vice_captain_id,
                        iconic_numbers_json, charter
                 FROM clubs WHERE world_id = ?1 ORDER BY id",
            )?;
            let mut rows = statement.query([world_id])?;
            while let Some(row) = rows.next()? {
                let id = u32_column(row, 0)?;
                let primary_color: String = row.get(10)?;
                let secondary_color: String = row.get(11)?;
                let badge_shape_code: String = row.get(12)?;
                let badge_pattern_code: String = row.get(13)?;
                let badge_motif_code: String = row.get(14)?;
                let home_kit_pattern_code: String = row.get(15)?;
                let away_primary_color: String = row.get(16)?;
                let away_secondary_color: String = row.get(17)?;
                let away_kit_pattern_code: String = row.get(18)?;
                let badge_shape = BadgeShape::from_code(&badge_shape_code).ok_or_else(|| {
                    DbError::CorruptWorld(format!(
                        "club {id} has unknown badge shape {badge_shape_code}"
                    ))
                })?;
                let badge_pattern =
                    BadgePattern::from_code(&badge_pattern_code).ok_or_else(|| {
                        DbError::CorruptWorld(format!(
                            "club {id} has unknown badge pattern {badge_pattern_code}"
                        ))
                    })?;
                let badge_motif = BadgeMotif::from_code(&badge_motif_code).ok_or_else(|| {
                    DbError::CorruptWorld(format!(
                        "club {id} has unknown badge motif {badge_motif_code}"
                    ))
                })?;
                let home_kit_pattern =
                    KitPattern::from_code(&home_kit_pattern_code).ok_or_else(|| {
                        DbError::CorruptWorld(format!(
                            "club {id} has unknown home kit pattern {home_kit_pattern_code}"
                        ))
                    })?;
                let away_kit_pattern =
                    KitPattern::from_code(&away_kit_pattern_code).ok_or_else(|| {
                        DbError::CorruptWorld(format!(
                            "club {id} has unknown away kit pattern {away_kit_pattern_code}"
                        ))
                    })?;
                let badge_established = row
                    .get::<_, Option<i64>>(19)?
                    .map(|year| {
                        u16::try_from(year).map_err(|_| {
                            DbError::CorruptWorld(format!(
                                "club {id} has invalid badge established year {year}"
                            ))
                        })
                    })
                    .transpose()?;
                let badge_text: Option<String> = row.get(20)?;
                let iconic_numbers_json: String = row.get(23)?;
                let charter_code: Option<String> = row.get(24)?;
                let charter = charter_code
                    .as_deref()
                    .map(|code| {
                        ClubCharter::from_code(code).ok_or_else(|| {
                            DbError::CorruptWorld(format!("club {id} has unknown charter {code}"))
                        })
                    })
                    .transpose()?;
                let iconic_numbers = if iconic_numbers_json == "[]" {
                    Vec::new()
                } else {
                    serde_json::from_str(&iconic_numbers_json).map_err(|error| {
                        DbError::CorruptWorld(format!(
                            "club {id} has invalid iconic numbers: {error}"
                        ))
                    })?
                };
                clubs.push(Club {
                    id,
                    nation_id: u32_column(row, 1)?,
                    league_id: u32_column(row, 2)?,
                    name: row.get(3)?,
                    short_name: row.get(4)?,
                    reputation: u8_column(row, 5)?,
                    balance: row.get(6)?,
                    wage_budget: u32_column(row, 7)?,
                    stadium: Stadium {
                        name: row.get(8)?,
                        capacity: u32_column(row, 9)?,
                    },
                    colors: ClubColors {
                        primary: color(&primary_color, id)?,
                        secondary: color(&secondary_color, id)?,
                    },
                    fanbase_size: 0,
                    fan_loyalty: 0,
                    badge_shape,
                    badge_pattern,
                    badge_motif,
                    home_kit_pattern,
                    away_primary_color: color(&away_primary_color, id)?,
                    away_secondary_color: color(&away_secondary_color, id)?,
                    away_kit_pattern,
                    badge_established,
                    badge_text,
                    identity: None,
                    captain_id: optional_u32_column(row, 21)?,
                    vice_captain_id: optional_u32_column(row, 22)?,
                    iconic_numbers,
                    charter,
                });
            }
        }

        {
            let mut identities: std::collections::HashMap<u32, ClubIdentity> =
                std::collections::HashMap::new();
            let mut statement = self.connection().prepare(
                "SELECT club_id, preset, possession, pressing, tempo, attacking_risk, squad_ethos
                 FROM club_identities WHERE owner_kind = 'world' AND owner_id = ?1",
            )?;
            let mut rows = statement.query([world_id])?;
            while let Some(row) = rows.next()? {
                let club_id = u32_column(row, 0)?;
                let preset_code: String = row.get(1)?;
                let preset = IdentityPreset::from_code(&preset_code).ok_or_else(|| {
                    DbError::CorruptWorld(format!(
                        "club {club_id} has unknown identity preset {preset_code}"
                    ))
                })?;
                let ethos_code: String = row.get(6)?;
                let squad_ethos = SquadEthos::from_code(&ethos_code).ok_or_else(|| {
                    DbError::CorruptWorld(format!(
                        "club {club_id} has unknown squad ethos {ethos_code}"
                    ))
                })?;
                identities.insert(
                    club_id,
                    ClubIdentity {
                        preset,
                        axes: TacticalAxes::new(
                            u8_column(row, 2)?,
                            u8_column(row, 3)?,
                            u8_column(row, 4)?,
                            u8_column(row, 5)?,
                        ),
                        squad_ethos,
                    },
                );
            }
            for club in &mut clubs {
                if let Some(identity) = identities.remove(&club.id) {
                    club.identity = Some(identity);
                }
            }
        }

        let mut players = Vec::new();
        {
            let mut statement = self.connection.prepare(
                "SELECT id, club_id, nation_id, name, position, age, squad_number,
                        finishing, passing, dribbling, tackling, marking, crossing, goalkeeping,
                        decisions, vision, composure, work_rate, leadership, pace, stamina,
                        strength, current_ability, potential, consistency, injury_proneness,
                        morale, form, fitness, wage, contract_expires, archetype, squad_tier, traits,
                        release_clause, sell_on_beneficiary_club_id, sell_on_percentage
                 FROM players WHERE world_id = ?1 ORDER BY id",
            )?;
            let mut rows = statement.query([world_id])?;
            while let Some(row) = rows.next()? {
                let id = u32_column(row, 0)?;
                let position_code: String = row.get(4)?;
                let position = sim_core::Position::from_code(&position_code).ok_or_else(|| {
                    DbError::CorruptWorld(format!(
                        "player {id} has unknown position {position_code}"
                    ))
                })?;
                let archetype_code: String = row.get(31)?;
                let archetype =
                    sim_core::PlayerArchetype::from_code(&archetype_code).ok_or_else(|| {
                        DbError::CorruptWorld(format!(
                            "player {id} has unknown archetype {archetype_code}"
                        ))
                    })?;
                let contract_expires = parse_date(row, 30)?;
                let squad_tier_code: String = row.get(32)?;
                let squad_tier =
                    sim_core::SquadTier::from_code(&squad_tier_code).ok_or_else(|| {
                        DbError::CorruptWorld(format!(
                            "player {id} has unknown squad tier {squad_tier_code}"
                        ))
                    })?;

                let age = u8_column(row, 5)?;
                let traits_text: String = row.get(33)?;
                let traits = traits_from_db(&traits_text, id)?;
                let release_clause = row.get::<_, Option<i64>>(34)?;
                let sell_on_beneficiary_club_id = optional_u32_column(row, 35)?;
                let sell_on_percentage = u8_column(row, 36)?;
                let sell_on_clause = sell_on_beneficiary_club_id.and_then(|beneficiary| {
                    (sell_on_percentage > 0).then_some(sim_core::SellOnClause {
                        beneficiary_club_id: beneficiary,
                        percentage: sell_on_percentage,
                    })
                });
                players.push(Player {
                    id,
                    club_id: optional_u32_column(row, 1)?,
                    nation_id: u32_column(row, 2)?,
                    name: row.get(3)?,
                    age,
                    position,
                    secondary_positions: sim_core::seeded_secondary_positions(position, age),
                    retraining_position: None,
                    retraining_progress: 0,
                    squad_number: optional_u8_column(row, 6)?,
                    attributes: sim_core::Attributes {
                        finishing: u8_column(row, 7)?,
                        passing: u8_column(row, 8)?,
                        dribbling: u8_column(row, 9)?,
                        tackling: u8_column(row, 10)?,
                        marking: u8_column(row, 11)?,
                        crossing: u8_column(row, 12)?,
                        goalkeeping: u8_column(row, 13)?,
                        decisions: u8_column(row, 14)?,
                        vision: u8_column(row, 15)?,
                        composure: u8_column(row, 16)?,
                        work_rate: u8_column(row, 17)?,
                        leadership: u8_column(row, 18)?,
                        pace: u8_column(row, 19)?,
                        stamina: u8_column(row, 20)?,
                        strength: u8_column(row, 21)?,
                    },
                    hidden: sim_core::HiddenAttributes {
                        current_ability: u8_column(row, 22)?,
                        potential: u8_column(row, 23)?,
                        consistency: u8_column(row, 24)?,
                        injury_proneness: u8_column(row, 25)?,
                    },
                    morale: u8_column(row, 26)?,
                    form: u8_column(row, 27)?,
                    fitness: u8_column(row, 28)?,
                    wage: u32_column(row, 29)?,
                    contract_expires,
                    archetype,
                    squad_tier,
                    traits,
                    release_clause,
                    sell_on_clause,
                    reject_all_offers: false,
                });
            }
        }

        let mut staff = Vec::new();
        {
            let mut statement = self.connection.prepare(
                "SELECT id, name, nationality_id, age, role, rating,
                        judging_ability, judging_potential, region_specialty,
                        wage_weekly, contract_expiry, club_id,
                        former_player_id, mentor_club_id, former_player_of_user,
                        career_apps_for_user
                 FROM staff WHERE world_id = ?1 ORDER BY id",
            )?;
            let mut rows = statement.query([world_id])?;
            while let Some(row) = rows.next()? {
                let id = u32_column(row, 0)?;
                let role_code: String = row.get(4)?;
                let role = StaffRole::from_code(&role_code).ok_or_else(|| {
                    DbError::CorruptWorld(format!("staff {id} has unknown role {role_code}"))
                })?;
                staff.push(Staff {
                    id,
                    name: row.get(1)?,
                    nationality_id: u32_column(row, 2)?,
                    age: u8_column(row, 3)?,
                    role,
                    rating: u8_column(row, 5)?,
                    judging_ability: u8_column(row, 6)?,
                    judging_potential: u8_column(row, 7)?,
                    region_specialty: optional_u32_column(row, 8)?,
                    wage_weekly: u32_column(row, 9)?,
                    contract_expiry: parse_date(row, 10)?,
                    club_id: optional_u32_column(row, 11)?,
                    former_player_id: optional_u32_column(row, 12)?,
                    mentor_club_id: optional_u32_column(row, 13)?,
                    former_player_of_user: row.get::<_, i64>(14)? != 0,
                    career_apps_for_user: u16::try_from(row.get::<_, i64>(15)?).map_err(|_| {
                        DbError::CorruptWorld(format!(
                            "staff {id} has invalid career apps for user"
                        ))
                    })?,
                });
            }
        }

        let mut facilities = Vec::new();
        {
            let mut statement = self.connection.prepare(
                "SELECT club_id, training_level, youth_level, scouting_level
                 FROM club_facilities WHERE world_id = ?1 ORDER BY club_id",
            )?;
            let mut rows = statement.query([world_id])?;
            while let Some(row) = rows.next()? {
                facilities.push(ClubFacilities {
                    club_id: u32_column(row, 0)?,
                    training_level: u8_column(row, 1)?,
                    youth_level: u8_column(row, 2)?,
                    scouting_level: u8_column(row, 3)?,
                    projects: Vec::new(),
                });
            }
        }
        {
            let mut statement = self.connection.prepare(
                "SELECT club_id, track, target_level, added_seats, cost, completion_date
                 FROM facility_projects WHERE world_id = ?1 ORDER BY club_id, track",
            )?;
            let mut rows = statement.query([world_id])?;
            while let Some(row) = rows.next()? {
                let club_id = u32_column(row, 0)?;
                let track_code: String = row.get(1)?;
                let track = FacilityTrack::from_code(&track_code).ok_or_else(|| {
                    DbError::CorruptWorld(format!(
                        "club {club_id} has unknown facility track {track_code}"
                    ))
                })?;
                if let Some(facilities) = facilities
                    .iter_mut()
                    .find(|facilities| facilities.club_id == club_id)
                {
                    facilities.projects.push(FacilityProject {
                        track,
                        target_level: u8_column(row, 2)?,
                        added_seats: u32_column(row, 3)?,
                        cost: row.get(4)?,
                        completion_date: parse_date(row, 5)?,
                    });
                }
            }
        }

        let mut fixtures = Vec::new();
        {
            let mut statement = self.connection.prepare(
                "SELECT id, league_id, season_start_year, matchday, kickoff_date,
                        home_club_id, away_club_id, home_goals, away_goals
                 FROM fixtures WHERE world_id = ?1 ORDER BY id",
            )?;
            let mut rows = statement.query([world_id])?;
            while let Some(row) = rows.next()? {
                let id = u32_column(row, 0)?;
                let date = parse_date(row, 4)?;
                let home_goals = optional_u8_column(row, 7)?;
                let away_goals = optional_u8_column(row, 8)?;
                let result = match (home_goals, away_goals) {
                    (Some(home_goals), Some(away_goals)) => Some(MatchResult {
                        home_goals,
                        away_goals,
                    }),
                    (None, None) => None,
                    _ => {
                        return Err(DbError::CorruptWorld(format!(
                            "fixture {id} has only one half of a score"
                        )));
                    }
                };
                fixtures.push(Fixture {
                    id,
                    league_id: u32_column(row, 1)?,
                    season_start_year: u16_column(row, 2)?,
                    matchday: u16_column(row, 3)?,
                    date,
                    home_club_id: u32_column(row, 5)?,
                    away_club_id: u32_column(row, 6)?,
                    result,
                    competition: sim_core::FixtureCompetition::League,
                    cup_id: None,
                    stage: None,
                });
            }
        }

        let mut world = World {
            name,
            seed: seed as u64,
            season_start_year,
            nations,
            leagues,
            clubs,
            players,
            fixtures,
            staff,
            facilities,
            rivalries: Vec::new(),
        };
        ensure_world_visual_identities(&mut world);
        ensure_world_identities(&mut world);
        sim_core::club_memory::ensure_world_rivalries(&mut world);
        sim_core::backfill_world_fanbases(&mut world);
        sim_core::personality::ensure_world_personality(&mut world);
        world
            .validate()
            .map_err(|error| DbError::CorruptWorld(error.to_string()))?;
        Ok(world)
    }
}

/// Create a fresh save database and store `world` in one call.
///
/// This is the entry point used by the worldgen CLI and by first-run setup. The
/// connection is dropped before returning, which checkpoints the WAL so the
/// resulting `.db` file is self-contained.
pub fn write_world_file(path: impl AsRef<Path>, world: &World) -> Result<i64, DbError> {
    let mut database = Database::open(path)?;
    database.save_world(world)
}

fn u8_column(row: &Row<'_>, index: usize) -> Result<u8, DbError> {
    let value: i64 = row.get(index)?;
    u8::try_from(value)
        .map_err(|_| DbError::CorruptWorld(format!("column {index} value {value} is not a u8")))
}

fn u16_column(row: &Row<'_>, index: usize) -> Result<u16, DbError> {
    let value: i64 = row.get(index)?;
    u16::try_from(value)
        .map_err(|_| DbError::CorruptWorld(format!("column {index} value {value} is not a u16")))
}

fn u32_column(row: &Row<'_>, index: usize) -> Result<u32, DbError> {
    let value: i64 = row.get(index)?;
    u32::try_from(value)
        .map_err(|_| DbError::CorruptWorld(format!("column {index} value {value} is not a u32")))
}

fn optional_u8_column(row: &Row<'_>, index: usize) -> Result<Option<u8>, DbError> {
    let value: Option<i64> = row.get(index)?;
    value
        .map(|value| {
            u8::try_from(value).map_err(|_| {
                DbError::CorruptWorld(format!("column {index} value {value} is not a u8"))
            })
        })
        .transpose()
}

fn optional_u32_column(row: &Row<'_>, index: usize) -> Result<Option<u32>, DbError> {
    let value: Option<i64> = row.get(index)?;
    value
        .map(|value| {
            u32::try_from(value).map_err(|_| {
                DbError::CorruptWorld(format!("column {index} value {value} is not a u32"))
            })
        })
        .transpose()
}

fn parse_date(row: &Row<'_>, index: usize) -> Result<sim_core::GameDate, DbError> {
    let raw: String = row.get(index)?;
    sim_core::GameDate::parse_iso(&raw).map_err(|error| {
        DbError::CorruptWorld(format!("column {index} has invalid date {raw}: {error}"))
    })
}

fn traits_to_db(traits: &[sim_core::PlayerTrait]) -> String {
    traits
        .iter()
        .map(|trait_kind| trait_kind.code())
        .collect::<Vec<_>>()
        .join(",")
}

fn traits_from_db(raw: &str, player_id: u32) -> Result<Vec<sim_core::PlayerTrait>, DbError> {
    let mut traits = Vec::new();
    for code in raw
        .split(',')
        .map(str::trim)
        .filter(|code| !code.is_empty())
    {
        let trait_kind = sim_core::PlayerTrait::from_code(code).ok_or_else(|| {
            DbError::CorruptWorld(format!("player {player_id} has unknown trait '{code}'"))
        })?;
        traits.push(trait_kind);
    }
    Ok(traits)
}

fn color(raw: &str, club_id: u32) -> Result<Color, DbError> {
    Color::from_hex(raw)
        .ok_or_else(|| DbError::CorruptWorld(format!("club {club_id} has invalid color {raw}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use sim_core::{generate_world, WorldGenConfig};

    struct TempDb {
        path: PathBuf,
    }

    impl TempDb {
        fn new(label: &str) -> Self {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("system clock is after the epoch")
                .as_nanos();
            Self {
                path: std::env::temp_dir().join(format!(
                    "openfootie-{label}-{}-{nanos}.db",
                    std::process::id()
                )),
            }
        }

        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDb {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
            for suffix in ["-wal", "-shm"] {
                let _ = fs::remove_file(PathBuf::from(format!("{}{suffix}", self.path.display())));
            }
        }
    }

    #[test]
    fn legacy_world_rows_backfill_visual_identity_on_load() {
        let world = generate_world(&WorldGenConfig::default());
        let mut database = Database::open_in_memory().expect("in-memory database");
        let world_id = database.save_world(&world).expect("save generated world");
        database
            .connection()
            .execute(
                "UPDATE clubs SET
                     badge_shape = 'heater', badge_pattern = 'solid', badge_motif = 'monogram',
                     home_kit_pattern = 'solid', away_primary_color = '#000000',
                     away_secondary_color = '#000000', away_kit_pattern = 'solid',
                     badge_established = NULL, badge_text = NULL
                 WHERE world_id = ?1",
                [world_id],
            )
            .expect("reset rows to the legacy sentinel");
        let loaded = database.load_world(world_id).expect("load legacy world");
        assert_eq!(loaded.clubs, world.clubs);
        assert!(loaded.clubs.iter().all(|club| {
            !club.visual_identity().is_legacy_sentinel()
                && sim_core::contrast_ratio(club.away_primary_color, club.colors.primary) >= 4.5
        }));
    }

    #[test]
    fn world_round_trips_through_sqlite() {
        let mut world = generate_world(&WorldGenConfig::default());
        world.fixtures[0].result = Some(MatchResult {
            home_goals: 3,
            away_goals: 1,
        });
        let mut database = Database::open_in_memory().expect("in-memory database");

        let world_id = database.save_world(&world).expect("save generated world");
        let loaded = database.load_world(world_id).expect("load saved world");

        assert_eq!(loaded, world);
        let identities: i64 = database
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM club_identities
                 WHERE owner_kind = 'world' AND owner_id = ?1",
                [world_id],
                |row| row.get(0),
            )
            .expect("world identity count");
        assert_eq!(identities, world.clubs.len() as i64);
        assert_eq!(
            database
                .connection()
                .query_row(
                    "SELECT COUNT(*) FROM players WHERE world_id = ?1 AND club_id IS NULL",
                    [world_id],
                    |row| row.get::<_, i64>(0),
                )
                .expect("free agent count"),
            40
        );
    }

    #[test]
    fn multiple_worlds_can_share_one_database() {
        let first = generate_world(&WorldGenConfig::default());
        let second = generate_world(&WorldGenConfig {
            seed: 9,
            name: "Second World".to_string(),
            ..WorldGenConfig::default()
        });
        let mut database = Database::open_in_memory().expect("in-memory database");

        let first_id = database.save_world(&first).expect("save first world");
        let second_id = database.save_world(&second).expect("save second world");

        assert_ne!(first_id, second_id);
        assert_eq!(database.load_world(first_id).unwrap(), first);
        assert_eq!(database.load_world(second_id).unwrap(), second);
    }

    #[test]
    fn loading_a_missing_world_is_an_error() {
        let database = Database::open_in_memory().expect("in-memory database");
        assert!(matches!(
            database.load_world(404),
            Err(DbError::WorldNotFound(404))
        ));
    }

    #[test]
    fn generated_world_saves_to_a_file_in_under_a_second() {
        let temp = TempDb::new("perf");
        let mut database = Database::open(temp.path()).expect("open save file");
        let started = Instant::now();

        let world = generate_world(&WorldGenConfig::default());
        let world_id = database.save_world(&world).expect("save generated world");

        let elapsed = started.elapsed();
        assert_eq!(world_id, 1);
        assert!(world.players.len() > 2_680, "academy prospects add players");
        assert_eq!(world.clubs.len(), 120);
        assert!(
            elapsed < Duration::from_secs(1),
            "generation + save took {elapsed:?}, expected under 1s"
        );

        drop(database);
        assert!(
            temp.path().metadata().expect("save file exists").len() > 0,
            "save file should not be empty"
        );
    }

    #[test]
    fn invalid_world_is_rejected_before_writing() {
        let mut world = generate_world(&WorldGenConfig::default());
        // Careers may carry a club into debt, so use a genuinely broken graph
        // for the rejection test.
        world.clubs[0].name.clear();
        let mut database = Database::open_in_memory().expect("in-memory database");

        let error = database
            .save_world(&world)
            .expect_err("invalid world must be rejected");
        assert!(matches!(error, DbError::InvalidWorld(_)));

        let worlds: i64 = database
            .connection()
            .query_row("SELECT COUNT(*) FROM worlds", [], |row| row.get(0))
            .expect("world count");
        assert_eq!(worlds, 0, "failed validation must not leave a world row");
    }
}
