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
    TikiTakaArchitects,
    ChaosCult,
    WonderkidFactory,
    TheFortress,
    SixthManSyndicate,
}

impl StarterArchetype {
    pub const ALL: [Self; 8] = [
        Self::PaceMerchants,
        Self::SetPieceBruisers,
        Self::HighRollers,
        Self::TikiTakaArchitects,
        Self::ChaosCult,
        Self::WonderkidFactory,
        Self::TheFortress,
        Self::SixthManSyndicate,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::PaceMerchants => "pace_merchants",
            Self::SetPieceBruisers => "set_piece_bruisers",
            Self::HighRollers => "high_rollers",
            Self::TikiTakaArchitects => "tiki_taka_architects",
            Self::ChaosCult => "chaos_cult",
            Self::WonderkidFactory => "wonderkid_factory",
            Self::TheFortress => "the_fortress",
            Self::SixthManSyndicate => "sixth_man_syndicate",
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
            Self::TikiTakaArchitects => "Tiki-Taka Architects",
            Self::ChaosCult => "Chaos Cult",
            Self::WonderkidFactory => "Wonderkid Factory",
            Self::TheFortress => "The Fortress",
            Self::SixthManSyndicate => "Sixth-Man Syndicate",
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
    pub passive_name: &'static str,
    pub passive_description: &'static str,
    pub starting_chips: u32,
    pub starter_perk: PerkId,
    /// Signature perks are exclusive to their archetype until its Match 15
    /// mastery challenge is completed.
    pub exclusive_signature: bool,
    pub unlock_challenge: Option<ChallengeId>,
    pub primary_color: &'static str,
    pub secondary_color: &'static str,
}

const ARCHETYPE_DEFS: [ArchetypeDef; 8] = [
    ArchetypeDef {
        id: StarterArchetype::PaceMerchants,
        name: "Pace Merchants",
        icon: "⚡",
        tagline: "Blink and you miss them.",
        description: "Electric wide players built for counters and chaos. Every turnover can become a footrace.",
        passive_name: "Counter Surge",
        passive_description: "Counter-attacks gain +25% bonus Combo and +15% shot pace.",
        starting_chips: 250,
        starter_perk: PerkId::RocketBoots,
        exclusive_signature: false,
        unlock_challenge: None,
        primary_color: "#22d3ee",
        secondary_color: "#0e7490",
    },
    ArchetypeDef {
        id: StarterArchetype::SetPieceBruisers,
        name: "Set-Piece Bruisers",
        icon: "🏰",
        tagline: "Corners are penalties.",
        description: "A squad of tall, nasty set-piece monsters who turn every dead ball into a siege.",
        passive_name: "Siege Set-Pieces",
        passive_description: "Corners & free-kicks generate +30% extra xG and set-piece goals pay +100 bonus Chips.",
        starting_chips: 200,
        starter_perk: PerkId::ToweringPresence,
        exclusive_signature: false,
        unlock_challenge: None,
        primary_color: "#f97316",
        secondary_color: "#7c2d12",
    },
    ArchetypeDef {
        id: StarterArchetype::HighRollers,
        name: "High-Rollers",
        icon: "🎩",
        tagline: "The house always wins.",
        description: "Flair players, a fat Chip stack, and a fragile glass wallet. Bigger payouts, fewer second chances.",
        passive_name: "House Edge",
        passive_description: "+1 free Shop Reroll every shop and +20% Chip payouts, but starts with 2 Hearts.",
        starting_chips: 450,
        starter_perk: PerkId::HighRoller,
        exclusive_signature: false,
        unlock_challenge: None,
        primary_color: "#eab308",
        secondary_color: "#713f12",
    },
    ArchetypeDef {
        id: StarterArchetype::TikiTakaArchitects,
        name: "Tiki-Taka Architects",
        icon: "🔄",
        tagline: "Death by a thousand passes.",
        description: "A patient passing machine that builds Combo with every completed pass and never stops running.",
        passive_name: "Passing Metronome",
        passive_description: "Short Passing boosts Combo gain per pass by +35% and reduces stamina drain by 10%.",
        starting_chips: 300,
        starter_perk: PerkId::TikiTakaEngine,
        exclusive_signature: true,
        unlock_challenge: None,
        primary_color: "#06b6d4",
        secondary_color: "#164e63",
    },
    ArchetypeDef {
        id: StarterArchetype::ChaosCult,
        name: "Chaos Cult",
        icon: "🟣",
        tagline: "Fouls, cards, and consequences.",
        description: "Unlocked by beating the Match 5 Boss. Aggressive bruisers who profit from every card in the stadium.",
        passive_name: "Card Offering",
        passive_description: "Every yellow or red card dealt to either team pays +120 Chips and adds +2 Combo.",
        starting_chips: 150,
        starter_perk: PerkId::AnkleBreaker,
        exclusive_signature: false,
        unlock_challenge: Some(ChallengeId::BossSlayer),
        primary_color: "#a855f7",
        secondary_color: "#3b0764",
    },
    ArchetypeDef {
        id: StarterArchetype::WonderkidFactory,
        name: "Wonderkid Factory",
        icon: "🌱",
        tagline: "The future is now.",
        description: "Unlocked by beating the Match 15 Boss. A full U21 squad that grows stronger after every win.",
        passive_name: "Academy Rise",
        passive_description: "All U21 players automatically gain +1 to a random attribute after every win.",
        starting_chips: 300,
        starter_perk: PerkId::YouthSurge,
        exclusive_signature: false,
        unlock_challenge: Some(ChallengeId::CasinoChampion),
        primary_color: "#10b981",
        secondary_color: "#064e3b",
    },
    ArchetypeDef {
        id: StarterArchetype::TheFortress,
        name: "The Fortress",
        icon: "🛡️",
        tagline: "Nothing gets through.",
        description: "Unlocked by clearing Match 15 with Tiki-Taka Architects. A brick wall that turns clean sheets into upgrades.",
        passive_name: "Unbreachable",
        passive_description: "Clean sheets grant +1 free Perk Level-Up token or +400 Chips. GK saves grant +2 Combo.",
        starting_chips: 200,
        starter_perk: PerkId::BrickWallGk,
        exclusive_signature: true,
        unlock_challenge: Some(ChallengeId::TikiTakaMastery),
        primary_color: "#64748b",
        secondary_color: "#0f172a",
    },
    ArchetypeDef {
        id: StarterArchetype::SixthManSyndicate,
        name: "Sixth-Man Syndicate",
        icon: "🔁",
        tagline: "The bench is a weapon.",
        description: "Unlocked by clearing Match 15 with Chaos Cult. Fresh legs flood the pitch and ignite mini-Fever surges.",
        passive_name: "Bench Syndicate",
        passive_description: "+2 extra sub slots (7 total). Every substitution triggers an immediate 5-minute mini-Fever surge.",
        starting_chips: 250,
        starter_perk: PerkId::SuperSubSerum,
        exclusive_signature: true,
        unlock_challenge: Some(ChallengeId::ChaosCultMastery),
        primary_color: "#ec4899",
        secondary_color: "#500724",
    },
];

pub fn archetype_def(archetype: StarterArchetype) -> &'static ArchetypeDef {
    ARCHETYPE_DEFS
        .iter()
        .find(|def| def.id == archetype)
        .expect("every StarterArchetype has a definition")
}

