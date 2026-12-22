//! The decoupled football world: nations, leagues, clubs, squads, and fixtures.
//!
//! The world is a plain data graph. Nothing here knows about SQLite, Tauri, or
//! the render loop, so the same `World` can be generated, imported from a
//! community pack, exported to JSON, or soaked headlessly in tests.

use std::collections::{HashMap, HashSet};
use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::attributes::{Attributes, HiddenAttributes, PlayerArchetype, Position};
use crate::identity::ClubIdentity;
use crate::operations::{ClubFacilities, FacilityTrack, SquadTier, Staff, StaffRole};
use crate::personality::{validate_player_traits, PlayerTrait};
use crate::schedule::{verify_league_schedule, ScheduleError};
use crate::visual::{BadgeMotif, BadgePattern, BadgeShape, KitPattern};
use crate::GameDate;

pub type NationId = u32;
pub type LeagueId = u32;
pub type ClubId = u32;
pub type PlayerId = u32;
pub type FixtureId = u32;

/// Version of the JSON world-pack format. Bumped only for breaking changes.
pub const WORLD_FORMAT_VERSION: u32 = 1;

/// A country that owns leagues and supplies nationality to generated players.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Nation {
    pub id: NationId,
    pub name: String,
    /// Three-letter code, e.g. `ALB`.
    pub code: String,
    /// 1–20 prestige used by the generator and the scouting screen.
    pub reputation: u8,
    /// 1–20 regen quality baseline. Zero is the legacy sentinel backfilled from
    /// `reputation` on load.
    #[serde(default)]
    pub regen_quality: u8,
}

/// A division. Promotion and relegation are data, not hard-coded engine rules.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct League {
    pub id: LeagueId,
    pub nation_id: NationId,
    pub name: String,
    /// 1 = top flight.
    pub tier: u8,
    /// 1–20.
    pub reputation: u8,
    /// Clubs that go up at the end of a season.
    pub promotion_spots: u8,
    /// Clubs that go down at the end of a season.
    pub relegation_spots: u8,
}

/// A small RGB value that serializes as `#RRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn to_hex(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.strip_prefix('#')?;
        if digits.len() != 6 || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let r = u8::from_str_radix(&digits[0..2], 16).ok()?;
        let g = u8::from_str_radix(&digits[2..4], 16).ok()?;
        let b = u8::from_str_radix(&digits[4..6], 16).ok()?;
        Some(Self { r, g, b })
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

impl Default for Color {
    fn default() -> Self {
        Self::rgb(0, 0, 0)
    }
}

impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::from_hex(&text)
            .ok_or_else(|| serde::de::Error::custom(format!("invalid #RRGGBB color: {text}")))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClubColors {
    pub primary: Color,
    pub secondary: Color,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stadium {
    pub name: String,
    pub capacity: u32,
}

/// A retired shirt number kept alive by a club legend. The record stays even
/// when the current holder leaves so the number can be passed down again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IconicNumberRecord {
    pub number: u8,
    pub legend_name: String,
    pub legend_player_id: PlayerId,
    pub retired_season: u32,
    #[serde(default)]
    pub holder_player_id: Option<PlayerId>,
}

/// A club with enough identity to feel real and enough money to make signings
/// interesting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Club {
    pub id: ClubId,
    pub nation_id: NationId,
    pub league_id: LeagueId,
    pub name: String,
    /// Short code for dense tables, e.g. `ASH`.
    pub short_name: String,
    /// 1–20 prestige.
    pub reputation: u8,
    /// Cash in whole currency units.
    pub balance: i64,
    /// Weekly wage budget in whole currency units.
    pub wage_budget: u32,
    pub stadium: Stadium,
    pub colors: ClubColors,
    /// Estimated active supporter base used to model home attendance.
    /// Zero on legacy payloads until deterministic backfill runs on load.
    #[serde(default)]
    pub fanbase_size: u32,
    /// 1–20; how well attendance holds up during poor form and poor runs.
    /// Zero on legacy payloads until deterministic backfill runs on load.
    #[serde(default)]
    pub fan_loyalty: u8,
    /// Deterministic badge and kit identity. Defaults are a legacy sentinel
    /// that is replaced deterministically on load for older saves and packs.
    #[serde(default)]
    pub badge_shape: BadgeShape,
    #[serde(default)]
    pub badge_pattern: BadgePattern,
    #[serde(default)]
    pub badge_motif: BadgeMotif,
    #[serde(default)]
    pub home_kit_pattern: KitPattern,
    #[serde(default)]
    pub away_primary_color: Color,
    #[serde(default)]
    pub away_secondary_color: Color,
    #[serde(default)]
    pub away_kit_pattern: KitPattern,
    /// Established year printed on the badge, e.g. `EST. 1898`.
    #[serde(default)]
    pub badge_established: Option<u16>,
    /// Optional short inscription on the badge, e.g. `UNITED`.
    #[serde(default)]
    pub badge_text: Option<String>,
    /// Intended style and squad-building identity. Optional only so pre-Phase-10
    /// world packs and legacy saves can be upgraded deterministically on load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identity: Option<ClubIdentity>,
    /// Club captain. Defaults on legacy payloads and is backfilled on load.
    #[serde(default)]
    pub captain_id: Option<PlayerId>,
    /// Vice-captain, ready to lead if the captain is unavailable.
    #[serde(default)]
    pub vice_captain_id: Option<PlayerId>,
    /// Retired legends' shirt numbers and their chosen successors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub iconic_numbers: Vec<IconicNumberRecord>,
    /// Optional asymmetric club charter. Legacy saves and v1 packs omit it and
    /// receive deterministic charters during load backfill.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub charter: Option<crate::charter::ClubCharter>,
}

