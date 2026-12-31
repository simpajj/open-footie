//! Procedural world generator.
//!
//! Defaults produce the full playable universe: three nations, two 20-team
//! divisions each, a complete double round robin, and roughly 2,600 players.
//! The scouting variant can add a deeper free-agent pool for large search
//! screens without changing the clubs, fixtures, or match results.
//! The generator deliberately seeds a few story-shaped archetypes (wonderkids,
//! aging cult heroes, poachers, free-agent bargains) so the first squad screen
//! already gives the manager something to care about.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::attributes::{Attributes, HiddenAttributes, PlayerArchetype, Position, PositionGroup};
use crate::operations::{
    default_club_facilities, default_scouting_level, max_scouts_for_level, staff_name, SquadTier,
    Staff, StaffRole, MAX_SCOUTING_LEVEL, STAFF_FIRST_NAMES, STAFF_LAST_NAMES,
};
use crate::rng::SplitMix64;
use crate::schedule::{berger_schedule_seeded, schedule_seed};
use crate::visual::{BadgeMotif, BadgePattern, BadgeShape, ClubVisualIdentity, KitPattern};
use crate::world::{
    Club, ClubColors, ClubId, Color, Fixture, League, Nation, NationId, Player, PlayerId, Stadium,
    World,
};
use crate::GameDate;

pub const NATIONS: usize = 3;
pub const DIVISIONS_PER_NATION: usize = 2;
pub const CLUBS_PER_DIVISION: usize = 20;
pub const PLAYERS_PER_CLUB: usize = 22;
pub const FREE_AGENTS: usize = 40;

/// Configuration for a generated world. Structural counts are fixed so every
/// generated league is guaranteed to be a clean 20-team double round robin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldGenConfig {
    pub seed: u64,
    pub name: String,
    pub season_start_year: u16,
}

impl Default for WorldGenConfig {
    fn default() -> Self {
        Self {
            seed: 0x00F0_017E,
            name: "OpenFootie World".to_string(),
            season_start_year: 2025,
        }
    }
}

/// Generate the default world. League, club, and stadium names follow each
/// nation's football culture, while the structural counts and seeded player
/// generation remain deterministic for a given seed.
pub fn generate_world(config: &WorldGenConfig) -> World {
    generate_world_with_free_agents(config, FREE_AGENTS)
}

/// Generate a world with an explicit free-agent pool.
///
/// Only the pool after [`FREE_AGENTS`] changes: club squads, fixtures, and the
/// seeded RNG stream that feeds them are untouched. The UI uses this to build a
/// 10,000-player scouting database while headless soaks keep the compact world.
pub fn generate_world_with_free_agents(config: &WorldGenConfig, free_agents: usize) -> World {
    generate_world_with_legacy_names(config, free_agents).0
}

/// Internal variant that also returns the legacy replay names used to keep the
/// main RNG stream identical to older builds.
pub(crate) fn generate_world_with_legacy_names(
    config: &WorldGenConfig,
    free_agents: usize,
) -> (World, BTreeMap<PlayerId, String>) {
    let season_start_year = config.season_start_year.max(1);
    let mut rng = SplitMix64::new(config.seed);
    let first_kickoff =
        GameDate::new(season_start_year, 8, 9).expect("the generator uses a valid kickoff date");

    let mut nations = Vec::with_capacity(NATIONS);
    let mut leagues = Vec::with_capacity(NATIONS * DIVISIONS_PER_NATION);
    let mut clubs = Vec::with_capacity(NATIONS * DIVISIONS_PER_NATION * CLUBS_PER_DIVISION);
    let mut club_rng = SplitMix64::new(config.seed ^ 0xC1B5_7A45_0F5E_ED42);
    let mut used_club_names = HashSet::new();

    for (nation_index, blueprint) in NATION_BLUEPRINTS.iter().enumerate() {
        let nation_id = nation_index as NationId + 1;
        nations.push(Nation {
            id: nation_id,
            name: blueprint.name.to_string(),
            code: blueprint.code.to_string(),
            reputation: blueprint.reputation,
            regen_quality: blueprint.reputation,
        });

        // Short names must be unique across both divisions so a 20-row table
        // never shows the same three-letter code twice.
        let mut used_short_names = HashSet::new();
        let club_identities =
            build_nation_club_identities(blueprint, &mut club_rng, &mut used_club_names);

        for tier_index in 0..DIVISIONS_PER_NATION {
            let tier = tier_index as u8 + 1;
            let league_id = (nation_index * DIVISIONS_PER_NATION + tier_index) as u32 + 1;
            leagues.push(League {
                id: league_id,
                nation_id,
                name: league_name(blueprint, tier),
                tier,
                reputation: blueprint.reputation.saturating_sub((tier - 1) * 6).max(1),
                promotion_spots: if tier == DIVISIONS_PER_NATION as u8 {
                    3
                } else {
                    0
                },
                relegation_spots: if tier == 1 { 3 } else { 0 },
            });

            for club_index in 0..CLUBS_PER_DIVISION {
                let reputation = if tier == 1 {
                    // 20 down to 12 across the top flight.
                    20 - (club_index * 8 / (CLUBS_PER_DIVISION - 1)) as u8
                } else {
                    // 11 down to 5 in the second tier.
                    11 - (club_index * 6 / (CLUBS_PER_DIVISION - 1)) as u8
                };
                let identity = &club_identities[tier_index * CLUBS_PER_DIVISION + club_index];
                let name = identity.name.clone();
                let short_name = make_short_name(&name, identity.short_hint, &mut used_short_names);
                let stadium_name = stadium_name(identity, &mut rng);
                let (primary, secondary) = COLOR_PAIRS[rng.range_usize(0, COLOR_PAIRS.len() - 1)];
                let reputation_squared = u32::from(reputation) * u32::from(reputation);

                clubs.push(Club {
                    id: clubs.len() as ClubId + 1,
                    nation_id,
                    league_id,
                    name,
                    short_name,
                    reputation,
                    balance: i64::from(reputation_squared) * 250_000
                        + i64::from(rng.range_u32(0, 5_000_000)),
                    wage_budget: reputation_squared * 2_000 + rng.range_u32(0, 75_000),
                    stadium: Stadium {
                        name: stadium_name,
                        capacity: reputation_squared * 110 + rng.range_u32(0, 6_000),
                    },
                    colors: ClubColors {
                        primary: Color::rgb(primary[0], primary[1], primary[2]),
                        secondary: Color::rgb(secondary[0], secondary[1], secondary[2]),
                    },
                    fanbase_size: 0,
                    fan_loyalty: 0,
                    badge_shape: BadgeShape::default(),
                    badge_pattern: BadgePattern::default(),
                    badge_motif: BadgeMotif::default(),
                    home_kit_pattern: KitPattern::default(),
                    away_primary_color: ClubVisualIdentity::default().away_primary_color,
                    away_secondary_color: ClubVisualIdentity::default().away_secondary_color,
                    away_kit_pattern: KitPattern::default(),
                    badge_established: None,
                    badge_text: None,
                    identity: None,
                    captain_id: None,
                    vice_captain_id: None,
                    iconic_numbers: Vec::new(),
                    charter: None,
                });
            }
        }
    }

    let mut players = Vec::with_capacity(clubs.len() * PLAYERS_PER_CLUB + free_agents);
    let mut next_player_id: PlayerId = 1;
    // New names draw from a dedicated stream; the main RNG still replays the
    // legacy naming draws so world traits and fixtures stay deterministic.
    let mut name_rng = SplitMix64::new(config.seed ^ 0x4E41_4D45_5F52_4E47);
    let mut legacy_used_names: Vec<HashSet<String>> = vec![HashSet::new(); NATIONS];
    let mut legacy_player_names: BTreeMap<PlayerId, String> = BTreeMap::new();

    for club in &clubs {
        let nation_index = (club.nation_id - 1) as usize;
        let blueprint = &NATION_BLUEPRINTS[nation_index];
        let legacy_pool = legacy_pool_for(blueprint);
        let archetypes = choose_archetypes(club.reputation, &mut rng);
        // Deduplicate natural names inside this squad only. Across a 10,000+
        // player world, real football names are allowed to repeat.
        let mut used_names: HashSet<String> = HashSet::new();

        for (slot, position) in SQUAD_TEMPLATE.iter().enumerate() {
            let name = generate_name(blueprint, &mut used_names, &mut name_rng);
            players.push(build_player(
                PlayerDraft {
                    id: next_player_id,
                    club_id: Some(club.id),
                    nation_id: club.nation_id,
                    squad_number: Some(slot as u8 + 1),
                    position: *position,
                    archetype: archetypes[slot],
                    base_reputation: club.reputation,
                    season_start_year,
                    name,
                },
                &mut rng,
            ));
            let old_name =
                legacy_generate_name(legacy_pool, &mut legacy_used_names[nation_index], &mut rng);
            legacy_player_names.insert(next_player_id, old_name);
            next_player_id += 1;
        }
    }

    for index in 0..free_agents {
        let nation_index = index % NATIONS;
        let blueprint = &NATION_BLUEPRINTS[nation_index];
        let legacy_pool = legacy_pool_for(blueprint);
        let position = FREE_AGENT_POSITIONS[index % FREE_AGENT_POSITIONS.len()];
        let is_extra = index >= FREE_AGENTS;
        let (archetype, base_reputation) = if is_extra {
            // Deep scouting pools need more variety than a wall of bargains.
            let archetype = match index % 16 {
                0 => PlayerArchetype::Wonderkid,
                1 => PlayerArchetype::Poacher,
                2 => PlayerArchetype::CultHero,
                3 | 4 => PlayerArchetype::FreeAgentBargain,
                _ => PlayerArchetype::SquadPlayer,
            };
            (archetype, 9 + (index % 11) as u8)
        } else {
            let archetype = if index % 3 == 0 {
                PlayerArchetype::FreeAgentBargain
            } else {
                PlayerArchetype::SquadPlayer
            };
            (archetype, 12)
        };
        let mut used_names: HashSet<String> = HashSet::new();
        let name = generate_name(blueprint, &mut used_names, &mut name_rng);
        let mut old_name = if is_extra {
            legacy_generate_name(legacy_pool, &mut legacy_used_names[nation_index], &mut rng)
        } else {
            String::new()
        };
        players.push(build_player(
            PlayerDraft {
                id: next_player_id,
                club_id: None,
                nation_id: nation_index as NationId + 1,
                squad_number: None,
                position,
                archetype,
                base_reputation,
                season_start_year,
                name,
            },
            &mut rng,
        ));
        if !is_extra {
            old_name =
                legacy_generate_name(legacy_pool, &mut legacy_used_names[nation_index], &mut rng);
        }
        legacy_player_names.insert(next_player_id, old_name);
        next_player_id += 1;
    }

    let mut fixtures =
        Vec::with_capacity(leagues.len() * CLUBS_PER_DIVISION * (CLUBS_PER_DIVISION - 1));
    let mut next_fixture_id = 1u32;
    for league in &leagues {
        let team_ids: Vec<ClubId> = clubs
            .iter()
            .filter(|club| club.league_id == league.id)
            .map(|club| club.id)
            .collect();
        let rounds = berger_schedule_seeded(
            &team_ids,
            schedule_seed(config.seed, season_start_year, league.id),
        )
        .expect("every generated division has an even, non-empty team count");

        for round in rounds {
            let date = first_kickoff.add_days(u32::from(round.matchday - 1) * 7);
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
                    competition: crate::FixtureCompetition::League,
                    cup_id: None,
                    stage: None,
                });
                next_fixture_id += 1;
            }
        }
    }

    let mut world = World {
        name: if config.name.trim().is_empty() {
            "OpenFootie World".to_string()
        } else {
            config.name.clone()
        },
        seed: config.seed,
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
    seed_world_support_with_legacy_names(&mut world, Some(&mut legacy_player_names));
    crate::identity::balance_world_identity_diversity(&mut world);
    (world, legacy_player_names)
}

struct PlayerDraft {
    id: PlayerId,
    club_id: Option<ClubId>,
    nation_id: NationId,
    squad_number: Option<u8>,
    position: Position,
    archetype: PlayerArchetype,
    base_reputation: u8,
    season_start_year: u16,
    name: String,
}

fn build_player(draft: PlayerDraft, rng: &mut SplitMix64) -> Player {
    let PlayerDraft {
        id,
        club_id,
        nation_id,
        squad_number,
        position,
        archetype,
        base_reputation,
        season_start_year,
        name,
    } = draft;
    let age = age_for(archetype, position, club_id.is_some(), rng);
    let base = 4 + i16::from(base_reputation) / 2;
    let mut attributes = base_attributes(position, base, rng);
    apply_archetype(&mut attributes, position, archetype, rng);
    if age >= 30 {
        attributes.leadership = attributes.leadership.saturating_add(1).min(20);
    }

    let current_ability = attributes.position_ability(position);
    let potential = potential_for(archetype, age, current_ability, rng);
    let consistency = (rng.range_u8(8, 15)
        + match archetype {
            PlayerArchetype::Wonderkid | PlayerArchetype::Star => 2,
            PlayerArchetype::CultHero => 1,
            _ => 0,
        })
    .min(20);
    let injury_proneness = (rng.range_u8(3, 12)
        + match archetype {
            PlayerArchetype::CultHero => 3,
            PlayerArchetype::AcademyGraduate => 1,
            _ => 0,
        })
    .min(20);

    let (morale, form, fitness) = if club_id.is_some() {
        (
            rng.range_u8(10, 19),
            rng.range_u8(8, 16),
            rng.range_u8(78, 100),
        )
    } else {
        (
            rng.range_u8(8, 15),
            rng.range_u8(7, 14),
            rng.range_u8(82, 100),
        )
    };

    let wage = if club_id.is_some() {
        (u32::from(current_ability) * u32::from(base_reputation) * u32::from(base_reputation) / 2)
            .max(500)
            + rng.range_u32(0, 250)
    } else if archetype == PlayerArchetype::FreeAgentBargain {
        u32::from(current_ability) * 8 + rng.range_u32(0, 400)
    } else {
        u32::from(current_ability) * 14 + rng.range_u32(0, 1_000)
    };

    let contract_expires = if club_id.is_some() {
        let years = match archetype {
            PlayerArchetype::Wonderkid | PlayerArchetype::AcademyGraduate => rng.range_u16(3, 5),
            PlayerArchetype::CultHero => rng.range_u16(1, 2),
            _ => rng.range_u16(1, 4),
        };
        GameDate::new(season_start_year.saturating_add(years), 6, 30)
            .expect("contract expiry is a valid date")
    } else {
        GameDate::new(season_start_year, 6, 30).expect("free-agent expiry is a valid date")
    };

    Player {
        id,
        club_id,
        nation_id,
        name,
        age,
        position,
        secondary_positions: crate::seeded_secondary_positions(position, age),
        retraining_position: None,
        retraining_progress: 0,
        squad_number,
        attributes,
        hidden: HiddenAttributes {
            current_ability,
            potential,
            consistency,
            injury_proneness,
        },
        morale,
        form,
        fitness,
        wage,
        contract_expires,
        archetype,
        squad_tier: SquadTier::Senior,
        traits: Vec::new(),
        release_clause: None,
        sell_on_clause: None,
        reject_all_offers: false,
    }
}

/// Fill every club with four backroom roles, a starting academy group, and
/// facility defaults, then add an open staff market.
///
/// The function is deliberately independent of the main generator RNG stream and
/// only depends on durable world data, so a v1 world pack imported into a fresh
/// database receives the same support staff and academy as the original world.
pub fn seed_world_support(world: &mut World) {
    seed_world_support_with_legacy_names(world, None);
}

