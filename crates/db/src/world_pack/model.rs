//! Serde types for the five-file JSON world pack.
//!
//! These types are deliberately separate from `sim_core`'s in-memory world.
//! Packs use human-readable string slugs for every reference, while the
//! simulation and SQLite use dense numeric ids. Keeping the wire format in its
//! own module means the engine never learns about files, slugs, or import
//! defaults.
//!
//! Numeric fields are stored as wider signed integers here so the validator can
//! report out-of-range values as structured errors instead of letting Serde
//! reject the whole file at parse time.

use serde::{Deserialize, Serialize};
use sim_core::{Attributes, Color, HiddenAttributes, PlayerArchetype, Position};

/// The five files that make up schema version 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PackFile {
    Manifest,
    Nations,
    Leagues,
    Clubs,
    Players,
}

impl PackFile {
    pub const ALL: [Self; 5] = [
        Self::Manifest,
        Self::Nations,
        Self::Leagues,
        Self::Clubs,
        Self::Players,
    ];

    pub fn file_name(self) -> &'static str {
        match self {
            Self::Manifest => "manifest.json",
            Self::Nations => "nations.json",
            Self::Leagues => "leagues.json",
            Self::Clubs => "clubs.json",
            Self::Players => "players.json",
        }
    }
}

impl std::fmt::Display for PackFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.file_name())
    }
}

/// A parsed world pack directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorldPackFiles {
    pub manifest: PackManifest,
    pub nations: Vec<PackNation>,
    pub leagues: Vec<PackLeague>,
    pub clubs: Vec<PackClub>,
    pub players: Vec<PackPlayer>,
}

/// `manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackManifest {
    /// Pack schema version. Version 1 is the only version this build reads.
    pub schema_version: i64,
    /// Stable, URL-safe identifier for the pack itself.
    pub pack_id: String,
    pub name: String,
    #[serde(default = "default_author")]
    pub author: String,
    /// First matchday date in `YYYY-MM-DD` form.
    pub start_date: String,
    #[serde(default = "default_currency")]
    pub currency: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub seed: u64,
    /// Season start year. When absent it is derived from `start_date`.
    #[serde(default)]
    pub season_start_year: Option<i64>,
}

fn default_author() -> String {
    "Unknown".to_string()
}

fn default_currency() -> String {
    "GBP".to_string()
}

/// `nations.json` entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackNation {
    /// Slug, unique within this file.
    pub id: String,
    pub name: String,
    /// Short code, unique within this file. Exported as lowercase slug.
    pub code: String,
    pub reputation: i64,
    /// Optional regen quality; older v1 packs omit it and backfill from rep.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub regen_quality: Option<i64>,
}

/// `leagues.json` entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackLeague {
    pub id: String,
    pub nation_id: String,
    pub name: String,
    pub tier: i64,
    pub reputation: i64,
    pub promotion_spots: i64,
    pub relegation_spots: i64,
    /// Optional link to the league above. `null` means the pack does not
    /// describe an explicit link.
    #[serde(default)]
    pub promotion_league_id: Option<String>,
    /// Optional link to the league below.
    #[serde(default)]
    pub relegation_league_id: Option<String>,
}

/// `clubs.json` entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackClub {
    pub id: String,
    pub league_id: String,
    pub nation_id: String,
    pub name: String,
    pub short_name: String,
    pub reputation: i64,
    pub balance: i64,
    pub wage_budget: i64,
    pub stadium: PackStadium,
    pub colors: PackClubColors,
    /// Optional visual identity fields. Older v1 packs omit all of them and
    /// receive deterministic defaults seeded from the club's numeric id and
    /// home colours on import.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge_shape: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge_pattern: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge_motif: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home_kit_pattern: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away_primary_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away_secondary_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub away_kit_pattern: Option<String>,
    /// Optional established year printed on the badge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge_established: Option<i64>,
    /// Optional short inscription printed on the badge.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub badge_text: Option<String>,
    /// Optional identity block. Older v1 packs omit it and receive deterministic
    /// defaults on import.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<PackClubIdentity>,
    /// Optional club captain player slug. Omitted packs get deterministic
    /// captains on import.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captain_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vice_captain_id: Option<String>,
    /// Optional asymmetric club charter. Older v1 packs omit it and receive a
    /// deterministic charter backfill on import.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charter: Option<String>,
}

/// Optional club identity fields on the v1 wire format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackClubIdentity {
    pub preset: String,
    pub possession: i64,
    pub pressing: i64,
    pub tempo: i64,
    pub attacking_risk: i64,
    pub squad_ethos: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackStadium {
    pub name: String,
    pub capacity: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackClubColors {
    /// `#RRGGBB`.
    pub primary: String,
    /// `#RRGGBB`.
    pub secondary: String,
}

/// `players.json` entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackPlayer {
    pub id: String,
    /// `null` or omitted means a free agent.
    #[serde(default)]
    pub club_id: Option<String>,
    pub nation_id: String,
    pub name: String,
    pub age: i64,
    /// Canonical snake_case position name. Short CM codes are accepted on import.
    pub position: String,
    #[serde(default)]
    pub squad_number: Option<i64>,
    pub attributes: PackAttributes,
    /// Optional hidden attributes. Omitted values are derived deterministically
    /// from the visible attributes, position, and age.
    #[serde(default)]
    pub hidden: Option<PackHiddenAttributes>,
    #[serde(default)]
    pub morale: Option<i64>,
    #[serde(default)]
    pub form: Option<i64>,
    #[serde(default)]
    pub fitness: Option<i64>,
    #[serde(default)]
    pub wage: Option<i64>,
    #[serde(default)]
    pub contract_expires: Option<String>,
    #[serde(default)]
    pub archetype: Option<String>,
    /// `senior` or `academy`. Omitted on older v1 packs, where every player is
    /// treated as a senior player and the importer seeds a fresh academy.
    #[serde(default)]
    pub squad_tier: Option<String>,
    /// Visible personality traits. Omitted v1 packs get deterministic traits
    /// seeded during import.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub traits: Vec<String>,
}