pub fn default_archetypes() -> [StarterArchetype; 4] {
    [
        StarterArchetype::PaceMerchants,
        StarterArchetype::SetPieceBruisers,
        StarterArchetype::HighRollers,
        StarterArchetype::TikiTakaArchitects,
    ]
}

pub fn archetype_unlocked(archetype: StarterArchetype, completed: &BTreeSet<ChallengeId>) -> bool {
    match archetype_def(archetype).unlock_challenge {
        Some(challenge) => completed.contains(&challenge),
        None => true,
    }
}

/// Archetype that owns an exclusive signature perk, if any.
pub fn exclusive_signature_owner(perk: PerkId) -> Option<StarterArchetype> {
    ARCHETYPE_DEFS
        .iter()
        .find(|def| def.exclusive_signature && def.starter_perk == perk)
        .map(|def| def.id)
}

pub(crate) const FIRST_NAMES: &[&str] = &[
    "Ace", "Jax", "Rio", "Zane", "Kai", "Milo", "Nico", "Rafa", "Enzo", "Luca", "Vito", "Rex",
    "Dex", "Finn", "Sol", "Tobi", "Remy", "Iker", "Yuki", "Obi", "Dara", "Nils", "Tade", "Ari",
    "Cass", "Juno", "Ziggy", "Bobby", "Marco", "Dante", "Hugo", "Ivan", "Leo", "Otto", "Paco",
    "Quinn", "Rico", "Sergio", "Timo", "Vinnie", "Bruno", "Felix", "Gino", "Kobe", "Jiro", "Kenji",
    "Sora", "Ren", "Hikaru", "Haru", "Akira", "Daichi", "Mateo", "Diego", "Javier", "Andres",
    "Luis", "Carlos", "Thiago", "Gabriel", "Pedro", "Joao", "Miguel", "Tomas", "Emil", "Viktor",
    "Lukas", "Jonas", "Elias", "Anders", "Kasper", "Mikkel", "Sven", "Oskar", "Rasmus", "Noa",
    "Jules", "Theo", "Mathis", "Bastien", "Etienne", "Luc", "Marcel", "Didier", "Thierry",
    "Olivier", "Laurent", "Pascal", "Stefan", "Dragan", "Nikola", "Milos", "Anton", "Bram", "Daan",
    "Joris", "Koen", "Seb", "Tariq", "Omar", "Karim", "Yusuf", "Malik", "Kwame", "Kofi", "Zola",
    "Biko", "Tau", "Ayo", "Dele", "Femi", "Tunde", "Chidi", "Emeka", "Nnamdi", "Sipho", "Thabo",
    "Bongani", "Kian", "Rory", "Callum", "Ewan", "Dev", "Rohan", "Arjun", "Kabir", "Neel", "Ravi",
];