fn seed_world_support_with_legacy_names(
    world: &mut World,
    mut legacy_player_names: Option<&mut BTreeMap<PlayerId, String>>,
) {
    crate::visual::ensure_world_visual_identities(world);
    crate::identity::ensure_world_identities(world);
    crate::club_memory::ensure_world_rivalries(world);
    crate::finance::backfill_world_fanbases(world);
    crate::charter::backfill_nation_regen_quality(world);
    crate::charter::seed_world_charters(world);
    let mut rng = SplitMix64::new(world.seed ^ 0x51A7_5EED_0F1C_0FFE);
    let club_ids: Vec<ClubId> = world.clubs.iter().map(|club| club.id).collect();
    // Facilities exist on every generated or previously seeded world. Their
    // presence distinguishes a deliberately empty academy from a legacy save
    // that has never had support data at all.
    let had_support = !world.facilities.is_empty();
    let mut used_staff_names: HashSet<String> = world
        .staff
        .iter()
        .map(|member| member.name.clone())
        .collect();
    let mut legacy_staff_names = used_staff_names.clone();
    let mut name_rng = SplitMix64::new(world.seed ^ 0x4E41_4D45_5F53_5446);

    for club_id in &club_ids {
        if world.facilities_of_club(*club_id).is_none() {
            let reputation = world.club(*club_id).map_or(10, |club| club.reputation);
            world
                .facilities
                .push(default_club_facilities(*club_id, reputation));
        }
    }
    let club_reputations: HashMap<ClubId, u8> = world
        .clubs
        .iter()
        .map(|club| (club.id, club.reputation))
        .collect();
    for facilities in &mut world.facilities {
        if !(1..=MAX_SCOUTING_LEVEL).contains(&facilities.scouting_level) {
            let reputation = club_reputations
                .get(&facilities.club_id)
                .copied()
                .unwrap_or(10);
            facilities.scouting_level = default_scouting_level(reputation);
        }
    }
    world
        .facilities
        .sort_by_key(|facilities| facilities.club_id);

    // Signed staff fill only backroom roles that are currently empty, so a
    // partially staffed imported world keeps its authored people.
    for club_id in &club_ids {
        let Some(club) = world.club(*club_id).cloned() else {
            continue;
        };
        for role in StaffRole::BACKROOM_ROLES {
            if world.staff_in_role(*club_id, role).is_some() {
                continue;
            }
            let id = next_staff_id(world);
            let reputation = i16::from(club.reputation);
            let base = 6 + reputation / 3;
            let rating = (base + rng.range_i32(-3, 2) as i16).clamp(1, 20) as u8;
            // Backroom wages are a modest slice of the player bill, not a second
            // first-team payroll.
            let wage =
                300 + u32::from(rating) * u32::from(rating) * 60 + u32::from(club.reputation) * 50;
            let age = rng.range_u8(34, 59);
            let years = rng.range_u16(2, 4);
            let name = staff_name_for_nation(
                world,
                club.nation_id,
                &mut used_staff_names,
                &mut legacy_staff_names,
                &mut name_rng,
                &mut rng,
            );
            world.staff.push(Staff {
                id,
                name,
                nationality_id: club.nation_id,
                age,
                role,
                rating,
                wage_weekly: wage,
                contract_expiry: GameDate::new(
                    world.season_start_year.saturating_add(years),
                    6,
                    30,
                )
                .expect("staff contract date is valid"),
                club_id: Some(*club_id),
                judging_ability: rating,
                judging_potential: rating,
                region_specialty: None,
                former_player_id: None,
                mentor_club_id: None,
                former_player_of_user: false,
                career_apps_for_user: 0,
            });
        }
    }

    // Normalise any authored scouts missing a region specialty on load.
    let staff_nations: Vec<(usize, NationId)> = world
        .staff
        .iter()
        .enumerate()
        .filter_map(|(index, member)| {
            if member.role == StaffRole::Scout && member.region_specialty.is_none() {
                let fallback = world
                    .club(member.club_id.unwrap_or(0))
                    .map_or(member.nationality_id, |club| club.nation_id);
                Some((index, fallback))
            } else {
                None
            }
        })
        .collect();
    for (index, nation_id) in staff_nations {
        world.staff[index].region_specialty = Some(nation_id);
    }

    // Every club starts with a small scouting network scaled to reputation:
    // one scout for smaller clubs, two for established top-flight sides. Never
    // exceed the facility's scout cap, even for an authored world pack.
    let nation_ids: Vec<NationId> = world.nations.iter().map(|nation| nation.id).collect();
    for club_id in &club_ids {
        let Some(club) = world.club(*club_id).cloned() else {
            continue;
        };
        let cap = max_scouts_for_level(
            world
                .facilities_of_club(*club_id)
                .map_or(1, |facilities| facilities.scouting_level),
        );
        let mut existing: Vec<usize> = world
            .staff
            .iter()
            .enumerate()
            .filter(|(_, member)| {
                member.club_id == Some(*club_id) && member.role == StaffRole::Scout
            })
            .map(|(index, _)| index)
            .collect();
        if existing.len() > cap {
            for index in existing.drain(cap..) {
                world.staff[index].club_id = None;
            }
        }
        if !existing.is_empty() {
            continue;
        }
        let desired = if club.reputation >= 12 { 2 } else { 1 };
        for slot in 0..desired.min(cap) {
            let id = next_staff_id(world);
            let reputation = i16::from(club.reputation);
            let base = 5 + reputation / 3;
            let judging_ability = (base + rng.range_i32(-2, 3) as i16).clamp(1, 20) as u8;
            let judging_potential = (base + 1 + rng.range_i32(-2, 3) as i16).clamp(1, 20) as u8;
            let rating = (u16::from(judging_ability) + u16::from(judging_potential))
                .div_ceil(2)
                .max(1) as u8;
            let wage =
                120 + u32::from(rating) * u32::from(rating) * 10 + u32::from(club.reputation) * 8;
            let age = rng.range_u8(32, 60);
            let years = rng.range_u16(2, 4);
            let region_specialty = if slot == 0 || nation_ids.is_empty() {
                Some(club.nation_id)
            } else {
                let home_index = nation_ids
                    .iter()
                    .position(|id| *id == club.nation_id)
                    .unwrap_or(0);
                Some(nation_ids[(home_index + slot) % nation_ids.len()])
            };
            let name = staff_name_for_nation(
                world,
                club.nation_id,
                &mut used_staff_names,
                &mut legacy_staff_names,
                &mut name_rng,
                &mut rng,
            );
            world.staff.push(Staff {
                id,
                name,
                nationality_id: club.nation_id,
                age,
                role: StaffRole::Scout,
                rating,
                wage_weekly: wage,
                contract_expiry: GameDate::new(
                    world.season_start_year.saturating_add(years),
                    6,
                    30,
                )
                .expect("scout contract date is valid"),
                club_id: Some(*club_id),
                judging_ability,
                judging_potential,
                region_specialty,
                former_player_id: None,
                mentor_club_id: None,
                former_player_of_user: false,
                career_apps_for_user: 0,
            });
        }
    }

    // A small open market gives every club something to browse on day one.
    let free_staff = world
        .staff
        .iter()
        .filter(|member| member.club_id.is_none())
        .count();
    for index in free_staff..36 {
        let nation_id = if world.nations.is_empty() {
            0
        } else {
            world.nations[index % world.nations.len()].id
        };
        let role = StaffRole::BACKROOM_ROLES[index % StaffRole::BACKROOM_ROLES.len()];
        let rating = rng.range_u8(5, 18);
        let wage = 300 + u32::from(rating) * u32::from(rating) * 55;
        let age = rng.range_u8(30, 62);
        let id = next_staff_id(world);
        let name = staff_name_for_nation(
            world,
            nation_id,
            &mut used_staff_names,
            &mut legacy_staff_names,
            &mut name_rng,
            &mut rng,
        );
        world.staff.push(Staff {
            id,
            name,
            nationality_id: nation_id,
            age,
            role,
            rating,
            wage_weekly: wage,
            contract_expiry: GameDate::new(world.season_start_year.saturating_add(2), 6, 30)
                .expect("free staff contract date is valid"),
            club_id: None,
            judging_ability: rating,
            judging_potential: rating,
            region_specialty: None,
            former_player_id: None,
            mentor_club_id: None,
            former_player_of_user: false,
            career_apps_for_user: 0,
        });
    }

    // Dedicated free-agent scouts so the hiring market always has real choice.
    let free_scout_target = 12usize;
    let mut free_scouts = world
        .staff
        .iter()
        .filter(|member| member.club_id.is_none() && member.role == StaffRole::Scout)
        .count();
    while free_scouts < free_scout_target && !nation_ids.is_empty() {
        let index = free_scouts;
        let nation_id = nation_ids[index % nation_ids.len()];
        let region_specialty = nation_ids[(index + 1) % nation_ids.len()];
        let judging_ability = rng.range_u8(5, 18);
        let judging_potential = rng.range_u8(5, 18);
        let rating = (u16::from(judging_ability) + u16::from(judging_potential))
            .div_ceil(2)
            .max(1) as u8;
        let wage = 120 + u32::from(rating) * u32::from(rating) * 10;
        let age = rng.range_u8(30, 62);
        let id = next_staff_id(world);
        let name = staff_name_for_nation(
            world,
            nation_id,
            &mut used_staff_names,
            &mut legacy_staff_names,
            &mut name_rng,
            &mut rng,
        );
        world.staff.push(Staff {
            id,
            name,
            nationality_id: nation_id,
            age,
            role: StaffRole::Scout,
            rating,
            wage_weekly: wage,
            contract_expiry: GameDate::new(world.season_start_year.saturating_add(2), 6, 30)
                .expect("free scout contract date is valid"),
            club_id: None,
            judging_ability,
            judging_potential,
            region_specialty: Some(region_specialty),
            former_player_id: None,
            mentor_club_id: None,
            former_player_of_user: false,
            career_apps_for_user: 0,
        });
        free_scouts += 1;
    }

    // Only seed an academy where the world does not already carry one. This
    // keeps a hand-authored pack and a career export lossless on re-import.
    let has_academy = world
        .players
        .iter()
        .any(|player| player.squad_tier == SquadTier::Academy);
    if has_academy || had_support {
        crate::personality::ensure_world_personality(world);
        return;
    }
    let mut legacy_academy_names: Vec<HashSet<String>> = world
        .nations
        .iter()
        .map(|nation| {
            world
                .players
                .iter()
                .filter(|player| player.nation_id == nation.id)
                .map(|player| {
                    legacy_player_names
                        .as_deref()
                        .and_then(|map| map.get(&player.id).cloned())
                        .unwrap_or_else(|| player.name.clone())
                })
                .collect()
        })
        .collect();
    let mut next_id = world
        .players
        .iter()
        .map(|player| player.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let world_seed = world.seed;
    for club_id in &club_ids {
        let Some(club) = world.club(*club_id).cloned() else {
            continue;
        };
        let mut used_names: HashSet<String> = world
            .players
            .iter()
            .filter(|player| player.club_id == Some(*club_id))
            .map(|player| player.name.clone())
            .collect();
        let count = rng.range_usize(6, 10);
        let nation_index = (club.nation_id.saturating_sub(1)) as usize;
        for index in 0..count {
            let position = YOUTH_POSITIONS[(club.id as usize + index) % YOUTH_POSITIONS.len()];
            let age = rng.range_u8(16, 19);
            let base = 3 + i16::from(club.reputation) / 3;
            let mut attributes = base_attributes(position, base, &mut rng);
            let archetype = if rng.chance(8) {
                PlayerArchetype::Wonderkid
            } else {
                PlayerArchetype::AcademyGraduate
            };
            apply_archetype(&mut attributes, position, archetype, &mut rng);
            let target = rng.range_u16(48, 104) as u8;
            adjust_ability(&mut attributes, position, target, &mut rng);
            let current_ability = attributes.position_ability(position);
            let potential = if archetype == PlayerArchetype::Wonderkid {
                rng.range_u16(176, 198) as u8
            } else {
                youth_potential(current_ability, rng.range_u16(0, 999), &mut rng)
            };
            let name = match blueprint_for_nation(world, club.nation_id)
                .or_else(|| NATION_BLUEPRINTS.get(nation_index))
            {
                Some(blueprint) => {
                    let name = generate_name(blueprint, &mut used_names, &mut name_rng);
                    let legacy_pool = legacy_pool_for(blueprint);
                    let old_name = legacy_generate_name(
                        legacy_pool,
                        &mut legacy_academy_names[nation_index],
                        &mut rng,
                    );
                    if let Some(map) = legacy_player_names.as_deref_mut() {
                        map.insert(next_id, old_name);
                    }
                    name
                }
                _ => staff_name(world.seed ^ next_id as u64),
            };
            let wage = (u32::from(current_ability) * 4 + rng.range_u32(250, 500)).max(400);
            world.players.push(Player {
                id: next_id,
                club_id: Some(*club_id),
                nation_id: club.nation_id,
                name,
                age,
                position,
                secondary_positions: crate::seeded_secondary_positions(position, age),
                retraining_position: None,
                retraining_progress: 0,
                squad_number: None,
                attributes,
                hidden: HiddenAttributes {
                    current_ability,
                    potential: potential.max(current_ability),
                    consistency: rng.range_u8(7, 14),
                    injury_proneness: rng.range_u8(3, 12),
                },
                morale: rng.range_u8(10, 18),
                form: 10,
                fitness: 100,
                wage,
                contract_expires: GameDate::new(
                    world.season_start_year.saturating_add(rng.range_u16(2, 4)),
                    6,
                    30,
                )
                .expect("academy contract date is valid"),
                archetype,
                squad_tier: SquadTier::Academy,
                traits: Vec::new(),
                release_clause: None,
                sell_on_clause: None,
                reject_all_offers: false,
            });
            if let Some(player) = world.players.last_mut() {
                player.traits = crate::personality::seed_player_traits(player, world_seed);
            }
            next_id = next_id.saturating_add(1);
        }
    }
    crate::personality::ensure_world_personality(world);
}

fn blueprint_for_nation(
    world: &World,
    nation_id: crate::NationId,
) -> Option<&'static NationBlueprint> {
    let nation = world.nation(nation_id)?;
    NATION_BLUEPRINTS
        .iter()
        .find(|blueprint| blueprint.name == nation.name || blueprint.code == nation.code)
}

fn staff_name_for_nation(
    world: &World,
    nation_id: crate::NationId,
    new_used: &mut HashSet<String>,
    legacy_used: &mut HashSet<String>,
    name_rng: &mut SplitMix64,
    rng: &mut SplitMix64,
) -> String {
    if let Some(blueprint) = blueprint_for_nation(world, nation_id) {
        let legacy_pool = legacy_pool_for(blueprint);
        let _ = legacy_generate_name(legacy_pool, legacy_used, rng);
        return generate_name(blueprint, new_used, name_rng);
    }
    for _ in 0..128 {
        let first = STAFF_FIRST_NAMES[rng.range_usize(0, STAFF_FIRST_NAMES.len() - 1)];
        let last = STAFF_LAST_NAMES[rng.range_usize(0, STAFF_LAST_NAMES.len() - 1)];
        let name = format!("{first} {last}");
        if new_used.insert(name.clone()) {
            return name;
        }
    }
    for _ in 0..256 {
        let first = STAFF_FIRST_NAMES[rng.range_usize(0, STAFF_FIRST_NAMES.len() - 1)];
        let last = STAFF_LAST_NAMES[rng.range_usize(0, STAFF_LAST_NAMES.len() - 1)];
        let initial = (b'A' + rng.range_u8(0, 25)) as char;
        let name = format!("{first} {initial}. {last}");
        if new_used.insert(name.clone()) {
            return name;
        }
    }
    let name = staff_name(world.seed ^ new_used.len() as u64);
    if new_used.insert(name.clone()) {
        name
    } else {
        let mut candidate = name;
        while new_used.contains(&candidate) {
            candidate.push_str(" Jr.");
        }
        new_used.insert(candidate.clone());
        candidate
    }
}

