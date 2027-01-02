//! Fixed card registry for Draft Royale.
//!
//! 90 named archetype cards: 10 per Tactical Tribe across Scout Tiers 1–6 plus
//! 10 Neutral/Core cards (reliable goalkeepers and versatile defenders and
//! midfielders available in every lobby). Tune attributes, traits and passives
//! directly in the table below.

use serde::{Deserialize, Serialize};

use crate::attributes::{Attributes, Position};

use super::config::{
    key_attr_ids, AttrId, Tribe, DREG_RATING, IN_FORM_ATTRIBUTE_BONUS, IN_FORM_PASSIVE_MULTIPLIER,
};

/// Dregs are generated filler players and never live in the shared pool.
pub const DREG_ID: &str = "academy_dreg";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Nationality {
    Albion,
    Esperia,
    Norrland,
}

impl Nationality {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Albion => "Albion",
            Self::Esperia => "Esperia",
            Self::Norrland => "Norrland",
        }
    }
}

/// Named passive archetypes. Each grants a small flat attribute package; on an
/// In-Form card the package is doubled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PassiveKind {
    Finisher,
    Playmaker,
    Engine,
    Anchor,
    Speedster,
    Aerial,
    Wingback,
    Keeper,
    Maestro,
    Enforcer,
    Poacher,
    SetPiece,
    Prospect,
    Presser,
    Trickster,
    Recycler,
    Wall,
    Catalyst,
    Antagonist,
    Destroyer,
}

