//! Deterministic Casino opponents and telegraphed boss fixtures.

use serde::{Deserialize, Serialize};

use crate::attributes::{Attributes, Position};
use crate::match_engine::{
    Formation, Marking, MatchPlayer, MatchTeam, Mentality, PassingStyle, Pressing, Tactics,
};
use crate::rng::SplitMix64;
use crate::{ClubId, PlayerId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BossKind {
    BrickWall,
    SpeedDemons,
    Galacticos,
    Endless { tier: u32 },
}

impl BossKind {
    pub fn display_name(self) -> String {
        match self {
            Self::BrickWall => "The Brick Wall".to_string(),
            Self::SpeedDemons => "The Speed Demons".to_string(),
            Self::Galacticos => "The Galacticos".to_string(),
            Self::Endless { tier } => format!("Endless Mutant #{tier}"),
        }
    }

    pub fn gimmick(self) -> String {
        match self {
            Self::BrickWall => {
                "25-rated GK · 5-at-the-back · Low Block. Bring a sledgehammer.".to_string()
            }
            Self::SpeedDemons => {
                "20 Pace across the XI · Direct counters. Blink and they are gone.".to_string()
            }
            Self::Galacticos => {
                "18+ attributes everywhere · starts 1-0 up · fades late. Good luck."
                    .to_string()
            }
            Self::Endless { tier } => match tier % 3 {
                0 => format!(
                    "Escalating mutants: 17+ attributes everywhere and a 1-0 head start (Tier {tier})."
                ),
                1 => format!(
                    "Escalating mutants: 20 Pace across the XI and lightning counters (Tier {tier})."
                ),
                _ => format!(
                    "Escalating mutants: fortress keeper and a deep low block (Tier {tier})."
                ),
            },
        }
    }
}

/// Everything the pre-match screen, live engine, and finish logic need about
/// the opposition.
#[derive(Debug, Clone)]
pub struct OpponentSetup {
    pub name: String,
    pub short_name: String,
    pub boss_kind: Option<BossKind>,
    pub boss_title: Option<String>,
    pub boss_gimmick: Option<String>,
    pub start_goal_advantage: u8,
    pub keeper_boost: f32,
    pub counter_bonus: f32,
    pub rating: f32,
    pub team: MatchTeam,
}

const BOSS_NAMES: [&str; 12] = [
    "The Brick Wall",
    "The Speed Demons",
    "The Galacticos",
    "The Iron Curtain",
    "The Blur",
    "The Titans",
    "The Sledgehammer",
    "The Flash",
    "The Emperor",
    "The Fortress",
    "The Bolts",
    "The Overlords",
];

const OPPONENT_NAMES: [&str; 16] = [
    "Harbour Hoodlums",
    "Steel City Strikers",
    "Redline Rovers",
    "Backstreet Ballers",
    "Thunder Alley",
    "Ironworks United",
    "Neon Nomads",
    "Cobblestone Kings",
    "Dockside Dynamo",
    "Furnace Athletic",
    "Velvet Vandals",
    "Scrapyard Sporting",
    "Midnight Mercenaries",
    "Brass Bell Rangers",
    "Rooftop Raiders",
    "Wildcard Wanderers",
];

const FIRST_NAMES: [&str; 20] = [
    "Bruno", "Dante", "Enzo", "Felix", "Gino", "Hugo", "Ivan", "Jax", "Kobe", "Leo", "Marco",
    "Nico", "Otto", "Paco", "Quinn", "Rico", "Sergio", "Timo", "Udo", "Vinnie",
];

const LAST_NAMES: [&str; 20] = [
    "Stone",
    "Blaze",
    "Steel",
    "Flash",
    "Vortex",
    "Bulldozer",
    "Quicksilver",
    "Anvil",
    "Comet",
    "Mallet",
    "Razor",
    "Thunder",
    "Piston",
    "Bullet",
    "Crusher",
    "Sprint",
    "Tower",
    "Meteor",
    "Bandit",
    "Cannon",
];

pub fn build_opponent(seed: u64, match_number: u32) -> OpponentSetup {
    build_opponent_with_bonus(seed, match_number, 0.0)
}

pub fn build_opponent_with_bonus(seed: u64, match_number: u32, rating_bonus: f32) -> OpponentSetup {
    let mut rng = SplitMix64::new(
        seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ u64::from(match_number).wrapping_mul(0xBF58_476D_1CE4_E5B9),
    );
    let boss_kind = if match_number >= 5 && match_number % 5 == 0 {
        Some(match match_number {
            5 => BossKind::BrickWall,
            10 => BossKind::SpeedDemons,
            15 => BossKind::Galacticos,
            other => BossKind::Endless {
                tier: other / 5 - 2,
            },
        })
    } else {
        None
    };

    let mut formation = match match_number % 4 {
        0 => Formation::FourTwoThreeOne,
        1 => Formation::FourFourTwo,
        2 => Formation::FourThreeThree,
        _ => Formation::ThreeFiveTwo,
    };
    let mut tactics = match match_number % 3 {
        0 => Tactics::new(
            formation,
            Mentality::Attacking,
            PassingStyle::Direct,
            Pressing::High,
        ),
        1 => Tactics::new(
            formation,
            Mentality::Balanced,
            PassingStyle::Mixed,
            Pressing::Normal,
        ),
        _ => Tactics::new(
            formation,
            Mentality::Defensive,
            PassingStyle::Mixed,
            Pressing::Low,
        ),
    };

    let mut name = OPPONENT_NAMES[rng.range_usize(0, OPPONENT_NAMES.len() - 1)].to_string();
    let mut short_name = short_name_for(&name);
    let mut boss_title = None;
    let mut boss_gimmick = None;
    let mut start_goal_advantage = 0u8;
    let mut keeper_boost = 0.0f32;
    let mut counter_bonus = 0.0f32;
    let mut pace_override: Option<u8> = None;
    let mut min_all_attr: Option<u8> = None;
    let mut gk_all_20 = false;

    let normal_rating = if match_number <= 15 {
        8.5 + 0.34 * (match_number.saturating_sub(1) as f32)
    } else {
        13.26 + 0.45 * (match_number.saturating_sub(15) as f32)
    };
    let mut rating = normal_rating.min(19.5);

    if let Some(kind) = boss_kind {
        let title = kind.display_name();
        boss_gimmick = Some(kind.gimmick());
        match kind {
            BossKind::BrickWall => {
                formation = Formation::ThreeFiveTwo;
                tactics = Tactics::with_marking(
                    formation,
                    Mentality::Defensive,
                    PassingStyle::Mixed,
                    Pressing::Low,
                    Marking::Zonal,
                );
                rating = 11.2;
                keeper_boost = 0.25;
                gk_all_20 = true;
            }
            BossKind::SpeedDemons => {
                formation = Formation::FourThreeThree;
                tactics = Tactics::with_marking(
                    formation,
                    Mentality::Balanced,
                    PassingStyle::Direct,
                    Pressing::High,
                    Marking::ManMarking,
                );
                rating = 12.6;
                pace_override = Some(20);
                counter_bonus = 0.12;
            }
            BossKind::Galacticos => {
                formation = Formation::FourTwoThreeOne;
                tactics = Tactics::with_marking(
                    formation,
                    Mentality::Overload,
                    PassingStyle::Direct,
                    Pressing::High,
                    Marking::ManMarking,
                );
                rating = 14.0;
                min_all_attr = Some(18);
                start_goal_advantage = 1;
            }
            BossKind::Endless { tier } => {
                rating = (normal_rating + 1.8 + tier as f32 * 0.35).min(20.0);
                match tier % 3 {
                    1 => {
                        formation = Formation::FourThreeThree;
                        tactics = Tactics::with_marking(
                            formation,
                            Mentality::Balanced,
                            PassingStyle::Direct,
                            Pressing::High,
                            Marking::ManMarking,
                        );
                        pace_override = Some(20);
                        counter_bonus = 0.18 + tier as f32 * 0.01;
                    }
                    2 => {
                        formation = Formation::ThreeFiveTwo;
                        tactics = Tactics::with_marking(
                            formation,
                            Mentality::Defensive,
                            PassingStyle::Mixed,
                            Pressing::Low,
                            Marking::Zonal,
                        );
                        keeper_boost = 0.40 + tier as f32 * 0.02;
                        gk_all_20 = true;
                    }
                    _ => {
                        formation = Formation::FourTwoThreeOne;
                        tactics = Tactics::with_marking(
                            formation,
                            Mentality::Overload,
                            PassingStyle::Mixed,
                            Pressing::High,
                            Marking::ManMarking,
                        );
                        min_all_attr = Some(17u8.saturating_add((tier / 3).min(3) as u8));
                        start_goal_advantage = 1;
                    }
                }
            }
        }
        name = if match_number > 15 {
            BOSS_NAMES
                [(match_number as usize / 5 - 1 + (rng.range_usize(0, 3) * 4)) % BOSS_NAMES.len()]
            .to_string()
        } else {
            title.clone()
        };
        short_name = if match_number > 15 {
            format!("M{}", match_number)
        } else {
            title
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(3)
                .collect::<String>()
                .to_uppercase()
        };
        boss_title = Some(title);
    }

    if rating_bonus != 0.0 {
        rating = (rating + rating_bonus).min(20.0);
    }

    let starters: Vec<Position> = formation.slots().iter().map(|slot| slot.position).collect();
    let bench_positions = [
        Position::Goalkeeper,
        Position::CentreBack,
        Position::CentreMidfielder,
        Position::LeftWing,
        Position::Striker,
    ];
    let club_id: ClubId = 2;
    let id_base = 100_000u32
        .saturating_add(match_number.saturating_mul(1_000))
        .saturating_mul(3);
    let mut players = Vec::with_capacity(16);
    let mut starter_ids = Vec::with_capacity(11);
    for (index, position) in starters
        .iter()
        .copied()
        .chain(bench_positions.into_iter())
        .enumerate()
    {
        let id: PlayerId = id_base + index as PlayerId;
        let mut attributes =
            opponent_attributes(position, rating, &mut rng, pace_override, min_all_attr);
        if gk_all_20 && position == Position::Goalkeeper {
            attributes.goalkeeping = 20;
            attributes.decisions = 20;
            attributes.composure = 20;
            attributes.leadership = 20;
        }
        let first = FIRST_NAMES[rng.range_usize(0, FIRST_NAMES.len() - 1)];
        let last = LAST_NAMES[rng.range_usize(0, LAST_NAMES.len() - 1)];
        players.push(MatchPlayer {
            id,
            name: format!("{first} {last}"),
            position,
            secondary_positions: Vec::new(),
            attributes,
            form: 10,
            morale: 14,
            // The Galacticos arrive with 18+ attributes everywhere, but their
            // egos and conditioning leave them vulnerable late on.
            fitness: if boss_kind == Some(BossKind::Galacticos) {
                84
            } else {
                100
            },
            injury_proneness: 10,
            traits: Vec::new(),
        });
        if index < 11 {
            starter_ids.push(id);
        }
    }
    let team = MatchTeam::new(club_id, name.clone(), tactics, players, starter_ids)
        .expect("generated opponent always has a valid XI");

    OpponentSetup {
        name,
        short_name,
        boss_kind,
        boss_title,
        boss_gimmick,
        start_goal_advantage,
        keeper_boost,
        counter_bonus,
        rating,
        team,
    }
}

fn short_name_for(name: &str) -> String {
    let letters: String = name
        .split_whitespace()
        .filter_map(|word| word.chars().next())
        .take(3)
        .collect();
    if letters.len() >= 2 {
        letters.to_uppercase()
    } else {
        name.chars().take(3).collect::<String>().to_uppercase()
    }
}

fn opponent_attributes(
    position: Position,
    rating: f32,
    rng: &mut SplitMix64,
    pace_override: Option<u8>,
    min_all_attr: Option<u8>,
) -> Attributes {
    let base = (rating.round() as i32).clamp(1, 20);
    let jitter = |rng: &mut SplitMix64| rng.range_i32(-1, 1);
    let mut vals = [base; 15];
    for value in &mut vals {
        *value = (base + jitter(rng)).clamp(1, 20);
    }
    let bumps: [(usize, i32); 7] = match position {
        Position::Goalkeeper => [(6, 4), (9, 1), (0, -5), (3, -4), (2, -4), (5, -3), (14, -1)],
        Position::CentreBack => [(3, 2), (4, 2), (14, 2), (0, -4), (2, -3), (6, -8), (5, -1)],
        Position::LeftBack | Position::RightBack => {
            [(12, 2), (3, 2), (5, 2), (0, -3), (6, -8), (4, 0), (8, 0)]
        }
        Position::DefensiveMidfielder => {
            [(3, 2), (1, 2), (4, 1), (0, -3), (6, -8), (14, 1), (8, 0)]
        }
        Position::CentreMidfielder => [(1, 2), (8, 2), (13, 1), (3, 1), (0, -2), (6, -8), (4, 0)],
        Position::AttackingMidfielder => {
            [(1, 2), (8, 2), (2, 2), (0, 1), (3, -2), (6, -8), (14, 0)]
        }
        Position::LeftWing | Position::RightWing => {
            [(12, 2), (2, 2), (5, 2), (0, 1), (3, -3), (6, -8), (14, 0)]
        }
        Position::Striker => [(0, 3), (12, 2), (9, 2), (3, -4), (1, -2), (6, -8), (14, 1)],
    };
    for (index, delta) in bumps {
        vals[index] = (vals[index] + delta).clamp(1, 20);
    }
    if let Some(min) = min_all_attr {
        for value in &mut vals {
            *value = (*value).max(i32::from(min)).min(20);
        }
    }
    if let Some(pace) = pace_override {
        vals[12] = i32::from(pace);
    }
    Attributes {
        finishing: vals[0] as u8,
        passing: vals[1] as u8,
        dribbling: vals[2] as u8,
        tackling: vals[3] as u8,
        marking: vals[4] as u8,
        crossing: vals[5] as u8,
        goalkeeping: vals[6] as u8,
        decisions: vals[7] as u8,
        vision: vals[8] as u8,
        composure: vals[9] as u8,
        work_rate: vals[10] as u8,
        leadership: vals[11] as u8,
        pace: vals[12] as u8,
        stamina: vals[13] as u8,
        strength: vals[14] as u8,
    }
}