/// Visible attributes, all `1..=20`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackAttributes {
    pub finishing: i64,
    pub passing: i64,
    pub dribbling: i64,
    pub tackling: i64,
    pub marking: i64,
    pub crossing: i64,
    pub goalkeeping: i64,
    pub decisions: i64,
    pub vision: i64,
    pub composure: i64,
    pub work_rate: i64,
    pub leadership: i64,
    pub pace: i64,
    pub stamina: i64,
    pub strength: i64,
}

impl PackAttributes {
    pub fn from_attributes(attributes: Attributes) -> Self {
        Self {
            finishing: i64::from(attributes.finishing),
            passing: i64::from(attributes.passing),
            dribbling: i64::from(attributes.dribbling),
            tackling: i64::from(attributes.tackling),
            marking: i64::from(attributes.marking),
            crossing: i64::from(attributes.crossing),
            goalkeeping: i64::from(attributes.goalkeeping),
            decisions: i64::from(attributes.decisions),
            vision: i64::from(attributes.vision),
            composure: i64::from(attributes.composure),
            work_rate: i64::from(attributes.work_rate),
            leadership: i64::from(attributes.leadership),
            pace: i64::from(attributes.pace),
            stamina: i64::from(attributes.stamina),
            strength: i64::from(attributes.strength),
        }
    }

    /// Entries in editor / validation order.
    pub fn entries(&self) -> [(&'static str, i64); 15] {
        [
            ("finishing", self.finishing),
            ("passing", self.passing),
            ("dribbling", self.dribbling),
            ("tackling", self.tackling),
            ("marking", self.marking),
            ("crossing", self.crossing),
            ("goalkeeping", self.goalkeeping),
            ("decisions", self.decisions),
            ("vision", self.vision),
            ("composure", self.composure),
            ("work_rate", self.work_rate),
            ("leadership", self.leadership),
            ("pace", self.pace),
            ("stamina", self.stamina),
            ("strength", self.strength),
        ]
    }
}

/// Hidden attributes that may be omitted from a pack.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PackHiddenAttributes {
    #[serde(default)]
    pub current_ability: Option<i64>,
    #[serde(default)]
    pub potential: Option<i64>,
    #[serde(default)]
    pub consistency: Option<i64>,
    #[serde(default)]
    pub injury_proneness: Option<i64>,
}

impl PackHiddenAttributes {
    pub fn from_hidden(hidden: HiddenAttributes) -> Self {
        Self {
            current_ability: Some(i64::from(hidden.current_ability)),
            potential: Some(i64::from(hidden.potential)),
            consistency: Some(i64::from(hidden.consistency)),
            injury_proneness: Some(i64::from(hidden.injury_proneness)),
        }
    }
}

/// Parse a canonical position name or a short CM code.
///
/// Canonical names come from the `Position` enum's snake_case Serde names:
/// `goalkeeper`, `centre_back`, `left_back`, `right_back`,
/// `defensive_midfielder`, `centre_midfielder`, `attacking_midfielder`,
/// `left_wing`, `right_wing`, `striker`.
pub fn parse_position(value: &str) -> Option<Position> {
    match value {
        "goalkeeper" => Some(Position::Goalkeeper),
        "centre_back" => Some(Position::CentreBack),
        "left_back" => Some(Position::LeftBack),
        "right_back" => Some(Position::RightBack),
        "defensive_midfielder" => Some(Position::DefensiveMidfielder),
        "centre_midfielder" => Some(Position::CentreMidfielder),
        "attacking_midfielder" => Some(Position::AttackingMidfielder),
        "left_wing" => Some(Position::LeftWing),
        "right_wing" => Some(Position::RightWing),
        "striker" => Some(Position::Striker),
        _ => Position::from_code(&value.to_ascii_uppercase()),
    }
}

/// Canonical snake_case name used on export.
pub fn position_slug(position: Position) -> &'static str {
    match position {
        Position::Goalkeeper => "goalkeeper",
        Position::CentreBack => "centre_back",
        Position::LeftBack => "left_back",
        Position::RightBack => "right_back",
        Position::DefensiveMidfielder => "defensive_midfielder",
        Position::CentreMidfielder => "centre_midfielder",
        Position::AttackingMidfielder => "attacking_midfielder",
        Position::LeftWing => "left_wing",
        Position::RightWing => "right_wing",
        Position::Striker => "striker",
    }
}

pub const POSITION_VALUES: [&str; 10] = [
    "goalkeeper",
    "centre_back",
    "left_back",
    "right_back",
    "defensive_midfielder",
    "centre_midfielder",
    "attacking_midfielder",
    "left_wing",
    "right_wing",
    "striker",
];

pub const ARCHETYPE_VALUES: [&str; 7] = [
    "wonderkid",
    "cult_hero",
    "poacher",
    "free_agent_bargain",
    "academy_graduate",
    "star",
    "squad_player",
];

pub fn parse_archetype(value: &str) -> Option<PlayerArchetype> {
    PlayerArchetype::from_code(value)
}

/// Validate and convert a pack color string.
pub fn parse_color(value: &str) -> Option<Color> {
    Color::from_hex(value)
}