impl PassiveKind {
    pub const fn label(self) -> &'static str {
        match self {
            Self::Finisher => "Finisher",
            Self::Playmaker => "Playmaker",
            Self::Engine => "Engine",
            Self::Anchor => "Anchor",
            Self::Speedster => "Speedster",
            Self::Aerial => "Aerial Threat",
            Self::Wingback => "Wing-Back",
            Self::Keeper => "Shot Stopper",
            Self::Maestro => "Maestro",
            Self::Enforcer => "Enforcer",
            Self::Poacher => "Poacher",
            Self::SetPiece => "Set-Piece Specialist",
            Self::Prospect => "Prospect",
            Self::Presser => "Presser",
            Self::Trickster => "Trickster",
            Self::Recycler => "Recycler",
            Self::Wall => "Wall",
            Self::Catalyst => "Catalyst",
            Self::Antagonist => "Antagonist",
            Self::Destroyer => "Destroyer",
        }
    }

    pub const fn attr_bonuses(self) -> &'static [(AttrId, u8)] {
        use AttrId::*;
        match self {
            Self::Finisher => &[(Finishing, 1), (Composure, 1)],
            Self::Playmaker => &[(Passing, 1), (Vision, 1)],
            Self::Engine => &[(WorkRate, 1), (Stamina, 1)],
            Self::Anchor => &[(Tackling, 1), (Marking, 1)],
            Self::Speedster => &[(Pace, 1), (Dribbling, 1)],
            Self::Aerial => &[(Strength, 1), (Finishing, 1)],
            Self::Wingback => &[(Crossing, 1), (Pace, 1)],
            Self::Keeper => &[(Goalkeeping, 2), (Composure, 1)],
            Self::Maestro => &[(Vision, 1), (Composure, 1)],
            Self::Enforcer => &[(Tackling, 1), (Strength, 1)],
            Self::Poacher => &[(Finishing, 1), (Pace, 1)],
            Self::SetPiece => &[(Crossing, 1), (Strength, 1)],
            Self::Prospect => &[(Decisions, 1), (Composure, 1)],
            Self::Presser => &[(WorkRate, 1), (Pace, 1)],
            Self::Trickster => &[(Dribbling, 1), (Crossing, 1)],
            Self::Recycler => &[(Passing, 1), (WorkRate, 1)],
            Self::Wall => &[(Marking, 1), (Strength, 1)],
            Self::Catalyst => &[(Passing, 1), (Pace, 1)],
            Self::Antagonist => &[(Tackling, 1), (Composure, 1)],
            Self::Destroyer => &[(Tackling, 1), (Stamina, 1)],
        }
    }

    pub fn description(self, in_form: bool) -> String {
        let multiplier = if in_form {
            IN_FORM_PASSIVE_MULTIPLIER
        } else {
            1
        };
        let parts: Vec<String> = self
            .attr_bonuses()
            .iter()
            .map(|(attr, amount)| {
                format!(
                    "+{} {}",
                    u16::from(*amount) * u16::from(multiplier),
                    attr.label()
                )
            })
            .collect();
        if in_form {
            format!("{} ×2: {}", self.label(), parts.join(", "))
        } else {
            format!("{}: {}", self.label(), parts.join(", "))
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CardDef {
    pub id: &'static str,
    pub name: &'static str,
    pub nationality: Nationality,
    pub tribe: Option<Tribe>,
    pub tier: u8,
    pub position: Position,
    pub secondary_positions: &'static [Position],
    pub age: u8,
    pub base_attributes: Attributes,
    pub trait_tag: &'static str,
    pub passive_kind: PassiveKind,
}

impl CardDef {
    pub fn trait_tag(&self) -> &'static str {
        self.trait_tag
    }

    pub fn passive(&self) -> String {
        self.passive_kind.description(false)
    }

    pub fn passive_in_form(&self) -> String {
        self.passive_kind.description(true)
    }
}

#[allow(clippy::too_many_arguments)]
const fn a(
    finishing: u8,
    passing: u8,
    dribbling: u8,
    tackling: u8,
    marking: u8,
    crossing: u8,
    goalkeeping: u8,
    decisions: u8,
    vision: u8,
    composure: u8,
    work_rate: u8,
    leadership: u8,
    pace: u8,
    stamina: u8,
    strength: u8,
) -> Attributes {
    Attributes {
        finishing,
        passing,
        dribbling,
        tackling,
        marking,
        crossing,
        goalkeeping,
        decisions,
        vision,
        composure,
        work_rate,
        leadership,
        pace,
        stamina,
        strength,
    }
}

/// All 90 fixed cards. Active lobby tribes + Neutral populate the shared pool.
pub static CARD_POOL: [CardDef; 90] = [
    CardDef {
        id: "gegen_gk",
        name: "Callum Steadfast",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::Gegenpress),
        tier: 1,
        position: Position::Goalkeeper,
        secondary_positions: &[],
        age: 24,
        base_attributes: a(5, 8, 7, 5, 5, 5, 14, 10, 8, 12, 9, 9, 7, 9, 10),
        trait_tag: "Sweeper Keeper",
        passive_kind: PassiveKind::Keeper,
    },
    CardDef {
        id: "gegen_runner",
        name: "Rafa Moreno",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Gegenpress),
        tier: 1,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 23,
        base_attributes: a(8, 11, 10, 10, 9, 9, 4, 11, 11, 10, 10, 8, 9, 10, 8),
        trait_tag: "Press Runner",
        passive_kind: PassiveKind::Engine,
    },
    CardDef {
        id: "gegen_ballwinner",
        name: "Lasse Holm",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::Gegenpress),
        tier: 2,
        position: Position::DefensiveMidfielder,
        secondary_positions: &[Position::CentreMidfielder],
        age: 25,
        base_attributes: a(8, 13, 10, 13, 12, 9, 6, 12, 11, 12, 12, 11, 10, 12, 12),
        trait_tag: "Ball Winner",
        passive_kind: PassiveKind::Enforcer,
    },
    CardDef {
        id: "gegen_winger",
        name: "Tobias Renn",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::Gegenpress),
        tier: 2,
        position: Position::LeftWing,
        secondary_positions: &[Position::RightWing, Position::Striker],
        age: 22,
        base_attributes: a(12, 11, 14, 9, 9, 13, 6, 11, 12, 11, 11, 10, 13, 11, 10),
        trait_tag: "Press Winger",
        passive_kind: PassiveKind::Presser,
    },
    CardDef {
        id: "gegen_cb",
        name: "Marek Voss",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::Gegenpress),
        tier: 3,
        position: Position::CentreBack,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 27,
        base_attributes: a(9, 12, 10, 15, 16, 10, 8, 14, 11, 14, 14, 13, 13, 13, 15),
        trait_tag: "High-Line Rock",
        passive_kind: PassiveKind::Anchor,
    },
    CardDef {
        id: "gegen_striker",
        name: "Diego Salva",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Gegenpress),
        tier: 3,
        position: Position::Striker,
        secondary_positions: &[Position::LeftWing],
        age: 24,
        base_attributes: a(17, 12, 14, 10, 10, 12, 8, 13, 13, 15, 13, 12, 15, 13, 15),
        trait_tag: "Hunting Striker",
        passive_kind: PassiveKind::Presser,
    },
    CardDef {
        id: "gegen_cm",
        name: "Elias Brandt",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::Gegenpress),
        tier: 4,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::DefensiveMidfielder, Position::AttackingMidfielder],
        age: 26,
        base_attributes: a(14, 17, 16, 16, 15, 15, 10, 17, 17, 16, 16, 14, 15, 16, 14),
        trait_tag: "Engine Room",
        passive_kind: PassiveKind::Engine,
    },
    CardDef {
        id: "gegen_fb",
        name: "Nico Ferran",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Gegenpress),
        tier: 4,
        position: Position::LeftBack,
        secondary_positions: &[Position::RightBack, Position::LeftWing],
        age: 24,
        base_attributes: a(12, 15, 15, 17, 16, 17, 10, 15, 14, 15, 16, 14, 16, 16, 14),
        trait_tag: "Overlapping Press",
        passive_kind: PassiveKind::Wingback,
    },
    CardDef {
        id: "gegen_am",
        name: "Kai Lindqvist",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::Gegenpress),
        tier: 5,
        position: Position::AttackingMidfielder,
        secondary_positions: &[Position::CentreMidfielder, Position::Striker],
        age: 25,
        base_attributes: a(18, 20, 19, 15, 15, 18, 12, 18, 19, 18, 17, 16, 18, 16, 15),
        trait_tag: "Counterpress Creator",
        passive_kind: PassiveKind::Maestro,
    },
    CardDef {
        id: "gegen_captain",
        name: "Bruno Vasquez",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Gegenpress),
        tier: 6,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 29,
        base_attributes: a(18, 20, 20, 20, 19, 19, 14, 20, 20, 20, 20, 18, 19, 20, 18),
        trait_tag: "Gegenpress General",
        passive_kind: PassiveKind::Playmaker,
    },
    CardDef {
        id: "tiki_anchor",
        name: "Pep Ferrer",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::TikiTaka),
        tier: 1,
        position: Position::DefensiveMidfielder,
        secondary_positions: &[Position::CentreMidfielder],
        age: 22,
        base_attributes: a(6, 11, 8, 11, 10, 7, 4, 10, 9, 10, 10, 9, 8, 10, 10),
        trait_tag: "La Pausa",
        passive_kind: PassiveKind::Recycler,
    },
    CardDef {
        id: "tiki_keeper",
        name: "Ivan Solano",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::TikiTaka),
        tier: 1,
        position: Position::Goalkeeper,
        secondary_positions: &[],
        age: 25,
        base_attributes: a(5, 8, 7, 5, 5, 5, 14, 11, 8, 11, 9, 9, 7, 9, 10),
        trait_tag: "Playmaker Keeper",
        passive_kind: PassiveKind::Keeper,
    },
    CardDef {
        id: "tiki_cm",
        name: "Santi Roca",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::TikiTaka),
        tier: 2,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::AttackingMidfielder],
        age: 23,
        base_attributes: a(10, 13, 12, 12, 11, 11, 6, 12, 13, 12, 12, 10, 11, 13, 10),
        trait_tag: "Rondo Metronome",
        passive_kind: PassiveKind::Playmaker,
    },
    CardDef {
        id: "tiki_cb",
        name: "Adria Puig",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::TikiTaka),
        tier: 2,
        position: Position::CentreBack,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 24,
        base_attributes: a(7, 10, 8, 13, 13, 8, 6, 12, 9, 12, 12, 11, 11, 11, 14),
        trait_tag: "Build-Up Rock",
        passive_kind: PassiveKind::Anchor,
    },
    CardDef {
        id: "tiki_winger",
        name: "Luca Bellini",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::TikiTaka),
        tier: 3,
        position: Position::LeftWing,
        secondary_positions: &[Position::AttackingMidfielder, Position::RightWing],
        age: 24,
        base_attributes: a(14, 13, 16, 11, 11, 15, 8, 13, 14, 13, 13, 12, 15, 13, 12),
        trait_tag: "Touchline Technician",
        passive_kind: PassiveKind::Trickster,
    },
    CardDef {
        id: "tiki_am",
        name: "Mateo Silva",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::TikiTaka),
        tier: 3,
        position: Position::AttackingMidfielder,
        secondary_positions: &[Position::CentreMidfielder],
        age: 26,
        base_attributes: a(14, 15, 16, 11, 11, 14, 8, 14, 15, 14, 13, 12, 14, 12, 11),
        trait_tag: "Final-Pass Merchant",
        passive_kind: PassiveKind::Maestro,
    },
    CardDef {
        id: "tiki_fb",
        name: "Joan Vidal",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::TikiTaka),
        tier: 4,
        position: Position::LeftBack,
        secondary_positions: &[Position::RightBack, Position::DefensiveMidfielder],
        age: 25,
        base_attributes: a(12, 15, 15, 16, 16, 18, 10, 15, 14, 15, 16, 14, 16, 16, 14),
        trait_tag: "Inverted Full-Back",
        passive_kind: PassiveKind::Wingback,
    },
    CardDef {
        id: "tiki_cm2",
        name: "Ruben Costa",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::TikiTaka),
        tier: 4,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 27,
        base_attributes: a(14, 17, 16, 16, 15, 15, 10, 16, 17, 16, 16, 14, 15, 17, 14),
        trait_tag: "Tempo Dictator",
        passive_kind: PassiveKind::Playmaker,
    },
    CardDef {
        id: "tiki_false9",
        name: "Andres Mora",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::TikiTaka),
        tier: 5,
        position: Position::Striker,
        secondary_positions: &[Position::AttackingMidfielder, Position::LeftWing],
        age: 26,
        base_attributes: a(20, 16, 18, 14, 14, 16, 12, 17, 17, 20, 17, 16, 19, 17, 19),
        trait_tag: "False Nine",
        passive_kind: PassiveKind::Catalyst,
    },
    CardDef {
        id: "tiki_maestro",
        name: "Xavi Ribalta",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::TikiTaka),
        tier: 6,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::AttackingMidfielder],
        age: 30,
        base_attributes: a(18, 20, 20, 20, 19, 19, 14, 20, 20, 20, 20, 18, 19, 20, 18),
        trait_tag: "Midfield Maestro",
        passive_kind: PassiveKind::Maestro,
    },
    CardDef {
        id: "counter_gk",
        name: "Owen Quick",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::CounterPunchers),
        tier: 1,
        position: Position::Goalkeeper,
        secondary_positions: &[],
        age: 23,
        base_attributes: a(5, 8, 7, 5, 5, 5, 15, 10, 8, 11, 9, 9, 7, 9, 10),
        trait_tag: "Launch Master",
        passive_kind: PassiveKind::Keeper,
    },
    CardDef {
        id: "counter_winger",
        name: "Jules Traore",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::CounterPunchers),
        tier: 1,
        position: Position::RightWing,
        secondary_positions: &[Position::Striker],
        age: 20,
        base_attributes: a(10, 9, 11, 7, 7, 11, 4, 9, 10, 9, 9, 8, 12, 9, 8),
        trait_tag: "Breakaway Pacer",
        passive_kind: PassiveKind::Speedster,
    },
    CardDef {
        id: "counter_cb",
        name: "Jonas Falk",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::CounterPunchers),
        tier: 2,
        position: Position::CentreBack,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 26,
        base_attributes: a(7, 10, 8, 13, 13, 8, 6, 13, 9, 12, 12, 11, 11, 11, 13),
        trait_tag: "Deep Anchor",
        passive_kind: PassiveKind::Wall,
    },
    CardDef {
        id: "counter_target",
        name: "Sam Okafor",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::CounterPunchers),
        tier: 2,
        position: Position::Striker,
        secondary_positions: &[Position::LeftWing],
        age: 24,
        base_attributes: a(15, 10, 12, 8, 8, 10, 6, 11, 11, 13, 11, 10, 13, 11, 13),
        trait_tag: "Hold-Up Pivot",
        passive_kind: PassiveKind::Aerial,
    },
    CardDef {
        id: "counter_cm",
        name: "Reece Dalton",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::CounterPunchers),
        tier: 3,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 25,
        base_attributes: a(12, 15, 14, 14, 13, 13, 8, 14, 15, 14, 14, 12, 13, 15, 12),
        trait_tag: "Direct Launcher",
        passive_kind: PassiveKind::Catalyst,
    },
    CardDef {
        id: "counter_fb",
        name: "Timo Lang",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::CounterPunchers),
        tier: 3,
        position: Position::RightBack,
        secondary_positions: &[Position::RightWing, Position::CentreBack],
        age: 23,
        base_attributes: a(10, 13, 13, 14, 14, 16, 8, 13, 12, 13, 14, 12, 14, 14, 12),
        trait_tag: "Rapid Overlap",
        passive_kind: PassiveKind::Wingback,
    },
    CardDef {
        id: "counter_striker",
        name: "Nico Cruz",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::CounterPunchers),
        tier: 4,
        position: Position::Striker,
        secondary_positions: &[Position::RightWing],
        age: 25,
        base_attributes: a(18, 14, 16, 12, 12, 14, 10, 15, 15, 18, 15, 14, 17, 15, 17),
        trait_tag: "Spring-Loaded Poacher",
        passive_kind: PassiveKind::Poacher,
    },
    CardDef {
        id: "counter_am",
        name: "Pavel Novak",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::CounterPunchers),
        tier: 4,
        position: Position::AttackingMidfielder,
        secondary_positions: &[Position::CentreMidfielder],
        age: 24,
        base_attributes: a(16, 17, 17, 13, 13, 16, 10, 16, 18, 16, 15, 14, 16, 14, 13),
        trait_tag: "Transition Trigger",
        passive_kind: PassiveKind::Speedster,
    },
    CardDef {
        id: "counter_st",
        name: "Malik Diallo",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::CounterPunchers),
        tier: 5,
        position: Position::Striker,
        secondary_positions: &[Position::LeftWing, Position::RightWing],
        age: 26,
        base_attributes: a(20, 16, 18, 14, 14, 16, 12, 17, 17, 19, 17, 16, 19, 17, 19),
        trait_tag: "Counter King",
        passive_kind: PassiveKind::Speedster,
    },
    CardDef {
        id: "counter_wing",
        name: "Enzo Marchetti",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::CounterPunchers),
        tier: 6,
        position: Position::RightWing,
        secondary_positions: &[Position::Striker, Position::AttackingMidfielder],
        age: 27,
        base_attributes: a(20, 19, 20, 17, 17, 20, 14, 19, 20, 19, 19, 18, 20, 19, 18),
        trait_tag: "Direct Threat",
        passive_kind: PassiveKind::Trickster,
    },
    CardDef {
        id: "setpiece_gk",
        name: "Derek Stone",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::SetPieceGiants),
        tier: 1,
        position: Position::Goalkeeper,
        secondary_positions: &[],
        age: 28,
        base_attributes: a(5, 8, 7, 5, 5, 5, 14, 11, 8, 11, 9, 9, 7, 9, 10),
        trait_tag: "Wall of the Box",
        passive_kind: PassiveKind::Keeper,
    },
    CardDef {
        id: "setpiece_cb",
        name: "Bjorn Aker",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::SetPieceGiants),
        tier: 1,
        position: Position::CentreBack,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 27,
        base_attributes: a(5, 8, 6, 11, 11, 6, 4, 10, 7, 10, 10, 9, 9, 9, 12),
        trait_tag: "Corner Monster",
        passive_kind: PassiveKind::Aerial,
    },
    CardDef {
        id: "setpiece_cb2",
        name: "Tomas Kral",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::SetPieceGiants),
        tier: 2,
        position: Position::CentreBack,
        secondary_positions: &[Position::RightBack],
        age: 29,
        base_attributes: a(7, 10, 8, 13, 13, 8, 6, 12, 9, 12, 12, 11, 11, 11, 14),
        trait_tag: "Aerial Colossus",
        passive_kind: PassiveKind::Wall,
    },
    CardDef {
        id: "setpiece_st",
        name: "Big Joe Miller",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::SetPieceGiants),
        tier: 2,
        position: Position::Striker,
        secondary_positions: &[Position::AttackingMidfielder],
        age: 28,
        base_attributes: a(15, 10, 12, 8, 8, 10, 6, 11, 11, 13, 11, 10, 13, 11, 13),
        trait_tag: "Target Man",
        passive_kind: PassiveKind::Aerial,
    },
    CardDef {
        id: "setpiece_dm",
        name: "Hugo Mateus",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::SetPieceGiants),
        tier: 3,
        position: Position::DefensiveMidfielder,
        secondary_positions: &[Position::CentreBack],
        age: 26,
        base_attributes: a(10, 14, 12, 15, 15, 11, 8, 14, 13, 14, 14, 13, 12, 14, 14),
        trait_tag: "Set-Piece Shield",
        passive_kind: PassiveKind::Enforcer,
    },
    CardDef {
        id: "setpiece_lw",
        name: "Callum Fox",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::SetPieceGiants),
        tier: 3,
        position: Position::LeftWing,
        secondary_positions: &[Position::RightWing],
        age: 24,
        base_attributes: a(14, 13, 15, 11, 11, 16, 8, 13, 14, 13, 13, 12, 15, 13, 12),
        trait_tag: "Dead-Ball Deliverer",
        passive_kind: PassiveKind::SetPiece,
    },
    CardDef {
        id: "setpiece_st2",
        name: "Dario Vinti",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::SetPieceGiants),
        tier: 4,
        position: Position::Striker,
        secondary_positions: &[Position::LeftWing],
        age: 27,
        base_attributes: a(18, 14, 16, 12, 12, 14, 10, 15, 15, 17, 15, 14, 17, 15, 18),
        trait_tag: "Header Merchant",
        passive_kind: PassiveKind::Aerial,
    },
    CardDef {
        id: "setpiece_cm",
        name: "Mikael Ruud",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::SetPieceGiants),
        tier: 4,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::AttackingMidfielder],
        age: 28,
        base_attributes: a(14, 17, 16, 16, 15, 15, 10, 16, 17, 16, 16, 14, 15, 17, 14),
        trait_tag: "Long-Throw Specialist",
        passive_kind: PassiveKind::SetPiece,
    },
    CardDef {
        id: "setpiece_am",
        name: "Arkaitz Zubi",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::SetPieceGiants),
        tier: 5,
        position: Position::AttackingMidfielder,
        secondary_positions: &[Position::Striker],
        age: 26,
        base_attributes: a(18, 19, 19, 15, 15, 18, 12, 18, 20, 18, 17, 16, 18, 16, 15),
        trait_tag: "Aerial Playmaker",
        passive_kind: PassiveKind::Aerial,
    },
    CardDef {
        id: "setpiece_titan",
        name: "Andrei Dragun",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::SetPieceGiants),
        tier: 6,
        position: Position::Striker,
        secondary_positions: &[Position::LeftWing],
        age: 29,
        base_attributes: a(20, 18, 20, 16, 16, 18, 14, 19, 19, 20, 19, 18, 20, 19, 20),
        trait_tag: "Set-Piece Titan",
        passive_kind: PassiveKind::Finisher,
    },
    CardDef {
        id: "shithouse_gk",
        name: "Tommy Banks",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::Shithousers),
        tier: 1,
        position: Position::Goalkeeper,
        secondary_positions: &[],
        age: 30,
        base_attributes: a(5, 8, 7, 5, 5, 5, 14, 10, 8, 12, 9, 9, 7, 9, 10),
        trait_tag: "Time Waster",
        passive_kind: PassiveKind::Keeper,
    },
    CardDef {
        id: "shithouse_cb",
        name: "Vince Marlow",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::Shithousers),
        tier: 1,
        position: Position::CentreBack,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 28,
        base_attributes: a(5, 8, 6, 11, 11, 6, 4, 11, 7, 10, 10, 9, 9, 9, 11),
        trait_tag: "Niggling Marker",
        passive_kind: PassiveKind::Enforcer,
    },
    CardDef {
        id: "shithouse_dm",
        name: "Rafa Breaker",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Shithousers),
        tier: 2,
        position: Position::DefensiveMidfielder,
        secondary_positions: &[Position::CentreMidfielder],
        age: 27,
        base_attributes: a(8, 12, 10, 13, 13, 9, 6, 12, 11, 12, 12, 11, 10, 12, 12),
        trait_tag: "Tactical Foul Merchant",
        passive_kind: PassiveKind::Destroyer,
    },
    CardDef {
        id: "shithouse_fb",
        name: "Luca Cardio",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Shithousers),
        tier: 2,
        position: Position::RightBack,
        secondary_positions: &[Position::LeftBack],
        age: 25,
        base_attributes: a(8, 11, 11, 12, 12, 14, 6, 11, 10, 11, 12, 10, 12, 12, 10),
        trait_tag: "Sly Shirt Puller",
        passive_kind: PassiveKind::Anchor,
    },
    CardDef {
        id: "shithouse_cm",
        name: "Jack Slater",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::Shithousers),
        tier: 3,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 26,
        base_attributes: a(12, 15, 14, 14, 13, 13, 8, 14, 16, 14, 14, 12, 13, 14, 12),
        trait_tag: "Wind-Up Specialist",
        passive_kind: PassiveKind::Presser,
    },
    CardDef {
        id: "shithouse_st",
        name: "Viktor Rask",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::Shithousers),
        tier: 3,
        position: Position::Striker,
        secondary_positions: &[Position::AttackingMidfielder],
        age: 25,
        base_attributes: a(16, 12, 14, 10, 10, 12, 8, 13, 13, 15, 13, 12, 15, 13, 16),
        trait_tag: "Elbow Merchant",
        passive_kind: PassiveKind::Antagonist,
    },
    CardDef {
        id: "shithouse_lb",
        name: "Marco Toselli",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Shithousers),
        tier: 4,
        position: Position::LeftBack,
        secondary_positions: &[Position::LeftWing],
        age: 26,
        base_attributes: a(12, 15, 15, 16, 17, 17, 10, 15, 14, 15, 16, 14, 16, 16, 14),
        trait_tag: "Touchline Pest",
        passive_kind: PassiveKind::Presser,
    },
    CardDef {
        id: "shithouse_cm2",
        name: "Dylan Price",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::Shithousers),
        tier: 4,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::AttackingMidfielder],
        age: 24,
        base_attributes: a(14, 18, 16, 16, 15, 15, 10, 16, 17, 16, 16, 14, 15, 16, 14),
        trait_tag: "Yellow-Card Magnet",
        passive_kind: PassiveKind::Engine,
    },
    CardDef {
        id: "shithouse_dm2",
        name: "Sergio Ruin",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Shithousers),
        tier: 5,
        position: Position::DefensiveMidfielder,
        secondary_positions: &[Position::CentreBack],
        age: 29,
        base_attributes: a(14, 19, 16, 19, 18, 15, 12, 18, 17, 18, 18, 17, 16, 18, 18),
        trait_tag: "Midfield Bouncer",
        passive_kind: PassiveKind::Antagonist,
    },
    CardDef {
        id: "shithouse_captain",
        name: "Frank Mercer",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::Shithousers),
        tier: 6,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 31,
        base_attributes: a(18, 20, 20, 20, 19, 19, 14, 20, 20, 20, 20, 18, 19, 20, 18),
        trait_tag: "Dark-Arts General",
        passive_kind: PassiveKind::Antagonist,
    },
    CardDef {
        id: "wonder_gk",
        name: "Leo Park",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::Wonderkids),
        tier: 1,
        position: Position::Goalkeeper,
        secondary_positions: &[],
        age: 18,
        base_attributes: a(5, 8, 7, 5, 5, 5, 14, 10, 8, 12, 9, 9, 7, 9, 10),
        trait_tag: "Academy Prodigy",
        passive_kind: PassiveKind::Keeper,
    },
    CardDef {
        id: "wonder_cm",
        name: "Eli Vega",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Wonderkids),
        tier: 1,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::AttackingMidfielder],
        age: 17,
        base_attributes: a(8, 11, 10, 10, 9, 9, 4, 11, 11, 10, 10, 8, 9, 10, 8),
        trait_tag: "Teen Metronome",
        passive_kind: PassiveKind::Prospect,
    },
    CardDef {
        id: "wonder_rw",
        name: "Noah Lind",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::Wonderkids),
        tier: 2,
        position: Position::RightWing,
        secondary_positions: &[Position::LeftWing, Position::Striker],
        age: 18,
        base_attributes: a(13, 11, 13, 9, 9, 13, 6, 11, 12, 11, 11, 10, 13, 11, 10),
        trait_tag: "Dazzling Teen",
        passive_kind: PassiveKind::Speedster,
    },
    CardDef {
        id: "wonder_cb",
        name: "Ewan Ross",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::Wonderkids),
        tier: 2,
        position: Position::CentreBack,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 19,
        base_attributes: a(7, 10, 8, 13, 14, 8, 6, 12, 9, 12, 12, 11, 11, 11, 13),
        trait_tag: "Composed Kid",
        passive_kind: PassiveKind::Anchor,
    },
    CardDef {
        id: "wonder_am",
        name: "Mateo Rey",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Wonderkids),
        tier: 3,
        position: Position::AttackingMidfielder,
        secondary_positions: &[Position::LeftWing],
        age: 19,
        base_attributes: a(14, 16, 15, 11, 11, 14, 8, 14, 15, 14, 13, 12, 14, 12, 11),
        trait_tag: "Next Big Thing",
        passive_kind: PassiveKind::Trickster,
    },
    CardDef {
        id: "wonder_st",
        name: "Felix Hart",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::Wonderkids),
        tier: 3,
        position: Position::Striker,
        secondary_positions: &[Position::RightWing],
        age: 18,
        base_attributes: a(16, 12, 14, 10, 10, 12, 8, 13, 13, 16, 13, 12, 15, 13, 15),
        trait_tag: "Golden Boot Prospect",
        passive_kind: PassiveKind::Poacher,
    },
    CardDef {
        id: "wonder_lb",
        name: "Theo Marsh",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::Wonderkids),
        tier: 4,
        position: Position::LeftBack,
        secondary_positions: &[Position::LeftWing],
        age: 19,
        base_attributes: a(12, 15, 15, 16, 17, 17, 10, 15, 14, 15, 16, 14, 16, 16, 14),
        trait_tag: "Flying Full-Back",
        passive_kind: PassiveKind::Wingback,
    },
    CardDef {
        id: "wonder_cm2",
        name: "Iker Sol",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Wonderkids),
        tier: 4,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 20,
        base_attributes: a(14, 17, 16, 16, 15, 15, 10, 16, 17, 16, 16, 14, 15, 17, 14),
        trait_tag: "Midfield Prodigy",
        passive_kind: PassiveKind::Playmaker,
    },
    CardDef {
        id: "wonder_am2",
        name: "Luka Nyberg",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::Wonderkids),
        tier: 5,
        position: Position::AttackingMidfielder,
        secondary_positions: &[Position::Striker, Position::CentreMidfielder],
        age: 20,
        base_attributes: a(18, 20, 19, 15, 15, 18, 12, 18, 19, 18, 17, 16, 18, 16, 15),
        trait_tag: "Generational Talent",
        passive_kind: PassiveKind::Maestro,
    },
    CardDef {
        id: "wonder_st2",
        name: "Alexei Varga",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Wonderkids),
        tier: 6,
        position: Position::Striker,
        secondary_positions: &[Position::LeftWing, Position::AttackingMidfielder],
        age: 20,
        base_attributes: a(20, 18, 20, 16, 16, 18, 14, 19, 19, 20, 19, 18, 20, 19, 20),
        trait_tag: "Wonderkid Phenom",
        passive_kind: PassiveKind::Finisher,
    },
    CardDef {
        id: "cat_gk",
        name: "Gino Conti",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Catenaccio),
        tier: 1,
        position: Position::Goalkeeper,
        secondary_positions: &[],
        age: 28,
        base_attributes: a(5, 8, 7, 5, 5, 5, 14, 11, 8, 11, 9, 9, 7, 9, 10),
        trait_tag: "Old-School Keeper",
        passive_kind: PassiveKind::Keeper,
    },
    CardDef {
        id: "cat_cb",
        name: "Alessio Ferri",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Catenaccio),
        tier: 1,
        position: Position::CentreBack,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 27,
        base_attributes: a(5, 8, 6, 12, 11, 6, 4, 10, 7, 10, 10, 9, 9, 9, 11),
        trait_tag: "No-Nonsense Stopper",
        passive_kind: PassiveKind::Anchor,
    },
    CardDef {
        id: "cat_rb",
        name: "Gianni Moretti",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Catenaccio),
        tier: 2,
        position: Position::RightBack,
        secondary_positions: &[Position::CentreBack],
        age: 26,
        base_attributes: a(8, 11, 11, 12, 13, 13, 6, 11, 10, 11, 12, 10, 12, 12, 10),
        trait_tag: "Lockdown Full-Back",
        passive_kind: PassiveKind::Anchor,
    },
    CardDef {
        id: "cat_dm",
        name: "Sergio Neri",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Catenaccio),
        tier: 2,
        position: Position::DefensiveMidfielder,
        secondary_positions: &[Position::CentreBack],
        age: 29,
        base_attributes: a(8, 12, 10, 14, 12, 9, 6, 12, 11, 12, 12, 11, 10, 12, 12),
        trait_tag: "Deep Screen",
        passive_kind: PassiveKind::Wall,
    },
    CardDef {
        id: "cat_cb2",
        name: "Luca Ferraro",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Catenaccio),
        tier: 3,
        position: Position::CentreBack,
        secondary_positions: &[Position::RightBack],
        age: 30,
        base_attributes: a(9, 12, 10, 15, 16, 10, 8, 14, 11, 14, 14, 13, 13, 13, 15),
        trait_tag: "Chain Defender",
        passive_kind: PassiveKind::Wall,
    },
    CardDef {
        id: "cat_lb",
        name: "Paolo Greco",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Catenaccio),
        tier: 3,
        position: Position::LeftBack,
        secondary_positions: &[Position::CentreBack],
        age: 25,
        base_attributes: a(10, 13, 13, 14, 14, 16, 8, 13, 12, 13, 14, 12, 14, 14, 12),
        trait_tag: "Tucked-In Full-Back",
        passive_kind: PassiveKind::Anchor,
    },
    CardDef {
        id: "cat_dm2",
        name: "Marco Fiore",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Catenaccio),
        tier: 4,
        position: Position::DefensiveMidfielder,
        secondary_positions: &[Position::CentreMidfielder],
        age: 28,
        base_attributes: a(12, 17, 14, 17, 16, 13, 10, 16, 15, 16, 16, 15, 14, 16, 16),
        trait_tag: "Midfield Wall",
        passive_kind: PassiveKind::Destroyer,
    },
    CardDef {
        id: "cat_cm",
        name: "Nico Lombardi",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Catenaccio),
        tier: 4,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 27,
        base_attributes: a(14, 17, 16, 16, 15, 15, 10, 17, 17, 16, 16, 14, 15, 16, 14),
        trait_tag: "Safe-Hands Midfielder",
        passive_kind: PassiveKind::Recycler,
    },
    CardDef {
        id: "cat_cb3",
        name: "Vittorio Sanna",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Catenaccio),
        tier: 5,
        position: Position::CentreBack,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 31,
        base_attributes: a(13, 16, 14, 19, 20, 14, 12, 18, 15, 18, 18, 17, 17, 17, 19),
        trait_tag: "Catenaccio Captain",
        passive_kind: PassiveKind::Wall,
    },
    CardDef {
        id: "cat_st",
        name: "Roberto Valli",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::Catenaccio),
        tier: 6,
        position: Position::Striker,
        secondary_positions: &[Position::LeftWing],
        age: 29,
        base_attributes: a(20, 18, 20, 16, 16, 18, 14, 19, 19, 20, 19, 18, 20, 19, 20),
        trait_tag: "Lone Counter Target",
        passive_kind: PassiveKind::Finisher,
    },
    CardDef {
        id: "wing_gk",
        name: "Ben Chambers",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::WingPlay),
        tier: 1,
        position: Position::Goalkeeper,
        secondary_positions: &[],
        age: 24,
        base_attributes: a(5, 8, 7, 5, 5, 5, 15, 10, 8, 11, 9, 9, 7, 9, 10),
        trait_tag: "Wide Distribution",
        passive_kind: PassiveKind::Keeper,
    },
    CardDef {
        id: "wing_lw",
        name: "Jamie Fleet",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::WingPlay),
        tier: 1,
        position: Position::LeftWing,
        secondary_positions: &[Position::AttackingMidfielder, Position::LeftBack],
        age: 22,
        base_attributes: a(10, 9, 12, 7, 7, 11, 4, 9, 10, 9, 9, 8, 11, 9, 8),
        trait_tag: "Touchline Flyer",
        passive_kind: PassiveKind::Speedster,
    },
    CardDef {
        id: "wing_rb",
        name: "Finlay Ross",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::WingPlay),
        tier: 2,
        position: Position::RightBack,
        secondary_positions: &[Position::RightWing],
        age: 23,
        base_attributes: a(8, 11, 11, 12, 12, 14, 6, 11, 10, 11, 12, 10, 12, 12, 10),
        trait_tag: "Overlapping Full-Back",
        passive_kind: PassiveKind::Wingback,
    },
    CardDef {
        id: "wing_rw",
        name: "Marco Vela",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::WingPlay),
        tier: 2,
        position: Position::RightWing,
        secondary_positions: &[Position::Striker],
        age: 23,
        base_attributes: a(12, 11, 13, 9, 9, 13, 6, 11, 12, 11, 11, 10, 14, 11, 10),
        trait_tag: "Right-Side Menace",
        passive_kind: PassiveKind::Trickster,
    },
    CardDef {
        id: "wing_lw2",
        name: "Oskar Lind",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::WingPlay),
        tier: 3,
        position: Position::LeftWing,
        secondary_positions: &[Position::Striker],
        age: 24,
        base_attributes: a(14, 13, 16, 11, 11, 15, 8, 13, 14, 13, 13, 12, 15, 13, 12),
        trait_tag: "Crossing Specialist",
        passive_kind: PassiveKind::Trickster,
    },
    CardDef {
        id: "wing_lb",
        name: "Tom Ash",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::WingPlay),
        tier: 3,
        position: Position::LeftBack,
        secondary_positions: &[Position::CentreBack],
        age: 25,
        base_attributes: a(10, 13, 13, 14, 14, 15, 8, 13, 12, 13, 14, 12, 15, 14, 12),
        trait_tag: "Marathon Full-Back",
        passive_kind: PassiveKind::Wingback,
    },
    CardDef {
        id: "wing_rw2",
        name: "Diego Luna",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::WingPlay),
        tier: 4,
        position: Position::RightWing,
        secondary_positions: &[Position::AttackingMidfielder],
        age: 25,
        base_attributes: a(17, 15, 17, 13, 13, 17, 10, 15, 16, 15, 15, 14, 17, 15, 14),
        trait_tag: "Wing Wizard",
        passive_kind: PassiveKind::Catalyst,
    },
    CardDef {
        id: "wing_cm",
        name: "Sami Berg",
        nationality: Nationality::Norrland,
        tribe: Some(Tribe::WingPlay),
        tier: 4,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::AttackingMidfielder],
        age: 25,
        base_attributes: a(14, 17, 16, 16, 15, 15, 10, 16, 17, 16, 16, 14, 15, 17, 14),
        trait_tag: "Wide-Switch Maestro",
        passive_kind: PassiveKind::Playmaker,
    },
    CardDef {
        id: "wing_lw3",
        name: "Theo Vance",
        nationality: Nationality::Albion,
        tribe: Some(Tribe::WingPlay),
        tier: 5,
        position: Position::LeftWing,
        secondary_positions: &[Position::Striker],
        age: 26,
        base_attributes: a(19, 17, 19, 15, 15, 19, 12, 17, 18, 17, 17, 16, 19, 17, 16),
        trait_tag: "Wing-Play Talisman",
        passive_kind: PassiveKind::Trickster,
    },
    CardDef {
        id: "wing_st",
        name: "Rafael Costa",
        nationality: Nationality::Esperia,
        tribe: Some(Tribe::WingPlay),
        tier: 6,
        position: Position::Striker,
        secondary_positions: &[Position::RightWing],
        age: 28,
        base_attributes: a(20, 18, 20, 16, 16, 18, 14, 19, 19, 20, 19, 18, 20, 19, 20),
        trait_tag: "Aerial Wing Target",
        passive_kind: PassiveKind::Aerial,
    },
    CardDef {
        id: "neutral_gk_t1",
        name: "Safe-Hands Sam",
        nationality: Nationality::Albion,
        tribe: None,
        tier: 1,
        position: Position::Goalkeeper,
        secondary_positions: &[],
        age: 26,
        base_attributes: a(5, 8, 7, 5, 5, 5, 14, 10, 8, 12, 9, 9, 7, 9, 10),
        trait_tag: "Reliable Hands",
        passive_kind: PassiveKind::Keeper,
    },
    CardDef {
        id: "neutral_util_t1",
        name: "Ola Nord",
        nationality: Nationality::Norrland,
        tribe: None,
        tier: 1,
        position: Position::CentreBack,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 25,
        base_attributes: a(5, 8, 6, 11, 11, 6, 4, 11, 7, 10, 10, 9, 9, 9, 11),
        trait_tag: "Utility Anchor",
        passive_kind: PassiveKind::Anchor,
    },
    CardDef {
        id: "neutral_gk_t2",
        name: "Petri Valo",
        nationality: Nationality::Esperia,
        tribe: None,
        tier: 2,
        position: Position::Goalkeeper,
        secondary_positions: &[],
        age: 27,
        base_attributes: a(7, 10, 9, 7, 7, 7, 16, 12, 10, 14, 11, 11, 9, 11, 12),
        trait_tag: "Steady Custodian",
        passive_kind: PassiveKind::Keeper,
    },
    CardDef {
        id: "neutral_util_t2",
        name: "Luke Hale",
        nationality: Nationality::Albion,
        tribe: None,
        tier: 2,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::DefensiveMidfielder, Position::AttackingMidfielder],
        age: 26,
        base_attributes: a(10, 13, 12, 12, 11, 11, 6, 13, 13, 12, 12, 10, 11, 12, 10),
        trait_tag: "Midfield Glue",
        passive_kind: PassiveKind::Recycler,
    },
    CardDef {
        id: "neutral_gk_t3",
        name: "Nils Ek",
        nationality: Nationality::Norrland,
        tribe: None,
        tier: 3,
        position: Position::Goalkeeper,
        secondary_positions: &[],
        age: 28,
        base_attributes: a(9, 12, 11, 9, 9, 9, 19, 14, 12, 15, 13, 13, 11, 13, 14),
        trait_tag: "Shot Stopper",
        passive_kind: PassiveKind::Keeper,
    },
    CardDef {
        id: "neutral_util_t3",
        name: "Rui Marco",
        nationality: Nationality::Esperia,
        tribe: None,
        tier: 3,
        position: Position::LeftBack,
        secondary_positions: &[Position::RightBack, Position::DefensiveMidfielder],
        age: 26,
        base_attributes: a(10, 13, 13, 14, 15, 15, 8, 13, 12, 13, 14, 12, 14, 14, 12),
        trait_tag: "Versatile Full-Back",
        passive_kind: PassiveKind::Anchor,
    },
    CardDef {
        id: "neutral_gk_t4",
        name: "Clive Mason",
        nationality: Nationality::Albion,
        tribe: None,
        tier: 4,
        position: Position::Goalkeeper,
        secondary_positions: &[],
        age: 29,
        base_attributes: a(11, 14, 13, 11, 11, 11, 20, 16, 14, 17, 15, 15, 13, 15, 16),
        trait_tag: "Commanding Keeper",
        passive_kind: PassiveKind::Keeper,
    },
    CardDef {
        id: "neutral_util_t4",
        name: "Freja Lind",
        nationality: Nationality::Norrland,
        tribe: None,
        tier: 4,
        position: Position::CentreMidfielder,
        secondary_positions: &[Position::DefensiveMidfielder],
        age: 27,
        base_attributes: a(14, 17, 16, 16, 15, 15, 10, 16, 18, 16, 16, 14, 15, 16, 14),
        trait_tag: "All-Round Engine",
        passive_kind: PassiveKind::Engine,
    },
    CardDef {
        id: "neutral_gk_t5",
        name: "Dario Porta",
        nationality: Nationality::Esperia,
        tribe: None,
        tier: 5,
        position: Position::Goalkeeper,
        secondary_positions: &[],
        age: 30,
        base_attributes: a(13, 16, 15, 13, 13, 13, 20, 19, 16, 19, 17, 17, 15, 17, 18),
        trait_tag: "Elite Guardian",
        passive_kind: PassiveKind::Keeper,
    },
    CardDef {
        id: "neutral_util_t6",
        name: "Gunnar Holm",
        nationality: Nationality::Norrland,
        tribe: None,
        tier: 6,
        position: Position::CentreBack,
        secondary_positions: &[Position::DefensiveMidfielder, Position::Striker],
        age: 30,
        base_attributes: a(15, 18, 16, 20, 20, 16, 14, 20, 17, 20, 20, 19, 19, 19, 20),
        trait_tag: "Talisman Defender",
        passive_kind: PassiveKind::Wall,
    },
];

