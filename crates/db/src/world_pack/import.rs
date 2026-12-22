//! Read, validate, and import a five-file pack into a fresh SQLite database.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use sim_core::{
    berger_schedule_seeded, derive_club_visual_identity_with_name, schedule_seed, Attributes,
    BadgeMotif, BadgePattern, BadgeShape, Club, ClubCharter, ClubColors, ClubIdentity, Color,
    Fixture, GameDate, HiddenAttributes, IdentityPreset, KitPattern, League, Nation, Player,
    PlayerArchetype, SquadEthos, Stadium, TacticalAxes, World,
};

use super::derive::{default_hidden_attributes, default_wage, fill_minimum_squads};
use super::model::{
    parse_archetype, parse_color, parse_position, PackFile, PackHiddenAttributes, PackLeague,
    PackPlayer, WorldPackFiles,
};
use super::validate::{validate_world_pack, ImportOptions, PackValidationError};
use super::{ImportReport, WorldPackError, PACK_SCHEMA_VERSION};
use crate::world_store::{LeagueLinkRecord, PackMetaRecord};
use crate::Database;

/// Read the five JSON files without validating cross-references.
///
/// Parse and I/O failures are collected into one structured report so a pack
/// author can fix several files in one pass.
pub fn read_world_pack(pack_dir: impl AsRef<Path>) -> Result<WorldPackFiles, WorldPackError> {
    let pack_dir = pack_dir.as_ref();
    let mut issues = PackValidationError::new();

    let manifest = read_json::<super::PackManifest>(pack_dir, PackFile::Manifest, &mut issues);
    let nations = read_json::<Vec<super::PackNation>>(pack_dir, PackFile::Nations, &mut issues);
    let leagues = read_json::<Vec<PackLeague>>(pack_dir, PackFile::Leagues, &mut issues);
    let clubs = read_json::<Vec<super::PackClub>>(pack_dir, PackFile::Clubs, &mut issues);
    let players = read_json::<Vec<PackPlayer>>(pack_dir, PackFile::Players, &mut issues);

    match (manifest, nations, leagues, clubs, players) {
        (Some(manifest), Some(nations), Some(leagues), Some(clubs), Some(players)) => {
            if issues.is_empty() {
                Ok(WorldPackFiles {
                    manifest,
                    nations,
                    leagues,
                    clubs,
                    players,
                })
            } else {
                Err(WorldPackError::Validation(issues))
            }
        }
        _ => Err(WorldPackError::Validation(issues)),
    }
}

fn read_json<T: DeserializeOwned>(
    pack_dir: &Path,
    file: PackFile,
    issues: &mut PackValidationError,
) -> Option<T> {
    let path = pack_dir.join(file.file_name());
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) => {
            issues.push(super::PackValidationIssue::new(
                file,
                None,
                None,
                format!("could not read {}: {error}", path.display()),
            ));
            return None;
        }
    };
    match serde_json::from_str(&text) {
        Ok(value) => Some(value),
        Err(error) => {
            issues.push(super::PackValidationIssue::new(
                file,
                None,
                None,
                format!("invalid JSON: {error}"),
            ));
            None
        }
    }
}