/// A sell-on percentage owed to a previous club when a player is sold.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SellOnClause {
    pub beneficiary_club_id: ClubId,
    /// One of 10, 15, 20, or 25 percent.
    pub percentage: u8,
}

/// A player contract and everything a manager needs to judge him at a glance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Player {
    pub id: PlayerId,
    /// `None` means a free agent.
    pub club_id: Option<ClubId>,
    pub nation_id: NationId,
    pub name: String,
    pub age: u8,
    pub position: Position,
    /// Extra positions the player can cover competently. Empty on legacy saves
    /// missing the field; `ensure_support_data` backfills deterministic defaults.
    #[serde(default)]
    pub secondary_positions: Vec<Position>,
    /// Active positional retraining target, if any.
    #[serde(default)]
    pub retraining_position: Option<Position>,
    /// Retraining completion percentage, `0..=100`.
    #[serde(default)]
    pub retraining_progress: u8,
    /// Shirt number inside the current club.
    pub squad_number: Option<u8>,
    pub attributes: Attributes,
    pub hidden: HiddenAttributes,
    /// 1–20.
    pub morale: u8,
    /// 1–20, 10 is average.
    pub form: u8,
    /// 0–100.
    pub fitness: u8,
    /// Weekly wage in whole currency units.
    pub wage: u32,
    pub contract_expires: GameDate,
    pub archetype: PlayerArchetype,
    /// Senior players are eligible for the first team; academy players train
    /// and play youth fixtures until they are promoted.
    #[serde(default)]
    pub squad_tier: SquadTier,
    /// Visible personality traits, capped at two. Empty on legacy saves and
    /// v1 world packs until deterministic seeding runs on load.
    #[serde(default)]
    pub traits: Vec<PlayerTrait>,
    /// Optional buy-out fee written into the player's contract.
    #[serde(default)]
    pub release_clause: Option<i64>,
    /// Percentage of the next cash sale owed to a previous club.
    #[serde(default)]
    pub sell_on_clause: Option<SellOnClause>,
    /// Per-player transfer policy: automatically reject incoming AI transfer
    /// and loan bids. Release clauses still override this policy.
    #[serde(default)]
    pub reject_all_offers: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MatchResult {
    pub home_goals: u8,
    pub away_goals: u8,
}

/// Which competition a fixture belongs to. League fixtures default so world
/// packs and pre-cup saves load unchanged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FixtureCompetition {
    #[default]
    League,
    DomesticCup,
    ContinentalCup,
}

/// Knockout stage tag for cup fixtures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CupStage {
    Group,
    Preliminary,
    RoundOf32,
    RoundOf16,
    QuarterFinal,
    SemiFinal,
    Final,
}

impl CupStage {
    pub fn label(self) -> &'static str {
        match self {
            Self::Group => "Group Stage",
            Self::Preliminary => "Preliminary Round",
            Self::RoundOf32 => "Round of 32",
            Self::RoundOf16 => "Round of 16",
            Self::QuarterFinal => "Quarter-Final",
            Self::SemiFinal => "Semi-Final",
            Self::Final => "Final",
        }
    }
}

/// One league or cup fixture. `result` is `None` until the match has been played.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fixture {
    pub id: FixtureId,
    pub league_id: LeagueId,
    pub season_start_year: u16,
    pub matchday: u16,
    pub date: GameDate,
    pub home_club_id: ClubId,
    pub away_club_id: ClubId,
    pub result: Option<MatchResult>,
    #[serde(default)]
    pub competition: FixtureCompetition,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cup_id: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<CupStage>,
}

impl Fixture {
    pub fn is_league(&self) -> bool {
        self.competition == FixtureCompetition::League
    }

    pub fn is_cup(&self) -> bool {
        self.competition != FixtureCompetition::League
    }
}

impl Fixture {
    pub fn is_played(&self) -> bool {
        self.result.is_some()
    }