/// Look up a card definition by fixed id.
pub fn card_def(id: &str) -> Option<&'static CardDef> {
    CARD_POOL.iter().find(|definition| definition.id == id)
}

/// True when a card belongs to the active lobby pool (active tribe or Neutral).
pub fn card_in_active_pool(definition: &CardDef, active_tribes: &[Tribe]) -> bool {
    match definition.tribe {
        None => true,
        Some(tribe) => active_tribes.contains(&tribe),
    }
}

/// Recompute the effective attributes of a card instance: base + passive
/// (doubled In-Form) + In-Form flat bonus + Wonderkid growth + permanent
/// bonuses from hero powers, capped at 20.
pub fn compute_attributes(
    definition: &CardDef,
    in_form: bool,
    growth_level: u8,
    permanent_bonus: &[u8; 15],
) -> Attributes {
    let mut values: [i16; 15] = definition.base_attributes.values().map(i16::from);

    let passive_multiplier = if in_form {
        i16::from(IN_FORM_PASSIVE_MULTIPLIER)
    } else {
        1
    };
    for (attr, amount) in definition.passive_kind.attr_bonuses() {
        values[attr.index()] += i16::from(*amount) * passive_multiplier;
    }

    if in_form {
        for value in values.iter_mut() {
            *value += i16::from(IN_FORM_ATTRIBUTE_BONUS);
        }
    }

    if definition.tribe == Some(Tribe::Wonderkids) {
        let key_attrs = key_attr_ids(definition.position);
        for _ in 0..growth_level {
            for attr in key_attrs {
                values[attr.index()] += 1;
            }
        }
    }

    for (index, bonus) in permanent_bonus.iter().enumerate() {
        values[index] += i16::from(*bonus);
    }

    let clamped: [u8; 15] = std::array::from_fn(|index| {
        values[index].clamp(
            i16::from(crate::attributes::MIN_ATTRIBUTE),
            i16::from(crate::attributes::MAX_ATTRIBUTE),
        ) as u8
    });
    Attributes::from_values(clamped)
}