/// Validate a pack, optionally allowing squad autofill, then import it into a
/// brand-new database at `db_path`.
///
/// Any existing file at `db_path` (and its `-wal`/`-shm` companions) is
/// replaced. All world rows, pack metadata, league links, and the generated
/// initial fixture list are written in one transaction.
pub fn import_world_pack(
    pack_dir: impl AsRef<Path>,
    db_path: impl AsRef<Path>,
    options: ImportOptions,
) -> Result<ImportReport, WorldPackError> {
    let pack_dir = pack_dir.as_ref();
    let db_path = db_path.as_ref();

    let mut pack = read_world_pack(pack_dir)?;
    validate_world_pack(&pack, &options)?;

    let autofilled_players = if options.allow_autofill {
        fill_minimum_squads(&mut pack)
    } else {
        0
    };

    if autofilled_players > 0 {
        // Filler players are generated from validated clubs, but run the strict
        // rules again so an autofill bug can never write an invalid world.
        validate_world_pack(&pack, &ImportOptions::default())?;
    }

    let prepared = build_world(&pack)?;

    match write_database(db_path, &prepared.world, &prepared.meta, &prepared.links) {
        Ok(world_id) => Ok(ImportReport {
            db_path: db_path.to_path_buf(),
            schema_version: PACK_SCHEMA_VERSION,
            pack_id: pack.manifest.pack_id.clone(),
            world_name: prepared.world.name.clone(),
            seed: prepared.world.seed,
            season_start_year: prepared.world.season_start_year,
            start_date: prepared.meta.start_date.clone(),
            nations: prepared.world.nations.len(),
            leagues: prepared.world.leagues.len(),
            clubs: prepared.world.clubs.len(),
            players: prepared.world.players.len(),
            free_agents: prepared.world.free_agents().count(),
            autofilled_players,
            fixtures: prepared.world.fixtures.len(),
            world_id,
        }),
        Err(error) => {
            remove_database_files(db_path);
            Err(error)
        }
    }
}

struct PreparedWorld {
    world: World,
    meta: PackMetaRecord,
    links: Vec<LeagueLinkRecord>,
}

fn optional_enum<T>(
    club_id: &str,
    field: &str,
    value: Option<&str>,
    parse: impl Fn(&str) -> Option<T>,
    fallback: T,
) -> Result<T, WorldPackError> {
    match value {
        Some(text) => parse(text).ok_or_else(|| {
            WorldPackError::InvalidPack(format!("club '{club_id}' has unknown {field} '{text}'"))
        }),
        None => Ok(fallback),
    }
}

fn optional_color(
    club_id: &str,
    field: &str,
    value: Option<&str>,
    fallback: Color,
) -> Result<Color, WorldPackError> {
    match value {
        Some(text) => parse_color(text).ok_or_else(|| {
            WorldPackError::InvalidPack(format!("club '{club_id}' has invalid {field} '{text}'"))
        }),
        None => Ok(fallback),
    }
}

