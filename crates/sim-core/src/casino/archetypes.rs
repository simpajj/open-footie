//! Starter archetypes for a Casino run.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::attributes::{Attributes, Position};
use crate::rng::SplitMix64;
use crate::PlayerId;

use super::challenges::ChallengeId;
use super::perks::PerkId;
use super::run::CasinoPlayer;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StarterArchetype {
    PaceMerchants,
    SetPieceBruisers,
    HighRollers,
    ChaosCult,
    WonderkidFactory,
}

impl StarterArchetype {
    pub const ALL: [Self; 5] = [
        Self::PaceMerchants,
        Self::SetPieceBruisers,
        Self::HighRollers,
        Self::ChaosCult,
        Self::WonderkidFactory,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::PaceMerchants => "pace_merchants",
            Self::SetPieceBruisers => "set_piece_bruisers",
            Self::HighRollers => "high_rollers",
            Self::ChaosCult => "chaos_cult",
            Self::WonderkidFactory => "wonderkid_factory",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|arch| arch.code() == code)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::PaceMerchants => "Pace Merchants",
            Self::SetPieceBruisers => "Set-Piece Bruisers",
            Self::HighRollers => "High-Rollers",
            Self::ChaosCult => "Chaos Cult",
            Self::WonderkidFactory => "Wonderkid Factory",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ArchetypeDef {
    pub id: StarterArchetype,
    pub name: &'static str,
    pub icon: &'static str,
    pub tagline: &'static str,
    pub description: &'static str,
    pub starting_chips: u32,
    pub starter_perk: PerkId,
    pub unlock_challenge: Option<ChallengeId>,
    pub primary_color: &'static str,
    pub secondary_color: &'static str,
}

const ARCHETYPE_DEFS: [ArchetypeDef; 5] = [
    ArchetypeDef {
        id: StarterArchetype::PaceMerchants,
        name: "Pace Merchants",
        icon: "⚡",
        tagline: "Blink and you miss them.",
        description: "Electric wide players and a head start on Rocket Boots. Built for counters and chaos.",
        starting_chips: 250,
        starter_perk: PerkId::RocketBoots,
        unlock_challenge: None,
        primary_color: "#22d3ee",
        secondary_color: "#0e7490",
    },
    ArchetypeDef {
        id: StarterArchetype::SetPieceBruisers,
        name: "Set-Piece Bruisers",
        icon: "🏰",
        tagline: "Corners are penalties.",
        description: "A squad of tall, nasty set-piece monsters starting with Towering Presence.",
        starting_chips: 200,
        starter_perk: PerkId::ToweringPresence,
        unlock_challenge: None,
        primary_color: "#f97316",
        secondary_color: "#7c2d12",
    },
    ArchetypeDef {
        id: StarterArchetype::HighRollers,
        name: "High-Rollers",
        icon: "🎩",
        tagline: "The house always wins.",
        description: "Flair players, a fat Chip stack, and the 12th Man roaring them on.",
        starting_chips: 450,
        starter_perk: PerkId::TwelfthMan,
        unlock_challenge: None,
        primary_color: "#eab308",
        secondary_color: "#713f12",
    },
    ArchetypeDef {
        id: StarterArchetype::ChaosCult,
        name: "Chaos Cult",
        icon: "🟣",
        tagline: "Fouls, cards, and consequences.",
        description: "Unlocked by beating the Match 5 Boss. Aggressive bruisers start with Ankle Breaker.",
        starting_chips: 150,
        starter_perk: PerkId::AnkleBreaker,
        unlock_challenge: Some(ChallengeId::BossSlayer),
        primary_color: "#a855f7",
        secondary_color: "#3b0764",
    },
    ArchetypeDef {
        id: StarterArchetype::WonderkidFactory,
        name: "Wonderkid Factory",
        icon: "🌱",
        tagline: "The future is now.",
        description: "Unlocked by beating the Match 15 Boss. A full U21 squad that scales hard with Youth Surge.",
        starting_chips: 300,
        starter_perk: PerkId::YouthSurge,
        unlock_challenge: Some(ChallengeId::CasinoChampion),
        primary_color: "#10b981",
        secondary_color: "#064e3b",
    },
];

pub fn archetype_def(archetype: StarterArchetype) -> &'static ArchetypeDef {
    ARCHETYPE_DEFS
        .iter()
        .find(|def| def.id == archetype)
        .expect("every StarterArchetype has a definition")
}

