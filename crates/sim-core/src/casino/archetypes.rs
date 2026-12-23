//! Guild origins, starting squads, and face-up Tavern recruit generation.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::attributes::{Attributes, Position};
use crate::rng::SplitMix64;
use crate::PlayerId;

use super::challenges::ChallengeId;
use super::rpg::{
    get_attribute, position_core_attributes, roll_recruit_class, set_attribute, PlayerClass,
    QuirkId, TrinketId, WoundState,
};
use super::run::{CasinoPlayer, ChaosPlayerMeta, TavernRecruit};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StarterArchetype {
    PenalLegion,
    FallenAcademy,
    IronBrotherhood,
    BloodCult,
    GildedMercenaries,
    Watchmen,
    // Legacy payload variants retained so old meta/Hall-of-Fame JSON loads.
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
    pub const ALL: [Self; 6] = [
        Self::PenalLegion,
        Self::FallenAcademy,
        Self::IronBrotherhood,
        Self::BloodCult,
        Self::GildedMercenaries,
        Self::Watchmen,
    ];

    pub const LEGACY: [Self; 8] = [
        Self::PaceMerchants,
        Self::SetPieceBruisers,
        Self::HighRollers,
        Self::TikiTakaArchitects,
        Self::ChaosCult,
        Self::WonderkidFactory,
        Self::TheFortress,
        Self::SixthManSyndicate,
    ];

    pub fn is_legacy(self) -> bool {
        Self::LEGACY.contains(&self)
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::PenalLegion => "penal_legion",
            Self::FallenAcademy => "fallen_academy",
            Self::IronBrotherhood => "iron_brotherhood",
            Self::BloodCult => "blood_cult",
            Self::GildedMercenaries => "gilded_mercenaries",
            Self::Watchmen => "watchmen",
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
        Self::ALL
            .into_iter()
            .chain(Self::LEGACY)
            .find(|arch| arch.code() == code)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::PenalLegion => "Penal Legion",
            Self::FallenAcademy => "Fallen Academy",
            Self::IronBrotherhood => "Iron Brotherhood",
            Self::BloodCult => "Blood Cult",
            Self::GildedMercenaries => "Gilded Mercenaries",
            Self::Watchmen => "Watchmen",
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

    pub fn canonical(self) -> Self {
        match self {
            Self::PenalLegion | Self::PaceMerchants => Self::PenalLegion,
            Self::FallenAcademy | Self::WonderkidFactory => Self::FallenAcademy,
            Self::IronBrotherhood | Self::TheFortress => Self::IronBrotherhood,
            Self::BloodCult | Self::ChaosCult => Self::BloodCult,
            Self::GildedMercenaries | Self::HighRollers => Self::GildedMercenaries,
            Self::Watchmen | Self::TikiTakaArchitects | Self::SixthManSyndicate => Self::Watchmen,
            Self::SetPieceBruisers => Self::IronBrotherhood,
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
    pub starter_class: PlayerClass,
    pub starter_trinket: TrinketId,
    pub unlock_challenge: Option<ChallengeId>,
    pub primary_color: &'static str,
    pub secondary_color: &'static str,
    pub nation: &'static str,
    pub dreg_attr_bonus: i32,
    pub vessel_extra_bonus: i32,
    pub wound_chance_mult: f32,
    pub stress_gain_mult: f32,
    pub virtue_bonus: f32,
    pub crown_mult: f32,
    pub bounty_mult: f32,
    pub surgeon_discount: f32,
    pub bench_stress_recovery_bonus: i32,
    pub stamina_recovery_bonus: f32,
}

const GUILD_DEFS: [ArchetypeDef; 6] = [
    ArchetypeDef {
        id: StarterArchetype::PenalLegion,
        name: "Penal Legion",
        icon: "⛓️",
        tagline: "Convicts with nothing left to lose.",
        description:
            "Chain-gang bruisers and cutthroats. Their dregs are hardened by hard labour and a little stronger before they even lace up.",
        passive_name: "Chain Gang",
        passive_description: "Dregs gain +2 core attributes. Bounty contracts pay +20% Crowns.",
        starting_chips: 180,
        starter_class: PlayerClass::Butcher,
        starter_trinket: TrinketId::IronShinpads,
        unlock_challenge: None,
        primary_color: "#b45309",
        secondary_color: "#451a03",
        nation: "Albion",
        dreg_attr_bonus: 2,
        vessel_extra_bonus: 0,
        wound_chance_mult: 1.0,
        stress_gain_mult: 1.0,
        virtue_bonus: 0.0,
        crown_mult: 1.0,
        bounty_mult: 1.20,
        surgeon_discount: 0.0,
        bench_stress_recovery_bonus: 0,
        stamina_recovery_bonus: 0.0,
    },
    ArchetypeDef {
        id: StarterArchetype::FallenAcademy,
        name: "Fallen Academy",
        icon: "🎓",
        tagline: "Prodigies expelled into the abyss.",
        description:
            "Failed scholars and gifted runaways. Their Vessels grow faster and the Surgeon's tent is always open to them.",
        passive_name: "Prodigy Bloodline",
        passive_description:
            "Vessels gain +1 extra key attribute after surviving a match. Surgeon treatments cost 20% less.",
        starting_chips: 200,
        starter_class: PlayerClass::Puppeteer,
        starter_trinket: TrinketId::PocketWatch,
        unlock_challenge: None,
        primary_color: "#4f46e5",
        secondary_color: "#1e1b4b",
        nation: "Gallia",
        dreg_attr_bonus: 0,
        vessel_extra_bonus: 1,
        wound_chance_mult: 1.0,
        stress_gain_mult: 1.0,
        virtue_bonus: 0.0,
        crown_mult: 1.0,
        bounty_mult: 1.0,
        surgeon_discount: 0.20,
        bench_stress_recovery_bonus: 0,
        stamina_recovery_bonus: 0.0,
    },
    ArchetypeDef {
        id: StarterArchetype::IronBrotherhood,
        name: "Iron Brotherhood",
        icon: "⚔️",
        tagline: "The wall does not bleed.",
        description:
            "Disciplined defenders sworn to hold the line. They suffer fewer wounds and turn shutouts into steady coin.",
        passive_name: "Iron Wall",
        passive_description: "Wound and knock chance reduced by 25%. Clean sheets pay +30 Crowns.",
        starting_chips: 190,
        starter_class: PlayerClass::Sentinel,
        starter_trinket: TrinketId::GravekeepersBell,
        unlock_challenge: None,
        primary_color: "#64748b",
        secondary_color: "#0f172a",
        nation: "Germania",
        dreg_attr_bonus: 0,
        vessel_extra_bonus: 0,
        wound_chance_mult: 0.75,
        stress_gain_mult: 1.0,
        virtue_bonus: 0.0,
        crown_mult: 1.0,
        bounty_mult: 1.0,
        surgeon_discount: 0.0,
        bench_stress_recovery_bonus: 0,
        stamina_recovery_bonus: 0.0,
    },
    ArchetypeDef {
        id: StarterArchetype::BloodCult,
        name: "Blood Cult",
        icon: "🩸",
        tagline: "Pain is a prayer. The pitch answers.",
        description:
            "Flagellants and whisperers who feed on Pressure. They resist Stress and bleed willingly at the Altar.",
        passive_name: "Crimson Rite",
        passive_description: "Stress gain reduced by 15%. Blood Altar pacts cost 15 less Stress.",
        starting_chips: 160,
        starter_class: PlayerClass::Flagellant,
        starter_trinket: TrinketId::BloodiedBandage,
        unlock_challenge: Some(ChallengeId::BossSlayer),
        primary_color: "#9e1f28",
        secondary_color: "#3b0764",
        nation: "Balkans",
        dreg_attr_bonus: 0,
        vessel_extra_bonus: 0,
        wound_chance_mult: 1.0,
        stress_gain_mult: 0.85,
        virtue_bonus: 0.0,
        crown_mult: 1.0,
        bounty_mult: 1.0,
        surgeon_discount: 0.0,
        bench_stress_recovery_bonus: 0,
        stamina_recovery_bonus: 0.0,
    },
    ArchetypeDef {
        id: StarterArchetype::GildedMercenaries,
        name: "Gilded Mercenaries",
        icon: "💰",
        tagline: "Every blade has a price.",
        description:
            "Well-funded and well-connected. Their contracts pay better and their purse starts heavier than most.",
        passive_name: "Golden Contract",
        passive_description: "+15% Crown payouts and Bounty rewards. Starts with +60 Crowns.",
        starting_chips: 260,
        starter_class: PlayerClass::Highwayman,
        starter_trinket: TrinketId::LuckyBoots,
        unlock_challenge: None,
        primary_color: "#dba74e",
        secondary_color: "#713f12",
        nation: "Iberia",
        dreg_attr_bonus: 0,
        vessel_extra_bonus: 0,
        wound_chance_mult: 1.0,
        stress_gain_mult: 1.0,
        virtue_bonus: 0.0,
        crown_mult: 1.15,
        bounty_mult: 1.15,
        surgeon_discount: 0.0,
        bench_stress_recovery_bonus: 0,
        stamina_recovery_bonus: 0.0,
    },
    ArchetypeDef {
        id: StarterArchetype::Watchmen,
        name: "Watchmen",
        icon: "🛡️",
        tagline: "The night shift never blinks.",
        description:
            "Grim sentinels who keep their heads when the abyss stares back. They are steadier under Stress and recover faster on the bench.",
        passive_name: "Vigil",
        passive_description: "Resolve Virtue chance +10%. Benched players recover +10 extra Stress.",
        starting_chips: 200,
        starter_class: PlayerClass::Ironclad,
        starter_trinket: TrinketId::BrassWhistle,
        unlock_challenge: Some(ChallengeId::CasinoChampion),
        primary_color: "#0f766e",
        secondary_color: "#042f2e",
        nation: "Nordland",
        dreg_attr_bonus: 0,
        vessel_extra_bonus: 0,
        wound_chance_mult: 1.0,
        stress_gain_mult: 1.0,
        virtue_bonus: 0.10,
        crown_mult: 1.0,
        bounty_mult: 1.0,
        surgeon_discount: 0.0,
        bench_stress_recovery_bonus: 10,
        stamina_recovery_bonus: 0.0,
    },
];

pub fn archetype_def(archetype: StarterArchetype) -> &'static ArchetypeDef {
    let canonical = archetype.canonical();
    GUILD_DEFS
        .iter()
        .find(|def| def.id == canonical)
        .expect("every StarterArchetype maps to a guild definition")
}

pub fn default_archetypes() -> [StarterArchetype; 4] {
    [
        StarterArchetype::PenalLegion,
        StarterArchetype::FallenAcademy,
        StarterArchetype::IronBrotherhood,
        StarterArchetype::GildedMercenaries,
    ]
}

pub fn archetype_unlocked(archetype: StarterArchetype, completed: &BTreeSet<ChallengeId>) -> bool {
    match archetype_def(archetype).unlock_challenge {
        Some(challenge) => completed.contains(&challenge),
        None => true,
    }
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
    "Stone",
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
    "Anvil",
    "Mallet",
    "Razor",
    "Piston",
    "Bullet",
    "Crusher",
    "Tower",
    "Bandit",
    "Quicksilver",
    "Bulldozer",
    "Carrion",
    "Gallow",
    "Grave",
    "Hollow",
    "Marrow",
    "Mourn",
    "Pyre",
    "Ruin",
    "Shroud",
    "Sigil",
    "Thorn",
    "Vigil",
    "Warden",
    "Wolfe",
    "Ash",
    "Bane",
    "Bleak",
    "Cinder",
    "Dread",
    "Ember",
    "Grim",
    "Hex",
    "Iron",
    "Jade",
    "Kneel",
    "Lament",
];

pub(crate) const NATIONS: &[&str] = &[
    "Albion",
    "Hibernia",
    "Caledonia",
    "Gallia",
    "Iberia",
    "Italia",
    "Germania",
    "Nordland",
    "Polonia",
    "Balkans",
    "Anatolia",
    "Numidia",
];

const CAPTAIN_NAMES: [(&str, &str); 6] = [
    ("Verek", "Chain-Born"),
    ("Elowen", "Ashquill"),
    ("Bastion", "Ironvow"),
    ("Mirelle", "Bloodhymn"),
    ("Castor", "Giltblade"),
    ("Sable", "Nightward"),
];

fn unique_name(rng: &mut SplitMix64, used: &mut BTreeSet<String>) -> String {
    for _ in 0..64 {
        let first = FIRST_NAMES[rng.range_usize(0, FIRST_NAMES.len() - 1)];
        let last = LAST_NAMES[rng.range_usize(0, LAST_NAMES.len() - 1)];
        let name = format!("{first} {last}");
        if used.insert(name.clone()) {
            return name;
        }
    }
    let first = FIRST_NAMES[rng.range_usize(0, FIRST_NAMES.len() - 1)];
    let last = LAST_NAMES[rng.range_usize(0, LAST_NAMES.len() - 1)];
    format!("{first} {last} {}", used.len())
}

fn base_slot_order() -> [Position; 15] {
    [
        Position::Goalkeeper,
        Position::Goalkeeper,
        Position::LeftBack,
        Position::CentreBack,
        Position::CentreBack,
        Position::RightBack,
        Position::CentreBack,
        Position::DefensiveMidfielder,
        Position::CentreMidfielder,
        Position::CentreMidfielder,
        Position::AttackingMidfielder,
        Position::LeftWing,
        Position::RightWing,
        Position::Striker,
        Position::Striker,
    ]
}

fn captain_position_for(class: PlayerClass) -> Position {
    match class {
        PlayerClass::Ironclad | PlayerClass::HexKeeper => Position::Goalkeeper,
        PlayerClass::Butcher => Position::CentreBack,
        PlayerClass::Sentinel => Position::CentreBack,
        PlayerClass::Marauder => Position::LeftBack,
        PlayerClass::Puppeteer => Position::AttackingMidfielder,
        PlayerClass::Flagellant => Position::CentreMidfielder,
        PlayerClass::Saboteur => Position::CentreMidfielder,
        PlayerClass::Executioner | PlayerClass::Highwayman | PlayerClass::Vessel => {
            Position::Striker
        }
        PlayerClass::Juggernaut => Position::Striker,
    }
}

pub fn generate_starter_squad(archetype: StarterArchetype, seed: u64) -> Vec<CasinoPlayer> {
    let def = archetype_def(archetype);
    let canonical = archetype.canonical();
    let mut rng = SplitMix64::new(
        seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
            ^ (archetype.code().len() as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9),
    );
    let mut used_names = BTreeSet::new();
    let mut positions: Vec<Position> = base_slot_order().to_vec();
    let captain_pos = captain_position_for(def.starter_class);
    let captain_slot = positions
        .iter()
        .position(|position| *position == captain_pos)
        .unwrap_or(0);
    let guild_index = StarterArchetype::ALL
        .iter()
        .position(|entry| *entry == canonical)
        .unwrap_or(0);
    let mut players = Vec::with_capacity(15);
    for (index, position) in positions.drain(..).enumerate() {
        let id: PlayerId = index as PlayerId + 1;
        let is_captain = index == captain_slot;
        let target_overall = if is_captain {
            rng.range_u8(136, 146)
        } else {
            rng.range_u8(102, 116)
        };
        let mut attributes = generate_attributes(position, target_overall, &mut rng);
        if !is_captain && def.dreg_attr_bonus != 0 {
            for attr in position_core_attributes(position) {
                let value = get_attribute(&attributes, attr);
                set_attribute(
                    &mut attributes,
                    attr,
                    value.saturating_add(def.dreg_attr_bonus as u8),
                );
            }
        }
        let (name, age, nation) = if is_captain {
            let (first, last) = CAPTAIN_NAMES[guild_index % CAPTAIN_NAMES.len()];
            (
                format!("{first} {last}"),
                25 + rng.range_u8(0, 6),
                def.nation.to_string(),
            )
        } else {
            (
                unique_name(&mut rng, &mut used_names),
                19 + rng.range_u8(0, 13),
                def.nation.to_string(),
            )
        };
        let quirks = if is_captain {
            let mut quirks = vec![QuirkId::FieldMarshal];
            let extra = QuirkId::POSITIVE[rng.range_usize(0, QuirkId::POSITIVE.len() - 1)];
            if extra != QuirkId::FieldMarshal {
                quirks.push(extra);
            }
            quirks
        } else {
            vec![QuirkId::POSITIVE[rng.range_usize(0, QuirkId::POSITIVE.len() - 1)]]
        };
        let meta = ChaosPlayerMeta {
            is_dreg: !is_captain,
            class: if is_captain {
                Some(def.starter_class)
            } else {
                None
            },
            quirks,
            trinket: if is_captain {
                Some(def.starter_trinket)
            } else {
                None
            },
            veteran_stars: 0,
            stress: 0,
            resolve_state: None,
            wound: WoundState::Healthy,
            scars: 0,
            matches_survived: 0,
        };
        players.push(CasinoPlayer {
            id,
            name,
            age,
            nation,
            position,
            secondary_positions: Vec::new(),
            attributes,
            stamina: 100.0,
            max_stamina: 100.0,
            meta,
        });
    }
    players
}

pub(crate) fn generate_attributes(
    position: Position,
    target_overall: u8,
    rng: &mut SplitMix64,
) -> Attributes {
    let base = (f32::from(target_overall) / 10.0).clamp(1.0, 20.0);
    let mut vals = [0i32; 15];
    for value in &mut vals {
        let jitter = rng.range_i32(-2, 2);
        *value = (base.round() as i32 + jitter).clamp(1, 20);
    }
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
            (7, 1),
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
    let mut attrs = Attributes::from_values(vals.map(|value| value as u8));
    nudge_overall(&mut attrs, position, target_overall);
    attrs
}

fn nudge_overall(attrs: &mut Attributes, position: Position, target: u8) {
    let target = target.clamp(1, 200);
    let core = position_core_attributes(position);
    let mut order: Vec<usize> = core.to_vec();
    order.extend((0..15).filter(|index| !core.contains(index)));
    let mut guard = 0;
    while attrs.position_ability(position) < target && guard < 1_500 {
        guard += 1;
        let index = order[guard % order.len()];
        let value = get_attribute(attrs, index);
        if value < 20 {
            set_attribute(attrs, index, value + 1);
        }
    }
    guard = 0;
    while attrs.position_ability(position) > target && guard < 1_500 {
        guard += 1;
        let index = order[order.len() - 1 - (guard % order.len())];
        let value = get_attribute(attrs, index);
        if value > 1 {
            set_attribute(attrs, index, value - 1);
        }
    }
}

fn recruit_positions() -> [Position; 16] {
    [
        Position::Goalkeeper,
        Position::CentreBack,
        Position::CentreBack,
        Position::CentreBack,
        Position::LeftBack,
        Position::RightBack,
        Position::DefensiveMidfielder,
        Position::CentreMidfielder,
        Position::CentreMidfielder,
        Position::AttackingMidfielder,
        Position::AttackingMidfielder,
        Position::LeftWing,
        Position::RightWing,
        Position::RightWing,
        Position::Striker,
        Position::Striker,
    ]
}

fn recruit_overall_window(tier: u8) -> (u8, u8) {
    match tier.clamp(1, 4) {
        1 => (118, 132),
        2 => (128, 145),
        3 => (150, 170),
        _ => (162, 188),
    }
}

fn recruit_fee_window(tier: u8) -> (u32, u32) {
    match tier.clamp(1, 4) {
        1 => (90, 125),
        2 => (120, 170),
        3 => (260, 360),
        _ => (340, 480),
    }
}

pub(crate) fn generate_tavern_recruit(
    rng: &mut SplitMix64,
    tier: u8,
    next_id: &mut PlayerId,
    used_names: &mut BTreeSet<String>,
) -> TavernRecruit {
    let positions = recruit_positions();
    let position = positions[rng.range_usize(0, positions.len() - 1)];
    let class = roll_recruit_class(rng, position, tier.clamp(1, 4), tier <= 2);
    let (base_min, base_max) = recruit_overall_window(tier);
    let (overall_min, overall_max) = if class == PlayerClass::Vessel {
        (112, 124)
    } else {
        (base_min, base_max)
    };
    let target = rng.range_u8(overall_min, overall_max);
    let attributes = generate_attributes(position, target, rng);
    let mut quirks = vec![QuirkId::POSITIVE[rng.range_usize(0, QuirkId::POSITIVE.len() - 1)]];
    if rng.chance(55) {
        let extra = QuirkId::POSITIVE[rng.range_usize(0, QuirkId::POSITIVE.len() - 1)];
        if !quirks.contains(&extra) {
            quirks.push(extra);
        }
    }
    if tier >= 3 && rng.chance(72) {
        let negative = QuirkId::NEGATIVE[rng.range_usize(0, QuirkId::NEGATIVE.len() - 1)];
        quirks.push(negative);
    }
    let age = if tier <= 2 {
        18 + rng.range_u8(0, 6)
    } else {
        23 + rng.range_u8(0, 8)
    };
    let id = *next_id;
    *next_id = next_id.saturating_add(1);
    let mut secondary_positions = Vec::new();
    if rng.chance(28) {
        let secondary = match position {
            Position::LeftWing => Position::RightWing,
            Position::RightWing => Position::LeftWing,
            Position::CentreBack => Position::DefensiveMidfielder,
            Position::DefensiveMidfielder => Position::CentreBack,
            Position::CentreMidfielder => Position::AttackingMidfielder,
            Position::AttackingMidfielder => Position::CentreMidfielder,
            Position::LeftBack => Position::LeftWing,
            Position::RightBack => Position::RightWing,
            Position::Striker => Position::AttackingMidfielder,
            Position::Goalkeeper => Position::Goalkeeper,
        };
        if secondary != position {
            secondary_positions.push(secondary);
        }
    }
    let (fee_min, fee_max) = recruit_fee_window(tier);
    let overall = attributes.position_ability(position);
    let fee = rng
        .range_u32(fee_min, fee_max)
        .saturating_add(u32::from(overall.saturating_sub(base_min)) * 2)
        .min(fee_max);
    let meta = ChaosPlayerMeta {
        is_dreg: false,
        class: Some(class),
        quirks,
        trinket: None,
        veteran_stars: 0,
        stress: 0,
        resolve_state: None,
        wound: WoundState::Healthy,
        scars: 0,
        matches_survived: 0,
    };
    TavernRecruit {
        player: CasinoPlayer {
            id,
            name: unique_name(rng, used_names),
            age,
            nation: NATIONS[rng.range_usize(0, NATIONS.len() - 1)].to_string(),
            position,
            secondary_positions,
            attributes,
            stamina: 100.0,
            max_stamina: 100.0,
            meta,
        },
        fee,
        locked: false,
    }
}