fn build_world(pack: &WorldPackFiles) -> Result<PreparedWorld, WorldPackError> {
    let start_date = GameDate::parse_iso(&pack.manifest.start_date)
        .map_err(|error| WorldPackError::InvalidPack(format!("invalid start_date: {error}")))?;
    let season_start_year = match pack.manifest.season_start_year {
        Some(year) => u16::try_from(year).map_err(|_| {
            WorldPackError::InvalidPack(format!("invalid season_start_year {year}"))
        })?,
        None => start_date.year(),
    };

    let mut nation_ids = HashMap::new();
    for (index, nation) in pack.nations.iter().enumerate() {
        nation_ids.insert(
            nation.id.clone(),
            checked_u32((index + 1) as i64, "nation id")?,
        );
    }
    let mut league_ids = HashMap::new();
    for (index, league) in pack.leagues.iter().enumerate() {
        league_ids.insert(
            league.id.clone(),
            checked_u32((index + 1) as i64, "league id")?,
        );
    }
    let mut club_ids = HashMap::new();
    for (index, club) in pack.clubs.iter().enumerate() {
        club_ids.insert(club.id.clone(), checked_u32((index + 1) as i64, "club id")?);
    }
    let mut player_ids = HashMap::new();
    for (index, player) in pack.players.iter().enumerate() {
        player_ids.insert(
            player.id.clone(),
            checked_u32((index + 1) as i64, "player id")?,
        );
    }

    let nations = pack
        .nations
        .iter()
        .map(|nation| {
            Ok(Nation {
                id: lookup(&nation_ids, &nation.id, "nation")?,
                name: nation.name.clone(),
                code: nation.code.clone(),
                reputation: checked_u8(nation.reputation, "nation reputation")?,
                regen_quality: match nation.regen_quality {
                    Some(value) => checked_u8(value, "nation regen quality")?,
                    None => 0,
                },
            })
        })
        .collect::<Result<Vec<_>, WorldPackError>>()?;

    let leagues = pack
        .leagues
        .iter()
        .map(|league| {
            Ok(League {
                id: lookup(&league_ids, &league.id, "league")?,
                nation_id: lookup(&nation_ids, &league.nation_id, "nation")?,
                name: league.name.clone(),
                tier: checked_u8(league.tier, "league tier")?,
                reputation: checked_u8(league.reputation, "league reputation")?,
                promotion_spots: checked_u8(league.promotion_spots, "promotion spots")?,
                relegation_spots: checked_u8(league.relegation_spots, "relegation spots")?,
            })
        })
        .collect::<Result<Vec<_>, WorldPackError>>()?;

    let clubs = pack
        .clubs
        .iter()
        .map(|club| {
            let id = lookup(&club_ids, &club.id, "club")?;
            let colors = ClubColors {
                primary: parse_color(&club.colors.primary).ok_or_else(|| {
                    WorldPackError::InvalidPack(format!(
                        "club '{}' has invalid primary color",
                        club.id
                    ))
                })?,
                secondary: parse_color(&club.colors.secondary).ok_or_else(|| {
                    WorldPackError::InvalidPack(format!(
                        "club '{}' has invalid secondary color",
                        club.id
                    ))
                })?,
            };
            let seeded = derive_club_visual_identity_with_name(id, colors, &club.name);
            Ok(Club {
                id,
                nation_id: lookup(&nation_ids, &club.nation_id, "nation")?,
                league_id: lookup(&league_ids, &club.league_id, "league")?,
                name: club.name.clone(),
                short_name: club.short_name.clone(),
                reputation: checked_u8(club.reputation, "club reputation")?,
                balance: club.balance,
                wage_budget: checked_u32(club.wage_budget, "wage budget")?,
                stadium: Stadium {
                    name: club.stadium.name.clone(),
                    capacity: checked_u32(club.stadium.capacity, "stadium capacity")?,
                },
                colors,
                fanbase_size: 0,
                fan_loyalty: 0,
                badge_shape: optional_enum(
                    &club.id,
                    "badge_shape",
                    club.badge_shape.as_deref(),
                    BadgeShape::from_code,
                    seeded.badge_shape,
                )?,
                badge_pattern: optional_enum(
                    &club.id,
                    "badge_pattern",
                    club.badge_pattern.as_deref(),
                    BadgePattern::from_code,
                    seeded.badge_pattern,
                )?,
                badge_motif: optional_enum(
                    &club.id,
                    "badge_motif",
                    club.badge_motif.as_deref(),
                    BadgeMotif::from_code,
                    seeded.badge_motif,
                )?,
                home_kit_pattern: optional_enum(
                    &club.id,
                    "home_kit_pattern",
                    club.home_kit_pattern.as_deref(),
                    KitPattern::from_code,
                    seeded.home_kit_pattern,
                )?,
                away_primary_color: optional_color(
                    &club.id,
                    "away_primary_color",
                    club.away_primary_color.as_deref(),
                    seeded.away_primary_color,
                )?,
                away_secondary_color: optional_color(
                    &club.id,
                    "away_secondary_color",
                    club.away_secondary_color.as_deref(),
                    seeded.away_secondary_color,
                )?,
                away_kit_pattern: optional_enum(
                    &club.id,
                    "away_kit_pattern",
                    club.away_kit_pattern.as_deref(),
                    KitPattern::from_code,
                    seeded.away_kit_pattern,
                )?,
                badge_established: match club.badge_established {
                    Some(year) => Some(checked_u16(year, "badge established year")?),
                    None => seeded.badge_established,
                },
                badge_text: match &club.badge_text {
                    Some(text) => {
                        let trimmed = text.trim();
                        if trimmed.is_empty() {
                            None
                        } else {
                            Some(trimmed.to_string())
                        }
                    }
                    None => seeded.badge_text,
                },
                identity: match &club.identity {
                    Some(identity) => Some(ClubIdentity {
                        preset: IdentityPreset::from_code(&identity.preset).ok_or_else(|| {
                            WorldPackError::InvalidPack(format!(
                                "club '{}' has unknown identity preset '{}'",
                                club.id, identity.preset
                            ))
                        })?,
                        axes: TacticalAxes::new(
                            checked_u8(identity.possession, "identity possession")?,
                            checked_u8(identity.pressing, "identity pressing")?,
                            checked_u8(identity.tempo, "identity tempo")?,
                            checked_u8(identity.attacking_risk, "identity attacking risk")?,
                        ),
                        squad_ethos: SquadEthos::from_code(&identity.squad_ethos).ok_or_else(
                            || {
                                WorldPackError::InvalidPack(format!(
                                    "club '{}' has unknown squad ethos '{}'",
                                    club.id, identity.squad_ethos
                                ))
                            },
                        )?,
                    }),
                    None => None,
                },
                captain_id: club
                    .captain_id
                    .as_deref()
                    .map(|slug| lookup(&player_ids, slug, "player"))
                    .transpose()?,
                vice_captain_id: club
                    .vice_captain_id
                    .as_deref()
                    .map(|slug| lookup(&player_ids, slug, "player"))
                    .transpose()?,
                iconic_numbers: Vec::new(),
                charter: match club.charter.as_deref() {
                    Some(code) => Some(ClubCharter::from_code(code).ok_or_else(|| {
                        WorldPackError::InvalidPack(format!(
                            "club '{}' has unknown charter '{code}'",
                            club.id
                        ))
                    })?),
                    None => None,
                },
            })
        })
        .collect::<Result<Vec<_>, WorldPackError>>()?;

    let players = pack
        .players
        .iter()
        .map(|player| {
            build_player(
                player,
                &player_ids,
                &nation_ids,
                &club_ids,
                season_start_year,
            )
        })
        .collect::<Result<Vec<_>, WorldPackError>>()?;

    let fixtures = build_fixtures(
        &leagues,
        &clubs,
        start_date,
        season_start_year,
        pack.manifest.seed,
    )?;

    let mut world = World {
        name: pack.manifest.name.clone(),
        seed: pack.manifest.seed,
        season_start_year,
        nations,
        leagues,
        clubs,
        players,
        fixtures,
        staff: Vec::new(),
        facilities: Vec::new(),
        rivalries: Vec::new(),
    };
    sim_core::generator::seed_world_support(&mut world);
    world
        .validate()
        .map_err(|error| WorldPackError::InvalidPack(error.to_string()))?;
    world
        .verify_schedules()
        .map_err(|error| WorldPackError::InvalidPack(error.to_string()))?;

    let meta = PackMetaRecord {
        schema_version: u32::try_from(PACK_SCHEMA_VERSION).unwrap_or(1),
        pack_id: pack.manifest.pack_id.clone(),
        author: pack.manifest.author.clone(),
        currency: pack.manifest.currency.clone(),
        description: pack.manifest.description.clone(),
        start_date: start_date.to_iso(),
    };

    let links = pack
        .leagues
        .iter()
        .map(|league| {
            Ok(LeagueLinkRecord {
                league_id: lookup(&league_ids, &league.id, "league")?,
                promotion_league_id: league
                    .promotion_league_id
                    .as_deref()
                    .map(|target| lookup(&league_ids, target, "promotion league"))
                    .transpose()?,
                relegation_league_id: league
                    .relegation_league_id
                    .as_deref()
                    .map(|target| lookup(&league_ids, target, "relegation league"))
                    .transpose()?,
            })
        })
        .collect::<Result<Vec<_>, WorldPackError>>()?;

    Ok(PreparedWorld { world, meta, links })
}