pub fn default_archetypes() -> [StarterArchetype; 3] {
    [
        StarterArchetype::PaceMerchants,
        StarterArchetype::SetPieceBruisers,
        StarterArchetype::HighRollers,
    ]
}

pub fn archetype_unlocked(archetype: StarterArchetype, completed: &BTreeSet<ChallengeId>) -> bool {
    match archetype_def(archetype).unlock_challenge {
        Some(challenge) => completed.contains(&challenge),
        None => true,
    }
}

const FIRST_NAMES: [&str; 24] = [
    "Bobby", "Dex", "Nico", "Rafa", "Kai", "Milo", "Ziggy", "Cass", "Juno", "Rex", "Ari", "Finn",
    "Sol", "Enzo", "Tobi", "Vito", "Luca", "Remy", "Iker", "Yuki", "Obi", "Dara", "Nils", "Tade",
];

const LAST_NAMES: [&str; 24] = [
    "Voltage",
    "Quickstep",
    "Brick",
    "Sledge",
    "Cannon",
    "Vance",
    "Cipher",
    "Blitz",
    "Maverick",
    "Sonic",
    "Fang",
    "Storm",
    "Sable",
    "Knight",
    "Rogue",
    "Jinx",
    "Frost",
    "Titan",
    "Lucky",
    "Nova",
    "Ace",
    "Riot",
    "Flare",
    "Prime",
];

const SQUAD_POSITIONS: [Position; 18] = [
    Position::Goalkeeper,
    Position::Goalkeeper,
    Position::CentreBack,
    Position::CentreBack,
    Position::CentreBack,
    Position::LeftBack,
    Position::RightBack,
    Position::CentreBack,
    Position::DefensiveMidfielder,
    Position::DefensiveMidfielder,
    Position::CentreMidfielder,
    Position::CentreMidfielder,
    Position::AttackingMidfielder,
    Position::AttackingMidfielder,
    Position::Striker,
    Position::Striker,
    Position::LeftWing,
    Position::RightWing,
];

pub fn generate_starter_squad(archetype: StarterArchetype, seed: u64) -> Vec<CasinoPlayer> {
    let mut rng = SplitMix64::new(seed ^ (archetype.code().len() as u64 * 0x9E37_79B9));
    let base_rating = match archetype {
        StarterArchetype::PaceMerchants => 11.2,
        StarterArchetype::SetPieceBruisers => 11.4,
        StarterArchetype::HighRollers => 11.5,
        StarterArchetype::ChaosCult => 11.1,
        StarterArchetype::WonderkidFactory => 10.2,
    };
    let u21_indices = [2usize, 9, 15];
    let mut players = Vec::with_capacity(18);
    for (index, position) in SQUAD_POSITIONS.into_iter().enumerate() {
        let id: PlayerId = index as PlayerId + 1;
        let age = if archetype == StarterArchetype::WonderkidFactory {
            17 + rng.range_u8(0, 4)
        } else if u21_indices.contains(&index) {
            18 + rng.range_u8(0, 3)
        } else {
            22 + rng.range_u8(0, 10)
        };
        let jitter = rng.next_f32() * 2.4 - 1.2;
        let rating = (base_rating + jitter).clamp(5.0, 19.0);
        let mut attributes = role_attributes(position, rating, &mut rng);
        apply_archetype_bonus(archetype, &mut attributes);
        let first = FIRST_NAMES[(index * 7 + rng.range_usize(0, 23)) % FIRST_NAMES.len()];
        let last = LAST_NAMES[(index * 5 + rng.range_usize(0, 23)) % LAST_NAMES.len()];
        players.push(CasinoPlayer {
            id,
            name: format!("{first} {last}"),
            position,
            attributes,
            age,
            stamina: 100.0,
            max_stamina: 100.0,
            mutation_label: None,
        });
    }
    players
}

