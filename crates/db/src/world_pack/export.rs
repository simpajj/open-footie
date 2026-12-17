//! Export any stored world (or the latest career save) to a five-file pack.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use rusqlite::OptionalExtension;
use sim_core::{
    default_formation_for_club, seed_ai_identity, GameDate, League, Nation, Player, World,
};

use super::model::{
    position_slug, PackAttributes, PackClub, PackClubColors, PackClubIdentity, PackFile,
    PackHiddenAttributes, PackLeague, PackManifest, PackNation, PackPlayer, PackStadium,
    WorldPackFiles,
};
use super::slug::{slugify, SlugFactory, MAX_SLUG_LENGTH};
use super::{ExportReport, WorldPackError, PACK_SCHEMA_VERSION};
use crate::world_store::{LeagueLinkRecord, PackMetaRecord};
use crate::Database;

/// Export the first stored world in `db_path` to `out_dir`.
///
/// If the database has no `worlds` row (the normal desktop layout, where a
/// career lives in `game_saves`), the latest career save is exported instead.
/// The output directory is created when missing; the five known files are
/// overwritten.
pub fn export_world_pack(
    db_path: impl AsRef<Path>,
    out_dir: impl AsRef<Path>,
) -> Result<ExportReport, WorldPackError> {
    let db_path = db_path.as_ref();
    let out_dir = out_dir.as_ref();
    let database = Database::open(db_path)?;
    let (world, meta, links) = load_export_source(&database, db_path)?;
    export_world_to_dir(&world, out_dir, meta.as_ref(), &links)
}

fn load_export_source(
    database: &Database,
    db_path: &Path,
) -> Result<(World, Option<PackMetaRecord>, Vec<LeagueLinkRecord>), WorldPackError> {
    let world_id: Option<i64> = database
        .connection()
        .query_row("SELECT id FROM worlds ORDER BY id LIMIT 1", [], |row| {
            row.get(0)
        })
        .optional()
        .map_err(crate::DbError::from)?;

    if let Some(world_id) = world_id {
        let world = database.load_world(world_id)?;
        let meta = database.load_pack_meta(world_id)?;
        let links = database.load_pack_links(world_id)?;
        return Ok((world, meta, links));
    }

    if let Some(save) = database.latest_save()? {
        let loaded = database.load_game(save.id)?;
        return Ok((loaded.game.world, None, Vec::new()));
    }

    Err(WorldPackError::NoWorld {
        database: db_path.to_path_buf(),
    })
}

/// Export an in-memory world without opening a database. Used by the desktop
/// editor's "Export World Pack" action so an unsaved career still works.
pub fn export_world_pack_from_world(
    world: &World,
    out_dir: impl AsRef<Path>,
) -> Result<ExportReport, WorldPackError> {
    let out_dir = out_dir.as_ref();
    world
        .validate()
        .map_err(|error| WorldPackError::InvalidPack(error.to_string()))?;
    export_world_to_dir(world, out_dir, None, &[])
}

pub(crate) fn export_world_to_dir(
    world: &World,
    out_dir: &Path,
    meta: Option<&PackMetaRecord>,
    links: &[LeagueLinkRecord],
) -> Result<ExportReport, WorldPackError> {
    let pack = world_to_pack(world, meta, links)?;
    fs::create_dir_all(out_dir).map_err(|source| WorldPackError::Io {
        path: out_dir.to_path_buf(),
        source,
    })?;

    write_json(out_dir, PackFile::Manifest, &pack.manifest)?;
    write_json(out_dir, PackFile::Nations, &pack.nations)?;
    write_json(out_dir, PackFile::Leagues, &pack.leagues)?;
    write_json(out_dir, PackFile::Clubs, &pack.clubs)?;
    write_json(out_dir, PackFile::Players, &pack.players)?;

    Ok(ExportReport {
        out_dir: out_dir.to_path_buf(),
        pack_id: pack.manifest.pack_id,
        world_name: pack.manifest.name,
        nations: pack.nations.len(),
        leagues: pack.leagues.len(),
        clubs: pack.clubs.len(),
        players: pack.players.len(),
    })
}

fn write_json<T: serde::Serialize>(
    out_dir: &Path,
    file: PackFile,
    value: &T,
) -> Result<(), WorldPackError> {
    let path = out_dir.join(file.file_name());
    let mut json = serde_json::to_string_pretty(value).map_err(|error| {
        WorldPackError::InvalidPack(format!("could not serialize {file}: {error}"))
    })?;
    json.push('\n');
    fs::write(&path, json).map_err(|source| WorldPackError::Io { path, source })
}