fn build_player(
    player: &PackPlayer,
    player_ids: &HashMap<String, u32>,
    nation_ids: &HashMap<String, u32>,
    club_ids: &HashMap<String, u32>,
    season_start_year: u16,
) -> Result<Player, WorldPackError> {
    let position = parse_position(&player.position).ok_or_else(|| {
        WorldPackError::InvalidPack(format!("player '{}' has invalid position", player.id))
    })?;
    let attributes = attributes_from_pack(&player.attributes)?;
    let age = checked_u8(player.age, "player age")?;

    let derived = default_hidden_attributes(&attributes, position, age);
    let hidden = hidden_from_pack(player.hidden.as_ref(), derived)?;

    let contract_expires = match player.contract_expires.as_deref() {
        Some(text) => GameDate::parse_iso(text).map_err(|error| {
            WorldPackError::InvalidPack(format!(
                "player '{}' has invalid contract_expires: {error}",
                player.id
            ))
        })?,
        None => GameDate::new(season_start_year.saturating_add(1), 6, 30).map_err(|error| {
            WorldPackError::InvalidPack(format!(
                "player '{}' default contract date is invalid: {error}",
                player.id
            ))
        })?,
    };

    let archetype = match player.archetype.as_deref() {
        Some(text) => parse_archetype(text).ok_or_else(|| {
            WorldPackError::InvalidPack(format!(
                "player '{}' has unknown archetype '{text}'",
                player.id
            ))
        })?,
        None => PlayerArchetype::SquadPlayer,
    };

    let squad_tier = match player.squad_tier.as_deref() {
        None => sim_core::SquadTier::Senior,
        Some(code) => sim_core::SquadTier::from_code(code).ok_or_else(|| {
            WorldPackError::InvalidPack(format!(
                "player '{}' has unknown squad tier '{code}'",
                player.id
            ))
        })?,
    };

    let traits = player
        .traits
        .iter()
        .map(|code| {
            sim_core::PlayerTrait::from_code(code).ok_or_else(|| {
                WorldPackError::InvalidPack(format!(
                    "player '{}' has unknown trait '{code}'",
                    player.id
                ))
            })
        })
        .collect::<Result<Vec<_>, _>>()?;

    Ok(Player {
        id: lookup(player_ids, &player.id, "player")?,
        club_id: player
            .club_id
            .as_deref()
            .map(|club| lookup(club_ids, club, "club"))
            .transpose()?,
        nation_id: lookup(nation_ids, &player.nation_id, "nation")?,
        name: player.name.clone(),
        age,
        position,
        secondary_positions: sim_core::seeded_secondary_positions(position, age),
        retraining_position: None,
        retraining_progress: 0,
        squad_number: player
            .squad_number
            .map(|value| checked_u8(value, "squad number"))
            .transpose()?,
        attributes,
        hidden,
        morale: optional_u8(player.morale, 10, "morale")?,
        form: optional_u8(player.form, 10, "form")?,
        fitness: optional_u8(player.fitness, 100, "fitness")?,
        wage: match player.wage {
            Some(value) => checked_u32(value, "wage")?,
            None => default_wage(hidden.current_ability),
        },
        contract_expires,
        archetype,
        squad_tier,
        traits,
        release_clause: None,
        sell_on_clause: None,
        reject_all_offers: false,
    })
}