/// A drafted player. Instances carry their own computed attributes so hero
/// bonuses, fusion and Wonderkid growth survive across rounds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardInstance {
    pub id: u32,
    pub def_id: String,
    pub position: Position,
    pub in_form: bool,
    pub growth_level: u8,
    pub permanent_bonus: [u8; 15],
    pub attributes: Attributes,
}

impl CardInstance {
    pub fn new(id: u32, definition: &CardDef) -> Self {
        let permanent_bonus = [0u8; 15];
        let attributes = compute_attributes(definition, false, 0, &permanent_bonus);
        Self {
            id,
            def_id: definition.id.to_string(),
            position: definition.position,
            in_form: false,
            growth_level: 0,
            permanent_bonus,
            attributes,
        }
    }

    pub fn dreg(id: u32, position: Position) -> Self {
        let mut attributes = Attributes {
            finishing: DREG_RATING,
            passing: DREG_RATING,
            dribbling: DREG_RATING,
            tackling: DREG_RATING,
            marking: DREG_RATING,
            crossing: DREG_RATING,
            goalkeeping: DREG_RATING,
            decisions: DREG_RATING,
            vision: DREG_RATING,
            composure: DREG_RATING,
            work_rate: DREG_RATING,
            leadership: DREG_RATING,
            pace: DREG_RATING,
            stamina: DREG_RATING,
            strength: DREG_RATING,
        };
        if position == Position::Goalkeeper {
            AttrId::Goalkeeping.add(&mut attributes, 1);
        }
        Self {
            id,
            def_id: DREG_ID.to_string(),
            position,
            in_form: false,
            growth_level: 0,
            permanent_bonus: [0u8; 15],
            attributes,
        }
    }