fn role_attributes(position: Position, rating: f32, rng: &mut SplitMix64) -> Attributes {
    let mut vals = [0i32; 15];
    for value in &mut vals {
        let jitter = rng.range_i32(-2, 2);
        *value = (rating.round() as i32 + jitter).clamp(1, 20);
    }
    // Order: Fin, Pas, Dri, Tac, Mar, Cro, Gk, Dec, Vis, Com, Wor, Lea, Pac, Sta, Str
    let bumps: [(usize, i32); 8] = match position {
        Position::Goalkeeper => [
            (6, 5),
            (9, 2),
            (7, 1),
            (0, -5),
            (3, -4),
            (2, -4),
            (5, -3),
            (12, -1),
        ],
        Position::CentreBack => [
            (3, 3),
            (4, 3),
            (14, 3),
            (0, -4),
            (2, -3),
            (5, -2),
            (12, -1),
            (6, -8),
        ],
        Position::LeftBack | Position::RightBack => [
            (12, 2),
            (3, 2),
            (5, 2),
            (4, 1),
            (0, -3),
            (6, -8),
            (11, 0),
            (9, 0),
        ],
        Position::DefensiveMidfielder => [
            (3, 2),
            (1, 2),
            (4, 1),
            (14, 1),
            (0, -3),
            (6, -8),
            (2, 0),
            (12, 0),
        ],
        Position::CentreMidfielder => [
            (1, 3),
            (8, 2),
            (13, 2),
            (3, 1),
            (0, -2),
            (6, -8),
            (4, 0),
            (12, 0),
        ],
        Position::AttackingMidfielder => [
            (1, 2),
            (8, 2),
            (2, 2),
            (0, 1),
            (3, -2),
            (6, -8),
            (4, 0),
            (12, 0),
        ],
        Position::LeftWing | Position::RightWing => [
            (12, 3),
            (2, 3),
            (5, 2),
            (0, 1),
            (3, -3),
            (6, -8),
            (4, 0),
            (14, 0),
        ],
        Position::Striker => [
            (0, 4),
            (12, 2),
            (9, 2),
            (14, 1),
            (3, -4),
            (1, -2),
            (6, -8),
            (4, 0),
        ],
    };
    for (idx, delta) in bumps {
        vals[idx] = (vals[idx] + delta).clamp(1, 20);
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

fn apply_archetype_bonus(archetype: StarterArchetype, attributes: &mut Attributes) {
    let adjust = |value: &mut u8, delta: i32| {
        *value = (i32::from(*value) + delta).clamp(1, 20) as u8;
    };
    match archetype {
        StarterArchetype::PaceMerchants => {
            adjust(&mut attributes.pace, 3);
            adjust(&mut attributes.stamina, 1);
            adjust(&mut attributes.dribbling, 1);
        }
        StarterArchetype::SetPieceBruisers => {
            adjust(&mut attributes.strength, 3);
            adjust(&mut attributes.crossing, 1);
            adjust(&mut attributes.tackling, 1);
            adjust(&mut attributes.pace, -1);
        }
        StarterArchetype::HighRollers => {
            adjust(&mut attributes.finishing, 2);
            adjust(&mut attributes.passing, 1);
            adjust(&mut attributes.composure, 2);
            adjust(&mut attributes.tackling, -1);
        }
        StarterArchetype::ChaosCult => {
            adjust(&mut attributes.tackling, 2);
            adjust(&mut attributes.strength, 2);
            adjust(&mut attributes.pace, 1);
            adjust(&mut attributes.composure, -1);
        }
        StarterArchetype::WonderkidFactory => {
            adjust(&mut attributes.pace, 2);
            adjust(&mut attributes.dribbling, 2);
            adjust(&mut attributes.passing, 1);
            adjust(&mut attributes.vision, 1);
        }
    }
}