fn hidden_from_pack(
    hidden: Option<&PackHiddenAttributes>,
    derived: HiddenAttributes,
) -> Result<HiddenAttributes, WorldPackError> {
    let mut result = derived;
    let Some(hidden) = hidden else {
        return Ok(result);
    };
    if let Some(value) = hidden.current_ability {
        result.current_ability = checked_u8(value, "current ability")?;
    }
    if let Some(value) = hidden.potential {
        result.potential = checked_u8(value, "potential")?;
    }
    if let Some(value) = hidden.consistency {
        result.consistency = checked_u8(value, "consistency")?;
    }
    if let Some(value) = hidden.injury_proneness {
        result.injury_proneness = checked_u8(value, "injury proneness")?;
    }
    Ok(result)
}

fn attributes_from_pack(attributes: &super::PackAttributes) -> Result<Attributes, WorldPackError> {
    Ok(Attributes {
        finishing: checked_u8(attributes.finishing, "finishing")?,
        passing: checked_u8(attributes.passing, "passing")?,
        dribbling: checked_u8(attributes.dribbling, "dribbling")?,
        tackling: checked_u8(attributes.tackling, "tackling")?,
        marking: checked_u8(attributes.marking, "marking")?,
        crossing: checked_u8(attributes.crossing, "crossing")?,
        goalkeeping: checked_u8(attributes.goalkeeping, "goalkeeping")?,
        decisions: checked_u8(attributes.decisions, "decisions")?,
        vision: checked_u8(attributes.vision, "vision")?,
        composure: checked_u8(attributes.composure, "composure")?,
        work_rate: checked_u8(attributes.work_rate, "work rate")?,
        leadership: checked_u8(attributes.leadership, "leadership")?,
        pace: checked_u8(attributes.pace, "pace")?,
        stamina: checked_u8(attributes.stamina, "stamina")?,
        strength: checked_u8(attributes.strength, "strength")?,
    })
}