    pub fn is_dreg(&self) -> bool {
        self.def_id == DREG_ID
    }

    pub fn def(&self) -> Option<&'static CardDef> {
        card_def(&self.def_id)
    }

    pub fn recompute(&mut self) {
        if let Some(definition) = self.def() {
            self.position = definition.position;
            self.attributes = compute_attributes(
                definition,
                self.in_form,
                self.growth_level,
                &self.permanent_bonus,
            );
        }
    }

    pub fn display_name(&self) -> String {
        if let Some(definition) = self.def() {
            if self.in_form {
                format!("{} ★", definition.name)
            } else {
                definition.name.to_string()
            }
        } else {
            format!("Academy Dreg ({})", self.position.code())
        }
    }

    pub fn name(&self) -> String {
        self.def()
            .map(|definition| definition.name.to_string())
            .unwrap_or_else(|| "Academy Dreg".to_string())
    }

    pub fn tier(&self) -> u8 {
        self.def().map(|definition| definition.tier).unwrap_or(0)
    }

    pub fn age(&self) -> u8 {
        self.def().map(|definition| definition.age).unwrap_or(30)
    }

    pub fn tribe(&self) -> Option<Tribe> {
        self.def().and_then(|definition| definition.tribe)
    }

    pub fn trait_tag(&self) -> &'static str {
        self.def()
            .map(|definition| definition.trait_tag)
            .unwrap_or("Academy Filler")
    }

    pub fn passive_text(&self) -> String {
        self.def()
            .map(|definition| definition.passive_kind.description(self.in_form))
            .unwrap_or_else(|| "No tribe. No sell value.".to_string())
    }

    /// Position-weighted overall rating on the familiar 1–20 scale.
    pub fn overall(&self) -> u8 {
        let ability = u16::from(self.attributes.position_ability(self.position));
        ((ability + 5) / 10).clamp(1, 20) as u8
    }

    pub fn key_attributes(&self) -> [(&'static str, u8); 4] {
        let ids = key_attr_ids(self.position);
        [
            (ids[0].label(), ids[0].get(&self.attributes)),
            (ids[1].label(), ids[1].get(&self.attributes)),
            (ids[2].label(), ids[2].get(&self.attributes)),
            (ids[3].label(), ids[3].get(&self.attributes)),
        ]
    }

    pub fn secondary_positions(&self) -> &'static [Position] {
        self.def()
            .map(|definition| definition.secondary_positions)
            .unwrap_or(&[])
    }
}