fn world_to_pack(
    world: &World,
    meta: Option<&PackMetaRecord>,
    links: &[LeagueLinkRecord],
) -> Result<WorldPackFiles, WorldPackError> {
    let nations = sorted_nations(world);
    let leagues = sorted_leagues(world);
    let clubs = sorted_clubs(world);
    let players = sorted_players(world);

    let mut nation_slugs = HashMap::new();
    let mut nation_factory = SlugFactory::new();
    for nation in &nations {
        nation_slugs.insert(nation.id, nation_factory.make(&nation.code, &nation.name));
    }

    let mut league_slugs = HashMap::new();
    let mut league_factory = SlugFactory::new();
    for league in &leagues {
        league_slugs.insert(league.id, league_factory.make(&league.name, "league"));
    }

    let mut club_slugs = HashMap::new();
    let mut club_factory = SlugFactory::new();
    for club in &clubs {
        club_slugs.insert(club.id, club_factory.make(&club.name, "club"));
    }

    let mut player_slugs = HashMap::new();
    let mut player_factory = SlugFactory::new();
    for player in &players {
        player_slugs.insert(player.id, player_factory.make(&player.name, "player"));
    }

    let stored_links: HashMap<u32, &LeagueLinkRecord> =
        links.iter().map(|link| (link.league_id, link)).collect();

    let pack_leagues: Vec<PackLeague> = leagues
        .iter()
        .map(|league| {
            let (promotion, relegation) = match stored_links.get(&league.id) {
                Some(link) => (link.promotion_league_id, link.relegation_league_id),
                None => (
                    infer_promotion(world, league),
                    infer_relegation(world, league),
                ),
            };
            PackLeague {
                id: slug_of(&league_slugs, league.id),
                nation_id: slug_of(&nation_slugs, league.nation_id),
                name: league.name.clone(),
                tier: i64::from(league.tier),
                reputation: i64::from(league.reputation),
                promotion_spots: i64::from(league.promotion_spots),
                relegation_spots: i64::from(league.relegation_spots),
                promotion_league_id: promotion
                    .map(|id| slug_of(&league_slugs, id))
                    .filter(|slug| !slug.is_empty()),
                relegation_league_id: relegation
                    .map(|id| slug_of(&league_slugs, id))
                    .filter(|slug| !slug.is_empty()),
            }
        })
        .collect();

    let pack_clubs: Vec<PackClub> = clubs
        .iter()
        .map(|club| PackClub {
            id: slug_of(&club_slugs, club.id),
            league_id: slug_of(&league_slugs, club.league_id),
            nation_id: slug_of(&nation_slugs, club.nation_id),
            name: club.name.clone(),
            short_name: club.short_name.clone(),
            reputation: i64::from(club.reputation),
            balance: club.balance,
            wage_budget: i64::from(club.wage_budget),
            stadium: PackStadium {
                name: club.stadium.name.clone(),
                capacity: i64::from(club.stadium.capacity),
            },
            colors: PackClubColors {
                primary: club.colors.primary.to_hex(),
                secondary: club.colors.secondary.to_hex(),
            },
            badge_shape: Some(club.badge_shape.code().to_string()),
            badge_pattern: Some(club.badge_pattern.code().to_string()),
            badge_motif: Some(club.badge_motif.code().to_string()),
            home_kit_pattern: Some(club.home_kit_pattern.code().to_string()),
            away_primary_color: Some(club.away_primary_color.to_hex()),
            away_secondary_color: Some(club.away_secondary_color.to_hex()),
            away_kit_pattern: Some(club.away_kit_pattern.code().to_string()),
            badge_established: club.badge_established.map(i64::from),
            badge_text: club.badge_text.clone(),
            captain_id: club
                .captain_id
                .map(|id| slug_of(&player_slugs, id))
                .filter(|slug| !slug.is_empty()),
            vice_captain_id: club
                .vice_captain_id
                .map(|id| slug_of(&player_slugs, id))
                .filter(|slug| !slug.is_empty()),
            charter: club.charter.map(|charter| charter.code().to_string()),
            identity: Some({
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
                PackClubIdentity {
                    preset: identity.preset.code().to_string(),
                    possession: i64::from(identity.axes.possession),
                    pressing: i64::from(identity.axes.pressing),
                    tempo: i64::from(identity.axes.tempo),
                    attacking_risk: i64::from(identity.axes.attacking_risk),
                    squad_ethos: identity.squad_ethos.code().to_string(),
                }
            }),
        })
        .collect();

    let pack_players: Vec<PackPlayer> = players
        .iter()
        .map(|player| PackPlayer {
            id: slug_of(&player_slugs, player.id),
            club_id: player
                .club_id
                .map(|club_id| slug_of(&club_slugs, club_id))
                .filter(|slug| !slug.is_empty()),
            nation_id: slug_of(&nation_slugs, player.nation_id),
            name: player.name.clone(),
            age: i64::from(player.age),
            position: position_slug(player.position).to_string(),
            squad_number: player.squad_number.map(i64::from),
            attributes: PackAttributes::from_attributes(player.attributes),
            hidden: Some(PackHiddenAttributes::from_hidden(player.hidden)),
            morale: Some(i64::from(player.morale)),
            form: Some(i64::from(player.form)),
            fitness: Some(i64::from(player.fitness)),
            wage: Some(i64::from(player.wage)),
            contract_expires: Some(player.contract_expires.to_iso()),
            archetype: Some(player.archetype.code().to_string()),
            squad_tier: Some(player.squad_tier.code().to_string()),
            traits: player
                .traits
                .iter()
                .map(|trait_kind| trait_kind.code().to_string())
                .collect(),
        })
        .collect();

    let mut pack_id = slugify(meta.map_or(world.name.as_str(), |meta| meta.pack_id.as_str()));
    if pack_id.is_empty() {
        pack_id = "openfootie-world".to_string();
    }
    pack_id.truncate(MAX_SLUG_LENGTH);
    while pack_id.ends_with('-') {
        pack_id.pop();
    }
    if pack_id.is_empty() {
        pack_id = "openfootie-world".to_string();
    }

    let start_date = meta
        .and_then(|meta| GameDate::parse_iso(&meta.start_date).ok())
        .map_or_else(|| infer_start_date(world), |date| date.to_iso());

    Ok(WorldPackFiles {
        manifest: PackManifest {
            schema_version: PACK_SCHEMA_VERSION,
            pack_id,
            name: world.name.clone(),
            author: meta.map_or_else(|| "OpenFootie".to_string(), |meta| meta.author.clone()),
            start_date,
            currency: meta.map_or_else(|| "GBP".to_string(), |meta| meta.currency.clone()),
            description: meta.map_or_else(
                || "Exported from OpenFootie.".to_string(),
                |meta| meta.description.clone(),
            ),
            seed: world.seed,
            season_start_year: Some(i64::from(world.season_start_year)),
        },
        nations: nations
            .iter()
            .map(|nation| PackNation {
                id: slug_of(&nation_slugs, nation.id),
                name: nation.name.clone(),
                code: nation.code.clone(),
                reputation: i64::from(nation.reputation),
                regen_quality: Some(i64::from(nation.regen_quality)),
            })
            .collect(),
        leagues: pack_leagues,
        clubs: pack_clubs,
        players: pack_players,
    })
}