fn build_fixtures(
    leagues: &[League],
    clubs: &[Club],
    start_date: GameDate,
    season_start_year: u16,
    world_seed: u64,
) -> Result<Vec<Fixture>, WorldPackError> {
    let mut clubs_by_league: HashMap<u32, Vec<u32>> = HashMap::new();
    for club in clubs {
        clubs_by_league
            .entry(club.league_id)
            .or_default()
            .push(club.id);
    }

    let mut fixtures = Vec::new();
    let mut next_fixture_id = 1u32;
    for league in leagues {
        let mut teams = clubs_by_league.remove(&league.id).unwrap_or_default();
        teams.sort_unstable();
        let rounds = berger_schedule_seeded(
            &teams,
            schedule_seed(world_seed, season_start_year, league.id),
        )
        .map_err(|error| {
            WorldPackError::InvalidPack(format!(
                "league '{}' cannot be scheduled: {error}",
                league.name
            ))
        })?;
        for round in rounds {
            let date = start_date.add_days(u32::from(round.matchday - 1) * 7);
            for scheduled in round.matches {
                fixtures.push(Fixture {
                    id: next_fixture_id,
                    league_id: league.id,
                    season_start_year,
                    matchday: round.matchday,
                    date,
                    home_club_id: scheduled.home,
                    away_club_id: scheduled.away,
                    result: None,
                    competition: sim_core::FixtureCompetition::League,
                    cup_id: None,
                    stage: None,
                });
                next_fixture_id = next_fixture_id.saturating_add(1);
            }
        }
    }
    Ok(fixtures)
}

fn write_database(
    db_path: &Path,
    world: &World,
    meta: &PackMetaRecord,
    links: &[LeagueLinkRecord],
) -> Result<i64, WorldPackError> {
    remove_database_files(db_path);
    if let Some(parent) = db_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).map_err(|source| WorldPackError::Io {
                path: parent.to_path_buf(),
                source,
            })?;
        }
    }
    let mut database = Database::open(db_path)?;
    let world_id = database.save_world_with_pack_meta(world, Some(meta), links)?;
    Ok(world_id)
}

fn remove_database_files(db_path: &Path) {
    let _ = fs::remove_file(db_path);
    for suffix in ["-wal", "-shm"] {
        let _ = fs::remove_file(PathBuf::from(format!("{}{suffix}", db_path.display())));
    }
}

fn lookup(map: &HashMap<String, u32>, slug: &str, kind: &str) -> Result<u32, WorldPackError> {
    map.get(slug).copied().ok_or_else(|| {
        WorldPackError::InvalidPack(format!("missing {kind} '{slug}' after validation"))
    })
}

fn checked_u8(value: i64, field: &str) -> Result<u8, WorldPackError> {
    u8::try_from(value)
        .map_err(|_| WorldPackError::InvalidPack(format!("{field} value {value} is not a u8")))
}

fn checked_u16(value: i64, field: &str) -> Result<u16, WorldPackError> {
    u16::try_from(value)
        .map_err(|_| WorldPackError::InvalidPack(format!("{field} {value} is out of range")))
}

fn checked_u32(value: i64, field: &str) -> Result<u32, WorldPackError> {
    u32::try_from(value)
        .map_err(|_| WorldPackError::InvalidPack(format!("{field} value {value} is not a u32")))
}

fn optional_u8(value: Option<i64>, default: u8, field: &str) -> Result<u8, WorldPackError> {
    match value {
        Some(value) => checked_u8(value, field),
        None => Ok(default),
    }
}