    /// `(home, away)` goals, if the match has been played.
    pub fn score(&self) -> Option<(u8, u8)> {
        self.result
            .map(|result| (result.home_goals, result.away_goals))
    }
}

/// Whether a seeded rivalry is a full local derby or a broader rivalry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RivalryKind {
    Derby,
    Rivalry,
}

impl RivalryKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Derby => "derby",
            Self::Rivalry => "rivalry",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Derby => "Derby",
            Self::Rivalry => "Rivalry",
        }
    }
}

/// One symmetric rivalry edge between two clubs in the same nation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClubRivalry {
    pub club_a: ClubId,
    pub club_b: ClubId,
    pub kind: RivalryKind,
}

/// The complete initial football universe for one season.
///
/// Everything references plain numeric ids. Keeping the graph flat makes JSON
/// import/export and SQLite persistence mechanical, and keeps the engine free of
/// file-format knowledge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct World {
    pub name: String,
    pub seed: u64,
    pub season_start_year: u16,
    pub nations: Vec<Nation>,
    pub leagues: Vec<League>,
    pub clubs: Vec<Club>,
    pub players: Vec<Player>,
    pub fixtures: Vec<Fixture>,
    /// Backroom staff across every club plus the open market.
    #[serde(default)]
    pub staff: Vec<Staff>,
    /// Training ground, youth academy, and construction state per club.
    #[serde(default)]
    pub facilities: Vec<ClubFacilities>,
    /// Deterministic same-nation rivalries. Empty on legacy saves/packs and
    /// backfilled by `seed_world_support`.
    #[serde(default)]
    pub rivalries: Vec<ClubRivalry>,
}

/// Versioned JSON envelope. The envelope exists so a future v2 can migrate old
/// community packs instead of guessing from the payload shape.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorldPack {
    pub format_version: u32,
    pub world: World,
}

impl World {
    pub fn to_pack(&self) -> WorldPack {
        WorldPack {
            format_version: WORLD_FORMAT_VERSION,
            world: self.clone(),
        }
    }

    /// Compact JSON, suitable for saves and database blobs.
    pub fn to_json(&self) -> Result<String, WorldError> {
        Ok(serde_json::to_string(&self.to_pack())?)
    }

    /// Human-friendly JSON for hand-edited world packs.
    pub fn to_json_pretty(&self) -> Result<String, WorldError> {
        Ok(serde_json::to_string_pretty(&self.to_pack())?)
    }

    /// Parse and validate a world pack. Validation is deliberately strict: a
    /// broken import should fail loudly before it reaches the match engine.
    pub fn from_json(json: &str) -> Result<Self, WorldError> {
        let mut pack: WorldPack = serde_json::from_str(json)?;
        if pack.format_version != WORLD_FORMAT_VERSION {
            return Err(WorldError::UnsupportedFormat {
                found: pack.format_version,
                supported: WORLD_FORMAT_VERSION,
            });
        }
        crate::visual::ensure_world_visual_identities(&mut pack.world);
        crate::personality::ensure_world_personality(&mut pack.world);
        crate::charter::backfill_nation_regen_quality(&mut pack.world);
        crate::charter::seed_world_charters(&mut pack.world);
        let club_reputations: HashMap<ClubId, u8> = pack
            .world
            .clubs
            .iter()
            .map(|club| (club.id, club.reputation))
            .collect();
        for facilities in &mut pack.world.facilities {
            if !(1..=crate::operations::MAX_SCOUTING_LEVEL).contains(&facilities.scouting_level) {
                let reputation = club_reputations
                    .get(&facilities.club_id)
                    .copied()
                    .unwrap_or(10);
                facilities.scouting_level = crate::operations::default_scouting_level(reputation);
            }
        }
        pack.world.validate()?;
        Ok(pack.world)
    }

    pub fn nation(&self, id: NationId) -> Option<&Nation> {
        self.nations.iter().find(|nation| nation.id == id)
    }

    pub fn league(&self, id: LeagueId) -> Option<&League> {
        self.leagues.iter().find(|league| league.id == id)
    }

    pub fn club(&self, id: ClubId) -> Option<&Club> {
        self.clubs.iter().find(|club| club.id == id)
    }

    pub fn player(&self, id: PlayerId) -> Option<&Player> {
        self.players.iter().find(|player| player.id == id)
    }

    /// The rivalry edge between two clubs, if one is seeded.
    pub fn rivalry_between(&self, first: ClubId, second: ClubId) -> Option<&ClubRivalry> {
        let (club_a, club_b) = if first < second {
            (first, second)
        } else {
            (second, first)
        };
        self.rivalries
            .iter()
            .find(|rivalry| rivalry.club_a == club_a && rivalry.club_b == club_b)
    }