pub(crate) const LAST_NAMES: &[&str] = &[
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
    "Riot",
    "Flare",
    "Prime",
    "Vega",
    "Crown",
    "Dynamo",
    "Fable",
    "Hazard",
    "Jet",
    "King",
    "Lynx",
    "Mirage",
    "Nitro",
    "Onyx",
    "Pulse",
    "Quake",
    "Raven",
    "Slate",
    "Talon",
    "Umbra",
    "Viper",
    "Wraith",
    "Zenith",
    "Atlas",
    "Bolt",
    "Comet",
    "Drift",
    "Echo",
    "Flint",
    "Ghost",
    "Halo",
    "Ion",
    "Jolt",
    "Karma",
    "Legend",
    "Meteor",
    "Nimbus",
    "Orbit",
    "Phantom",
    "Quill",
    "Rocket",
    "Shadow",
    "Thunder",
    "Ultra",
    "Vortex",
    "Wild",
    "Xenon",
    "Yeti",
    "Zephyr",
    "Steele",
    "Blaze",
    "Stone",
    "Flash",
    "Anvil",
    "Mallet",
    "Razor",
    "Piston",
    "Bullet",
    "Crusher",
    "Sprint",
    "Tower",
    "Bandit",
    "Quicksilver",
    "Bulldozer",
    "Diablo",
    "Estrella",
    "Furia",
    "Gigante",
    "Halcon",
    "Indigo",
    "Jaguar",
    "Kaiser",
    "Leon",
    "Mamba",
    "Nordico",
    "Oso",
    "Pantera",
    "Quetzal",
    "Rojo",
    "Sombra",
    "Toro",
    "Unico",
    "Valiente",
    "Zorro",
    "Alba",
    "Brisa",
    "Cielo",
    "Duende",
    "Eclipso",
    "Fuego",
    "Grito",
    "Hijo",
    "Isla",
    "Junco",
    "Kappa",
    "Lobo",
    "Marea",
    "Nube",
    "Oro",
    "Plata",
    "Quimera",
    "Rayo",
    "Solano",
    "Trueno",
    "Viento",
    "Yate",
    "Zafiro",
    "Acero",
    "Boreal",
    "Cobalto",
    "Delta",
    "Eclipse",
    "Fenix",
    "Galaxia",
    "Hielo",
    "Imperio",
    "Jade",
    "Kripton",
    "Lumina",
    "Mistico",
    "Nebula",
    "Onda",
    "Prisma",
    "Quasar",
    "Ritual",
    "Sabio",
    "Tifon",
    "Utopia",
    "Vertigo",
    "Whisper",
    "Yunque",
    "Kestrel",
    "Halcyon",
    "Meridian",
];