fn sorted_nations(world: &World) -> Vec<&Nation> {
    let mut nations: Vec<&Nation> = world.nations.iter().collect();
    nations.sort_by_key(|nation| nation.id);
    nations
}

fn sorted_leagues(world: &World) -> Vec<&League> {
    let mut leagues: Vec<&League> = world.leagues.iter().collect();
    leagues.sort_by_key(|league| league.id);
    leagues
}

fn sorted_clubs(world: &World) -> Vec<&sim_core::Club> {
    let mut clubs: Vec<&sim_core::Club> = world.clubs.iter().collect();
    clubs.sort_by_key(|club| club.id);
    clubs
}

fn sorted_players(world: &World) -> Vec<&Player> {
    let mut players: Vec<&Player> = world.players.iter().collect();
    players.sort_by_key(|player| player.id);
    players
}

fn slug_of(map: &HashMap<u32, String>, id: u32) -> String {
    map.get(&id).cloned().unwrap_or_default()
}

fn infer_promotion(world: &World, league: &League) -> Option<u32> {
    if league.promotion_spots == 0 || league.tier <= 1 {
        return None;
    }
    let target_tier = league.tier - 1;
    world
        .leagues
        .iter()
        .find(|other| other.nation_id == league.nation_id && other.tier == target_tier)
        .map(|other| other.id)
}

fn infer_relegation(world: &World, league: &League) -> Option<u32> {
    if league.relegation_spots == 0 {
        return None;
    }
    let target_tier = league.tier.checked_add(1)?;
    world
        .leagues
        .iter()
        .find(|other| other.nation_id == league.nation_id && other.tier == target_tier)
        .map(|other| other.id)
}

fn infer_start_date(world: &World) -> String {
    world
        .fixtures
        .iter()
        .filter(|fixture| fixture.season_start_year == world.season_start_year)
        .map(|fixture| fixture.date)
        .min()
        .or_else(|| GameDate::new(world.season_start_year, 8, 9).ok())
        .or_else(|| GameDate::new(2099, 1, 1).ok())
        .map_or_else(|| "2099-01-01".to_string(), |date| date.to_iso())
}