    /// All rivalry edges involving one club.
    pub fn rivalries_of<'a>(&'a self, club_id: ClubId) -> impl Iterator<Item = &'a ClubRivalry> {
        self.rivalries
            .iter()
            .filter(move |rivalry| rivalry.club_a == club_id || rivalry.club_b == club_id)
    }

    /// The other club and rivalry kind for every seeded rivalry of a club.
    pub fn rivals_of(&self, club_id: ClubId) -> Vec<(ClubId, RivalryKind)> {
        let mut rivals: Vec<(ClubId, RivalryKind)> = self
            .rivalries_of(club_id)
            .map(|rivalry| {
                let other = if rivalry.club_a == club_id {
                    rivalry.club_b
                } else {
                    rivalry.club_a
                };
                (other, rivalry.kind)
            })
            .collect();
        rivals.sort_by_key(|(other, kind)| (*other, *kind));
        rivals
    }

    pub fn clubs_in_league<'a>(
        &'a self,
        league_id: LeagueId,
    ) -> impl Iterator<Item = &'a Club> + 'a {
        self.clubs
            .iter()
            .filter(move |club| club.league_id == league_id)
    }

    pub fn players_of_club<'a>(&'a self, club_id: ClubId) -> impl Iterator<Item = &'a Player> + 'a {
        self.players
            .iter()
            .filter(move |player| player.club_id == Some(club_id))
    }

    pub fn senior_players_of_club<'a>(
        &'a self,
        club_id: ClubId,
    ) -> impl Iterator<Item = &'a Player> + 'a {
        self.players.iter().filter(move |player| {
            player.club_id == Some(club_id) && player.squad_tier == SquadTier::Senior
        })
    }

    pub fn academy_players_of_club<'a>(
        &'a self,
        club_id: ClubId,
    ) -> impl Iterator<Item = &'a Player> + 'a {
        self.players.iter().filter(move |player| {
            player.club_id == Some(club_id) && player.squad_tier == SquadTier::Academy
        })
    }

    pub fn staff_of_club<'a>(&'a self, club_id: ClubId) -> impl Iterator<Item = &'a Staff> + 'a {
        self.staff
            .iter()
            .filter(move |member| member.club_id == Some(club_id))
    }

    pub fn staff_in_role(&self, club_id: ClubId, role: StaffRole) -> Option<&Staff> {
        self.staff
            .iter()
            .filter(|member| member.club_id == Some(club_id) && member.role == role)
            .max_by_key(|member| member.rating)
    }

    pub fn staff_rating(&self, club_id: ClubId, role: StaffRole) -> u8 {
        self.staff_in_role(club_id, role)
            .map_or(0, |member| member.rating)
    }

    pub fn facilities_of_club(&self, club_id: ClubId) -> Option<&ClubFacilities> {
        self.facilities
            .iter()
            .find(|facilities| facilities.club_id == club_id)
    }

    pub fn free_agents(&self) -> impl Iterator<Item = &Player> {
        self.players
            .iter()
            .filter(|player| player.club_id.is_none())
    }

    pub fn fixtures_for_league<'a>(
        &'a self,
        league_id: LeagueId,
    ) -> impl Iterator<Item = &'a Fixture> + 'a {
        self.fixtures
            .iter()
            .filter(move |fixture| fixture.league_id == league_id)
    }

    /// Referential-integrity and scale checks for any world, generated or
    /// imported. Full schedule integrity is checked separately by
    /// [`World::verify_schedules`], because a mid-season save need not contain
    /// every fixture from opening day.
    pub fn validate(&self) -> Result<(), WorldError> {
        if self.name.trim().is_empty() {
            return Err(WorldError::Invalid("world name is empty".to_string()));
        }
        if self.season_start_year == 0 {
            return Err(WorldError::Invalid(
                "season start year must be at least 1".to_string(),
            ));
        }

        require_unique("nation", self.nations.iter().map(|nation| nation.id))?;
        require_unique("league", self.leagues.iter().map(|league| league.id))?;
        require_unique("club", self.clubs.iter().map(|club| club.id))?;
        require_unique("player", self.players.iter().map(|player| player.id))?;
        require_unique("fixture", self.fixtures.iter().map(|fixture| fixture.id))?;
        require_unique("staff", self.staff.iter().map(|member| member.id))?;
        require_unique(
            "club facilities",
            self.facilities.iter().map(|facilities| facilities.club_id),
        )?;

        let nation_codes = unique_strings(self.nations.iter().map(|nation| &nation.code));
        if nation_codes.is_none() {
            return Err(WorldError::Invalid(
                "nation codes must be unique and non-empty".to_string(),
            ));
        }

        for nation in &self.nations {
            if nation.name.trim().is_empty() {
                return Err(WorldError::Invalid(format!(
                    "nation {} has an empty name",
                    nation.id
                )));
            }
            check_scale("nation reputation", nation.reputation, 1, 20)?;
            check_scale("nation regen quality", nation.regen_quality, 0, 20)?;
        }

        let nations: HashMap<NationId, &Nation> = self
            .nations
            .iter()
            .map(|nation| (nation.id, nation))
            .collect();
        let leagues: HashMap<LeagueId, &League> = self
            .leagues
            .iter()
            .map(|league| (league.id, league))
            .collect();
        let clubs: HashMap<ClubId, &Club> = self.clubs.iter().map(|club| (club.id, club)).collect();
        let mut league_tiers = HashSet::new();

        for league in &self.leagues {
            let nation = nations.get(&league.nation_id).ok_or_else(|| {
                WorldError::Invalid(format!(
                    "league {} references missing nation {}",
                    league.id, league.nation_id
                ))
            })?;
            if nation.id != league.nation_id {
                return Err(WorldError::Invalid(format!(
                    "league {} has inconsistent nation",
                    league.id
                )));
            }
            if league.name.trim().is_empty() {
                return Err(WorldError::Invalid(format!(
                    "league {} has an empty name",
                    league.id
                )));
            }
            if league.tier == 0 {
                return Err(WorldError::Invalid(format!(
                    "league {} has tier 0",
                    league.id
                )));
            }
            check_scale("league reputation", league.reputation, 1, 20)?;
            check_scale("league promotion spots", league.promotion_spots, 0, 20)?;
            check_scale("league relegation spots", league.relegation_spots, 0, 20)?;
            if !league_tiers.insert((league.nation_id, league.tier)) {
                return Err(WorldError::Invalid(format!(
                    "nation {} has more than one tier {} league",
                    league.nation_id, league.tier
                )));
            }
        }

        for club in &self.clubs {
            if club.name.trim().is_empty() || club.short_name.trim().is_empty() {
                return Err(WorldError::Invalid(format!(
                    "club {} has an empty name",
                    club.id
                )));
            }
            check_scale("club reputation", club.reputation, 1, 20)?;
            // A career can legitimately run a club into debt. World-pack imports
            // still reject negative balances in their own validator.
            if club.balance < -1_000_000_000_000 {
                return Err(WorldError::Invalid(format!(
                    "club {} has an implausible balance",
                    club.id
                )));
            }
            if club.wage_budget == 0 {
                return Err(WorldError::Invalid(format!(
                    "club {} has no wage budget",
                    club.id
                )));
            }
            if club.stadium.name.trim().is_empty() || club.stadium.capacity == 0 {
                return Err(WorldError::Invalid(format!(
                    "club {} has an invalid stadium",
                    club.id
                )));
            }
            if let Some(captain_id) = club.captain_id {
                if !self
                    .players
                    .iter()
                    .any(|player| player.id == captain_id && player.club_id == Some(club.id))
                {
                    return Err(WorldError::Invalid(format!(
                        "club {} captain {} is not in its squad",
                        club.id, captain_id
                    )));
                }
            }
            if let Some(vice_id) = club.vice_captain_id {
                if club.vice_captain_id == club.captain_id {
                    return Err(WorldError::Invalid(format!(
                        "club {} has the same captain and vice-captain",
                        club.id
                    )));
                }
                if !self
                    .players
                    .iter()
                    .any(|player| player.id == vice_id && player.club_id == Some(club.id))
                {
                    return Err(WorldError::Invalid(format!(
                        "club {} vice-captain {} is not in its squad",
                        club.id, vice_id
                    )));
                }
            }
            if let Some(identity) = &club.identity {
                identity.validate().map_err(|message| {
                    WorldError::Invalid(format!("club {} identity: {message}", club.id))
                })?;
            }
            let mut iconic_numbers = HashSet::new();
            for record in &club.iconic_numbers {
                if !(1..=99).contains(&record.number) || !iconic_numbers.insert(record.number) {
                    return Err(WorldError::Invalid(format!(
                        "club {} has an invalid or duplicate iconic number {}",
                        club.id, record.number
                    )));
                }
                if record.legend_name.trim().is_empty() {
                    return Err(WorldError::Invalid(format!(
                        "club {} has an empty iconic legend name",
                        club.id
                    )));
                }
                if let Some(holder_id) = record.holder_player_id {
                    let valid_holder = self
                        .players
                        .iter()
                        .any(|player| player.id == holder_id && player.club_id == Some(club.id));
                    if !valid_holder {
                        return Err(WorldError::Invalid(format!(
                            "club {} iconic number {} holder {} is not in its squad",
                            club.id, record.number, holder_id
                        )));
                    }
                }
            }

            let league = leagues.get(&club.league_id).ok_or_else(|| {
                WorldError::Invalid(format!(
                    "club {} references missing league {}",
                    club.id, club.league_id
                ))
            })?;
            if !nations.contains_key(&club.nation_id) {
                return Err(WorldError::Invalid(format!(
                    "club {} references missing nation {}",
                    club.id, club.nation_id
                )));
            }
            if league.nation_id != club.nation_id {
                return Err(WorldError::Invalid(format!(
                    "club {} and league {} disagree about the nation",
                    club.id, league.id
                )));
            }
        }

        let mut squad_numbers: HashMap<ClubId, HashSet<u8>> = HashMap::new();
        for player in &self.players {
            if player.name.trim().is_empty() {
                return Err(WorldError::Invalid(format!(
                    "player {} has an empty name",
                    player.id
                )));
            }
            if !nations.contains_key(&player.nation_id) {
                return Err(WorldError::Invalid(format!(
                    "player {} references missing nation {}",
                    player.id, player.nation_id
                )));
            }
            if let Some(club_id) = player.club_id {
                if !clubs.contains_key(&club_id) {
                    return Err(WorldError::Invalid(format!(
                        "player {} references missing club {club_id}",
                        player.id
                    )));
                }
            } else if player.squad_tier == SquadTier::Academy {
                return Err(WorldError::Invalid(format!(
                    "academy player {} has no club",
                    player.id
                )));
            }
            check_scale("player age", player.age, 14, 50)?;
            check_scale("player morale", player.morale, 1, 20)?;
            check_scale("player form", player.form, 1, 20)?;
            check_scale("player fitness", player.fitness, 0, 100)?;
            if player.wage == 0 {
                return Err(WorldError::Invalid(format!(
                    "player {} has no wage",
                    player.id
                )));
            }
            if let Some((name, value)) = player.attributes.first_invalid() {
                return Err(WorldError::Invalid(format!(
                    "player {} has invalid {name} value {value}",
                    player.id
                )));
            }
            if let Some((name, value)) = player.hidden.first_invalid() {
                return Err(WorldError::Invalid(format!(
                    "player {} has invalid {name} value {value}",
                    player.id
                )));
            }
            if player.hidden.potential < player.hidden.current_ability {
                return Err(WorldError::Invalid(format!(
                    "player {} has potential below current ability",
                    player.id
                )));
            }
            validate_player_traits(&player.traits).map_err(|message| {
                WorldError::Invalid(format!("player {} {message}", player.id))
            })?;

            if let Some(number) = player.squad_number {
                check_scale("player squad number", number, 1, 99)?;
                if let Some(club_id) = player.club_id {
                    let numbers = squad_numbers.entry(club_id).or_default();
                    if !numbers.insert(number) {
                        return Err(WorldError::Invalid(format!(
                            "club {club_id} uses squad number {number} more than once"
                        )));
                    }
                }
            }
        }

        for member in &self.staff {
            if member.role != StaffRole::Scout && member.region_specialty.is_some() {
                return Err(WorldError::Invalid(format!(
                    "staff member {} has a scouting region but is not a scout",
                    member.id
                )));
            }
            if member.name.trim().is_empty() {
                return Err(WorldError::Invalid(format!(
                    "staff member {} has an empty name",
                    member.id
                )));
            }
            if !nations.contains_key(&member.nationality_id) {
                return Err(WorldError::Invalid(format!(
                    "staff member {} references missing nation {}",
                    member.id, member.nationality_id
                )));
            }
            if let Some(club_id) = member.club_id {
                if !clubs.contains_key(&club_id) {
                    return Err(WorldError::Invalid(format!(
                        "staff member {} references missing club {club_id}",
                        member.id
                    )));
                }
            }
            check_scale("staff age", member.age, 18, 70)?;
            check_scale("staff rating", member.rating, 1, 20)?;
            check_scale("staff judging ability", member.judging_ability, 1, 20)?;
            check_scale("staff judging potential", member.judging_potential, 1, 20)?;
            if let Some(region) = member.region_specialty {
                if !nations.contains_key(&region) {
                    return Err(WorldError::Invalid(format!(
                        "staff member {} references missing region nation {region}",
                        member.id
                    )));
                }
            }
            if member.role == StaffRole::Scout && member.region_specialty.is_none() {
                return Err(WorldError::Invalid(format!(
                    "scout {} has no region specialty",
                    member.id
                )));
            }
            if member.wage_weekly == 0 {
                return Err(WorldError::Invalid(format!(
                    "staff member {} has no wage",
                    member.id
                )));
            }
        }
        let mut staff_roles: HashSet<(ClubId, StaffRole)> = HashSet::new();
        let mut scout_counts: HashMap<ClubId, usize> = HashMap::new();
        for member in &self.staff {
            if let Some(club_id) = member.club_id {
                if member.role == StaffRole::Scout {
                    *scout_counts.entry(club_id).or_insert(0) += 1;
                } else if !staff_roles.insert((club_id, member.role)) {
                    return Err(WorldError::Invalid(format!(
                        "club {club_id} has more than one {}",
                        member.role.label()
                    )));
                }
            }
        }

        for facilities in &self.facilities {
            if !clubs.contains_key(&facilities.club_id) {
                return Err(WorldError::Invalid(format!(
                    "facilities reference missing club {}",
                    facilities.club_id
                )));
            }
            check_scale(
                "training level",
                facilities.training_level,
                1,
                crate::operations::MAX_FACILITY_LEVEL,
            )?;
            check_scale(
                "youth level",
                facilities.youth_level,
                1,
                crate::operations::MAX_FACILITY_LEVEL,
            )?;
            check_scale(
                "scouting level",
                facilities.scouting_level,
                1,
                crate::operations::MAX_SCOUTING_LEVEL,
            )?;
            let cap = crate::operations::max_scouts_for_level(facilities.scouting_level);
            let employed = scout_counts.get(&facilities.club_id).copied().unwrap_or(0);
            if employed > cap {
                return Err(WorldError::Invalid(format!(
                    "club {} employs {employed} scouts for a cap of {cap}",
                    facilities.club_id
                )));
            }
            let mut tracks = HashSet::new();
            for project in &facilities.projects {
                if !tracks.insert(project.track) {
                    return Err(WorldError::Invalid(format!(
                        "club {} has two active {} projects",
                        facilities.club_id,
                        project.track.label()
                    )));
                }
                check_scale(
                    "project target level",
                    project.target_level,
                    1,
                    project.track.max_level(),
                )?;
                if project.cost < 0 {
                    return Err(WorldError::Invalid(format!(
                        "club {} has a negative project cost",
                        facilities.club_id
                    )));
                }
                if project.track == FacilityTrack::Stadium && project.added_seats == 0 {
                    return Err(WorldError::Invalid(format!(
                        "club {} has a stadium project with no seats",
                        facilities.club_id
                    )));
                }
            }
        }

        // Scout caps apply even when a pack omits an explicit facilities row
        // and falls back to deterministic reputation defaults.
        for club in &self.clubs {
            let scouting_level = self.facilities_of_club(club.id).map_or_else(
                || crate::operations::default_scouting_level(club.reputation),
                |facilities| facilities.scouting_level,
            );
            let cap = crate::operations::max_scouts_for_level(scouting_level);
            let employed = scout_counts.get(&club.id).copied().unwrap_or(0);
            if employed > cap {
                return Err(WorldError::Invalid(format!(
                    "club {} employs {employed} scouts for a cap of {cap}",
                    club.id
                )));
            }
        }

        for fixture in &self.fixtures {
            if fixture.home_club_id == fixture.away_club_id {
                return Err(WorldError::Invalid(format!(
                    "fixture {} has the same club on both sides",
                    fixture.id
                )));
            }
            let home = clubs.get(&fixture.home_club_id).ok_or_else(|| {
                WorldError::Invalid(format!(
                    "fixture {} references missing home club {}",
                    fixture.id, fixture.home_club_id
                ))
            })?;
            let away = clubs.get(&fixture.away_club_id).ok_or_else(|| {
                WorldError::Invalid(format!(
                    "fixture {} references missing away club {}",
                    fixture.id, fixture.away_club_id
                ))
            })?;
            if fixture.competition == FixtureCompetition::League {
                let league = leagues.get(&fixture.league_id).ok_or_else(|| {
                    WorldError::Invalid(format!(
                        "fixture {} references missing league {}",
                        fixture.id, fixture.league_id
                    ))
                })?;
                // Historical fixtures keep the division they were played in. Once
                // promotion and relegation move a club, only current-season fixtures
                // must agree with today's league membership.
                let current_season_fixture = fixture.season_start_year >= self.season_start_year;
                if current_season_fixture
                    && (home.league_id != league.id || away.league_id != league.id)
                {
                    return Err(WorldError::Invalid(format!(
                        "fixture {} mixes clubs from another league",
                        fixture.id
                    )));
                }
            } else if fixture.competition == FixtureCompetition::DomesticCup
                && home.nation_id != away.nation_id
            {
                return Err(WorldError::Invalid(format!(
                    "domestic cup fixture {} crosses nations",
                    fixture.id
                )));
            }
            if fixture.matchday == 0 {
                return Err(WorldError::Invalid(format!(
                    "fixture {} has matchday 0",
                    fixture.id
                )));
            }
        }

        let mut rivalry_pairs = HashSet::new();
        for rivalry in &self.rivalries {
            let first = clubs.get(&rivalry.club_a).ok_or_else(|| {
                WorldError::Invalid(format!(
                    "rivalry references missing club {}",
                    rivalry.club_a
                ))
            })?;
            let second = clubs.get(&rivalry.club_b).ok_or_else(|| {
                WorldError::Invalid(format!(
                    "rivalry references missing club {}",
                    rivalry.club_b
                ))
            })?;
            if rivalry.club_a == rivalry.club_b {
                return Err(WorldError::Invalid(format!(
                    "club {} is listed as its own rival",
                    rivalry.club_a
                )));
            }
            if first.nation_id != second.nation_id {
                return Err(WorldError::Invalid(format!(
                    "rivalry between clubs {} and {} crosses nations",
                    rivalry.club_a, rivalry.club_b
                )));
            }
            let pair = if rivalry.club_a < rivalry.club_b {
                (rivalry.club_a, rivalry.club_b)
            } else {
                (rivalry.club_b, rivalry.club_a)
            };
            if !rivalry_pairs.insert(pair) {
                return Err(WorldError::Invalid(format!(
                    "duplicate rivalry between clubs {} and {}",
                    pair.0, pair.1
                )));
            }
        }

        Ok(())
    }

    /// Assert that every league has a complete double round-robin schedule.
    ///
    /// This is stronger than [`World::validate`] and is intended for freshly
    /// generated worlds. A save taken halfway through a season will fail it
    /// because unplayed future fixtures may have been trimmed.
    pub fn verify_schedules(&self) -> Result<(), ScheduleError> {
        for league in &self.leagues {
            verify_league_schedule(&self.fixtures, league.id)?;
        }
        Ok(())
    }
}