fn next_staff_id(world: &World) -> u32 {
    world
        .staff
        .iter()
        .map(|member| member.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

/// Add a small youth intake to every club. Most are squad filler, a few are real
/// prospects, and the Head of Youth and academy level shift the odds.
#[allow(dead_code)]
pub(crate) fn generate_youth_intake(
    world: &mut World,
    rng: &mut SplitMix64,
    season_start_year: u16,
    total: usize,
    club_quality: &HashMap<ClubId, f64>,
) -> Vec<PlayerId> {
    let mut legacy_player_names = BTreeMap::new();
    generate_youth_intake_with_legacy(
        world,
        rng,
        season_start_year,
        total,
        club_quality,
        &mut legacy_player_names,
    )
}

pub(crate) fn generate_youth_intake_with_legacy(
    world: &mut World,
    rng: &mut SplitMix64,
    season_start_year: u16,
    total: usize,
    club_quality: &HashMap<ClubId, f64>,
    legacy_player_names: &mut BTreeMap<PlayerId, String>,
) -> Vec<PlayerId> {
    if total == 0 {
        return Vec::new();
    }
    // Spread the intake across the clubs with the smallest squads first, so
    // annual turnover roughly replaces retirements without overloading anyone.
    let mut clubs = world.clubs.clone();
    clubs.sort_by_key(|club| (world.players_of_club(club.id).count(), club.id));
    let mut used_names: HashMap<ClubId, HashSet<String>> = world
        .clubs
        .iter()
        .map(|club| {
            let names = world
                .players
                .iter()
                .filter(|player| player.club_id == Some(club.id))
                .map(|player| player.name.clone())
                .collect();
            (club.id, names)
        })
        .collect();
    let mut legacy_used_names: Vec<HashSet<String>> = world
        .nations
        .iter()
        .map(|nation| {
            world
                .players
                .iter()
                .filter(|player| player.nation_id == nation.id)
                .map(|player| {
                    legacy_player_names
                        .get(&player.id)
                        .cloned()
                        .unwrap_or_else(|| player.name.clone())
                })
                .collect()
        })
        .collect();
    let mut name_rng =
        SplitMix64::new(world.seed ^ 0x594F_5554_485F_4E4D ^ u64::from(season_start_year));
    let mut next_id = world
        .players
        .iter()
        .map(|player| player.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let mut added = Vec::with_capacity(total);
    let world_seed = world.seed;

    for index in 0..total {
        let club = &clubs[index % clubs.len()];
        let Some(nation_index) = world
            .nations
            .iter()
            .position(|nation| nation.id == club.nation_id)
        else {
            continue;
        };
        let Some(blueprint) = blueprint_for_nation(world, club.nation_id)
            .or_else(|| NATION_BLUEPRINTS.get(nation_index))
        else {
            continue;
        };
        let slot = index / clubs.len();
        let mut position = YOUTH_POSITIONS[(club.id as usize + slot) % YOUTH_POSITIONS.len()];
        if position == Position::Goalkeeper {
            let goalkeepers = world
                .players_of_club(club.id)
                .filter(|player| player.position == Position::Goalkeeper)
                .count();
            if goalkeepers >= 3 {
                position = Position::CentreMidfielder;
            }
        }
        // Most regens arrive at 19, with a smaller 18-year-old stream. Starting
        // one year older keeps the <=21 bucket from swallowing the prime group
        // while still leaving a full decade of development before 30.
        let quality = club_quality
            .get(&club.id)
            .copied()
            .unwrap_or(1.0)
            .clamp(0.7, 1.6);
        let age = rng.range_u8(16, 18);
        let roll = rng.range_u16(0, 999);
        let wonderkid_odds = (7.0 * quality).round().clamp(1.0, 30.0) as u16;
        let prodigy = roll < wonderkid_odds;
        let ability_bonus = ((quality - 1.0) * 30.0).round() as u16;
        let target_ability = if prodigy {
            (rng.range_u16(126, 135) + ability_bonus).min(170) as u8
        } else {
            (rng.range_u16(72, 110) + ability_bonus).min(150) as u8
        };
        let base = 4 + rng.range_i32(0, 2) as i16;
        let mut attributes = base_attributes(position, base, rng);
        let archetype = if prodigy {
            PlayerArchetype::Wonderkid
        } else {
            PlayerArchetype::AcademyGraduate
        };
        apply_archetype(&mut attributes, position, archetype, rng);
        adjust_ability(&mut attributes, position, target_ability, rng);
        let current_ability = attributes.position_ability(position);
        let potential: u8 = if prodigy {
            (rng.range_u16(188, 200) + ability_bonus).min(200) as u8
        } else {
            let base = youth_potential(current_ability, roll, rng);
            (u16::from(base) + ability_bonus).min(200) as u8
        };
        // Academy players do not occupy first-team shirt numbers.
        let squad_number = None;
        let club_names = used_names.entry(club.id).or_default();
        let name = generate_name(blueprint, club_names, &mut name_rng);
        let legacy_pool = legacy_pool_for(blueprint);
        let old_name = legacy_generate_name(legacy_pool, &mut legacy_used_names[nation_index], rng);
        legacy_player_names.insert(next_id, old_name);
        let wage = (u32::from(current_ability) * 8 + rng.range_u32(250, 750)).max(500);
        let years = rng.range_u16(3, 5);
        let contract_expires = GameDate::new(season_start_year.saturating_add(years), 6, 30)
            .expect("youth contract expiry is valid");
        world.players.push(Player {
            id: next_id,
            club_id: Some(club.id),
            nation_id: club.nation_id,
            name,
            age,
            position,
            secondary_positions: crate::seeded_secondary_positions(position, age),
            retraining_position: None,
            retraining_progress: 0,
            squad_number,
            attributes,
            hidden: HiddenAttributes {
                current_ability,
                potential: potential.max(current_ability),
                consistency: rng.range_u8(7, 14),
                injury_proneness: rng.range_u8(3, 12),
            },
            morale: rng.range_u8(10, 18),
            form: 10,
            fitness: 100,
            wage,
            contract_expires,
            archetype,
            squad_tier: SquadTier::Academy,
            traits: Vec::new(),
            release_clause: None,
            sell_on_clause: None,
            reject_all_offers: false,
        });
        if let Some(player) = world.players.last_mut() {
            player.traits = crate::personality::seed_player_traits(player, world_seed);
        }
        added.push(next_id);
        next_id = next_id.saturating_add(1);
    }
    added
}

fn youth_key_indices(position: Position) -> &'static [usize] {
    match position.group() {
        PositionGroup::Goalkeeper => &[6, 7, 9, 11, 13],
        PositionGroup::Defence => &[3, 4, 14, 7, 12, 13],
        PositionGroup::Midfield => &[1, 8, 13, 10, 7, 2],
        PositionGroup::Attack => &[0, 2, 12, 9, 1],
    }
}

fn attribute_at_mut(attributes: &mut Attributes, index: usize) -> &mut u8 {
    match index {
        0 => &mut attributes.finishing,
        1 => &mut attributes.passing,
        2 => &mut attributes.dribbling,
        3 => &mut attributes.tackling,
        4 => &mut attributes.marking,
        5 => &mut attributes.crossing,
        6 => &mut attributes.goalkeeping,
        7 => &mut attributes.decisions,
        8 => &mut attributes.vision,
        9 => &mut attributes.composure,
        10 => &mut attributes.work_rate,
        11 => &mut attributes.leadership,
        12 => &mut attributes.pace,
        13 => &mut attributes.stamina,
        _ => &mut attributes.strength,
    }
}

fn adjust_ability(
    attributes: &mut Attributes,
    position: Position,
    target: u8,
    rng: &mut SplitMix64,
) {
    let keys = youth_key_indices(position);
    let mut guard = 0;
    while attributes.position_ability(position) < target && guard < 512 {
        guard += 1;
        let index = keys[rng.range_usize(0, keys.len() - 1)];
        let value = attribute_at_mut(attributes, index);
        if *value < 20 {
            *value += 1;
        }
    }
    while attributes.position_ability(position) > target && guard < 1_024 {
        guard += 1;
        let index = keys[rng.range_usize(0, keys.len() - 1)];
        let value = attribute_at_mut(attributes, index);
        if *value > 1 {
            *value -= 1;
        }
    }
    // Fallback across every attribute for extreme low/high rolls.
    let mut guard = 0;
    while attributes.position_ability(position) < target && guard < 2_048 {
        guard += 1;
        let index = rng.range_usize(0, 14);
        let value = attribute_at_mut(attributes, index);
        if *value < 20 {
            *value += 1;
        }
    }
    let mut guard = 0;
    while attributes.position_ability(position) > target && guard < 2_048 {
        guard += 1;
        let index = rng.range_usize(0, 14);
        let value = attribute_at_mut(attributes, index);
        if *value > 1 {
            *value -= 1;
        }
    }
}

fn youth_potential(current_ability: u8, roll: u16, rng: &mut SplitMix64) -> u8 {
    let target = if roll < 5 {
        rng.range_u16(190, 200)
    } else if roll < 55 {
        rng.range_u16(172, 190)
    } else if roll < 220 {
        rng.range_u16(148, 172)
    } else if roll < 520 {
        rng.range_u16(126, 148)
    } else {
        rng.range_u16(96, 126)
    };
    target.max(u16::from(current_ability)).min(200) as u8
}

/// Add one emergency academy call-up at a specific position. This is the safety
/// net that guarantees every club can field a goalkeeper and a full squad even
/// after a brutal retirement summer.
pub(crate) fn generate_emergency_player(
    world: &mut World,
    rng: &mut SplitMix64,
    club_id: ClubId,
    position: Position,
    season_start_year: u16,
    legacy_player_names: &mut BTreeMap<PlayerId, String>,
) -> Option<PlayerId> {
    let club = world.club(club_id)?.clone();
    let nation_index = (club.nation_id.saturating_sub(1)) as usize;
    let blueprint = blueprint_for_nation(world, club.nation_id)
        .or_else(|| NATION_BLUEPRINTS.get(nation_index))?;
    let mut used_names: HashSet<String> = world
        .players
        .iter()
        .filter(|player| player.club_id == Some(club_id))
        .map(|player| player.name.clone())
        .collect();
    let mut legacy_used_names: HashSet<String> = world
        .players
        .iter()
        .filter(|player| player.nation_id == club.nation_id)
        .map(|player| {
            legacy_player_names
                .get(&player.id)
                .cloned()
                .unwrap_or_else(|| player.name.clone())
        })
        .collect();
    let mut squad_numbers: HashSet<u8> = world
        .players_of_club(club_id)
        .filter_map(|player| player.squad_number)
        .collect();
    let age = rng.range_u8(18, 24);
    let base = 3 + i16::from(club.reputation) / 4;
    let mut attributes = base_attributes(position, base, rng);
    apply_archetype(&mut attributes, position, PlayerArchetype::SquadPlayer, rng);
    let current_ability = attributes.position_ability(position);
    let potential = (u16::from(current_ability) + rng.range_u16(5, 35)).min(200) as u8;
    let squad_number = (1..=99u8).find(|number| !squad_numbers.contains(number));
    if let Some(number) = squad_number {
        squad_numbers.insert(number);
    }
    let mut name_rng =
        SplitMix64::new(world.seed ^ 0x454D_4552_4745_4E43 ^ u64::from(season_start_year));
    let name = generate_name(blueprint, &mut used_names, &mut name_rng);
    let legacy_pool = legacy_pool_for(blueprint);
    let old_name = legacy_generate_name(legacy_pool, &mut legacy_used_names, rng);
    let id = world
        .players
        .iter()
        .map(|player| player.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    legacy_player_names.insert(id, old_name);
    let wage = (u32::from(current_ability) * 8 + rng.range_u32(300, 800)).max(500);
    let contract_expires = GameDate::new(season_start_year.saturating_add(2), 6, 30)
        .expect("emergency contract expiry is valid");
    let world_seed = world.seed;
    world.players.push(Player {
        id,
        club_id: Some(club_id),
        nation_id: club.nation_id,
        name,
        age,
        position,
        secondary_positions: crate::seeded_secondary_positions(position, age),
        retraining_position: None,
        retraining_progress: 0,
        squad_number,
        attributes,
        hidden: HiddenAttributes {
            current_ability,
            potential: potential.max(current_ability),
            consistency: rng.range_u8(7, 14),
            injury_proneness: rng.range_u8(3, 12),
        },
        morale: rng.range_u8(9, 16),
        form: 10,
        fitness: 100,
        wage,
        contract_expires,
        archetype: PlayerArchetype::AcademyGraduate,
        squad_tier: SquadTier::Senior,
        traits: Vec::new(),
        release_clause: None,
        sell_on_clause: None,
        reject_all_offers: false,
    });
    if let Some(player) = world.players.last_mut() {
        player.traits = crate::personality::seed_player_traits(player, world_seed);
    }
    Some(id)
}

/// Replenish the unattached pool. Free agents remain signable at any time and
/// keep the market moving even when every club is up against its budget.
#[allow(dead_code)]
pub(crate) fn generate_free_agents(
    world: &mut World,
    rng: &mut SplitMix64,
    season_start_year: u16,
    count: usize,
) -> Vec<PlayerId> {
    let mut legacy_player_names = BTreeMap::new();
    generate_free_agents_with_legacy(
        world,
        rng,
        season_start_year,
        count,
        &mut legacy_player_names,
    )
}

pub(crate) fn generate_free_agents_with_legacy(
    world: &mut World,
    rng: &mut SplitMix64,
    season_start_year: u16,
    count: usize,
    legacy_player_names: &mut BTreeMap<PlayerId, String>,
) -> Vec<PlayerId> {
    let mut legacy_used_names: Vec<HashSet<String>> = world
        .nations
        .iter()
        .map(|nation| {
            world
                .players
                .iter()
                .filter(|player| player.nation_id == nation.id)
                .map(|player| {
                    legacy_player_names
                        .get(&player.id)
                        .cloned()
                        .unwrap_or_else(|| player.name.clone())
                })
                .collect()
        })
        .collect();
    let mut name_rng =
        SplitMix64::new(world.seed ^ 0x4652_4545_4147_454E ^ u64::from(season_start_year));
    let mut next_id = world
        .players
        .iter()
        .map(|player| player.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let mut added = Vec::new();

    for index in 0..count {
        let nation_index = index % NATION_BLUEPRINTS.len();
        let blueprint = &NATION_BLUEPRINTS[nation_index];
        let legacy_pool = legacy_pool_for(blueprint);
        let position = FREE_AGENT_POSITIONS[index % FREE_AGENT_POSITIONS.len()];
        let archetype = match index % 12 {
            0 => PlayerArchetype::Wonderkid,
            1 => PlayerArchetype::Poacher,
            2 => PlayerArchetype::CultHero,
            3 | 4 => PlayerArchetype::FreeAgentBargain,
            _ => PlayerArchetype::SquadPlayer,
        };
        let base_reputation = 8 + rng.range_u8(0, 8);
        let mut used_names: HashSet<String> = HashSet::new();
        let name = generate_name(blueprint, &mut used_names, &mut name_rng);
        let player = build_player(
            PlayerDraft {
                id: next_id,
                club_id: None,
                nation_id: nation_index as NationId + 1,
                squad_number: None,
                position,
                archetype,
                base_reputation,
                season_start_year,
                name,
            },
            rng,
        );
        let old_name = legacy_generate_name(legacy_pool, &mut legacy_used_names[nation_index], rng);
        legacy_player_names.insert(next_id, old_name);
        let mut player = player;
        player.traits = crate::personality::seed_player_traits(&player, world.seed);
        world.players.push(player);
        added.push(next_id);
        next_id = next_id.saturating_add(1);
    }
    added
}

fn age_for(
    archetype: PlayerArchetype,
    position: Position,
    has_club: bool,
    rng: &mut SplitMix64,
) -> u8 {
    match archetype {
        PlayerArchetype::Wonderkid => rng.range_u8(16, 19),
        PlayerArchetype::CultHero => rng.range_u8(33, 37),
        PlayerArchetype::Poacher => rng.range_u8(22, 29),
        PlayerArchetype::Star => rng.range_u8(25, 31),
        PlayerArchetype::AcademyGraduate => rng.range_u8(17, 19),
        PlayerArchetype::FreeAgentBargain => rng.range_u8(25, 31),
        PlayerArchetype::SquadPlayer if !has_club => rng.range_u8(24, 34),
        PlayerArchetype::SquadPlayer => match position.group() {
            PositionGroup::Goalkeeper => rng.range_u8(22, 34),
            PositionGroup::Defence => rng.range_u8(20, 32),
            PositionGroup::Midfield => rng.range_u8(19, 31),
            PositionGroup::Attack => rng.range_u8(19, 30),
        },
    }
}

fn potential_for(
    archetype: PlayerArchetype,
    age: u8,
    current_ability: u8,
    rng: &mut SplitMix64,
) -> u8 {
    let target = match archetype {
        PlayerArchetype::Wonderkid => rng.range_u8(170, 200),
        PlayerArchetype::CultHero => current_ability,
        PlayerArchetype::AcademyGraduate => {
            // Always leave visible room to grow, even when the teenager is
            // already good enough for the first team.
            let growth = u16::from(current_ability) + rng.range_u16(15, 45);
            growth.max(rng.range_u16(135, 185)).min(200) as u8
        }
        PlayerArchetype::Star => (u16::from(current_ability) + rng.range_u16(0, 8)).min(200) as u8,
        PlayerArchetype::FreeAgentBargain => {
            (u16::from(current_ability) + rng.range_u16(0, 10)).min(200) as u8
        }
        PlayerArchetype::Poacher | PlayerArchetype::SquadPlayer => {
            let growth = match age {
                0..=18 => rng.range_u16(35, 80),
                19..=21 => rng.range_u16(20, 50),
                22..=24 => rng.range_u16(8, 28),
                25..=27 => rng.range_u16(0, 12),
                _ => 0,
            };
            (u16::from(current_ability) + growth).min(200) as u8
        }
    };
    target.max(current_ability)
}

fn choose_archetypes(reputation: u8, rng: &mut SplitMix64) -> [PlayerArchetype; 22] {
    let mut archetypes = [PlayerArchetype::SquadPlayer; PLAYERS_PER_CLUB];
    let mut used = [false; PLAYERS_PER_CLUB];

    // Wonderkids can be any outfielder. They are rare enough to feel like a find.
    if rng.chance(30) {
        if let Some(slot) = pick_unused_slot(rng, &used, 4, 19) {
            archetypes[slot] = PlayerArchetype::Wonderkid;
            used[slot] = true;
        }
    }

    // Strikers first: poacher and cult hero compete for the two slots.
    let mut striker_slots = vec![20, 21];
    if rng.chance(45) {
        if let Some(slot) = take_striker_slot(rng, &mut striker_slots, &mut used) {
            archetypes[slot] = PlayerArchetype::Poacher;
        }
    }
    if rng.chance(30) {
        if let Some(slot) = take_striker_slot(rng, &mut striker_slots, &mut used) {
            archetypes[slot] = PlayerArchetype::CultHero;
        }
    }

    // Big clubs always have one player who is clearly the main man.
    if reputation >= 17 {
        if let Some(slot) = pick_unused_slot(rng, &used, 4, 21) {
            archetypes[slot] = PlayerArchetype::Star;
            used[slot] = true;
        }
    }

    for _ in 0..2 {
        if rng.chance(55) {
            if let Some(slot) = pick_unused_slot(rng, &used, 0, 21) {
                archetypes[slot] = PlayerArchetype::AcademyGraduate;
                used[slot] = true;
            }
        }
    }

    archetypes
}

fn pick_unused_slot(
    rng: &mut SplitMix64,
    used: &[bool],
    start: usize,
    end: usize,
) -> Option<usize> {
    let pool: Vec<usize> = (start..=end).filter(|slot| !used[*slot]).collect();
    if pool.is_empty() {
        None
    } else {
        Some(pool[rng.range_usize(0, pool.len() - 1)])
    }
}

fn take_striker_slot(
    rng: &mut SplitMix64,
    striker_slots: &mut Vec<usize>,
    used: &mut [bool],
) -> Option<usize> {
    if striker_slots.is_empty() {
        return None;
    }
    let index = rng.range_usize(0, striker_slots.len() - 1);
    let slot = striker_slots.remove(index);
    used[slot] = true;
    Some(slot)
}

fn base_attributes(position: Position, base: i16, rng: &mut SplitMix64) -> Attributes {
    let bonus = position_bonuses(position);
    Attributes {
        finishing: roll(base, bonus.finishing, rng),
        passing: roll(base, bonus.passing, rng),
        dribbling: roll(base, bonus.dribbling, rng),
        tackling: roll(base, bonus.tackling, rng),
        marking: roll(base, bonus.marking, rng),
        crossing: roll(base, bonus.crossing, rng),
        goalkeeping: roll(base, bonus.goalkeeping, rng),
        decisions: roll(base, bonus.decisions, rng),
        vision: roll(base, bonus.vision, rng),
        composure: roll(base, bonus.composure, rng),
        work_rate: roll(base, bonus.work_rate, rng),
        leadership: roll(base, bonus.leadership, rng),
        pace: roll(base, bonus.pace, rng),
        stamina: roll(base, bonus.stamina, rng),
        strength: roll(base, bonus.strength, rng),
    }
}

fn roll(base: i16, bonus: i16, rng: &mut SplitMix64) -> u8 {
    let noise = rng.range_i32(-2, 2) as i16;
    (base + bonus + noise).clamp(1, 20) as u8
}

#[derive(Default, Clone, Copy)]
struct Bonuses {
    finishing: i16,
    passing: i16,
    dribbling: i16,
    tackling: i16,
    marking: i16,
    crossing: i16,
    goalkeeping: i16,
    decisions: i16,
    vision: i16,
    composure: i16,
    work_rate: i16,
    leadership: i16,
    pace: i16,
    stamina: i16,
    strength: i16,
}

fn position_bonuses(position: Position) -> Bonuses {
    let mut bonus = match position.group() {
        PositionGroup::Goalkeeper => Bonuses {
            goalkeeping: 6,
            decisions: 2,
            composure: 2,
            leadership: 1,
            passing: -2,
            dribbling: -5,
            finishing: -6,
            tackling: -7,
            marking: -7,
            crossing: -5,
            vision: -1,
            pace: -2,
            stamina: -1,
            ..Bonuses::default()
        },
        PositionGroup::Defence => Bonuses {
            tackling: 4,
            marking: 4,
            strength: 3,
            decisions: 2,
            composure: 2,
            work_rate: 2,
            passing: -1,
            dribbling: -2,
            finishing: -4,
            vision: -1,
            leadership: 1,
            goalkeeping: -8,
            pace: 1,
            stamina: 2,
            ..Bonuses::default()
        },
        PositionGroup::Midfield => Bonuses {
            passing: 4,
            vision: 3,
            dribbling: 2,
            decisions: 2,
            work_rate: 2,
            stamina: 3,
            composure: 1,
            tackling: 1,
            crossing: 1,
            marking: -1,
            goalkeeping: -8,
            leadership: 1,
            ..Bonuses::default()
        },
        PositionGroup::Attack => Bonuses {
            finishing: 4,
            composure: 3,
            dribbling: 3,
            pace: 2,
            vision: 1,
            passing: 1,
            goalkeeping: -8,
            tackling: -4,
            marking: -4,
            crossing: 1,
            decisions: 1,
            stamina: 1,
            strength: 1,
            ..Bonuses::default()
        },
    };

    match position {
        Position::LeftBack | Position::RightBack => {
            bonus.pace += 3;
            bonus.crossing += 3;
            bonus.marking -= 1;
        }
        Position::CentreBack => {
            bonus.strength += 2;
            bonus.pace -= 1;
        }
        Position::DefensiveMidfielder => {
            bonus.tackling += 2;
            bonus.passing += 1;
            bonus.vision -= 1;
        }
        Position::CentreMidfielder => {
            bonus.vision += 2;
            bonus.tackling += 1;
        }
        Position::AttackingMidfielder => {
            bonus.dribbling += 2;
            bonus.finishing += 1;
            bonus.tackling -= 2;
        }
        Position::LeftWing | Position::RightWing => {
            bonus.pace += 3;
            bonus.crossing += 2;
            bonus.strength -= 1;
        }
        Position::Striker => {
            bonus.finishing += 2;
            bonus.composure += 1;
            bonus.tackling -= 1;
        }
        Position::Goalkeeper => {}
    }

    bonus
}

fn apply_archetype(
    attributes: &mut Attributes,
    position: Position,
    archetype: PlayerArchetype,
    rng: &mut SplitMix64,
) {
    match archetype {
        PlayerArchetype::Wonderkid => {
            at_least(&mut attributes.dribbling, rng.range_u8(13, 18));
            at_least(&mut attributes.passing, rng.range_u8(12, 17));
            at_least(&mut attributes.vision, rng.range_u8(12, 17));
            at_least(&mut attributes.pace, rng.range_u8(13, 18));
            at_least(&mut attributes.composure, rng.range_u8(10, 16));
            at_least(&mut attributes.work_rate, rng.range_u8(12, 17));
            if position.group() == PositionGroup::Attack {
                at_least(&mut attributes.finishing, rng.range_u8(12, 17));
            }
        }
        PlayerArchetype::CultHero => {
            attributes.finishing = rng.range_u8(15, 20);
            attributes.composure = rng.range_u8(16, 20);
            attributes.strength = rng.range_u8(13, 18);
            attributes.leadership = rng.range_u8(12, 18);
            attributes.pace = rng.range_u8(3, 8);
            attributes.stamina = rng.range_u8(5, 10);
            attributes.dribbling = rng.range_u8(5, 11);
        }
        PlayerArchetype::Poacher => {
            attributes.finishing = rng.range_u8(16, 20);
            attributes.composure = rng.range_u8(15, 20);
            attributes.pace = rng.range_u8(13, 18);
            attributes.dribbling = rng.range_u8(11, 16);
            attributes.passing = rng.range_u8(5, 11);
            attributes.vision = rng.range_u8(6, 12);
            attributes.tackling = rng.range_u8(2, 7);
            attributes.marking = rng.range_u8(2, 6);
            attributes.work_rate = rng.range_u8(8, 14);
        }
        PlayerArchetype::Star => boost_key_attributes(attributes, position, 2),
        PlayerArchetype::FreeAgentBargain => boost_key_attributes(attributes, position, 2),
        PlayerArchetype::AcademyGraduate | PlayerArchetype::SquadPlayer => {}
    }
}

fn boost_key_attributes(attributes: &mut Attributes, position: Position, amount: u8) {
    let bump = |value: &mut u8| *value = value.saturating_add(amount).min(20);
    match position.group() {
        PositionGroup::Goalkeeper => {
            bump(&mut attributes.goalkeeping);
            bump(&mut attributes.decisions);
            bump(&mut attributes.composure);
        }
        PositionGroup::Defence => {
            bump(&mut attributes.tackling);
            bump(&mut attributes.marking);
            bump(&mut attributes.strength);
        }
        PositionGroup::Midfield => {
            bump(&mut attributes.passing);
            bump(&mut attributes.vision);
            bump(&mut attributes.stamina);
        }
        PositionGroup::Attack => {
            bump(&mut attributes.finishing);
            bump(&mut attributes.dribbling);
            bump(&mut attributes.pace);
        }
    }
}

fn at_least(value: &mut u8, floor: u8) {
    if *value < floor {
        *value = floor;
    }
}

fn generate_name(
    blueprint: &NationBlueprint,
    used: &mut HashSet<String>,
    rng: &mut SplitMix64,
) -> String {
    let pick_first = |rng: &mut SplitMix64| {
        blueprint.first_names[rng.range_usize(0, blueprint.first_names.len() - 1)]
    };
    let pick_last = |rng: &mut SplitMix64| {
        blueprint.last_names[rng.range_usize(0, blueprint.last_names.len() - 1)]
    };

    // Natural First Last combinations. Double-barrelled surnames are an
    // intentional stylistic rate rather than a collision-avoidance fallback.
    for _ in 0..512 {
        let first = pick_first(rng);
        let last = pick_last(rng);
        let double_barrel = rng.range_u32(0, 99) < u32::from(blueprint.double_surname_percent);
        let name = if double_barrel {
            let mut second = pick_last(rng);
            for _ in 0..8 {
                if second != last {
                    break;
                }
                second = pick_last(rng);
            }
            if second == last {
                format!("{first} {last}")
            } else {
                match blueprint.code {
                    "ESP" => format!("{first} {last} {second}"),
                    _ => format!("{first} {last}-{second}"),
                }
            }
        } else {
            format!("{first} {last}")
        };
        if used.insert(name.clone()) {
            return name;
        }
    }

    // Club-level collision fallback: keep re-rolling natural names first.
    for _ in 0..2_048 {
        let first = pick_first(rng);
        let last = pick_last(rng);
        let name = format!("{first} {last}");
        if used.insert(name.clone()) {
            return name;
        }
    }

    // A natural second given name is the next fallback, never middle initials
    // or forced double-barrels.
    for _ in 0..1_024 {
        let first = pick_first(rng);
        let middle = pick_first(rng);
        if first == middle {
            continue;
        }
        let last = pick_last(rng);
        let name = format!("{first} {middle} {last}");
        if used.insert(name.clone()) {
            return name;
        }
    }

    // Pathological tiny-pool imports: keep a readable suffix rather than a
    // numeric id or stacked initials.
    let first = pick_first(rng);
    let last = pick_last(rng);
    let base = format!("{first} {last}");
    for suffix in ["", " Jr.", " II", " III", " IV", " V"] {
        let candidate = format!("{base}{suffix}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
    }
    let mut candidate = base;
    while !used.insert(candidate.clone()) {
        candidate.push_str(" Jr.");
    }
    candidate
}

/// Generate one naturally localized person name for a nation. Used by the
/// living-world manager pool so AI managers follow the same naming pools as
/// players and staff.
pub(crate) fn localized_person_name(
    world: &World,
    nation_id: NationId,
    used: &mut HashSet<String>,
    rng: &mut SplitMix64,
) -> String {
    if let Some(blueprint) = blueprint_for_nation(world, nation_id) {
        return generate_name(blueprint, used, rng);
    }
    let nation_index = nation_id.saturating_sub(1) as usize;
    if let Some(blueprint) = NATION_BLUEPRINTS.get(nation_index) {
        return generate_name(blueprint, used, rng);
    }
    for _ in 0..128 {
        let first = STAFF_FIRST_NAMES[rng.range_usize(0, STAFF_FIRST_NAMES.len() - 1)];
        let last = STAFF_LAST_NAMES[rng.range_usize(0, STAFF_LAST_NAMES.len() - 1)];
        let name = format!("{first} {last}");
        if used.insert(name.clone()) {
            return name;
        }
    }
    staff_name(world.seed ^ used.len() as u64)
}

/// Add 2–3 elite U19 academy prospects for a Golden Generation world event.
///
/// This uses its own deterministic RNG stream derived from the world seed,
/// club, and season, so it never disturbs the main simulation stream or match
/// results for the rest of the world.
pub(crate) fn add_golden_generation_intake(
    world: &mut World,
    club_id: ClubId,
    season_start_year: u16,
    legacy_player_names: &mut BTreeMap<PlayerId, String>,
) -> Vec<PlayerId> {
    let Some(club) = world.club(club_id).cloned() else {
        return Vec::new();
    };
    let nation_index = (club.nation_id.saturating_sub(1)) as usize;
    let Some(blueprint) =
        blueprint_for_nation(world, club.nation_id).or_else(|| NATION_BLUEPRINTS.get(nation_index))
    else {
        return Vec::new();
    };
    let seed = world
        .seed
        .wrapping_mul(0xD1B5_4A32_D192_ED03)
        .wrapping_add(u64::from(club_id).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(u64::from(season_start_year).wrapping_mul(0xBF58_476D_1CE4_E5B9))
        ^ 0x600D_4745_4E45_5241;
    let mut rng = SplitMix64::new(seed);
    let mut name_rng = SplitMix64::new(seed ^ 0x4E41_4D45_5347_454E);
    let mut legacy_rng = SplitMix64::new(seed ^ 0x4C45_4741_4359_4E41);
    let legacy_pool = legacy_pool_for(blueprint);
    let mut legacy_used: HashSet<String> = world
        .players
        .iter()
        .filter(|player| player.nation_id == club.nation_id)
        .map(|player| {
            legacy_player_names
                .get(&player.id)
                .cloned()
                .unwrap_or_else(|| player.name.clone())
        })
        .collect();
    let mut used_names: HashSet<String> = world
        .players
        .iter()
        .filter(|player| player.club_id == Some(club_id))
        .map(|player| player.name.clone())
        .collect();
    let world_seed = world.seed;
    let count = rng.range_usize(2, 3);
    let mut next_id = world
        .players
        .iter()
        .map(|player| player.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1);
    let mut added = Vec::with_capacity(count);
    for index in 0..count {
        let position = YOUTH_POSITIONS[(club.id as usize + index * 3 + 1) % YOUTH_POSITIONS.len()];
        let age = rng.range_u8(17, 19);
        let base = 4 + i16::from(club.reputation) / 4;
        let mut attributes = base_attributes(position, base, &mut rng);
        let archetype = PlayerArchetype::Wonderkid;
        apply_archetype(&mut attributes, position, archetype, &mut rng);
        let target_ability = rng.range_u16(116, 142) as u8;
        adjust_ability(&mut attributes, position, target_ability, &mut rng);
        let current_ability = attributes.position_ability(position);
        let potential = rng
            .range_u16(176, 200)
            .max(u16::from(current_ability))
            .min(200) as u8;
        let name = generate_name(blueprint, &mut used_names, &mut name_rng);
        let old_name = legacy_generate_name(legacy_pool, &mut legacy_used, &mut legacy_rng);
        legacy_player_names.insert(next_id, old_name);
        let wage = (u32::from(current_ability) * 7 + rng.range_u32(250, 700)).max(500);
        let years = rng.range_u16(3, 5);
        let contract_expires = GameDate::new(season_start_year.saturating_add(years), 6, 30)
            .expect("golden generation contract expiry is valid");
        world.players.push(Player {
            id: next_id,
            club_id: Some(club_id),
            nation_id: club.nation_id,
            name,
            age,
            position,
            secondary_positions: crate::seeded_secondary_positions(position, age),
            retraining_position: None,
            retraining_progress: 0,
            squad_number: None,
            attributes,
            hidden: HiddenAttributes {
                current_ability,
                potential: potential.max(current_ability),
                consistency: rng.range_u8(10, 17),
                injury_proneness: rng.range_u8(2, 9),
            },
            morale: rng.range_u8(13, 19),
            form: 10,
            fitness: 100,
            wage,
            contract_expires,
            archetype: PlayerArchetype::Wonderkid,
            squad_tier: SquadTier::Academy,
            traits: Vec::new(),
            release_clause: None,
            sell_on_clause: None,
            reject_all_offers: false,
        });
        if let Some(player) = world.players.last_mut() {
            player.traits = crate::personality::seed_player_traits(player, world_seed);
        }
        added.push(next_id);
        next_id = next_id.saturating_add(1);
    }
    added
}

fn fold_ascii_letter(character: char) -> Option<char> {
    let lowered = character.to_lowercase().next().unwrap_or(character);
    let folded = match lowered {
        'á' | 'à' | 'ä' | 'â' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ë' | 'ê' => 'e',
        'í' | 'ì' | 'ï' | 'î' => 'i',
        'ó' | 'ò' | 'ö' | 'ô' | 'õ' | 'ø' => 'o',
        'ú' | 'ù' | 'ü' | 'û' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        'ý' | 'ÿ' => 'y',
        'ß' => 's',
        other => other,
    };
    if folded.is_ascii_alphabetic() {
        Some(folded.to_ascii_uppercase())
    } else {
        None
    }
}

fn ascii_letters_upper(input: &str) -> String {
    input.chars().filter_map(fold_ascii_letter).collect()
}

fn meaningful_club_word(name: &str) -> String {
    const IGNORED: &[&str] = &[
        "FC",
        "CF",
        "CD",
        "UD",
        "RC",
        "SC",
        "AC",
        "SK",
        "FF",
        "BK",
        "IK",
        "IF",
        "GIF",
        "IFK",
        "BOIS",
        "REAL",
        "ATLETICO",
        "SPORTING",
        "DEPORTIVO",
        "UNION",
        "OLD",
        "THE",
        "DE",
        "DEL",
        "LA",
        "EL",
        "ST",
        "SAINT",
        "CLUB",
        "LOS",
        "LAS",
    ];
    let words: Vec<String> = name
        .split(|character: char| character.is_whitespace() || character == '-' || character == '/')
        .map(ascii_letters_upper)
        .filter(|word| !word.is_empty())
        .collect();
    for word in &words {
        if !IGNORED.contains(&word.as_str()) {
            return word.clone();
        }
    }
    words
        .into_iter()
        .next_back()
        .unwrap_or_else(|| "CLB".to_string())
}

fn three_letter_base(word: &str) -> String {
    let letters = ascii_letters_upper(word);
    let mut base: String = letters.chars().take(3).collect();
    while base.len() < 3 {
        base.push('X');
    }
    base
}

fn make_short_name(name: &str, hint: &str, used: &mut HashSet<String>) -> String {
    let base = three_letter_base(&meaningful_club_word(name));
    if used.insert(base.clone()) {
        return base;
    }

    // Two clubs can share a city or heritage root. Use the naming pattern as
    // the tie-breaker so short codes stay readable and always exactly three
    // letters instead of ending in digits.
    let hint_letters = ascii_letters_upper(hint);
    let mut candidates = Vec::new();
    if !hint_letters.is_empty() {
        candidates.push(format!("{}{}", &base[..2], &hint_letters[..1]));
    }
    if hint_letters.len() >= 2 {
        candidates.push(format!("{}{}", &base[..1], &hint_letters[..2]));
        candidates.push(format!(
            "{}{}{}",
            &base[..1],
            &hint_letters[..1],
            &base[2..3]
        ));
    }
    if hint_letters.len() >= 3 {
        candidates.push(hint_letters[..3].to_string());
    }
    let initial_letters: String = name
        .split_whitespace()
        .map(ascii_letters_upper)
        .filter_map(|word| word.chars().next())
        .collect();
    if initial_letters.len() >= 3 {
        candidates.push(initial_letters.chars().take(3).collect());
    }
    for candidate in candidates {
        if candidate.len() == 3
            && candidate
                .chars()
                .all(|character| character.is_ascii_uppercase())
            && used.insert(candidate.clone())
        {
            return candidate;
        }
    }

    let first = base.chars().next().unwrap_or('C');
    for second in b'A'..=b'Z' {
        for third in b'A'..=b'Z' {
            let candidate = format!("{first}{}{}", second as char, third as char);
            if used.insert(candidate.clone()) {
                return candidate;
            }
        }
    }
    base
}

const SQUAD_TEMPLATE: [Position; PLAYERS_PER_CLUB] = [
    Position::Goalkeeper,
    Position::Goalkeeper,
    Position::Goalkeeper,
    Position::CentreBack,
    Position::CentreBack,
    Position::CentreBack,
    Position::CentreBack,
    Position::LeftBack,
    Position::LeftBack,
    Position::RightBack,
    Position::RightBack,
    Position::DefensiveMidfielder,
    Position::DefensiveMidfielder,
    Position::CentreMidfielder,
    Position::CentreMidfielder,
    Position::CentreMidfielder,
    Position::AttackingMidfielder,
    Position::AttackingMidfielder,
    Position::LeftWing,
    Position::RightWing,
    Position::Striker,
    Position::Striker,
];

const YOUTH_POSITIONS: [Position; 10] = [
    Position::CentreBack,
    Position::CentreMidfielder,
    Position::Striker,
    Position::LeftBack,
    Position::RightWing,
    Position::Goalkeeper,
    Position::AttackingMidfielder,
    Position::DefensiveMidfielder,
    Position::RightBack,
    Position::LeftWing,
];

const FREE_AGENT_POSITIONS: [Position; 10] = [
    Position::Striker,
    Position::Goalkeeper,
    Position::CentreBack,
    Position::CentreMidfielder,
    Position::AttackingMidfielder,
    Position::LeftWing,
    Position::RightBack,
    Position::DefensiveMidfielder,
    Position::LeftBack,
    Position::RightWing,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum ClubPattern {
    Prefix(&'static str),
    Suffix(&'static str),
}

impl ClubPattern {
    fn apply(self, stem: &str) -> String {
        match self {
            Self::Prefix(prefix) => format!("{prefix} {stem}"),
            Self::Suffix(suffix) => format!("{stem} {suffix}"),
        }
    }

    fn hint(self) -> &'static str {
        match self {
            Self::Prefix(word) | Self::Suffix(word) => word,
        }
    }
}

#[derive(Clone, Copy)]
enum StadiumPattern {
    Prefix(&'static str),
    Suffix(&'static str),
}

impl StadiumPattern {
    fn apply(self, location: &str) -> String {
        match self {
            Self::Prefix(prefix) => format!("{prefix}{location}"),
            Self::Suffix(suffix) => format!("{location}{suffix}"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeritageFamily {
    Standalone,
    Landmark,
    CulturalPrefix,
}

#[derive(Clone, Copy, Debug)]
struct HeritageName {
    club: &'static str,
    stadium: &'static str,
    family: HeritageFamily,
}

struct ClubIdentity {
    name: String,
    location: &'static str,
    short_hint: &'static str,
    stadium_override: Option<&'static str>,
    stadium_pattern: Option<StadiumPattern>,
}

const ALBION_PATTERN_QUOTAS: &[(ClubPattern, usize)] = &[
    (ClubPattern::Suffix("United"), 2),
    (ClubPattern::Suffix("City"), 2),
    (ClubPattern::Suffix("Town"), 1),
    (ClubPattern::Suffix("Rovers"), 2),
    (ClubPattern::Suffix("Wanderers"), 1),
    (ClubPattern::Suffix("Albion"), 1),
    (ClubPattern::Suffix("Athletic"), 1),
    (ClubPattern::Suffix("County"), 1),
    (ClubPattern::Suffix("Argyle"), 1),
    (ClubPattern::Suffix("Orient"), 1),
];

const ESPERIA_PATTERN_QUOTAS: &[(ClubPattern, usize)] = &[
    (ClubPattern::Prefix("Real"), 4),
    (ClubPattern::Prefix("Atlético"), 3),
    (ClubPattern::Prefix("Sporting"), 2),
    (ClubPattern::Prefix("Deportivo"), 3),
    (ClubPattern::Prefix("Unión"), 2),
    (ClubPattern::Prefix("CD"), 2),
    (ClubPattern::Prefix("UD"), 1),
    (ClubPattern::Prefix("RC"), 1),
    (ClubPattern::Suffix("CF"), 2),
];

const FROSTMARK_PATTERN_QUOTAS: &[(ClubPattern, usize)] = &[
    (ClubPattern::Prefix("IFK"), 5),
    (ClubPattern::Prefix("GIF"), 3),
    (ClubPattern::Suffix("FF"), 4),
    (ClubPattern::Suffix("BK"), 4),
    (ClubPattern::Suffix("IK"), 3),
    (ClubPattern::Suffix("IF"), 3),
    (ClubPattern::Suffix("BoIS"), 3),
];

const ALBION_STADIUM_PATTERNS: [StadiumPattern; 5] = [
    StadiumPattern::Suffix(" Park"),
    StadiumPattern::Suffix(" Ground"),
    StadiumPattern::Suffix(" Road"),
    StadiumPattern::Suffix(" Lane"),
    StadiumPattern::Suffix(" Stadium"),
];

const ESPERIA_STADIUM_PATTERNS: [StadiumPattern; 3] = [
    StadiumPattern::Prefix("Estadio de "),
    StadiumPattern::Prefix("Estadio Municipal de "),
    StadiumPattern::Prefix("Campo de "),
];

const FROSTMARK_STADIUM_PATTERNS: [StadiumPattern; 4] = [
    StadiumPattern::Suffix(" Arena"),
    StadiumPattern::Suffix(" IP"),
    StadiumPattern::Suffix("vallen"),
    StadiumPattern::Suffix(" Stadion"),
];

fn league_name(blueprint: &NationBlueprint, tier: u8) -> String {
    match (blueprint.code, tier) {
        ("ALB", 1) => "Albion Premier Division".to_string(),
        ("ALB", _) => "Albion First Division".to_string(),
        ("ESP", 1) => "Liga Esperiana".to_string(),
        ("ESP", _) => "Segunda Esperiana".to_string(),
        ("NOR", 1) => "Frostmarksligan".to_string(),
        ("NOR", _) => "Frostmarkserien".to_string(),
        (_, 1) => format!("{} Premier Division", blueprint.name),
        _ => format!("{} First Division", blueprint.name),
    }
}

fn shuffle<T>(items: &mut [T], rng: &mut SplitMix64) {
    if items.len() < 2 {
        return;
    }
    for index in (1..items.len()).rev() {
        let swap = rng.range_usize(0, index);
        items.swap(index, swap);
    }
}

fn pattern_deck(quotas: &[(ClubPattern, usize)]) -> Vec<ClubPattern> {
    let mut deck = Vec::new();
    for (pattern, count) in quotas {
        for _ in 0..*count {
            deck.push(*pattern);
        }
    }
    deck
}

fn take_stems(
    pool: &[&'static str],
    used: &mut HashSet<&'static str>,
    count: usize,
    rng: &mut SplitMix64,
) -> Vec<&'static str> {
    let mut candidates: Vec<&'static str> = pool
        .iter()
        .copied()
        .filter(|stem| !used.contains(stem))
        .collect();
    shuffle(&mut candidates, rng);
    assert!(
        candidates.len() >= count,
        "club name pool ran out of distinct stems"
    );
    candidates.truncate(count);
    for stem in &candidates {
        used.insert(stem);
    }
    candidates
}

fn patterned_identity(pattern: ClubPattern, stem: &'static str) -> ClubIdentity {
    ClubIdentity {
        name: pattern.apply(stem),
        location: stem,
        short_hint: pattern.hint(),
        stadium_override: None,
        stadium_pattern: None,
    }
}

fn bare_identity(stem: &'static str) -> ClubIdentity {
    ClubIdentity {
        name: stem.to_string(),
        location: stem,
        short_hint: stem,
        stadium_override: None,
        stadium_pattern: None,
    }
}

fn heritage_identity(entry: HeritageName) -> ClubIdentity {
    ClubIdentity {
        name: entry.club.to_string(),
        location: entry.club,
        short_hint: entry.club,
        stadium_override: Some(entry.stadium),
        stadium_pattern: None,
    }
}

fn shared_patterned_identities(
    towns: &[&'static str],
    pattern_deck: &mut Vec<ClubPattern>,
    used_stems: &mut HashSet<&'static str>,
    rng: &mut SplitMix64,
) -> Vec<ClubIdentity> {
    let use_triple = rng.chance(12);
    let shared_stem_count = if use_triple {
        rng.range_usize(2, 3)
    } else {
        rng.range_usize(2, 4)
    };
    let stems = take_stems(towns, used_stems, shared_stem_count, rng);
    let mut identities = Vec::new();
    for (index, stem) in stems.into_iter().enumerate() {
        let group_size = if use_triple && index == 0 { 3 } else { 2 };
        let mut chosen_patterns = Vec::with_capacity(group_size);
        for _ in 0..group_size {
            let position = pattern_deck
                .iter()
                .position(|pattern| !chosen_patterns.contains(pattern))
                .expect("pattern deck has enough distinct patterns for a shared-city group");
            chosen_patterns.push(pattern_deck.remove(position));
        }
        for pattern in chosen_patterns {
            identities.push(patterned_identity(pattern, stem));
        }
    }
    identities
}

fn select_heritage(
    entries: &[HeritageName],
    family: HeritageFamily,
    count: usize,
    rng: &mut SplitMix64,
) -> Vec<HeritageName> {
    let mut pool: Vec<HeritageName> = entries
        .iter()
        .copied()
        .filter(|entry| entry.family == family)
        .collect();
    shuffle(&mut pool, rng);
    assert!(pool.len() >= count, "club heritage pool ran out of entries");
    pool.truncate(count);
    pool
}

fn build_albion_identities(blueprint: &NationBlueprint, rng: &mut SplitMix64) -> Vec<ClubIdentity> {
    let mut identities = Vec::with_capacity(CLUBS_PER_DIVISION * DIVISIONS_PER_NATION);
    let mut used_stems: HashSet<&'static str> = HashSet::new();
    let mut deck = pattern_deck(ALBION_PATTERN_QUOTAS);
    shuffle(&mut deck, rng);
    identities.extend(shared_patterned_identities(
        blueprint.towns,
        &mut deck,
        &mut used_stems,
        rng,
    ));
    let unique_pattern_count = deck.len();
    let unique_stems = take_stems(blueprint.towns, &mut used_stems, unique_pattern_count, rng);
    for (pattern, stem) in deck.into_iter().zip(unique_stems) {
        identities.push(patterned_identity(pattern, stem));
    }

    let bare_towns = take_stems(blueprint.towns, &mut used_stems, 14, rng);
    let bare_districts = take_stems(blueprint.districts, &mut used_stems, 6, rng);
    for stem in bare_towns.into_iter().chain(bare_districts) {
        identities.push(bare_identity(stem));
    }

    let standalone = select_heritage(blueprint.heritage, HeritageFamily::Standalone, 3, rng);
    let landmarks = select_heritage(blueprint.heritage, HeritageFamily::Landmark, 4, rng);
    for entry in standalone.into_iter().chain(landmarks) {
        identities.push(heritage_identity(entry));
    }
    debug_assert_eq!(identities.len(), CLUBS_PER_DIVISION * DIVISIONS_PER_NATION);
    identities
}

fn build_esperia_identities(
    blueprint: &NationBlueprint,
    rng: &mut SplitMix64,
) -> Vec<ClubIdentity> {
    let mut identities = Vec::with_capacity(CLUBS_PER_DIVISION * DIVISIONS_PER_NATION);
    let mut used_stems: HashSet<&'static str> = HashSet::new();
    let mut deck = pattern_deck(ESPERIA_PATTERN_QUOTAS);
    shuffle(&mut deck, rng);
    identities.extend(shared_patterned_identities(
        blueprint.towns,
        &mut deck,
        &mut used_stems,
        rng,
    ));
    let unique_pattern_count = deck.len();
    let unique_stems = take_stems(blueprint.towns, &mut used_stems, unique_pattern_count, rng);
    for (pattern, stem) in deck.into_iter().zip(unique_stems) {
        identities.push(patterned_identity(pattern, stem));
    }

    let bare_towns = take_stems(blueprint.towns, &mut used_stems, 9, rng);
    let bare_districts = take_stems(blueprint.districts, &mut used_stems, 4, rng);
    for stem in bare_towns.into_iter().chain(bare_districts) {
        identities.push(bare_identity(stem));
    }

    let cultural = select_heritage(blueprint.heritage, HeritageFamily::CulturalPrefix, 3, rng);
    let standalone = select_heritage(blueprint.heritage, HeritageFamily::Standalone, 2, rng);
    let landmarks = select_heritage(blueprint.heritage, HeritageFamily::Landmark, 2, rng);
    for entry in cultural.into_iter().chain(standalone).chain(landmarks) {
        identities.push(heritage_identity(entry));
    }
    debug_assert_eq!(identities.len(), CLUBS_PER_DIVISION * DIVISIONS_PER_NATION);
    identities
}

fn build_frostmark_identities(
    blueprint: &NationBlueprint,
    rng: &mut SplitMix64,
) -> Vec<ClubIdentity> {
    let mut identities = Vec::with_capacity(CLUBS_PER_DIVISION * DIVISIONS_PER_NATION);
    let mut used_stems: HashSet<&'static str> = HashSet::new();
    let mut deck = pattern_deck(FROSTMARK_PATTERN_QUOTAS);
    shuffle(&mut deck, rng);
    identities.extend(shared_patterned_identities(
        blueprint.towns,
        &mut deck,
        &mut used_stems,
        rng,
    ));
    let unique_pattern_count = deck.len();
    let unique_stems = take_stems(blueprint.towns, &mut used_stems, unique_pattern_count, rng);
    for (pattern, stem) in deck.into_iter().zip(unique_stems) {
        identities.push(patterned_identity(pattern, stem));
    }

    let standalone_districts = take_stems(blueprint.districts, &mut used_stems, 8, rng);
    let standalone_heritage =
        select_heritage(blueprint.heritage, HeritageFamily::Standalone, 7, rng);
    for stem in standalone_districts {
        identities.push(bare_identity(stem));
    }
    for entry in standalone_heritage {
        identities.push(heritage_identity(entry));
    }
    debug_assert_eq!(identities.len(), CLUBS_PER_DIVISION * DIVISIONS_PER_NATION);
    identities
}

fn build_nation_club_identities(
    blueprint: &NationBlueprint,
    rng: &mut SplitMix64,
    used_global_names: &mut HashSet<String>,
) -> Vec<ClubIdentity> {
    let mut identities = match blueprint.code {
        "ESP" => build_esperia_identities(blueprint, rng),
        "NOR" => build_frostmark_identities(blueprint, rng),
        _ => build_albion_identities(blueprint, rng),
    };
    let stadium_patterns: &[StadiumPattern] = match blueprint.code {
        "ESP" => &ESPERIA_STADIUM_PATTERNS,
        "NOR" => &FROSTMARK_STADIUM_PATTERNS,
        _ => &ALBION_STADIUM_PATTERNS,
    };
    let mut next_pattern = 0usize;
    for identity in &mut identities {
        if identity.stadium_override.is_none() {
            identity.stadium_pattern =
                Some(stadium_patterns[next_pattern % stadium_patterns.len()]);
            next_pattern += 1;
        }
    }
    shuffle(&mut identities, rng);
    // Keep the first club of each nation alphabetically first in its division,
    // matching the legacy pre-season table order for the default user club.
    if let Some((first_index, _)) = identities
        .iter()
        .enumerate()
        .min_by(|(_, first), (_, second)| first.name.cmp(&second.name))
    {
        identities.swap(0, first_index);
    }
    for identity in &identities {
        let inserted = used_global_names.insert(identity.name.clone());
        assert!(
            inserted,
            "generator produced duplicate club name {}",
            identity.name
        );
    }
    identities
}

fn stadium_name(identity: &ClubIdentity, rng: &mut SplitMix64) -> String {
    // Consume exactly one sample from the main RNG per club, as the legacy
    // stadium generator did, so colors, capacities, players, and fixtures stay
    // on the same deterministic stream.
    let _ = rng.range_usize(0, 3);
    if let Some(stadium) = identity.stadium_override {
        return stadium.to_string();
    }
    identity
        .stadium_pattern
        .expect("non-heritage clubs have a stadium pattern")
        .apply(identity.location)
}

const COLOR_PAIRS: [([u8; 3], [u8; 3]); 12] = [
    ([20, 40, 90], [255, 255, 255]),
    ([178, 34, 34], [255, 215, 0]),
    ([0, 102, 51], [255, 255, 255]),
    ([30, 64, 175], [255, 220, 0]),
    ([128, 0, 32], [0, 60, 120]),
    ([20, 20, 20], [255, 120, 0]),
    ([125, 200, 235], [255, 255, 255]),
    ([255, 170, 0], [16, 16, 16]),
    ([75, 0, 130], [255, 200, 60]),
    ([100, 0, 30], [160, 210, 235]),
    ([0, 120, 120], [245, 240, 220]),
    ([245, 245, 245], [20, 20, 20]),
];

struct NationBlueprint {
    name: &'static str,
    code: &'static str,
    reputation: u8,
    /// Intentional rate of hyphenated / double-barrelled surnames, in percent.
    double_surname_percent: u8,
    towns: &'static [&'static str],
    districts: &'static [&'static str],
    heritage: &'static [HeritageName],
    first_names: &'static [&'static str],
    last_names: &'static [&'static str],
}

const NATION_BLUEPRINTS: [NationBlueprint; NATIONS] = [
    NationBlueprint {
        name: "Albion",
        code: "ALB",
        reputation: 18,
        double_surname_percent: 3,
        towns: &[
            "Ashford",
            "Barrowfield",
            "Dunmore",
            "Elmsley",
            "Fairhaven",
            "Greyport",
            "Harrowgate",
            "Ironbridge",
            "Kingsbury",
            "Langford",
            "Millcastle",
            "Northwood",
            "Oakvale",
            "Redcliffe",
            "Stonebridge",
            "Thornwick",
            "Yarrow",
            "Avebury",
            "Bexley",
            "Carrow",
            "Drayton",
            "Eastmere",
            "Fenwick",
            "Galewood",
            "Halstead",
            "Isbourne",
            "Kirkby",
            "Larkhall",
            "Marlow",
            "Netherby",
            "Ockham",
            "Pendle",
            "Quenby",
            "Ravensmoor",
            "Saltby",
            "Tarnwell",
            "Ulverton",
            "Valebrook",
            "Wexford",
            "Yardley",
            "Aldermere",
            "Bramford",
        ],
        districts: &[
            "Camden",
            "Westbourne",
            "Blackheath",
            "Pelham",
            "Portway",
            "Hampstead",
            "Moorfields",
            "Shoreditch",
            "Docklands",
            "Newington",
            "Stockwell",
            "Bermondsey",
            "Holloway",
            "Peckham",
            "Clerkenwell",
        ],
        heritage: &[
            HeritageName {
                club: "Foundry",
                stadium: "The Foundry",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Ironworks",
                stadium: "Ironworks Ground",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Glasshouse",
                stadium: "The Glasshouse",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Harbour",
                stadium: "Harbour Ground",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Millworks",
                stadium: "The Millworks",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Highgate Villa",
                stadium: "Highgate Park",
                family: HeritageFamily::Landmark,
            },
            HeritageName {
                club: "Oakwood Forest",
                stadium: "Oakwood Park",
                family: HeritageFamily::Landmark,
            },
            HeritageName {
                club: "Crown Palace",
                stadium: "Palace Ground",
                family: HeritageFamily::Landmark,
            },
            HeritageName {
                club: "Victoria Park",
                stadium: "Victoria Park",
                family: HeritageFamily::Landmark,
            },
            HeritageName {
                club: "St. Jude's",
                stadium: "St. Jude's Field",
                family: HeritageFamily::Landmark,
            },
            HeritageName {
                club: "Old Foundry",
                stadium: "The Old Foundry",
                family: HeritageFamily::Landmark,
            },
            HeritageName {
                club: "Redbridge Villa",
                stadium: "Redbridge Park",
                family: HeritageFamily::Landmark,
            },
            HeritageName {
                club: "Kingsmoor Estate",
                stadium: "Kingsmoor Ground",
                family: HeritageFamily::Landmark,
            },
            HeritageName {
                club: "Blackwater Dock",
                stadium: "Blackwater Dock",
                family: HeritageFamily::Landmark,
            },
            HeritageName {
                club: "Northgate House",
                stadium: "Northgate Ground",
                family: HeritageFamily::Landmark,
            },
        ],
        first_names: &[
            "Alfie", "Arthur", "Ben", "Callum", "Charlie", "Danny", "Declan", "Eddie", "Finlay",
            "George", "Harry", "Isaac", "Jack", "Jamie", "Joe", "Jordan", "Kieran", "Leo", "Lewis",
            "Marcus", "Nathan", "Oliver", "Reece", "Sam", "Theo", "Toby", "Tyler", "Will", "Aaron",
            "Adam", "Aidan", "Alex", "Archie", "Ashley", "Bailey", "Barney", "Bobby", "Bradley",
            "Brandon", "Cameron", "Casey", "Chris", "Cody", "Connor", "Corey", "Dale", "Damian",
            "Daniel", "David", "Dean", "Dylan", "Elliot", "Ethan", "Ewan", "Felix", "Finn",
            "Frank", "Freddie", "Gareth", "Gary", "Gavin", "Glenn", "Graham", "Grant", "Harvey",
            "Henry", "Hugo", "Ian", "Jacob", "Jake", "James", "Jason", "Jay", "Joel", "Josh",
            "Jude", "Kai", "Karl", "Keaton", "Keith", "Ken", "Kevin", "Kian", "Kyle", "Laurie",
            "Lee", "Lennon", "Liam", "Logan", "Louie", "Luca", "Luke", "Malachi", "Mark", "Martin",
            "Matty", "Max", "Michael", "Mikey", "Mitchell", "Morgan", "Neil", "Nick", "Noel",
            "Oscar", "Owen", "Pat", "Paul", "Peter", "Phil", "Rhys", "Ricky", "Riley", "Rob",
            "Robin", "Ronnie", "Rory", "Ross", "Ryan", "Scott", "Sean", "Seth", "Shane", "Shaun",
            "Simon", "Sonny", "Spencer", "Stanley", "Stephen", "Steve", "Teddy", "Thomas", "Tim",
            "Tom", "Tony", "Travis", "Tristan", "Troy", "Warren", "Wayne", "Wesley", "Zac", "Zach",
        ],
        last_names: &[
            "Adams",
            "Bailey",
            "Bennett",
            "Blake",
            "Brennan",
            "Carter",
            "Clarke",
            "Cole",
            "Dawson",
            "Doyle",
            "Ellis",
            "Fletcher",
            "Foster",
            "Grant",
            "Hall",
            "Harper",
            "Hughes",
            "Hunt",
            "Jennings",
            "Kelly",
            "Lawson",
            "Marsh",
            "Mercer",
            "Morgan",
            "Nash",
            "Palmer",
            "Quinn",
            "Reid",
            "Rowe",
            "Shaw",
            "Sinclair",
            "Turner",
            "Walsh",
            "Ward",
            "Webb",
            "Young",
            "Abbott",
            "Anderson",
            "Bagley",
            "Barnes",
            "Bellingham",
            "Booth",
            "Bradley",
            "Bridges",
            "Brooks",
            "Burton",
            "Campbell",
            "Carson",
            "Chapman",
            "Clayton",
            "Collier",
            "Cooper",
            "Cox",
            "Cross",
            "Curran",
            "Davidson",
            "Dean",
            "Dickinson",
            "Donaldson",
            "Drake",
            "Dyer",
            "Emerson",
            "Falconer",
            "Fenton",
            "Fleming",
            "Forbes",
            "Francis",
            "Fry",
            "Gardiner",
            "Gates",
            "Gill",
            "Godfrey",
            "Gould",
            "Greenwood",
            "Grundy",
            "Hale",
            "Handley",
            "Harman",
            "Harvey",
            "Hayes",
            "Hendry",
            "Higgins",
            "Hogan",
            "Hood",
            "Houghton",
            "Hudson",
            "Hyde",
            "Jarvis",
            "Jones",
            "Keating",
            "Kenny",
            "Kinsey",
            "Lake",
            "Langley",
            "Leach",
            "Leslie",
            "Locke",
            "Lowe",
            "Maddox",
            "Manning",
            "Marsden",
            "Matthew",
            "McClean",
            "McDowell",
            "McKay",
            "McManus",
            "Merrick",
            "Mills",
            "Molloy",
            "Moreton",
            "Moss",
            "Mullen",
            "Naylor",
            "Newman",
            "Nixon",
            "Norton",
            "Oliver",
            "Oswald",
            "Painter",
            "Parkinson",
            "Payne",
            "Peel",
            "Perrin",
            "Phillips",
            "Pitt",
            "Pomeroy",
            "Power",
            "Priest",
            "Purdy",
            "Quinlan",
            "Randall",
            "Ray",
            "Reed",
            "Reynolds",
            "Riddell",
            "Roach",
            "Robson",
            "Roper",
            "Rowland",
            "Ruff",
            "Sadler",
            "Samuel",
            "Sargent",
            "Scott",
            "Senior",
            "Shearer",
            "Shipley",
            "Simmonds",
            "Slade",
            "Smith",
            "Southgate",
            "Spicer",
            "Staines",
            "Stanton",
            "Steel",
            "Stevens",
            "Stokes",
            "Stratton",
            "Stubbs",
            "Sutcliffe",
            "Sykes",
            "Tate",
            "Tennant",
            "Thurlow",
            "Tindall",
            "Tomlinson",
            "Townley",
            "Tremayne",
            "Trowbridge",
            "Turnbull",
            "Tyler",
            "Urquhart",
            "Veal",
            "Vine",
            "Wainwright",
            "Waldron",
            "Walmsley",
            "Ware",
            "Waters",
            "Waugh",
            "Weir",
            "Welton",
            "Weston",
            "Wheeler",
            "Whitelaw",
            "Whitmore",
            "Wiggins",
            "Wilkes",
            "Williams",
            "Wilmot",
            "Windsor",
            "Winship",
            "Wiseman",
            "Wolstenholme",
            "Woodhouse",
            "Wooldridge",
            "Worthington",
            "Wycliffe",
            "Yallop",
            "Yeoman",
        ],
    },
    NationBlueprint {
        name: "Esperia",
        code: "ESP",
        reputation: 16,
        double_surname_percent: 4,
        towns: &[
            "Almar",
            "Bellavista",
            "Costanova",
            "Dorada",
            "Fontalba",
            "Granvia",
            "Islara",
            "Jazmin",
            "Llevant",
            "Marisma",
            "Naranja",
            "Oliva",
            "Palmar",
            "Quintana",
            "Rioverde",
            "Salinas",
            "Terrano",
            "Valdoro",
            "Zafiro",
            "Alcala",
            "Aranda",
            "Baeza",
            "Calanda",
            "Carmona",
            "Cazorla",
            "Denara",
            "Encinas",
            "Fuentera",
            "Gandara",
            "Hontana",
            "Illora",
            "Jarales",
            "Lumbrera",
            "Mediana",
            "Nerola",
            "Ontara",
            "Peralejo",
            "Ribalta",
            "Segura",
            "Tolara",
            "Valtierra",
            "Zorita",
        ],
        districts: &[
            "Poniente", "Mirador", "Sierra", "Levante", "Centro", "Ribera", "Alameda", "Prado",
            "Retiro", "Arrabal", "Ensanche", "Carmen", "Delicias", "Ventilla", "Tetuan",
        ],
        heritage: &[
            HeritageName {
                club: "Rayo del Sur",
                stadium: "Estadio del Sur",
                family: HeritageFamily::CulturalPrefix,
            },
            HeritageName {
                club: "Rayo del Alba",
                stadium: "Estadio del Alba",
                family: HeritageFamily::CulturalPrefix,
            },
            HeritageName {
                club: "Estrella del Mar",
                stadium: "Estadio del Mar",
                family: HeritageFamily::CulturalPrefix,
            },
            HeritageName {
                club: "Estrella del Norte",
                stadium: "Estadio del Norte",
                family: HeritageFamily::CulturalPrefix,
            },
            HeritageName {
                club: "Puerto Sol",
                stadium: "Estadio Puerto Sol",
                family: HeritageFamily::CulturalPrefix,
            },
            HeritageName {
                club: "Puerto Claro",
                stadium: "Estadio Puerto Claro",
                family: HeritageFamily::CulturalPrefix,
            },
            HeritageName {
                club: "Bahía",
                stadium: "Estadio de la Bahía",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Atlántico",
                stadium: "Estadio Atlántico",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Costa Azul",
                stadium: "Estadio Costa Azul",
                family: HeritageFamily::Landmark,
            },
            HeritageName {
                club: "Torre Vieja",
                stadium: "Estadio Torre Vieja",
                family: HeritageFamily::Landmark,
            },
            HeritageName {
                club: "Santa Cruz",
                stadium: "Estadio Santa Cruz",
                family: HeritageFamily::Landmark,
            },
            HeritageName {
                club: "San Rafael",
                stadium: "Estadio San Rafael",
                family: HeritageFamily::Landmark,
            },
            HeritageName {
                club: "El Faro",
                stadium: "Estadio El Faro",
                family: HeritageFamily::Landmark,
            },
            HeritageName {
                club: "Campo Nuevo",
                stadium: "Estadio Campo Nuevo",
                family: HeritageFamily::Landmark,
            },
            HeritageName {
                club: "Valle Verde",
                stadium: "Estadio Valle Verde",
                family: HeritageFamily::Landmark,
            },
        ],
        first_names: &[
            "Adrian",
            "Alejandro",
            "Alvaro",
            "Andres",
            "Angel",
            "Antonio",
            "Arturo",
            "Bruno",
            "Carlos",
            "Cesar",
            "Cristian",
            "Daniel",
            "David",
            "Diego",
            "Domingo",
            "Eduardo",
            "Emilio",
            "Enrique",
            "Ernesto",
            "Esteban",
            "Fabian",
            "Federico",
            "Felipe",
            "Fernando",
            "Francisco",
            "Gabriel",
            "Gerardo",
            "Gonzalo",
            "Guillermo",
            "Hector",
            "Hugo",
            "Ignacio",
            "Iker",
            "Ismael",
            "Ivan",
            "Jacobo",
            "Jaime",
            "Javier",
            "Joaquin",
            "Jorge",
            "Jose",
            "Juan",
            "Julian",
            "Leandro",
            "Lorenzo",
            "Lucas",
            "Luis",
            "Manuel",
            "Marcelo",
            "Marcos",
            "Mario",
            "Martin",
            "Mateo",
            "Mauricio",
            "Miguel",
            "Nicolas",
            "Oscar",
            "Pablo",
            "Pedro",
            "Rafael",
            "Ramon",
            "Raul",
            "Ricardo",
            "Roberto",
            "Rodrigo",
            "Ruben",
            "Salvador",
            "Samuel",
            "Santiago",
            "Saul",
            "Sergio",
            "Simon",
            "Tomas",
            "Valentin",
            "Vicente",
            "Victor",
            "Xavier",
            "Alonso",
            "Amaro",
            "Benito",
            "Bernardo",
            "Blas",
            "Borja",
            "Camilo",
            "Carmelo",
            "Ciro",
            "Damian",
            "Elias",
            "Ezequiel",
            "Felix",
            "Gaspar",
            "German",
            "Gil",
            "Gregorio",
            "Hernan",
            "Humberto",
            "Isaac",
            "Lazaro",
            "Leon",
            "Leonardo",
            "Mariano",
            "Maximo",
            "Nestor",
            "Octavio",
            "Pascual",
            "Patricio",
            "Pau",
            "Quique",
            "Ramiro",
            "Renato",
            "Rogelio",
            "Ruy",
            "Sebastian",
            "Teo",
            "Ulises",
            "Uriel",
        ],
        last_names: &[
            "Aguilar",
            "Almeida",
            "Aranda",
            "Bautista",
            "Belmonte",
            "Blanco",
            "Cabrera",
            "Campos",
            "Cardoso",
            "Castillo",
            "Cortes",
            "Cruz",
            "Delgado",
            "Duarte",
            "Escobar",
            "Fuentes",
            "Gallardo",
            "Garrido",
            "Gil",
            "Guzman",
            "Herrera",
            "Iglesias",
            "Lara",
            "Leon",
            "Luna",
            "Marin",
            "Medina",
            "Molina",
            "Montero",
            "Navarro",
            "Ortega",
            "Paredes",
            "Pena",
            "Ramirez",
            "Reyes",
            "Rivas",
            "Acosta",
            "Alcala",
            "Alfaro",
            "Andrade",
            "Aparicio",
            "Arenas",
            "Armenteros",
            "Arroyo",
            "Ayala",
            "Ballesteros",
            "Barbero",
            "Barrios",
            "Benavente",
            "Bernal",
            "Blancas",
            "Bravo",
            "Bustamante",
            "Calderon",
            "Camara",
            "Cantos",
            "Carballo",
            "Carmona",
            "Carrillo",
            "Casares",
            "Castellanos",
            "Cejas",
            "Cervera",
            "Chamorro",
            "Cifuentes",
            "Coloma",
            "Cordero",
            "Correa",
            "Cortina",
            "Costa",
            "Cuellar",
            "Cuevas",
            "Delacruz",
            "Delatorre",
            "Dominguez",
            "Duque",
            "Elizondo",
            "Eraso",
            "Escribano",
            "Esquivel",
            "Fajardo",
            "Feliciano",
            "Fernandez",
            "Fidalgo",
            "Fonseca",
            "Fragoso",
            "Gaitan",
            "Gallegos",
            "Garcia",
            "Gavidia",
            "Godoy",
            "Gracia",
            "Guerra",
            "Guillen",
            "Heredia",
            "Hierro",
            "Horta",
            "Illescas",
            "Iribarren",
            "Jara",
            "Jordan",
            "Lacruz",
            "Laguna",
            "Larios",
            "Lemos",
            "Lopes",
            "Lozano",
            "Lugo",
            "Machado",
            "Madrid",
            "Manrique",
            "Marchena",
            "Martel",
            "Maza",
            "Menendez",
            "Mesa",
            "Miranda",
            "Montana",
            "Mora",
            "Moreno",
            "Moya",
            "Naranjo",
            "Navarrete",
            "Noguera",
            "Ochoa",
            "Olmo",
            "Orozco",
            "Ovalle",
            "Pacheco",
            "Palacios",
            "Pantoja",
            "Pascual",
            "Paz",
            "Pelaez",
            "Perez",
            "Pernia",
            "Piquer",
            "Polanco",
            "Portillo",
            "Prieto",
            "Puerto",
            "Quesada",
            "Quintana",
            "Rabadan",
            "Randez",
            "Real",
            "Redondo",
            "Rendon",
            "Retamal",
            "Ribera",
            "Rios",
            "Robledo",
            "Rocamora",
            "Rojas",
            "Roma",
            "Romo",
            "Rosa",
            "Rosario",
            "Ruiz",
            "Sabado",
            "Sainz",
            "Salas",
            "Salgado",
            "Sanabria",
            "Sanjuan",
            "Santamaria",
            "Santos",
            "Sarmiento",
            "Saucedo",
            "Serna",
            "Sierra",
            "Soler",
            "Soriano",
            "Suarez",
            "Tamayo",
            "Tejedor",
            "Teran",
            "Toledo",
            "Tormo",
            "Torrecilla",
            "Trejo",
            "Trillo",
            "Ubeda",
            "Ugarte",
            "Unzueta",
            "Uribe",
            "Valencina",
            "Valera",
            "Vallejo",
            "Vara",
            "Vega",
            "Vera",
            "Vergara",
            "Vidal",
            "Vigil",
            "Villanueva",
            "Vivanco",
            "Yanez",
            "Zafra",
            "Zaragoza",
        ],
    },
    NationBlueprint {
        name: "Frostmark",
        code: "NOR",
        reputation: 14,
        double_surname_percent: 3,
        towns: &[
            "Bjornhem",
            "Coldvik",
            "Dimmervik",
            "Eldsdal",
            "Fjallhamn",
            "Frostby",
            "Glasberg",
            "Grimsholm",
            "Havskarr",
            "Ismark",
            "Kallhagen",
            "Koldal",
            "Lillvik",
            "Nordhem",
            "Osterfjall",
            "Raukdal",
            "Silvervik",
            "Skymning",
            "Stenhamn",
            "Stormdal",
            "Tornhem",
            "Vintervik",
            "Ytterdal",
            "Alvmark",
            "Backadal",
            "Dalsmark",
            "Ekenvik",
            "Forshem",
            "Gullvik",
            "Halshem",
            "Ingadal",
            "Jarnhem",
            "Kallberg",
            "Ljungmark",
            "Mellhem",
            "Norrhem",
            "Ockeldal",
            "Rimdal",
            "Solmark",
            "Tallhem",
            "Ulvsdal",
            "Vretlund",
        ],
        districts: &[
            "Aspholm",
            "Bjorkhagen",
            "Dimmertorp",
            "Eldsmark",
            "Fjallhem",
            "Glaslunda",
            "Havslund",
            "Isviken",
            "Kalllunda",
            "Lindlunda",
            "Morkdalen",
            "Nordvind",
            "Silverhem",
            "Tornvik",
            "Vinterhamn",
        ],
        heritage: &[
            HeritageName {
                club: "Frostvik",
                stadium: "Frostvik Arena",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Vargfjall",
                stadium: "Vargfjall Arena",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Silverdal",
                stadium: "Silverdalsvallen",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Stormvind",
                stadium: "Stormvind Arena",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Oden",
                stadium: "Odenvallen",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Tor",
                stadium: "Torvallen",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Freja",
                stadium: "Freja Arena",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Njord",
                stadium: "Njordvallen",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Balder",
                stadium: "Balder Arena",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Yggdrasil",
                stadium: "Yggdrasil Arena",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Midgard",
                stadium: "Midgardvallen",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Valkyria",
                stadium: "Valkyria Arena",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Saga",
                stadium: "Sagavallen",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Runsten",
                stadium: "Runstensvallen",
                family: HeritageFamily::Standalone,
            },
            HeritageName {
                club: "Nordstjarna",
                stadium: "Nordstjarna Arena",
                family: HeritageFamily::Standalone,
            },
        ],
        first_names: &[
            "Anders",
            "Axel",
            "Bjorn",
            "Casper",
            "Elias",
            "Emil",
            "Erik",
            "Filip",
            "Gustav",
            "Halvor",
            "Henrik",
            "Isak",
            "Jens",
            "Jonas",
            "Karl",
            "Lars",
            "Leif",
            "Magnus",
            "Mattias",
            "Nils",
            "Oskar",
            "Petter",
            "Rasmus",
            "Sigurd",
            "Stefan",
            "Sven",
            "Torbjorn",
            "Ulf",
            "Viktor",
            "Wilhelm",
            "Alf",
            "Arne",
            "Birger",
            "Bo",
            "Dag",
            "Einar",
            "Erland",
            "Espen",
            "Fredrik",
            "Frode",
            "Geir",
            "Gudmund",
            "Gunnar",
            "Hakon",
            "Hans",
            "Harald",
            "Heikki",
            "Helge",
            "Ivar",
            "Jan",
            "Joakim",
            "Johan",
            "Jorgen",
            "Kjell",
            "Knut",
            "Kristian",
            "Kristen",
            "Lasse",
            "Lennart",
            "Ludvig",
            "Mads",
            "Mikkel",
            "Morten",
            "Ola",
            "Olav",
            "Ove",
            "Paal",
            "Per",
            "Ragnar",
            "Rune",
            "Sigge",
            "Sigvard",
            "Simen",
            "Snorre",
            "Stellan",
            "Stig",
            "Tage",
            "Terje",
            "Thor",
            "Thorbjorn",
            "Tore",
            "Torsten",
            "Trygve",
            "Valdemar",
            "Vegard",
            "Vidar",
            "Yngvar",
            "Ake",
            "Aleksander",
            "Andreas",
            "Anton",
            "Arvid",
            "Bendik",
            "Bjarne",
            "Brynjar",
            "Didrik",
            "Eirik",
            "Even",
            "Falk",
            "Gabriel",
            "Georg",
            "Gregers",
            "Hallvard",
            "Herman",
            "Hogne",
            "Inge",
            "Ingvar",
            "Iver",
            "Jakob",
            "Janne",
            "Jarle",
            "Jesper",
            "Johannes",
            "Jokum",
            "Julian",
            "Kasper",
            "Kare",
            "Kristoffer",
            "Laurits",
            "Linus",
            "Loke",
            "Lukas",
            "Malte",
            "Marcus",
            "Marius",
            "Mathias",
            "Nikolai",
            "Njord",
            "Odin",
            "Olle",
            "Orjan",
            "Ottar",
            "Peder",
            "Pontus",
            "Preben",
            "Ragnvald",
            "Reinholdt",
            "Ruben",
            "Samuel",
            "Sebastian",
            "Sigbjorn",
            "Sindre",
            "Sjurd",
            "Skjold",
            "Steinar",
            "Sture",
            "Sverre",
            "Teodor",
            "Tim",
            "Tormod",
            "Torvald",
            "Trond",
            "Ture",
            "Ulrik",
            "Uno",
            "Valentin",
            "Viggo",
            "Vilhelm",
            "Wessel",
            "Yngve",
        ],
        last_names: &[
            "Aaberg",
            "Ahlgren",
            "Berg",
            "Bergstrom",
            "Bjork",
            "Blom",
            "Dahl",
            "Ek",
            "Ekstrom",
            "Engberg",
            "Falk",
            "Fjell",
            "Forsberg",
            "Fredriksen",
            "Gundersen",
            "Haugen",
            "Hedlund",
            "Holm",
            "Jakobsen",
            "Jansen",
            "Karlsen",
            "Knutsen",
            "Kristensen",
            "Lager",
            "Lind",
            "Lund",
            "Mikkelsen",
            "Molin",
            "Nilsen",
            "Nordby",
            "Olsen",
            "Pedersen",
            "Rasmussen",
            "Sandberg",
            "Sjoberg",
            "Strom",
            "Aaker",
            "Alvestad",
            "Andresen",
            "Asp",
            "Bardsen",
            "Bendixen",
            "Berglund",
            "Bjerke",
            "Blomberg",
            "Borgen",
            "Brenna",
            "Brynildsen",
            "Carlsen",
            "Christoffersen",
            "Dalby",
            "Ditlevsen",
            "Eide",
            "Elvestad",
            "Engstrom",
            "Erlandsen",
            "Fagerberg",
            "Falkenberg",
            "Fjeld",
            "Flaten",
            "Foss",
            "Fremstad",
            "Frost",
            "Garstad",
            "Gjertsen",
            "Gravdal",
            "Gudbrandsen",
            "Gunnarsen",
            "Hagen",
            "Hannevik",
            "Haraldsson",
            "Haug",
            "Havik",
            "Heiberg",
            "Helgesen",
            "Helmersen",
            "Hesselberg",
            "Hjort",
            "Holmberg",
            "Homme",
            "Hovland",
            "Isaksen",
            "Jarl",
            "Jerpstad",
            "Jordal",
            "Kahrs",
            "Kilen",
            "Klausen",
            "Kolstad",
            "Koren",
            "Krogstad",
            "Kvalheim",
            "Lahti",
            "Lauritzen",
            "Leikvoll",
            "Lindberg",
            "Lindkvist",
            "Lofthus",
            "Lokken",
            "Lundblad",
            "Lundquist",
            "Lyng",
            "Maanum",
            "Makinen",
            "Mathisen",
            "Melhus",
            "Mjollner",
            "Molde",
            "Mork",
            "Moss",
            "Myrdal",
            "Nesheim",
            "Nielsen",
            "Nordberg",
            "Nordstrom",
            "Nyberg",
            "Nylund",
            "Offerdal",
            "Onstad",
            "Ording",
            "Osnes",
            "Ostlund",
            "Paal",
            "Petersen",
            "Pihlstrom",
            "Pleym",
            "Pram",
            "Rabben",
            "Ragnarson",
            "Randby",
            "Ranta",
            "Rehn",
            "Rennan",
            "Ribsskog",
            "Rinde",
            "Risnes",
            "Rohde",
            "Romo",
            "Rope",
            "Rovik",
            "Rydberg",
            "Rypdal",
            "Sarheim",
            "Schjolberg",
            "Seierstad",
            "Sem",
            "Setnes",
            "Sjursen",
            "Skage",
            "Skau",
            "Skjelbred",
            "Skoge",
            "Skoland",
            "Skretteberg",
            "Skyberg",
            "Smed",
            "Smeby",
            "Snildal",
            "Soderlund",
            "Solbakken",
            "Solhjell",
            "Sommer",
            "Sorensen",
            "Soteland",
            "Spakmo",
            "Spilde",
            "Stavem",
            "Stenseth",
            "Stefansen",
            "Stenbro",
            "Stensby",
            "Stien",
            "Stjerna",
            "Stokke",
            "Stolpe",
            "Storeide",
            "Storslett",
            "Strandheim",
            "Stubberud",
            "Stuge",
            "Sture",
            "Styrke",
            "Sundby",
            "Sundli",
            "Suren",
            "Svalestad",
            "Svanger",
            "Svartvatn",
            "Sveen",
            "Svelland",
            "Svenne",
            "Sverdrup",
            "Svindland",
            "Svinsaga",
            "Svorkmo",
            "Sylte",
            "Syslak",
            "Saevig",
            "Sorhaug",
            "Sorum",
        ],
    },
];
/// Original small name pools. Kept only to replay the legacy RNG consumption
/// so generated worlds stay deterministic for existing tests and soaks while new
/// names come from the expanded pools.
struct LegacyNamePool {
    code: &'static str,
    first_names: &'static [&'static str],
    last_names: &'static [&'static str],
}

const LEGACY_NAME_POOLS: [LegacyNamePool; NATIONS] = [
    LegacyNamePool {
        code: "ALB",
        first_names: &[
            "Alfie", "Arthur", "Ben", "Callum", "Charlie", "Danny", "Declan", "Eddie", "Finlay",
            "George", "Harry", "Isaac", "Jack", "Jamie", "Joe", "Jordan", "Kieran", "Leo", "Lewis",
            "Marcus", "Nathan", "Oliver", "Reece", "Sam", "Theo", "Toby", "Tyler", "Will",
        ],
        last_names: &[
            "Adams", "Bailey", "Bennett", "Blake", "Brennan", "Carter", "Clarke", "Cole", "Dawson",
            "Doyle", "Ellis", "Fletcher", "Foster", "Grant", "Hall", "Harper", "Hughes", "Hunt",
            "Jennings", "Kelly", "Lawson", "Marsh", "Mercer", "Morgan", "Nash", "Palmer", "Quinn",
            "Reid", "Rowe", "Shaw", "Sinclair", "Turner", "Walsh", "Ward", "Webb", "Young",
        ],
    },
    LegacyNamePool {
        code: "ESP",
        first_names: &[
            "Adrian",
            "Alejandro",
            "Alvaro",
            "Andres",
            "Bruno",
            "Carlos",
            "Cesar",
            "Diego",
            "Eduardo",
            "Emilio",
            "Enrique",
            "Fabian",
            "Fernando",
            "Gabriel",
            "Gonzalo",
            "Hugo",
            "Ignacio",
            "Iker",
            "Ivan",
            "Javier",
            "Jorge",
            "Lucas",
            "Manuel",
            "Marcos",
            "Mateo",
            "Nicolas",
            "Pablo",
            "Raul",
            "Sergio",
            "Tomas",
        ],
        last_names: &[
            "Aguilar", "Almeida", "Aranda", "Bautista", "Belmonte", "Blanco", "Cabrera", "Campos",
            "Cardoso", "Castillo", "Cortes", "Cruz", "Delgado", "Duarte", "Escobar", "Fuentes",
            "Gallardo", "Garrido", "Gil", "Guzman", "Herrera", "Iglesias", "Lara", "Leon", "Luna",
            "Marin", "Medina", "Molina", "Montero", "Navarro", "Ortega", "Paredes", "Pena",
            "Ramirez", "Reyes", "Rivas",
        ],
    },
    LegacyNamePool {
        code: "NOR",
        first_names: &[
            "Anders", "Axel", "Bjorn", "Casper", "Elias", "Emil", "Erik", "Filip", "Gustav",
            "Halvor", "Henrik", "Isak", "Jens", "Jonas", "Karl", "Lars", "Leif", "Magnus",
            "Mattias", "Nils", "Oskar", "Petter", "Rasmus", "Sigurd", "Stefan", "Sven", "Torbjorn",
            "Ulf", "Viktor", "Wilhelm",
        ],
        last_names: &[
            "Aaberg",
            "Ahlgren",
            "Berg",
            "Bergstrom",
            "Bjork",
            "Blom",
            "Dahl",
            "Ek",
            "Ekstrom",
            "Engberg",
            "Falk",
            "Fjell",
            "Forsberg",
            "Fredriksen",
            "Gundersen",
            "Haugen",
            "Hedlund",
            "Holm",
            "Jakobsen",
            "Jansen",
            "Karlsen",
            "Knutsen",
            "Kristensen",
            "Lager",
            "Lind",
            "Lund",
            "Mikkelsen",
            "Molin",
            "Nilsen",
            "Nordby",
            "Olsen",
            "Pedersen",
            "Rasmussen",
            "Sandberg",
            "Sjoberg",
            "Strom",
        ],
    },
];

fn legacy_pool_for(blueprint: &NationBlueprint) -> &'static LegacyNamePool {
    LEGACY_NAME_POOLS
        .iter()
        .find(|pool| pool.code == blueprint.code)
        .expect("every generated nation has a legacy name pool")
}

fn legacy_generate_name(
    pool: &LegacyNamePool,
    used: &mut HashSet<String>,
    rng: &mut SplitMix64,
) -> String {
    for _ in 0..256 {
        let first = pool.first_names[rng.range_usize(0, pool.first_names.len() - 1)];
        let last = pool.last_names[rng.range_usize(0, pool.last_names.len() - 1)];
        let name = format!("{first} {last}");
        if used.insert(name.clone()) {
            return name;
        }
    }
    for _ in 0..1_024 {
        let first = pool.first_names[rng.range_usize(0, pool.first_names.len() - 1)];
        let last = pool.last_names[rng.range_usize(0, pool.last_names.len() - 1)];
        let second = pool.last_names[rng.range_usize(0, pool.last_names.len() - 1)];
        if last == second {
            continue;
        }
        let name = match pool.code {
            "ESP" => format!("{first} {last} {second}"),
            _ => format!("{first} {last}-{second}"),
        };
        if used.insert(name.clone()) {
            return name;
        }
    }
    for _ in 0..1_024 {
        let first = pool.first_names[rng.range_usize(0, pool.first_names.len() - 1)];
        let middle = pool.first_names[rng.range_usize(0, pool.first_names.len() - 1)];
        if first == middle {
            continue;
        }
        let last = pool.last_names[rng.range_usize(0, pool.last_names.len() - 1)];
        let name = format!("{first} {middle} {last}");
        if used.insert(name.clone()) {
            return name;
        }
    }
    for _ in 0..2_048 {
        let first = pool.first_names[rng.range_usize(0, pool.first_names.len() - 1)];
        let middle = pool.first_names[rng.range_usize(0, pool.first_names.len() - 1)];
        if first == middle {
            continue;
        }
        let last = pool.last_names[rng.range_usize(0, pool.last_names.len() - 1)];
        let second = pool.last_names[rng.range_usize(0, pool.last_names.len() - 1)];
        if last == second {
            continue;
        }
        let name = match pool.code {
            "ESP" => format!("{first} {middle} {last} {second}"),
            _ => format!("{first} {middle} {last}-{second}"),
        };
        if used.insert(name.clone()) {
            return name;
        }
    }
    let first = pool.first_names[rng.range_usize(0, pool.first_names.len() - 1)];
    let last = pool.last_names[rng.range_usize(0, pool.last_names.len() - 1)];
    let base = format!("{first} {last}");
    for suffix in ["", " Jr.", " II", " III", " IV", " V"] {
        let candidate = format!("{base}{suffix}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
    }
    let mut candidate = base;
    while !used.insert(candidate.clone()) {
        candidate.push_str(" Jr.");
    }
    candidate
}

#[cfg(test)]
mod tests {
    use super::*;

    fn world() -> World {
        generate_world(&WorldGenConfig::default())
    }

    #[test]
    fn generates_the_full_default_universe() {
        let world = world();

        assert_eq!(world.nations.len(), 3);
        assert_eq!(world.leagues.len(), 6);
        assert_eq!(world.clubs.len(), 120);
        let seniors = world
            .players
            .iter()
            .filter(|player| player.squad_tier == SquadTier::Senior)
            .count();
        let academy = world
            .players
            .iter()
            .filter(|player| player.squad_tier == SquadTier::Academy)
            .count();
        assert_eq!(seniors, 2_680);
        assert!((720..=1_200).contains(&academy));
        assert_eq!(world.fixtures.len(), 2_280);

        for league in &world.leagues {
            assert_eq!(world.clubs_in_league(league.id).count(), 20);
            assert_eq!(world.fixtures_for_league(league.id).count(), 380);
        }
        assert_eq!(world.free_agents().count(), 40);
    }

    #[test]
    fn generated_fixtures_alternate_home_and_away_fairly() {
        let world = world();
        for league in &world.leagues {
            let mut sequences: HashMap<ClubId, Vec<char>> = world
                .clubs_in_league(league.id)
                .map(|club| (club.id, Vec::new()))
                .collect();
            for fixture in world.fixtures_for_league(league.id) {
                sequences
                    .get_mut(&fixture.home_club_id)
                    .expect("home club is in the league")
                    .push('H');
                sequences
                    .get_mut(&fixture.away_club_id)
                    .expect("away club is in the league")
                    .push('A');
            }

            for (club_id, sequence) in sequences {
                let longest_home = sequence
                    .iter()
                    .fold((0, 0), |(longest, current), result| {
                        let next = if *result == 'H' { current + 1 } else { 0 };
                        (longest.max(next), next)
                    })
                    .0;
                let longest_away = sequence
                    .iter()
                    .fold((0, 0), |(longest, current), result| {
                        let next = if *result == 'A' { current + 1 } else { 0 };
                        (longest.max(next), next)
                    })
                    .0;
                assert!(
                    longest_home <= 2,
                    "club {club_id} has a {longest_home}-match home streak: {sequence:?}"
                );
                assert!(
                    longest_away <= 2,
                    "club {club_id} has a {longest_away}-match away streak: {sequence:?}"
                );
                assert!(
                    sequence[..3].contains(&'H') && sequence[..3].contains(&'A'),
                    "club {club_id} must have both venues in the first three matchdays: {sequence:?}"
                );
            }
        }
    }

    #[test]
    fn seeds_playable_archetypes() {
        let world = world();
        let wonderkids: Vec<_> = world
            .players
            .iter()
            .filter(|player| player.archetype == PlayerArchetype::Wonderkid)
            .collect();
        let cult_heroes: Vec<_> = world
            .players
            .iter()
            .filter(|player| player.archetype == PlayerArchetype::CultHero)
            .collect();
        let poachers: Vec<_> = world
            .players
            .iter()
            .filter(|player| player.archetype == PlayerArchetype::Poacher)
            .collect();
        let bargains: Vec<_> = world
            .players
            .iter()
            .filter(|player| player.archetype == PlayerArchetype::FreeAgentBargain)
            .collect();

        assert!(!wonderkids.is_empty());
        for player in &wonderkids {
            assert!(player.age <= 19);
            assert!(player.hidden.potential >= 160);
            assert!(player.hidden.potential >= player.hidden.current_ability);
        }

        assert!(!cult_heroes.is_empty());
        for player in &cult_heroes {
            assert_eq!(player.position, Position::Striker);
            assert!(player.age >= 33);
            assert!(player.attributes.pace <= 10);
            assert!(player.attributes.finishing >= 15);
        }

        assert!(!poachers.is_empty());
        for player in &poachers {
            assert_eq!(player.position, Position::Striker);
            assert!(player.attributes.finishing >= 16);
            assert!((22..=29).contains(&player.age));
        }

        assert_eq!(bargains.len(), 14);
        for player in &bargains {
            assert!(player.club_id.is_none());
            assert!(player.wage < 5_000);
            assert!(player.hidden.current_ability >= 100);
        }
    }

    #[test]
    fn same_seed_is_reproducible_and_other_seeds_differ() {
        let first = world();
        let second = world();
        assert_eq!(first, second);

        let third = generate_world(&WorldGenConfig {
            seed: 7,
            ..WorldGenConfig::default()
        });
        assert_ne!(first, third);
    }

    #[test]
    fn club_names_and_short_names_are_unique() {
        let world = world();
        let all_names: HashSet<&str> = world.clubs.iter().map(|club| club.name.as_str()).collect();
        assert_eq!(all_names.len(), world.clubs.len(), "duplicate club names");
        for club in &world.clubs {
            assert_eq!(club.short_name.len(), 3, "short code {}", club.short_name);
            assert!(
                club.short_name
                    .chars()
                    .all(|character| character.is_ascii_uppercase()),
                "unclean short code {}",
                club.short_name
            );
        }

        for nation in &world.nations {
            let clubs: Vec<_> = world
                .clubs
                .iter()
                .filter(|club| club.nation_id == nation.id)
                .collect();
            let names: HashSet<&str> = clubs.iter().map(|club| club.name.as_str()).collect();
            let codes: HashSet<&str> = clubs.iter().map(|club| club.short_name.as_str()).collect();
            assert_eq!(
                names.len(),
                clubs.len(),
                "nation {} has duplicate club names",
                nation.name
            );
            assert_eq!(
                codes.len(),
                clubs.len(),
                "nation {} has duplicate short names",
                nation.name
            );
        }
    }

    #[test]
    fn league_club_and_stadium_names_follow_national_styles() {
        let world = world();
        let league_names: HashSet<&str> = world
            .leagues
            .iter()
            .map(|league| league.name.as_str())
            .collect();
        for name in [
            "Albion Premier Division",
            "Albion First Division",
            "Liga Esperiana",
            "Segunda Esperiana",
            "Frostmarksligan",
            "Frostmarkserien",
        ] {
            assert!(league_names.contains(name), "missing league {name}");
        }

        let albion = world
            .nations
            .iter()
            .find(|nation| nation.code == "ALB")
            .expect("Albion");
        let esperia = world
            .nations
            .iter()
            .find(|nation| nation.code == "ESP")
            .expect("Esperia");
        let frostmark = world
            .nations
            .iter()
            .find(|nation| nation.code == "NOR")
            .expect("Frostmark");

        let albion_clubs: Vec<_> = world
            .clubs
            .iter()
            .filter(|club| club.nation_id == albion.id)
            .collect();
        assert!(albion_clubs
            .iter()
            .any(|club| club.name.ends_with(" Rovers")));
        assert!(albion_clubs
            .iter()
            .any(|club| club.stadium.name.ends_with(" Park")));
        assert!(albion_clubs
            .iter()
            .any(|club| club.stadium.name.ends_with(" Lane")));

        let esperia_clubs: Vec<_> = world
            .clubs
            .iter()
            .filter(|club| club.nation_id == esperia.id)
            .collect();
        assert!(esperia_clubs
            .iter()
            .any(|club| club.name.starts_with("Real ")));
        assert!(esperia_clubs
            .iter()
            .any(|club| club.name.starts_with("Deportivo ")));
        assert!(esperia_clubs.iter().any(|club| club.name.ends_with(" CF")));
        assert!(esperia_clubs
            .iter()
            .any(|club| club.stadium.name.starts_with("Estadio de ")));

        let frostmark_clubs: Vec<_> = world
            .clubs
            .iter()
            .filter(|club| club.nation_id == frostmark.id)
            .collect();
        assert!(frostmark_clubs
            .iter()
            .any(|club| club.name.starts_with("IFK ")));
        assert!(frostmark_clubs
            .iter()
            .any(|club| club.name.ends_with(" BoIS")));
        assert!(frostmark_clubs
            .iter()
            .any(|club| club.stadium.name.ends_with(" Arena")));
        assert!(frostmark_clubs
            .iter()
            .any(|club| club.stadium.name.ends_with("vallen")));
    }

    fn nation_clubs(world: &World, nation_id: NationId) -> Vec<&Club> {
        world
            .clubs
            .iter()
            .filter(|club| club.nation_id == nation_id)
            .collect()
    }

    fn club_name_tokens(name: &str) -> Vec<String> {
        name.split_whitespace()
            .map(ascii_letters_upper)
            .filter(|token| !token.is_empty())
            .collect()
    }

    fn shared_town_stem_count(
        world: &World,
        blueprint: &NationBlueprint,
        nation_id: NationId,
    ) -> usize {
        let clubs = nation_clubs(world, nation_id);
        blueprint
            .towns
            .iter()
            .filter(|town| {
                let target = ascii_letters_upper(town);
                clubs
                    .iter()
                    .filter(|club| {
                        club_name_tokens(&club.name)
                            .iter()
                            .any(|token| token == &target)
                    })
                    .count()
                    > 1
            })
            .count()
    }

    fn is_heritage_name(blueprint: &NationBlueprint, name: &str) -> bool {
        blueprint.heritage.iter().any(|entry| entry.club == name)
    }

    fn is_swedish_club_form(name: &str) -> bool {
        let tokens: Vec<&str> = name.split_whitespace().collect();
        matches!(tokens.first().copied(), Some("IFK" | "GIF"))
            || matches!(
                tokens.last().copied(),
                Some("FF" | "BK" | "IK" | "IF" | "BoIS")
            )
    }

    #[test]
    fn club_name_stem_pools_are_large_and_distinct() {
        for blueprint in &NATION_BLUEPRINTS {
            assert!(
                blueprint.towns.len() >= 35,
                "{} only has {} towns",
                blueprint.name,
                blueprint.towns.len()
            );
            assert!(
                blueprint.districts.len() >= 12,
                "{} only has {} districts",
                blueprint.name,
                blueprint.districts.len()
            );
            assert!(
                blueprint.heritage.len() >= 12,
                "{} only has {} heritage names",
                blueprint.name,
                blueprint.heritage.len()
            );
            let mut stems = HashSet::new();
            for town in blueprint.towns {
                assert!(
                    stems.insert(*town),
                    "{} has duplicate town stem {town}",
                    blueprint.name
                );
            }
            for district in blueprint.districts {
                assert!(
                    stems.insert(*district),
                    "{} has duplicate district stem {district}",
                    blueprint.name
                );
            }
            for entry in blueprint.heritage {
                assert!(
                    stems.insert(entry.club),
                    "{} has duplicate heritage stem {}",
                    blueprint.name,
                    entry.club
                );
            }
            assert!(
                stems.len() >= 60,
                "{} only has {} distinct stems",
                blueprint.name,
                stems.len()
            );
        }
    }

    #[test]
    fn procedural_club_names_have_realistic_variety_and_rare_derbies() {
        let world = generate_world(&WorldGenConfig {
            seed: 42,
            ..WorldGenConfig::default()
        });

        let all_names: HashSet<&str> = world.clubs.iter().map(|club| club.name.as_str()).collect();
        assert_eq!(all_names.len(), world.clubs.len(), "duplicate club names");
        for league in &world.leagues {
            let division_clubs: Vec<&Club> = world.clubs_in_league(league.id).collect();
            let codes: HashSet<&str> = division_clubs
                .iter()
                .map(|club| club.short_name.as_str())
                .collect();
            assert_eq!(
                codes.len(),
                division_clubs.len(),
                "duplicate short codes in {}",
                league.name
            );
        }
        for club in &world.clubs {
            assert_eq!(club.short_name.len(), 3, "short code {}", club.short_name);
            assert!(
                club.short_name
                    .chars()
                    .all(|character| character.is_ascii_uppercase()),
                "unclean short code {} for {}",
                club.short_name,
                club.name
            );
            assert!(!club.name.ends_with(" FC"), "FC leaked into {}", club.name);
            for doubled in [
                " Park Park",
                " Ground Ground",
                " Stadium Stadium",
                " Arena Arena",
                " Palace Stadium",
            ] {
                assert!(
                    !club.stadium.name.contains(doubled),
                    "awkward stadium name {} for {}",
                    club.stadium.name,
                    club.name
                );
            }
        }

        let albion = world
            .nations
            .iter()
            .find(|nation| nation.code == "ALB")
            .expect("Albion");
        let albion_blueprint = blueprint_for_nation(&world, albion.id).expect("Albion blueprint");
        let albion_clubs = nation_clubs(&world, albion.id);
        assert_eq!(albion_clubs.len(), 40);
        let albion_no_suffix = albion_clubs
            .iter()
            .filter(|club| {
                !matches!(
                    club.name.split_whitespace().last(),
                    Some(
                        "FC" | "United"
                            | "City"
                            | "Town"
                            | "Rovers"
                            | "Wanderers"
                            | "Albion"
                            | "Athletic"
                            | "County"
                            | "Argyle"
                            | "Orient"
                    )
                )
            })
            .count();
        assert!(
            albion_no_suffix * 100 >= albion_clubs.len() * 35,
            "Albion only has {albion_no_suffix}/40 clubs without a trailing suffix"
        );
        let albion_fc = albion_clubs
            .iter()
            .filter(|club| club.name.ends_with(" FC"))
            .count();
        assert!(albion_fc <= 2, "Albion has {albion_fc} FC names");
        let albion_heritage = albion_clubs
            .iter()
            .filter(|club| is_heritage_name(albion_blueprint, &club.name))
            .count();
        assert!(
            albion_heritage * 10 >= albion_clubs.len(),
            "Albion only has {albion_heritage} heritage names"
        );
        let albion_shared = shared_town_stem_count(&world, albion_blueprint, albion.id);
        assert!(
            (2..=4).contains(&albion_shared),
            "Albion has {albion_shared} shared town stems"
        );

        let esperia = world
            .nations
            .iter()
            .find(|nation| nation.code == "ESP")
            .expect("Esperia");
        let esperia_blueprint =
            blueprint_for_nation(&world, esperia.id).expect("Esperia blueprint");
        let esperia_clubs = nation_clubs(&world, esperia.id);
        assert_eq!(esperia_clubs.len(), 40);
        let esperia_bare = esperia_clubs
            .iter()
            .filter(|club| {
                esperia_blueprint.towns.contains(&club.name.as_str())
                    || esperia_blueprint.districts.contains(&club.name.as_str())
            })
            .count();
        assert!(
            esperia_bare * 100 >= esperia_clubs.len() * 30,
            "Esperia only has {esperia_bare} bare geographic names"
        );
        let esperia_heritage = esperia_clubs
            .iter()
            .filter(|club| is_heritage_name(esperia_blueprint, &club.name))
            .count();
        assert!(
            esperia_heritage * 100 >= esperia_clubs.len() * 15,
            "Esperia only has {esperia_heritage} cultural/landmark names"
        );
        let esperia_named = esperia_clubs
            .iter()
            .filter(|club| {
                ["Real ", "Atlético ", "Sporting ", "Deportivo ", "Unión "]
                    .iter()
                    .any(|prefix| club.name.starts_with(prefix))
            })
            .count();
        let esperia_abbreviated = esperia_clubs
            .iter()
            .filter(|club| {
                ["CD ", "UD ", "RC "]
                    .iter()
                    .any(|prefix| club.name.starts_with(prefix))
                    || club.name.ends_with(" CF")
            })
            .count();
        assert!(
            esperia_named >= 12,
            "Esperia only has {esperia_named} classic named patterns"
        );
        assert!(
            esperia_abbreviated <= 8,
            "Esperia has {esperia_abbreviated} abbreviation-led names"
        );
        assert!(
            (esperia_named + esperia_abbreviated) * 100 >= esperia_clubs.len() * 45,
            "Esperia only has {} classic pattern clubs",
            esperia_named + esperia_abbreviated
        );
        let esperia_shared = shared_town_stem_count(&world, esperia_blueprint, esperia.id);
        assert!(
            (2..=4).contains(&esperia_shared),
            "Esperia has {esperia_shared} shared town stems"
        );

        let frostmark = world
            .nations
            .iter()
            .find(|nation| nation.code == "NOR")
            .expect("Frostmark");
        let frostmark_blueprint =
            blueprint_for_nation(&world, frostmark.id).expect("Frostmark blueprint");
        let frostmark_clubs = nation_clubs(&world, frostmark.id);
        assert_eq!(frostmark_clubs.len(), 40);
        let frostmark_standalone = frostmark_clubs
            .iter()
            .filter(|club| {
                frostmark_blueprint.districts.contains(&club.name.as_str())
                    || is_heritage_name(frostmark_blueprint, &club.name)
            })
            .count();
        assert!(
            frostmark_standalone * 100 >= frostmark_clubs.len() * 35,
            "Frostmark only has {frostmark_standalone} standalone names"
        );
        let frostmark_forms = frostmark_clubs
            .iter()
            .filter(|club| is_swedish_club_form(&club.name))
            .count();
        assert!(
            frostmark_forms * 100 >= frostmark_clubs.len() * 60,
            "Frostmark only has {frostmark_forms} Swedish club-form names"
        );
        let frostmark_shared = shared_town_stem_count(&world, frostmark_blueprint, frostmark.id);
        assert!(
            (2..=4).contains(&frostmark_shared),
            "Frostmark has {frostmark_shared} shared town stems"
        );
    }

    #[test]
    fn short_names_follow_meaningful_club_words_and_resolve_collisions() {
        let mut used = HashSet::new();
        assert_eq!(make_short_name("Real Almar", "Real", &mut used), "ALM");
        let shared_second = make_short_name("Atlético Almar", "Atlético", &mut used);
        assert_eq!(shared_second.len(), 3);
        assert_ne!(shared_second, "ALM");
        assert_eq!(make_short_name("IFK Solvik", "IFK", &mut used), "SOL");
        assert_eq!(
            make_short_name("Old Foundry", "Old Foundry", &mut used),
            "FOU"
        );
        assert_eq!(
            make_short_name("Barrowfield United", "United", &mut used),
            "BAR"
        );
        let rovers = make_short_name("Barrowfield Rovers", "Rovers", &mut used);
        assert_eq!(rovers.len(), 3);
        assert_ne!(rovers, "BAR");
        assert_eq!(
            used.len(),
            6,
            "short codes must stay unique after collision handling"
        );
    }

    #[test]
    fn club_name_invariants_hold_across_seeds() {
        for seed in [0, 1, 7, 42, 99, 2_026] {
            let world = generate_world(&WorldGenConfig {
                seed,
                ..WorldGenConfig::default()
            });
            let names: HashSet<&str> = world.clubs.iter().map(|club| club.name.as_str()).collect();
            assert_eq!(
                names.len(),
                world.clubs.len(),
                "seed {seed} duplicate names"
            );
            for league in &world.leagues {
                let codes: HashSet<&str> = world
                    .clubs_in_league(league.id)
                    .map(|club| club.short_name.as_str())
                    .collect();
                assert_eq!(
                    codes.len(),
                    CLUBS_PER_DIVISION,
                    "seed {seed} duplicate short codes in {}",
                    league.name
                );
            }
            for club in &world.clubs {
                assert!(!club.name.ends_with(" FC"));
                assert!(!club.stadium.name.contains(" Park Park"));
                assert!(!club.stadium.name.contains(" Palace Stadium"));
            }
            for nation in &world.nations {
                let blueprint =
                    blueprint_for_nation(&world, nation.id).expect("generated nation blueprint");
                let shared = shared_town_stem_count(&world, blueprint, nation.id);
                assert!(
                    (2..=4).contains(&shared),
                    "seed {seed} {} has {shared} shared town stems",
                    nation.name
                );
            }
        }
    }

    #[test]
    fn seed_42_world_is_deterministic() {
        let config = WorldGenConfig {
            seed: 42,
            ..WorldGenConfig::default()
        };
        assert_eq!(generate_world(&config), generate_world(&config));
    }

    #[test]
    fn prints_generated_club_tables_for_seed_42() {
        let world = generate_world(&WorldGenConfig {
            seed: 42,
            ..WorldGenConfig::default()
        });
        println!("\nGenerated club tables (seed 42)");
        for nation in &world.nations {
            println!("\n{}", nation.name);
            for league in world
                .leagues
                .iter()
                .filter(|league| league.nation_id == nation.id)
            {
                println!("  {} (Tier {})", league.name, league.tier);
                let mut clubs: Vec<&Club> = world.clubs_in_league(league.id).collect();
                clubs.sort_by(|first, second| {
                    second
                        .reputation
                        .cmp(&first.reputation)
                        .then_with(|| first.name.cmp(&second.name))
                });
                for (index, club) in clubs.iter().enumerate() {
                    println!(
                        "    {:>2}. {:<24} {:<3}  {}",
                        index + 1,
                        club.name,
                        club.short_name,
                        club.stadium.name
                    );
                }
            }
        }
    }

    #[test]
    fn every_club_has_a_full_squad_and_unique_numbers() {
        let world = world();
        for club in &world.clubs {
            let squad: Vec<_> = world.senior_players_of_club(club.id).collect();
            assert_eq!(squad.len(), PLAYERS_PER_CLUB);

            let numbers: HashSet<u8> = squad
                .iter()
                .filter_map(|player| player.squad_number)
                .collect();
            assert_eq!(numbers.len(), PLAYERS_PER_CLUB);

            let goalkeepers = squad
                .iter()
                .filter(|player| player.position == Position::Goalkeeper)
                .count();
            assert_eq!(goalkeepers, 3);
        }
    }

    #[test]
    fn staff_names_are_localized_unique_and_diverse() {
        let world = world();
        let mut all_names = HashSet::new();
        for member in &world.staff {
            assert!(
                all_names.insert(member.name.clone()),
                "duplicate staff name: {}",
                member.name
            );
            let blueprint = blueprint_for_nation(&world, member.nationality_id)
                .expect("generated nation has a name blueprint");
            let first = member
                .name
                .split_whitespace()
                .next()
                .expect("staff has a first name");
            assert!(
                blueprint.first_names.contains(&first),
                "{} is not in the {} first-name pool",
                member.name,
                blueprint.name
            );
        }

        for club in &world.clubs {
            let staff: Vec<&Staff> = world.staff_of_club(club.id).collect();
            let backroom = staff
                .iter()
                .filter(|member| member.role != StaffRole::Scout)
                .count();
            let scouts = staff
                .iter()
                .filter(|member| member.role == StaffRole::Scout)
                .count();
            assert_eq!(backroom, StaffRole::BACKROOM_ROLES.len());
            assert!(
                (1..=2).contains(&scouts),
                "{} has {scouts} scouts",
                club.name
            );
            let surnames: HashSet<&str> = staff
                .iter()
                .filter_map(|member| member.name.split_whitespace().last())
                .collect();
            assert!(
                surnames.len() >= 2,
                "{} staff share a surname: {:?}",
                club.name,
                staff.iter().map(|member| &member.name).collect::<Vec<_>>()
            );
        }

        let free_agents: Vec<&Staff> = world
            .staff
            .iter()
            .filter(|member| member.club_id.is_none())
            .collect();
        assert!(free_agents.len() >= 24);
        let surnames: HashSet<&str> = free_agents
            .iter()
            .filter_map(|member| member.name.split_whitespace().last())
            .collect();
        assert!(
            surnames.len() >= 10,
            "free-agent surname pool is too narrow: {surnames:?}"
        );
    }

    #[test]
    fn youth_intake_ages_abilities_and_names_are_sane() {
        let mut world = world();
        let mut rng = SplitMix64::new(99);
        let ids = generate_youth_intake(&mut world, &mut rng, 2026, 24, &HashMap::new());
        assert_eq!(ids.len(), 24);
        for id in ids {
            let player = world.player(id).expect("generated youth");
            assert!((16..=18).contains(&player.age));
            assert!(
                (60..=135).contains(&player.hidden.current_ability),
                "{} CA {} age {} pos {}",
                player.name,
                player.hidden.current_ability,
                player.age,
                player.position.code()
            );
            assert!(player.hidden.potential >= player.hidden.current_ability);
            assert!(player.hidden.potential >= 96);
            assert!(
                player.name.split_whitespace().last().is_none_or(|token| {
                    !token.chars().all(|character| character.is_ascii_digit())
                }),
                "numeric regen name: {}",
                player.name
            );
        }
    }

    fn name_tokens_are_regionalized(name: &str, blueprint: &NationBlueprint) -> bool {
        let tokens: Vec<&str> = name
            .split(|character: char| character.is_whitespace() || character == '-')
            .filter(|token| !token.is_empty())
            .filter(|token| !matches!(*token, "Jr." | "II" | "III" | "IV" | "V"))
            .collect();
        let Some((first, rest)) = tokens.split_first() else {
            return false;
        };
        if !blueprint.first_names.contains(first) {
            return false;
        }
        rest.iter().all(|token| {
            blueprint.last_names.contains(token) || blueprint.first_names.contains(token)
        }) && rest
            .iter()
            .any(|token| blueprint.last_names.contains(token))
    }

    #[test]
    fn player_and_staff_names_are_regionalized_without_middle_initials() {
        let world = generate_world_with_free_agents(&WorldGenConfig::default(), 7_400);
        for player in &world.players {
            let blueprint =
                blueprint_for_nation(&world, player.nation_id).expect("generated nation blueprint");
            assert!(
                name_tokens_are_regionalized(&player.name, blueprint),
                "{} name {} does not match {} pools",
                blueprint.name,
                player.name,
                blueprint.name
            );
            assert!(
                !player.name.contains('.') || player.name.ends_with("Jr."),
                "middle initial leaked into player name: {}",
                player.name
            );
        }
        for member in &world.staff {
            let blueprint = blueprint_for_nation(&world, member.nationality_id)
                .expect("generated nation blueprint");
            assert!(
                name_tokens_are_regionalized(&member.name, blueprint),
                "staff name {} does not match {} pools",
                member.name,
                blueprint.name
            );
            assert!(
                !member.name.contains('.') || member.name.ends_with("Jr."),
                "middle initial leaked into staff name: {}",
                member.name
            );
        }
    }

    #[test]
    fn deep_name_pools_do_not_use_numeric_suffixes() {
        let world = generate_world_with_free_agents(&WorldGenConfig::default(), 7_400);
        let mut club_names: HashMap<ClubId, HashSet<String>> = HashMap::new();
        for player in &world.players {
            assert!(
                player.name.split_whitespace().last().is_none_or(|token| {
                    !token.chars().all(|character| character.is_ascii_digit())
                }),
                "numeric name: {}",
                player.name
            );
            assert!(!player.name.trim().is_empty());
            // Names may repeat across the wider world; a squad must stay clean.
            if let Some(club_id) = player.club_id {
                assert!(
                    club_names
                        .entry(club_id)
                        .or_default()
                        .insert(player.name.clone()),
                    "duplicate squad name at club {club_id}: {}",
                    player.name
                );
            }
        }
    }

    #[test]
    fn expanded_name_pools_keep_double_barrel_rate_low_and_squads_unique() {
        let mut rng = SplitMix64::new(0x5EED_CAFE);
        for blueprint in &NATION_BLUEPRINTS {
            let mut total = 0usize;
            let mut double_barrelled = 0usize;
            for club in 0..40 {
                let mut used = HashSet::new();
                for _ in 0..25 {
                    let name = generate_name(blueprint, &mut used, &mut rng);
                    let tokens: Vec<&str> = name
                        .split_whitespace()
                        .filter(|token| !matches!(*token, "Jr." | "II" | "III" | "IV" | "V"))
                        .collect();
                    let is_double = name.contains('-') || tokens.len() > 2;
                    if is_double {
                        double_barrelled += 1;
                    }
                    total += 1;
                }
                assert_eq!(
                    used.len(),
                    25,
                    "{} club {club} produced a duplicate full name",
                    blueprint.name
                );
            }
            if matches!(blueprint.code, "ALB" | "NOR") {
                let rate = double_barrelled as f64 / total as f64;
                assert!(
                    rate < 0.06,
                    "{} double-barrelled rate was {rate:.3}",
                    blueprint.name
                );
            }
        }
    }

    #[test]
    fn generated_world_uses_only_fictional_names() {
        let world = generate_world(&WorldGenConfig {
            seed: 42,
            ..WorldGenConfig::default()
        });
        let banned = [
            "Norrland",
            "Superettan",
            "Primera División",
            "Segunda División",
            "Djurgarden",
            "Hammarby",
            "Elfsborg",
            "Mjallby",
            "Hacken",
            "Sirius",
            "Bromma",
            "Kungsholmen",
            "Sundbyberg",
            "Sodermalm",
            "Vasastan",
            "Ostermalm",
            "Solna",
            "Nacka",
            "Taby",
            "Enskede",
            "Farsta",
            "Aspudden",
            "Bagarmossen",
        ];
        let display_names = world
            .nations
            .iter()
            .map(|nation| nation.name.as_str())
            .chain(world.leagues.iter().map(|league| league.name.as_str()))
            .chain(world.clubs.iter().map(|club| club.name.as_str()))
            .chain(world.clubs.iter().map(|club| club.stadium.name.as_str()));
        for name in display_names {
            for banned_name in banned {
                assert!(
                    !name.contains(banned_name),
                    "generated name {name} contains real-world name {banned_name}"
                );
            }
        }
    }

    #[test]
    fn contracts_and_wages_are_plausible() {
        let world = world();
        for player in world.players_of_club(world.clubs[0].id) {
            assert!(player.wage > 0);
            assert!(player.contract_expires.year() > world.season_start_year);
            assert!(player.attributes.first_invalid().is_none());
            assert!(player.hidden.first_invalid().is_none());
        }
    }
}