fn unique_first_name(rng: &mut SplitMix64, used: &mut BTreeSet<&'static str>) -> &'static str {
    let mut index = rng.range_usize(0, FIRST_NAMES.len() - 1);
    for _ in 0..FIRST_NAMES.len() {
        let candidate = FIRST_NAMES[index];
        if !used.contains(candidate) {
            used.insert(candidate);
            return candidate;
        }
        index = (index + 1) % FIRST_NAMES.len();
    }
    FIRST_NAMES[index]
}

fn unique_last_name(rng: &mut SplitMix64, used: &mut BTreeSet<&'static str>) -> &'static str {
    let mut index = rng.range_usize(0, LAST_NAMES.len() - 1);
    for _ in 0..LAST_NAMES.len() {
        let candidate = LAST_NAMES[index];
        if !used.contains(candidate) {
            used.insert(candidate);
            return candidate;
        }
        index = (index + 1) % LAST_NAMES.len();
    }
    LAST_NAMES[index]
}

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
        StarterArchetype::PaceMerchants => 11.9,
        StarterArchetype::SetPieceBruisers => 12.0,
        StarterArchetype::HighRollers => 12.0,
        StarterArchetype::TikiTakaArchitects => 12.0,
        StarterArchetype::ChaosCult => 11.8,
        StarterArchetype::WonderkidFactory => 11.0,
        StarterArchetype::TheFortress => 12.1,
        StarterArchetype::SixthManSyndicate => 11.9,
    };
    let u21_indices = [2usize, 9, 15];
    let mut players = Vec::with_capacity(18);
    let mut used_first: BTreeSet<&'static str> = BTreeSet::new();
    let mut used_last: BTreeSet<&'static str> = BTreeSet::new();
    for (index, position) in SQUAD_POSITIONS.into_iter().enumerate() {
        let id: PlayerId = index as PlayerId + 1;
        let age = if archetype == StarterArchetype::WonderkidFactory {
            17 + rng.range_u8(0, 4)
        } else if archetype == StarterArchetype::TheFortress {
            25 + rng.range_u8(0, 8)
        } else if archetype == StarterArchetype::SixthManSyndicate {
            20 + rng.range_u8(0, 8)
        } else if u21_indices.contains(&index) {
            18 + rng.range_u8(0, 3)
        } else {
            22 + rng.range_u8(0, 10)
        };
        let jitter = rng.next_f32() * 2.4 - 1.2;
        let rating = (base_rating + jitter).clamp(5.0, 19.0);
        let mut attributes = role_attributes(position, rating, &mut rng);
        apply_archetype_bonus(archetype, &mut attributes);
        let first = unique_first_name(&mut rng, &mut used_first);
        let last = unique_last_name(&mut rng, &mut used_last);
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
        StarterArchetype::TikiTakaArchitects => {
            adjust(&mut attributes.passing, 3);
            adjust(&mut attributes.vision, 2);
            adjust(&mut attributes.stamina, 2);
            adjust(&mut attributes.dribbling, 1);
            adjust(&mut attributes.strength, -1);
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
        StarterArchetype::TheFortress => {
            adjust(&mut attributes.strength, 2);
            adjust(&mut attributes.tackling, 2);
            adjust(&mut attributes.marking, 2);
            adjust(&mut attributes.composure, 1);
            adjust(&mut attributes.pace, -1);
        }
        StarterArchetype::SixthManSyndicate => {
            adjust(&mut attributes.stamina, 2);
            adjust(&mut attributes.passing, 1);
            adjust(&mut attributes.pace, 1);
            adjust(&mut attributes.tackling, 1);
        }
    }
}