/// Errors from validating, reading, or writing a world.
#[derive(Debug)]
pub enum WorldError {
    UnsupportedFormat { found: u32, supported: u32 },
    Json(serde_json::Error),
    Invalid(String),
}

impl fmt::Display for WorldError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedFormat { found, supported } => write!(
                f,
                "world format version {found} is not supported (this build reads {supported})"
            ),
            Self::Json(error) => write!(f, "invalid world JSON: {error}"),
            Self::Invalid(message) => write!(f, "invalid world: {message}"),
        }
    }
}

impl std::error::Error for WorldError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Json(error) => Some(error),
            _ => None,
        }
    }
}

impl From<serde_json::Error> for WorldError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error)
    }
}

fn require_unique<T>(kind: &str, values: impl Iterator<Item = T>) -> Result<(), WorldError>
where
    T: std::hash::Hash + Eq + Copy + fmt::Display,
{
    let mut seen = HashSet::new();
    for value in values {
        if !seen.insert(value) {
            return Err(WorldError::Invalid(format!("duplicate {kind} id {value}")));
        }
    }
    Ok(())
}

fn unique_strings<'a>(values: impl Iterator<Item = &'a String>) -> Option<HashSet<&'a str>> {
    let mut seen = HashSet::new();
    for value in values {
        if value.trim().is_empty() || !seen.insert(value.as_str()) {
            return None;
        }
    }
    Some(seen)
}

fn check_scale(name: &str, value: u8, min: u8, max: u8) -> Result<(), WorldError> {
    if value < min || value > max {
        return Err(WorldError::Invalid(format!(
            "{name} {value} is outside {min}..={max}"
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generate_world;
    use crate::WorldGenConfig;

    #[test]
    fn colors_round_trip_as_hex() {
        let color = Color::rgb(18, 52, 86);
        assert_eq!(color.to_hex(), "#123456");
        assert_eq!(Color::from_hex("#123456"), Some(color));
        assert_eq!(Color::from_hex("123456"), None);
        assert_eq!(Color::from_hex("#12345"), None);
        assert_eq!(Color::from_hex("#GGGGGG"), None);
    }

    #[test]
    fn generated_world_passes_strict_validation() {
        let world = generate_world(&WorldGenConfig::default());
        world.validate().expect("generated world must be valid");
        world
            .verify_schedules()
            .expect("generated world must have complete schedules");
    }

    #[test]
    fn json_round_trip_preserves_world_and_dates() {
        let world = generate_world(&WorldGenConfig {
            seed: 77,
            ..WorldGenConfig::default()
        });
        let json = world.to_json_pretty().expect("world serializes");
        assert!(json.contains("\"format_version\": 1"));
        assert!(json.contains("\"contract_expires\": \"20"));

        let restored = World::from_json(&json).expect("world parses");
        assert_eq!(restored, world);
        restored.verify_schedules().expect("round-trip schedules");
    }

    #[test]
    fn unsupported_json_format_is_rejected() {
        let world = generate_world(&WorldGenConfig::default());
        let json = world.to_json().expect("world serializes");
        let json = json.replace("\"format_version\":1", "\"format_version\":999");
        let error = World::from_json(&json).expect_err("future format must fail");
        assert!(matches!(
            error,
            WorldError::UnsupportedFormat {
                found: 999,
                supported: 1
            }
        ));
    }

    #[test]
    fn validation_catches_dangling_references() {
        let mut world = generate_world(&WorldGenConfig::default());
        world.players[0].club_id = Some(999_999);
        let error = world.validate().expect_err("dangling club must fail");
        assert!(error.to_string().contains("missing club"));
    }
}
