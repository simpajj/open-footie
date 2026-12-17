//! Generational lineage, iconic shirt numbers, the Club Museum, and storyline
//! job offers.
//!
//! Everything here is deterministic and additive: it never consumes the main
//! career RNG stream, never touches match-engine probabilities, and never
//! changes transfer economy maths. Retired legends enter the manager and
//! backroom pools through dedicated deterministic rolls, while former-player
//! totals and club eras are derived from existing career archives.

use std::cmp::Reverse;
use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::career::{CareerError, DayReport};
use crate::identity::{default_formation_for_club, IdentityPreset};
use crate::inbox::{InboxEntity, InboxKind};
use crate::managers::{AiManager, AiManagerId};
use crate::match_engine::{Formation, FormationLine};
use crate::operations::{SquadTier, Staff, StaffId, StaffRole};
use crate::personality::PlayerTrait;
use crate::rng::SplitMix64;
use crate::world::{ClubId, IconicNumberRecord, PlayerId};
use crate::{Game, GameDate, Player, Position};

pub const AI_MANAGER_FREE_AGENT_CAP: usize = 24;
pub const FREE_BACKROOM_STAFF_CAP: usize = 56;
pub const FORMER_PLAYER_MIN_APPS: u32 = 25;
pub const FORMER_PLAYER_MIN_FEE: i64 = 5_000_000;
pub const FORMER_CLUB_PLAYER_CAP_PER_CLUB: usize = 200;
pub const ICONIC_LEGEND_MIN_APPS: u32 = 120;
pub const ICONIC_LEGEND_MIN_GOALS: u32 = 50;
pub const ICONIC_LEGEND_MIN_CAPTAIN_SEASONS: u16 = 3;
pub const RETIRING_NOTABLE_MIN_APPS: u32 = 100;
pub const RETIRING_LEGEND_MIN_APPS: u32 = 200;

fn default_former_player_position() -> Position {
    Position::CentreMidfielder
}

/// Explicit narrative hook attached to a mid-save job offer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorylineHook {
    DethroneYourDynasty,
    FallenGiantRebuild,
    PostTakeoverContender,
    Tier2PromotionProject,
    ContinentalContender,
}

impl StorylineHook {
    pub const ALL: [Self; 5] = [
        Self::DethroneYourDynasty,
        Self::FallenGiantRebuild,
        Self::PostTakeoverContender,
        Self::Tier2PromotionProject,
        Self::ContinentalContender,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::DethroneYourDynasty => "dethrone_your_dynasty",
            Self::FallenGiantRebuild => "fallen_giant_rebuild",
            Self::PostTakeoverContender => "post_takeover_contender",
            Self::Tier2PromotionProject => "tier2_promotion_project",
            Self::ContinentalContender => "continental_contender",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::DethroneYourDynasty => "Dethrone Your Dynasty",
            Self::FallenGiantRebuild => "Fallen Giant Rebuild",
            Self::PostTakeoverContender => "Post-Takeover Contender",
            Self::Tier2PromotionProject => "Tier 2 Promotion Project",
            Self::ContinentalContender => "Continental Contender",
        }
    }
}

/// Window in which a job offer was generated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobOfferWindow {
    January,
    Summer,
}

impl JobOfferWindow {
    pub const fn label(self) -> &'static str {
        match self {
            Self::January => "January window",
            Self::Summer => "Summer window",
        }
    }
}

/// A club board's offer to take over as manager mid-save.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobOffer {
    pub id: u64,
    pub club_id: ClubId,
    pub offered_on: GameDate,
    pub expires_on: GameDate,
    pub window: JobOfferWindow,
    pub storyline_hook: StorylineHook,
    pub narrative: String,
    /// The user-built club this offer is asking the manager to challenge.
    #[serde(default)]
    pub former_club_id: Option<ClubId>,
}

impl JobOffer {
    pub fn is_active_on(&self, date: GameDate) -> bool {
        self.expires_on >= date
    }
}

/// Lightweight index entry for a notable player who left or retired at a
/// managed club.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormerClubPlayer {
    pub player_id: PlayerId,
    pub player_name: String,
    pub club_id: ClubId,
    #[serde(default = "default_former_player_position")]
    pub position: Position,
    pub departed_season: u16,
    pub apps: u32,
    pub goals: u32,
    #[serde(default)]
    pub assists: u32,
    #[serde(default)]
    pub clean_sheets: u32,
    #[serde(default)]
    pub avg_rating: f64,
    #[serde(default)]
    pub transfer_fee: i64,
    #[serde(default)]
    pub retired: bool,
}

/// Current status of one former managed-club player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FormerClubPlayerStatus {
    Active {
        club_id: Option<ClubId>,
    },
    Managing {
        club_id: Option<ClubId>,
        manager_id: AiManagerId,
    },
    Coaching {
        club_id: Option<ClubId>,
        staff_id: StaffId,
    },
    Retired,
}

/// Compact archived season inside a club era.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClubEraSeason {
    pub season_start_year: u16,
    pub season_label: String,
    pub league_name: String,
    pub league_tier: u8,
    pub league_position: u16,
    pub points: u16,
    pub board_verdict: String,
    pub identity_preset_label: String,
    pub domestic_cup_run: String,
    pub continental_cup_run: String,
    pub top_scorer_name: Option<String>,
    pub top_scorer_detail: Option<String>,
    pub player_of_season_name: Option<String>,
    pub player_of_season_detail: Option<String>,
    pub trophies: u8,
}

/// Auto-grouped story era made from archived season summaries and identity
/// history rows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClubEra {
    pub label: String,
    pub title: String,
    pub start_year: u16,
    pub end_year: u16,
    pub headline: String,
    pub trophy_count: u32,
    pub promotion_count: u32,
    pub relegation_count: u32,
    pub top_performer: Option<String>,
    pub seasons: Vec<ClubEraSeason>,
}

/// One slot in a club's all-time best XI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BestXiPlayer {
    pub player_id: PlayerId,
    pub player_name: String,
    pub position: Position,
    pub slot_index: u8,
    pub slot_position: Position,
    /// `gk`, `def`, `mid`, or `att`.
    pub slot_line: String,
    pub slot_lane: u8,
    pub apps: u32,
    pub goals: u32,
    pub assists: u32,
    pub clean_sheets: u32,
    pub avg_rating: f64,
    pub trophies: u32,
    pub score: f64,
    pub player_exists: bool,
}

/// Greatest XI across the save's tenure with one club.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BestXi {
    pub formation: Formation,
    pub players: Vec<BestXiPlayer>,
}

/// Snapshot captured before a retiring player is removed from the world.
#[derive(Debug, Clone)]
pub(crate) struct RetiredPlayerSnapshot {
    pub id: PlayerId,
    pub name: String,
    pub nationality_id: u32,
    pub age: u8,
    pub position: Position,
    pub leadership: u8,
    pub current_ability: u8,
    pub traits: Vec<PlayerTrait>,
    pub squad_tier: SquadTier,
    pub club_id: Option<ClubId>,
    pub club_apps: u32,
    pub club_goals: u32,
    pub was_captain: bool,
    pub captain_seasons: u16,
    pub mentor_club_id: Option<ClubId>,
    pub former_player_of_user: bool,
    pub career_apps_for_user: u16,
    pub user_club_legend: bool,
}

fn iconic_candidates_for_position(position: Position) -> &'static [u8] {
    match position {
        Position::Goalkeeper => &[1],
        Position::CentreBack => &[4, 5, 6],
        Position::LeftBack => &[3],
        Position::RightBack => &[2],
        Position::DefensiveMidfielder => &[6, 4],
        Position::CentreMidfielder => &[8, 10],
        Position::AttackingMidfielder => &[10, 8],
        Position::LeftWing | Position::RightWing => &[7, 11],
        Position::Striker => &[9, 10],
    }
}

fn position_from_player_or_history(game: &Game, club_id: ClubId, player_id: PlayerId) -> Position {
    if let Some(player) = game.world.player(player_id) {
        return player.position;
    }
    if let Some(former) = game
        .former_club_players
        .iter()
        .find(|record| record.club_id == club_id && record.player_id == player_id)
    {
        return former.position;
    }
    game.transfer_history
        .iter()
        .rev()
        .find(|record| record.player_id == player_id)
        .map_or(Position::CentreMidfielder, |record| record.position)
}

fn season_era_bucket(
    summary: &crate::SeasonWrappedSummary,
    previous_tier: Option<u8>,
) -> &'static str {
    let relegated = previous_tier.is_some_and(|previous| {
        summary.league_tier > 0 && previous > 0 && summary.league_tier > previous
    });
    let promoted = previous_tier.is_some_and(|previous| {
        summary.league_tier > 0 && previous > 0 && summary.league_tier < previous
    });
    let trophies = u8::from(summary.league_position == 1)
        + u8::from(summary.domestic_cup_run == "Winners")
        + u8::from(summary.continental_cup_run == "Winners");
    if trophies > 0 || (summary.league_tier <= 1 && (1..=4).contains(&summary.league_position)) {
        return "dominant";
    }
    if relegated || summary.board_verdict == "Furious" || summary.league_position >= 14 {
        return "rebuild";
    }
    if promoted || (summary.league_tier > 1 && summary.league_position <= 6) {
        return "climb";
    }
    if summary.board_verdict == "Under pressure" || summary.league_position >= 11 {
        return "rebuild";
    }
    "foundation"
}

fn era_label(bucket: &str) -> &'static str {
    match bucket {
        "dominant" => "The Dynasty",
        "climb" => "The Climb",
        "rebuild" => "The Rebuild",
        _ => "The Foundation",
    }
}

fn era_headline(bucket: &str, trophies: u32, promotions: u32, relegations: u32) -> String {
    let mut parts = Vec::new();
    if trophies > 0 {
        parts.push(format!(
            "{trophies} {}",
            if trophies == 1 { "trophy" } else { "trophies" }
        ));
    }
    if promotions > 0 {
        parts.push(format!(
            "{promotions} {}",
            if promotions == 1 {
                "promotion"
            } else {
                "promotions"
            }
        ));
    }
    if relegations > 0 {
        parts.push(format!(
            "{relegations} {}",
            if relegations == 1 {
                "relegation"
            } else {
                "relegations"
            }
        ));
    }
    if !parts.is_empty() {
        return parts.join(" · ");
    }
    match bucket {
        "dominant" => "A trophy-chasing side at the top of its powers.".to_string(),
        "climb" => "Building upward, season after season.".to_string(),
        "rebuild" => "A hard reset that forged the next generation.".to_string(),
        _ => "Steady progress and a clear club identity.".to_string(),
    }
}

impl Game {
    // ----- Load backfill and cleanup ---------------------------------------

    pub(crate) fn ensure_storyline_data(&mut self) {
        if self.user_managed_clubs.is_empty() {
            self.user_managed_clubs.push(self.user_club_id);
        } else if !self.user_managed_clubs.contains(&self.user_club_id) {
            self.user_managed_clubs.push(self.user_club_id);
        }
        let valid_clubs: HashSet<ClubId> = self.world.clubs.iter().map(|club| club.id).collect();
        self.user_managed_clubs
            .retain(|club_id| valid_clubs.contains(club_id));
        let user_club_id = self.user_club_id;
        for summary in &mut self.season_wrapped_summaries {
            if summary.club_id.is_none() {
                summary.club_id = Some(user_club_id);
            }
            if summary.league_tier == 0 {
                if let Some(league) = self
                    .world
                    .leagues
                    .iter()
                    .find(|league| league.name == summary.league_name)
                {
                    summary.league_tier = league.tier;
                } else if let Some(club) = self.world.club(user_club_id) {
                    if let Some(league) = self.world.league(club.league_id) {
                        if league.name == summary.league_name {
                            summary.league_tier = league.tier;
                        }
                    }
                }
            }
        }
        for entry in &mut self.identity_history {
            if entry.club_id.is_none() {
                entry.club_id = Some(user_club_id);
            }
        }
        self.job_offers.retain(|offer| {
            valid_clubs.contains(&offer.club_id)
                && offer.club_id != self.user_club_id
                && offer.expires_on >= self.date
        });
        let max_offer_id = self
            .job_offers
            .iter()
            .map(|offer| offer.id)
            .max()
            .unwrap_or(0);
        if self.next_job_offer_id <= max_offer_id {
            self.next_job_offer_id = max_offer_id.saturating_add(1);
        }
        if self.next_job_offer_id == 0 {
            self.next_job_offer_id = 1;
        }
        let managed = self.user_managed_clubs.clone();
        self.sync_former_club_players(&managed);
        for record in &mut self.former_club_players {
            if record.retired && self.world.player(record.player_id).is_some() {
                record.retired = false;
            }
        }
        self.reconcile_iconic_numbers();
    }

    pub fn reconcile_iconic_numbers(&mut self) {
        let player_clubs: HashMap<PlayerId, Option<ClubId>> = self
            .world
            .players
            .iter()
            .map(|player| (player.id, player.club_id))
            .collect();
        for club in &mut self.world.clubs {
            if club.iconic_numbers.is_empty() {
                continue;
            }
            for record in &mut club.iconic_numbers {
                if let Some(holder_id) = record.holder_player_id {
                    let still_here =
                        player_clubs.get(&holder_id).copied().flatten() == Some(club.id);
                    if !still_here {
                        record.holder_player_id = None;
                    }
                }
            }
        }
    }

    // ----- Retiring legends ------------------------------------------------

    pub(crate) fn snapshot_retired_player(
        &self,
        player: &Player,
        was_captain: bool,
    ) -> RetiredPlayerSnapshot {
        let managed_clubs: HashSet<ClubId> = self.user_managed_clubs.iter().copied().collect();
        let club_id = player.club_id;
        let (club_apps, club_goals) = club_id
            .and_then(|club_id| {
                self.player_club_totals
                    .get(&club_id)
                    .and_then(|players| players.get(&player.id))
            })
            .map_or((0, 0), |total| (total.apps, total.goals));
        let mut career_apps_for_user = 0u32;
        for (club_id, players) in &self.player_club_totals {
            if managed_clubs.contains(club_id) {
                if let Some(total) = players.get(&player.id) {
                    career_apps_for_user = career_apps_for_user.saturating_add(total.apps);
                }
            }
        }
        if career_apps_for_user == 0 {
            for row in self.player_career_history_for(player.id) {
                if let Some(club_id) = row.club_id {
                    if managed_clubs.contains(&club_id) {
                        career_apps_for_user =
                            career_apps_for_user.saturating_add(u32::from(row.apps));
                    }
                }
            }
        }
        let former_player_of_user =
            career_apps_for_user > 0 || club_id.is_some_and(|id| managed_clubs.contains(&id));
        let mentor_club_id = club_id.or_else(|| {
            self.player_club_totals
                .iter()
                .filter_map(|(club_id, players)| {
                    players.get(&player.id).map(|total| (total.apps, *club_id))
                })
                .max_by_key(|(apps, club_id)| (*apps, Reverse(*club_id)))
                .map(|(_, club_id)| club_id)
        });
        let captain_seasons = club_id
            .and_then(|club_id| {
                self.club_captain_seasons
                    .get(&club_id)
                    .and_then(|players| players.get(&player.id))
                    .copied()
            })
            .unwrap_or(0);
        let user_club_legend = club_id == Some(self.user_club_id)
            && (club_apps >= ICONIC_LEGEND_MIN_APPS
                || club_goals >= ICONIC_LEGEND_MIN_GOALS
                || captain_seasons >= ICONIC_LEGEND_MIN_CAPTAIN_SEASONS);
        RetiredPlayerSnapshot {
            id: player.id,
            name: player.name.clone(),
            nationality_id: player.nation_id,
            age: player.age,
            position: player.position,
            leadership: player.attributes.leadership,
            current_ability: player.hidden.current_ability,
            traits: player.traits.clone(),
            squad_tier: player.squad_tier,
            club_id,
            club_apps,
            club_goals,
            was_captain,
            captain_seasons,
            mentor_club_id,
            former_player_of_user,
            career_apps_for_user: career_apps_for_user.min(u32::from(u16::MAX)) as u16,
            user_club_legend,
        }
    }

    pub(crate) fn process_retired_legends(
        &mut self,
        snapshots: &[RetiredPlayerSnapshot],
        report: &mut DayReport,
    ) {
        // Iconic shirt numbers and former-player records are handled first.
        for snapshot in snapshots {
            if snapshot.user_club_legend {
                self.award_iconic_number(snapshot, report);
            }
            let managed = self.user_managed_clubs.clone();
            if let Some(club_id) = snapshot.club_id {
                if managed.contains(&club_id) && snapshot.club_apps >= FORMER_PLAYER_MIN_APPS {
                    self.upsert_former_club_player(
                        club_id,
                        snapshot.id,
                        &snapshot.name,
                        snapshot.position,
                        fee_for_departure(self, club_id, snapshot.id),
                        true,
                    );
                }
            }
        }

        for snapshot in snapshots {
            if !snapshot_is_notable(snapshot) {
                continue;
            }
            let mut rng = SplitMix64::new(
                self.seed
                    ^ 0x5245_5449_5245_4D4E
                    ^ u64::from(snapshot.id).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                    ^ u64::from(self.season_start_year).wrapping_mul(0xD6E8_FEB8_6659_FD93),
            );
            let legend = snapshot.club_apps >= RETIRING_LEGEND_MIN_APPS
                || snapshot.club_goals >= 100
                || snapshot.captain_seasons >= ICONIC_LEGEND_MIN_CAPTAIN_SEASONS
                || (snapshot.was_captain && snapshot.club_apps >= ICONIC_LEGEND_MIN_APPS);
            let chance = if legend { 68 } else { 38 };
            if !rng.chance(chance) {
                continue;
            }
            let goes_into_management = rng.chance(42);
            if goes_into_management {
                self.create_legend_manager(snapshot, &mut rng, report);
            } else {
                self.create_legend_staff(snapshot, &mut rng, report);
            }
        }

        self.cap_free_agent_pools();
        let managed = self.user_managed_clubs.clone();
        self.sync_former_club_players(&managed);
        for record in &mut self.former_club_players {
            if record.retired && self.world.player(record.player_id).is_some() {
                record.retired = false;
            }
        }
        self.reconcile_iconic_numbers();
    }

    fn award_iconic_number(&mut self, snapshot: &RetiredPlayerSnapshot, report: &mut DayReport) {
        let Some(club_id) = snapshot.club_id else {
            return;
        };
        if club_id != self.user_club_id {
            return;
        }
        let claimed: HashSet<u8> = self
            .world
            .club(club_id)
            .map(|club| {
                club.iconic_numbers
                    .iter()
                    .map(|record| record.number)
                    .collect()
            })
            .unwrap_or_default();
        let Some(number) = iconic_candidates_for_position(snapshot.position)
            .iter()
            .copied()
            .find(|number| !claimed.contains(number))
        else {
            return;
        };
        let record = IconicNumberRecord {
            number,
            legend_name: snapshot.name.clone(),
            legend_player_id: snapshot.id,
            retired_season: u32::from(self.season_start_year),
            holder_player_id: None,
        };
        if let Some(club) = self.world.clubs.iter_mut().find(|club| club.id == club_id) {
            club.iconic_numbers.push(record);
            club.iconic_numbers.sort_by_key(|record| record.number);
        }
        let club_name = self.club_name(club_id);
        let first = format!(
            "{} retires after {} appearances and {} goals for {}.",
            snapshot.name, snapshot.club_apps, snapshot.club_goals, club_name
        );
        let second = format!(
            "Pass Down Shirt Number #{number} to a <= 23 First Team or Academy player from Club → History."
        );
        self.push_inbox(
            report,
            InboxKind::IconicNumber,
            format!("Iconic number available — #{number}"),
            vec![first, second],
            vec![InboxEntity::club(club_id, club_name)],
        );
    }

    fn create_legend_manager(
        &mut self,
        snapshot: &RetiredPlayerSnapshot,
        rng: &mut SplitMix64,
        report: &mut DayReport,
    ) {
        let mentor_club_id = snapshot.mentor_club_id.or(snapshot.club_id);
        let identity = mentor_club_id
            .map(|club_id| self.club_identity(club_id).preset)
            .unwrap_or(IdentityPreset::PragmaticGrind);
        let formation = mentor_club_id
            .map(default_formation_for_club)
            .unwrap_or(Formation::FourFourTwo);
        let nationality = self
            .world
            .nation(snapshot.nationality_id)
            .map_or_else(|| "Unknown".to_string(), |nation| nation.name.clone());
        let reputation = (4
            + snapshot.club_apps / 30
            + snapshot.club_goals / 20
            + u32::from(snapshot.leadership) / 4
            + u32::from(snapshot.club_apps >= RETIRING_LEGEND_MIN_APPS) * 3)
            .clamp(4, 16) as u8;
        let id = self
            .ai_managers
            .iter()
            .map(|manager| manager.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let manager = AiManager {
            id,
            name: snapshot.name.clone(),
            nationality,
            age: snapshot.age.clamp(34, 70),
            reputation,
            preferred_identity: identity,
            preferred_formation: formation,
            club_id: None,
            hired_date: self.date,
            wins: 0,
            draws: 0,
            losses: 0,
            trophies: 0,
            former_player_id: Some(snapshot.id),
            mentor_club_id,
            former_player_of_user: snapshot.former_player_of_user,
            career_apps_for_user: snapshot.career_apps_for_user,
        };
        self.ai_managers.push(manager);
        self.ai_managers.sort_by_key(|manager| manager.id);
        if snapshot.former_player_of_user {
            let mut entities = Vec::new();
            if let Some(club_id) = mentor_club_id {
                if self.world.club(club_id).is_some() {
                    entities.push(InboxEntity::club(club_id, self.club_name(club_id)));
                }
            }
            let first = format!(
                "{} has moved into management after {} appearances under you.",
                snapshot.name, snapshot.career_apps_for_user
            );
            let second = format!(
                "He leaves the pitch with {} club appearances and {} goals.",
                snapshot.club_apps, snapshot.club_goals
            );
            self.push_inbox(
                report,
                InboxKind::ManagerNews,
                format!("Former player enters management — {}", snapshot.name),
                vec![first, second],
                entities,
            );
        }
        let _ = rng;
    }

    fn create_legend_staff(
        &mut self,
        snapshot: &RetiredPlayerSnapshot,
        rng: &mut SplitMix64,
        report: &mut DayReport,
    ) {
        let mentor_club_id = snapshot.mentor_club_id.or(snapshot.club_id);
        let role = if snapshot.position == Position::Goalkeeper {
            StaffRole::GoalkeepingCoach
        } else {
            match rng.range_usize(0, 2) {
                0 => StaffRole::AssistantManager,
                1 => StaffRole::FirstTeamCoach,
                _ => StaffRole::HeadOfYouth,
            }
        };
        let rating = ((u16::from(snapshot.current_ability) / 10
            + u16::from(snapshot.leadership) / 3)
            .clamp(4, 18)) as u8;
        let id = self
            .world
            .staff
            .iter()
            .map(|member| member.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        let expiry =
            GameDate::new(self.season_start_year.saturating_add(2), 6, 30).unwrap_or(self.date);
        let member = Staff {
            id,
            name: snapshot.name.clone(),
            nationality_id: snapshot.nationality_id,
            age: snapshot.age.clamp(30, 68),
            role,
            rating,
            wage_weekly: 300 + u32::from(rating) * u32::from(rating) * 55,
            contract_expiry: expiry,
            club_id: None,
            judging_ability: rating,
            judging_potential: rating,
            region_specialty: None,
            former_player_id: Some(snapshot.id),
            mentor_club_id,
            former_player_of_user: snapshot.former_player_of_user,
            career_apps_for_user: snapshot.career_apps_for_user,
        };
        self.world.staff.push(member);
        if snapshot.former_player_of_user {
            let mut entities = vec![InboxEntity::staff(id, snapshot.name.clone())];
            if let Some(club_id) = mentor_club_id {
                if self.world.club(club_id).is_some() {
                    entities.push(InboxEntity::club(club_id, self.club_name(club_id)));
                }
            }
            let first = format!(
                "{} has joined the coaching market as a {}.",
                snapshot.name,
                role.label().to_lowercase()
            );
            let second = format!(
                "The former player under you made {} appearances under your management.",
                snapshot.career_apps_for_user
            );
            self.push_inbox(
                report,
                InboxKind::StaffNews,
                format!("Former player enters coaching — {}", snapshot.name),
                vec![first, second],
                entities,
            );
        }
    }

    fn cap_free_agent_pools(&mut self) {
        let free_managers = self
            .ai_managers
            .iter()
            .filter(|manager| manager.club_id.is_none())
            .count();
        if free_managers > AI_MANAGER_FREE_AGENT_CAP {
            let excess = free_managers - AI_MANAGER_FREE_AGENT_CAP;
            let mut removable: Vec<(u8, Reverse<AiManagerId>)> = self
                .ai_managers
                .iter()
                .filter(|manager| manager.club_id.is_none() && manager.former_player_id.is_some())
                .map(|manager| (manager.reputation, Reverse(manager.id)))
                .collect();
            removable.sort();
            let remove_ids: HashSet<AiManagerId> = removable
                .into_iter()
                .take(excess)
                .map(|(_, Reverse(id))| id)
                .collect();
            if !remove_ids.is_empty() {
                self.ai_managers
                    .retain(|manager| !remove_ids.contains(&manager.id));
                self.manager_h2h
                    .retain(|manager_id, _| !remove_ids.contains(manager_id));
            }
        }

        let free_backroom = self
            .world
            .staff
            .iter()
            .filter(|member| member.club_id.is_none() && member.role != StaffRole::Scout)
            .count();
        if free_backroom > FREE_BACKROOM_STAFF_CAP {
            let excess = free_backroom - FREE_BACKROOM_STAFF_CAP;
            let mut removable: Vec<(u8, Reverse<StaffId>)> = self
                .world
                .staff
                .iter()
                .filter(|member| {
                    member.club_id.is_none()
                        && member.role != StaffRole::Scout
                        && member.former_player_id.is_some()
                })
                .map(|member| (member.rating, Reverse(member.id)))
                .collect();
            removable.sort();
            let remove_ids: HashSet<StaffId> = removable
                .into_iter()
                .take(excess)
                .map(|(_, Reverse(id))| id)
                .collect();
            if !remove_ids.is_empty() {
                self.world
                    .staff
                    .retain(|member| !remove_ids.contains(&member.id));
                self.scouting_assignments
                    .retain(|staff_id, _| !remove_ids.contains(staff_id));
            }
        }
    }

    // ----- Iconic shirt numbers -------------------------------------------

    pub fn assign_iconic_number(
        &mut self,
        number: u8,
        player_id: PlayerId,
    ) -> Result<IconicNumberRecord, CareerError> {
        let club_id = self.user_club_id;
        let player = self.world.player(player_id).ok_or_else(|| {
            CareerError::InvalidState(format!("player {player_id} does not exist"))
        })?;
        if player.club_id != Some(club_id) {
            return Err(CareerError::InvalidState(
                "the successor must be at your club".to_string(),
            ));
        }
        if player.age > 23 {
            return Err(CareerError::InvalidState(
                "the successor must be 23 or younger".to_string(),
            ));
        }
        let record_exists = self
            .world
            .club(club_id)
            .is_some_and(|club| club.iconic_numbers.iter().any(|rec| rec.number == number));
        if !record_exists {
            return Err(CareerError::InvalidState(format!(
                "shirt number #{number} has no iconic legend to inherit from"
            )));
        }
        let updated = {
            let club = self
                .world
                .clubs
                .iter_mut()
                .find(|club| club.id == club_id)
                .ok_or(CareerError::UnknownClub { club_id })?;
            for record in &mut club.iconic_numbers {
                if record.number != number && record.holder_player_id == Some(player_id) {
                    record.holder_player_id = None;
                }
            }
            let record = club
                .iconic_numbers
                .iter_mut()
                .find(|record| record.number == number)
                .expect("record existence checked above");
            record.holder_player_id = Some(player_id);
            record.clone()
        };
        if let Some(player) = self
            .world
            .players
            .iter_mut()
            .find(|player| player.id == player_id)
        {
            player.morale = player.morale.saturating_add(2).min(20);
        }
        Ok(updated)
    }

    pub fn iconic_number_for_player(
        &self,
        player_id: PlayerId,
    ) -> Option<(ClubId, IconicNumberRecord)> {
        for club in &self.world.clubs {
            if let Some(record) = club
                .iconic_numbers
                .iter()
                .find(|record| record.holder_player_id == Some(player_id))
            {
                return Some((club.id, record.clone()));
            }
        }
        None
    }

    // ----- Former club players --------------------------------------------

    pub fn former_club_players_for(&self, club_id: ClubId) -> Vec<&FormerClubPlayer> {
        let mut records: Vec<&FormerClubPlayer> = self
            .former_club_players
            .iter()
            .filter(|record| record.club_id == club_id)
            .collect();
        records.sort_by(|first, second| {
            second
                .apps
                .cmp(&first.apps)
                .then_with(|| second.goals.cmp(&first.goals))
                .then_with(|| first.player_name.cmp(&second.player_name))
                .then_with(|| first.player_id.cmp(&second.player_id))
        });
        records
    }

    pub fn former_player_status(&self, player_id: PlayerId) -> FormerClubPlayerStatus {
        if let Some(player) = self.world.player(player_id) {
            return FormerClubPlayerStatus::Active {
                club_id: player.club_id,
            };
        }
        if let Some(manager) = self
            .ai_managers
            .iter()
            .find(|manager| manager.former_player_id == Some(player_id))
        {
            return FormerClubPlayerStatus::Managing {
                club_id: manager.club_id,
                manager_id: manager.id,
            };
        }
        if let Some(member) = self
            .world
            .staff
            .iter()
            .find(|member| member.former_player_id == Some(player_id))
        {
            return FormerClubPlayerStatus::Coaching {
                club_id: member.club_id,
                staff_id: member.id,
            };
        }
        FormerClubPlayerStatus::Retired
    }

    pub(crate) fn sync_former_club_players(&mut self, club_ids: &[ClubId]) {
        let mut additions = Vec::new();
        for &club_id in club_ids {
            if self.world.club(club_id).is_none() {
                continue;
            }
            let existing: HashSet<PlayerId> = self
                .former_club_players
                .iter()
                .filter(|record| record.club_id == club_id)
                .map(|record| record.player_id)
                .collect();
            let mut candidate_ids: BTreeMap<PlayerId, (String, u32, u32)> = BTreeMap::new();
            if let Some(players) = self.player_club_totals.get(&club_id) {
                for (player_id, total) in players {
                    if total.apps >= FORMER_PLAYER_MIN_APPS {
                        candidate_ids.insert(
                            *player_id,
                            (total.player_name.clone(), total.apps, total.goals),
                        );
                    }
                }
            }
            for record in &self.transfer_history {
                if record.from_club_id == Some(club_id) && record.fee >= FORMER_PLAYER_MIN_FEE {
                    candidate_ids.entry(record.player_id).or_insert_with(|| {
                        let apps = self
                            .player_club_totals
                            .get(&club_id)
                            .and_then(|players| players.get(&record.player_id))
                            .map_or(0, |total| total.apps);
                        let goals = self
                            .player_club_totals
                            .get(&club_id)
                            .and_then(|players| players.get(&record.player_id))
                            .map_or(0, |total| total.goals);
                        (record.player_name.clone(), apps, goals)
                    });
                }
            }
            for (player_id, (name, apps, goals)) in candidate_ids {
                if existing.contains(&player_id) {
                    continue;
                }
                if self
                    .world
                    .player(player_id)
                    .is_some_and(|player| player.club_id == Some(club_id))
                {
                    continue;
                }
                let position = position_from_player_or_history(self, club_id, player_id);
                let fee = fee_for_departure(self, club_id, player_id);
                let (assists, clean_sheets, avg_rating) =
                    aggregate_history_for_club(self, player_id, club_id);
                let retired = self.world.player(player_id).is_none();
                additions.push(FormerClubPlayer {
                    player_id,
                    player_name: name,
                    club_id,
                    position,
                    departed_season: self.season_start_year,
                    apps,
                    goals,
                    assists,
                    clean_sheets,
                    avg_rating,
                    transfer_fee: fee,
                    retired,
                });
            }
        }
        if !additions.is_empty() {
            self.former_club_players.extend(additions);
        }
        // Keep the index bounded per club by retaining the most established names.
        let mut by_club: BTreeMap<ClubId, Vec<usize>> = BTreeMap::new();
        for (index, record) in self.former_club_players.iter().enumerate() {
            by_club.entry(record.club_id).or_default().push(index);
        }
        let mut remove = HashSet::new();
        for (_, indices) in by_club {
            if indices.len() <= FORMER_CLUB_PLAYER_CAP_PER_CLUB {
                continue;
            }
            let mut sorted = indices;
            sorted.sort_by_key(|index| {
                let record = &self.former_club_players[*index];
                (record.apps, record.goals, Reverse(record.player_id))
            });
            let excess = sorted.len() - FORMER_CLUB_PLAYER_CAP_PER_CLUB;
            remove.extend(sorted.into_iter().take(excess));
        }
        if !remove.is_empty() {
            let mut index = 0usize;
            self.former_club_players.retain(|_| {
                let keep = !remove.contains(&index);
                index += 1;
                keep
            });
        }
    }

    fn upsert_former_club_player(
        &mut self,
        club_id: ClubId,
        player_id: PlayerId,
        player_name: &str,
        position: Position,
        transfer_fee: i64,
        retired: bool,
    ) {
        let (assists, clean_sheets, avg_rating) =
            aggregate_history_for_club(self, player_id, club_id);
        let (apps, goals) = self
            .player_club_totals
            .get(&club_id)
            .and_then(|players| players.get(&player_id))
            .map_or((0, 0), |total| (total.apps, total.goals));
        if apps < FORMER_PLAYER_MIN_APPS && transfer_fee < FORMER_PLAYER_MIN_FEE {
            return;
        }
        let departed_season = self.season_start_year;
        if let Some(record) = self
            .former_club_players
            .iter_mut()
            .find(|record| record.club_id == club_id && record.player_id == player_id)
        {
            record.player_name = player_name.to_string();
            record.position = position;
            record.departed_season = departed_season;
            record.apps = apps;
            record.goals = goals;
            record.assists = assists;
            record.clean_sheets = clean_sheets;
            record.avg_rating = avg_rating;
            record.transfer_fee = record.transfer_fee.max(transfer_fee);
            record.retired = retired;
            return;
        }
        self.former_club_players.push(FormerClubPlayer {
            player_id,
            player_name: player_name.to_string(),
            club_id,
            position,
            departed_season,
            apps,
            goals,
            assists,
            clean_sheets,
            avg_rating,
            transfer_fee,
            retired,
        });
    }

    pub(crate) fn record_former_player_departure(
        &mut self,
        club_id: ClubId,
        player_id: PlayerId,
        player_name: &str,
        position: Position,
        transfer_fee: i64,
    ) {
        let managed = self.user_managed_clubs.contains(&club_id) || club_id == self.user_club_id;
        if !managed {
            return;
        }
        self.upsert_former_club_player(
            club_id,
            player_id,
            player_name,
            position,
            transfer_fee,
            false,
        );
    }

    // ----- Club Museum: eras and all-time XI ------------------------------

    pub fn club_eras(&self, club_id: ClubId) -> Vec<ClubEra> {
        if self.world.club(club_id).is_none() {
            return Vec::new();
        }
        let user_club_id = self.user_club_id;
        let mut summaries: BTreeMap<u16, &crate::SeasonWrappedSummary> = BTreeMap::new();
        for summary in &self.season_wrapped_summaries {
            let belongs = summary.club_id == Some(club_id)
                || (summary.club_id.is_none() && club_id == user_club_id);
            if belongs {
                summaries.insert(summary.season_start_year, summary);
            }
        }
        let mut identity_rows: BTreeMap<u16, &crate::ClubIdentityHistoryEntry> = BTreeMap::new();
        for entry in &self.identity_history {
            let belongs = entry.club_id == Some(club_id)
                || (entry.club_id.is_none() && club_id == user_club_id);
            if belongs {
                identity_rows.insert(entry.season_start_year, entry);
            }
        }
        let mut years: Vec<u16> = summaries
            .keys()
            .chain(identity_rows.keys())
            .copied()
            .collect();
        years.sort_unstable();
        years.dedup();
        if years.is_empty() {
            return Vec::new();
        }
        let mut seasons: Vec<(ClubEraSeason, &'static str, i8)> = Vec::new();
        let mut previous_tier: Option<u8> = None;
        for year in years {
            let summary = summaries.get(&year).copied();
            let identity = identity_rows.get(&year).copied();
            let league_tier = summary.map_or(0, |summary| summary.league_tier);
            let identity_label = identity
                .map(|entry| entry.preset.label().to_string())
                .or_else(|| summary.map(|summary| summary.identity_preset_label.clone()))
                .unwrap_or_else(|| "Unknown".to_string());
            let league_position = summary
                .map(|summary| summary.league_position)
                .or_else(|| identity.and_then(|entry| entry.league_position))
                .unwrap_or(0);
            let season = ClubEraSeason {
                season_start_year: year,
                season_label: summary.map_or_else(
                    || format!("{}/{:02}", year, (year + 1) % 100),
                    |summary| summary.season_label.clone(),
                ),
                league_name: summary
                    .map_or_else(|| "League".to_string(), |s| s.league_name.clone()),
                league_tier,
                league_position,
                points: summary.map_or(0, |summary| summary.points),
                board_verdict: summary.map_or_else(
                    || "Archived".to_string(),
                    |summary| summary.board_verdict.clone(),
                ),
                identity_preset_label: identity_label,
                domestic_cup_run: summary.map_or_else(
                    || "—".to_string(),
                    |summary| summary.domestic_cup_run.clone(),
                ),
                continental_cup_run: summary.map_or_else(
                    || "—".to_string(),
                    |summary| summary.continental_cup_run.clone(),
                ),
                top_scorer_name: summary
                    .and_then(|summary| summary.top_scorer.as_ref())
                    .map(|highlight| highlight.player_name.clone()),
                top_scorer_detail: summary
                    .and_then(|summary| summary.top_scorer.as_ref())
                    .map(|highlight| highlight.detail.clone()),
                player_of_season_name: summary
                    .and_then(|summary| summary.player_of_season.as_ref())
                    .map(|highlight| highlight.player_name.clone()),
                player_of_season_detail: summary
                    .and_then(|summary| summary.player_of_season.as_ref())
                    .map(|highlight| highlight.detail.clone()),
                trophies: summary.map_or(0, count_summary_trophies),
            };
            let bucket = summary.map_or_else(
                || {
                    if league_position >= 14 {
                        "rebuild"
                    } else if (1..=4).contains(&league_position) {
                        "dominant"
                    } else {
                        "foundation"
                    }
                },
                |summary| season_era_bucket(summary, previous_tier),
            );
            let tier_move = if league_tier > 0 {
                match previous_tier {
                    Some(previous) if league_tier < previous => 1,
                    Some(previous) if league_tier > previous => -1,
                    _ => 0,
                }
            } else {
                0
            };
            if league_tier > 0 {
                previous_tier = Some(league_tier);
            }
            seasons.push((season, bucket, tier_move));
        }
        let mut eras = Vec::new();
        let mut index = 0usize;
        while index < seasons.len() {
            let bucket = seasons[index].1;
            let start = index;
            while index < seasons.len() && seasons[index].1 == bucket {
                index += 1;
            }
            let slice = &seasons[start..index];
            let first_year = slice
                .first()
                .map_or(0, |(season, _, _)| season.season_start_year);
            let last_year = slice
                .last()
                .map_or(0, |(season, _, _)| season.season_start_year);
            let mut trophy_count = 0u32;
            let mut promotion_count = 0u32;
            let mut relegation_count = 0u32;
            let mut performer_counts: BTreeMap<String, u32> = BTreeMap::new();
            for (season, _, tier_move) in slice {
                trophy_count = trophy_count.saturating_add(u32::from(season.trophies));
                if *tier_move > 0 {
                    promotion_count = promotion_count.saturating_add(1);
                } else if *tier_move < 0 {
                    relegation_count = relegation_count.saturating_add(1);
                }
                for name in [
                    season.top_scorer_name.as_ref(),
                    season.player_of_season_name.as_ref(),
                ]
                .into_iter()
                .flatten()
                {
                    *performer_counts.entry(name.clone()).or_insert(0) += 1;
                }
            }
            let top_performer = performer_counts
                .into_iter()
                .max_by(|first, second| first.1.cmp(&second.1).then_with(|| second.0.cmp(&first.0)))
                .map(|(name, _)| name);
            let label = era_label(bucket).to_string();
            let title = if first_year == last_year {
                format!("{first_year}: {label}")
            } else {
                format!("{first_year}–{last_year}: {label}")
            };
            eras.push(ClubEra {
                label,
                title,
                start_year: first_year,
                end_year: last_year,
                headline: era_headline(bucket, trophy_count, promotion_count, relegation_count),
                trophy_count,
                promotion_count,
                relegation_count,
                top_performer,
                seasons: slice.iter().map(|(season, _, _)| season.clone()).collect(),
            });
        }
        eras
    }

    pub fn all_time_best_xi(&self, club_id: ClubId) -> BestXi {
        let formation = if club_id == self.user_club_id {
            self.user_tactics.formation
        } else {
            Formation::FourFourTwo
        };
        let Some(club) = self.world.club(club_id) else {
            return BestXi {
                formation,
                players: Vec::new(),
            };
        };
        let club_name = club.name.clone();
        let mut candidate_ids: HashSet<PlayerId> = HashSet::new();
        if let Some(players) = self.player_club_totals.get(&club_id) {
            for (player_id, total) in players {
                if total.apps > 0 || total.goals > 0 {
                    candidate_ids.insert(*player_id);
                }
            }
        }
        for player in &self.world.players {
            if player.club_id == Some(club_id) {
                candidate_ids.insert(player.id);
            }
        }
        for record in &self.former_club_players {
            if record.club_id == club_id && record.apps > 0 {
                candidate_ids.insert(record.player_id);
            }
        }
        struct Candidate {
            player_id: PlayerId,
            name: String,
            position: Position,
            apps: u32,
            goals: u32,
            assists: u32,
            clean_sheets: u32,
            avg_rating: f64,
            trophies: u32,
            base_score: f64,
        }
        let mut candidates: Vec<Candidate> = candidate_ids
            .into_iter()
            .filter_map(|player_id| {
                let total = self
                    .player_club_totals
                    .get(&club_id)
                    .and_then(|players| players.get(&player_id));
                let history = self.player_career_history_for(player_id);
                let mut history_apps = 0u32;
                let mut history_goals = 0u32;
                let mut assists = 0u32;
                let mut clean_sheets = 0u32;
                let mut rating_weighted = 0f64;
                let mut rating_apps = 0u32;
                for row in &history {
                    if row.club_id != Some(club_id) {
                        continue;
                    }
                    let apps = u32::from(row.apps);
                    history_apps = history_apps.saturating_add(apps);
                    history_goals = history_goals.saturating_add(u32::from(row.goals));
                    assists = assists.saturating_add(u32::from(row.assists));
                    clean_sheets = clean_sheets.saturating_add(u32::from(row.clean_sheets));
                    if row.avg_rating > 0.0 && apps > 0 {
                        rating_weighted += row.avg_rating * f64::from(apps);
                        rating_apps = rating_apps.saturating_add(apps);
                    }
                }
                let apps = total.map_or(history_apps, |total| total.apps.max(history_apps));
                let goals = total.map_or(history_goals, |total| total.goals.max(history_goals));
                if apps == 0 && goals == 0 {
                    return None;
                }
                let avg_rating = if rating_apps > 0 {
                    rating_weighted / f64::from(rating_apps)
                } else {
                    6.0
                };
                let name = total
                    .map(|total| total.player_name.clone())
                    .or_else(|| self.world.player(player_id).map(|p| p.name.clone()))
                    .or_else(|| {
                        self.former_club_players
                            .iter()
                            .find(|record| {
                                record.club_id == club_id && record.player_id == player_id
                            })
                            .map(|record| record.player_name.clone())
                    })
                    .or_else(|| {
                        self.transfer_history
                            .iter()
                            .rev()
                            .find(|record| record.player_id == player_id)
                            .map(|record| record.player_name.clone())
                    })
                    .unwrap_or_else(|| format!("Player {player_id}"));
                let position = position_from_player_or_history(self, club_id, player_id);
                let trophies = self
                    .player_honors
                    .get(&player_id)
                    .map(|honors| {
                        honors
                            .iter()
                            .filter(|honor| honor.club_name == club_name)
                            .count() as u32
                    })
                    .unwrap_or(0);
                let base_score = avg_rating * 10.0
                    + f64::from(apps.min(500)) * 0.02
                    + f64::from(goals) * 0.25
                    + f64::from(assists) * 0.15
                    + f64::from(clean_sheets) * 0.08
                    + f64::from(trophies) * 0.6;
                Some(Candidate {
                    player_id,
                    name,
                    position,
                    apps,
                    goals,
                    assists,
                    clean_sheets,
                    avg_rating,
                    trophies,
                    base_score,
                })
            })
            .collect();
        candidates.sort_by(|first, second| {
            second
                .base_score
                .partial_cmp(&first.base_score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| first.player_id.cmp(&second.player_id))
        });
        let mut used: HashSet<PlayerId> = HashSet::new();
        let mut chosen: Vec<BestXiPlayer> = Vec::new();
        for (slot_index, slot) in formation.slots().iter().enumerate() {
            let mut best: Option<(usize, f64)> = None;
            for (index, candidate) in candidates.iter().enumerate() {
                if used.contains(&candidate.player_id) {
                    continue;
                }
                let fit = slot.positional_fit(candidate.position);
                if fit <= 0.0 {
                    continue;
                }
                let score =
                    candidate.base_score * (0.55 + 0.45 * f64::from(fit)) + f64::from(fit) * 12.0;
                if best.is_none_or(|(_, best_score)| score > best_score) {
                    best = Some((index, score));
                }
            }
            let Some((candidate_index, score)) = best else {
                continue;
            };
            let candidate = &candidates[candidate_index];
            used.insert(candidate.player_id);
            chosen.push(BestXiPlayer {
                player_id: candidate.player_id,
                player_name: candidate.name.clone(),
                position: candidate.position,
                slot_index: slot_index as u8,
                slot_position: slot.position,
                slot_line: match slot.line {
                    FormationLine::Goalkeeper => "gk",
                    FormationLine::Defence => "def",
                    FormationLine::Midfield => "mid",
                    FormationLine::Attack => "att",
                }
                .to_string(),
                slot_lane: slot.lane,
                apps: candidate.apps,
                goals: candidate.goals,
                assists: candidate.assists,
                clean_sheets: candidate.clean_sheets,
                avg_rating: candidate.avg_rating,
                trophies: candidate.trophies,
                score,
                player_exists: self.world.player(candidate.player_id).is_some(),
            });
        }
        BestXi {
            formation,
            players: chosen,
        }
    }

    // ----- Storyline job offers -------------------------------------------

    pub fn active_job_offers(&self) -> Vec<&JobOffer> {
        let mut offers: Vec<&JobOffer> = self
            .job_offers
            .iter()
            .filter(|offer| offer.is_active_on(self.date))
            .collect();
        offers.sort_by_key(|offer| offer.id);
        offers
    }

    pub(crate) fn maybe_generate_job_offers(&mut self, report: &mut DayReport) {
        self.expire_job_offers();
        if self.date.month() == 1
            && self.date.day() == 1
            && self.job_offer_january_season != Some(self.season_start_year)
        {
            self.job_offer_january_season = Some(self.season_start_year);
            self.generate_job_offers(report, JobOfferWindow::January);
        }
    }

    pub(crate) fn generate_summer_job_offers(&mut self, old_season: u16, report: &mut DayReport) {
        self.expire_job_offers();
        if self.job_offer_summer_season == Some(old_season) {
            return;
        }
        self.job_offer_summer_season = Some(old_season);
        self.generate_job_offers(report, JobOfferWindow::Summer);
    }

    fn expire_job_offers(&mut self) {
        self.job_offers.retain(|offer| {
            offer.is_active_on(self.date)
                && self.world.club(offer.club_id).is_some()
                && offer.club_id != self.user_club_id
        });
    }

    fn generate_job_offers(&mut self, report: &mut DayReport, window: JobOfferWindow) {
        if self.job_offers.len() >= 3 {
            return;
        }
        let mut rng = SplitMix64::new(
            self.seed
                ^ 0x4A4F_424F_4646_4552
                ^ u64::from(self.date.year()).wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ u64::from(self.date.month()).wrapping_mul(0xD6E8_FEB8)
                ^ u64::from(self.season_start_year),
        );
        let position_bonus = self.user_position().map_or(0, |position| {
            if position <= 4 {
                15
            } else if position <= 8 {
                8
            } else {
                0
            }
        });
        let chance = (35 + self.manager_reputation.min(20) * 2 + position_bonus).clamp(30, 90);
        if !rng.chance(u32::from(chance)) {
            return;
        }
        let target_count = if window == JobOfferWindow::Summer && rng.chance(35) {
            2
        } else {
            1
        };
        let dynasties = self.dynasty_clubs();
        let active_clubs: HashSet<ClubId> =
            self.job_offers.iter().map(|offer| offer.club_id).collect();
        let mut candidates: Vec<ClubId> = self
            .world
            .clubs
            .iter()
            .filter(|club| club.id != self.user_club_id)
            .filter(|club| !active_clubs.contains(&club.id))
            .filter(|club| {
                let lower = self.manager_reputation.saturating_sub(4).max(4);
                let upper = self.manager_reputation.saturating_add(8);
                club.reputation >= lower && club.reputation <= upper
            })
            .map(|club| club.id)
            .collect();
        if candidates.is_empty() {
            candidates = self
                .world
                .clubs
                .iter()
                .filter(|club| club.id != self.user_club_id)
                .filter(|club| !active_clubs.contains(&club.id))
                .map(|club| club.id)
                .collect();
        }
        if candidates.is_empty() {
            return;
        }
        let mut chosen_clubs = Vec::new();
        for _ in 0..target_count {
            if candidates.is_empty() {
                break;
            }
            let index = rng.range_usize(0, candidates.len() - 1);
            let club_id = candidates.swap_remove(index);
            if chosen_clubs.contains(&club_id) {
                continue;
            }
            chosen_clubs.push(club_id);
        }
        for club_id in chosen_clubs {
            let Some(club) = self.world.club(club_id).cloned() else {
                continue;
            };
            let league = self.world.league(club.league_id);
            let tier = league.map_or(2, |league| league.tier);
            let mut hook = None;
            for dynasty_id in &dynasties {
                let Some(dynasty) = self.world.club(*dynasty_id) else {
                    continue;
                };
                if dynasty.id != club.id && dynasty.league_id == club.league_id {
                    hook = Some((StorylineHook::DethroneYourDynasty, Some(dynasty.id)));
                    break;
                }
            }
            let (storyline_hook, former_club_id) = if let Some(hook) = hook {
                hook
            } else {
                let recent_takeover = self.world_event_history.iter().any(|record| {
                    record.kind == crate::WorldEventKind::TycoonTakeover
                        && record.club_id == club_id
                        && record.season.saturating_add(2) >= self.season_start_year
                });
                if recent_takeover {
                    (StorylineHook::PostTakeoverContender, None)
                } else if tier == 2 && club.reputation >= 10 {
                    (StorylineHook::FallenGiantRebuild, None)
                } else if tier == 2 {
                    (StorylineHook::Tier2PromotionProject, None)
                } else {
                    (StorylineHook::ContinentalContender, None)
                }
            };
            let narrative = narrative_for_hook(
                storyline_hook,
                former_club_id
                    .and_then(|id| self.world.club(id))
                    .map_or("your old club", |club| club.name.as_str()),
                &club.name,
            );
            let id = self.next_job_offer_id.max(1);
            self.next_job_offer_id = id.saturating_add(1);
            let expires_on = self.date.add_days(match window {
                JobOfferWindow::January => 14,
                JobOfferWindow::Summer => 21,
            });
            let offer = JobOffer {
                id,
                club_id,
                offered_on: self.date,
                expires_on,
                window,
                storyline_hook,
                narrative: narrative.clone(),
                former_club_id,
            };
            self.job_offers.push(offer);
            let expectation = self.board_expectation_for_club(club_id);
            let second = format!(
                "Board target: top-{expectation} · offer expires {}.",
                expires_on
            );
            let club_name = club.name.clone();
            self.push_inbox(
                report,
                InboxKind::JobOffer,
                format!("Job offer — {club_name}"),
                vec![narrative, second],
                vec![InboxEntity::club(club_id, club_name)],
            );
        }
    }

    pub fn respond_to_job_offer(
        &mut self,
        offer_id: u64,
        accept: bool,
    ) -> Result<bool, CareerError> {
        let offer = self
            .job_offers
            .iter()
            .find(|offer| offer.id == offer_id && offer.is_active_on(self.date))
            .cloned()
            .ok_or_else(|| {
                CareerError::InvalidState(format!("job offer {offer_id} is no longer active"))
            })?;
        self.job_offers.retain(|item| item.id != offer_id);
        let club_name = self.club_name(offer.club_id);
        if !accept {
            let body = vec![offer.narrative.clone()];
            self.push_inbox_direct(
                InboxKind::JobOffer,
                format!("Job offer declined — {club_name}"),
                body,
                vec![InboxEntity::club(offer.club_id, club_name)],
            );
            return Ok(false);
        }
        if offer.club_id == self.user_club_id {
            return Err(CareerError::InvalidState(
                "you already manage that club".to_string(),
            ));
        }
        if self.world.club(offer.club_id).is_none() {
            return Err(CareerError::InvalidState(format!(
                "club {} does not exist",
                offer.club_id
            )));
        }
        let old_club_id = self.user_club_id;
        let new_club_id = offer.club_id;
        let old_club_name = self.club_name(old_club_id);
        let managed = self.user_managed_clubs.clone();
        self.sync_former_club_players(&managed);
        let old_success = self.club_had_strong_success(old_club_id);
        // Free the new club's AI manager into the pool first.
        if let Some(index) = self
            .ai_managers
            .iter()
            .position(|manager| manager.club_id == Some(new_club_id))
        {
            self.ai_managers[index].club_id = None;
        }
        let replacement_id = self.fill_vacant_manager(old_club_id, old_success);
        let promoted_assistant = replacement_id.and_then(|manager_id| {
            let manager = self.ai_manager(manager_id)?;
            (old_success && manager.mentor_club_id == Some(old_club_id)).then(|| manager.clone())
        });
        self.user_club_id = new_club_id;
        if !self.user_managed_clubs.contains(&new_club_id) {
            self.user_managed_clubs.push(new_club_id);
        }
        self.user_lineup.clear();
        self.transfer_offers.clear();
        self.transfer_negotiations
            .retain(|negotiation| !negotiation.is_open());
        self.transfer_list.clear();
        self.loan_list.clear();
        self.loan_offers.clear();
        self.fire_sale_listings.clear();
        self.scout_assignments.clear();
        self.scouted_players.clear();
        self.scouting_assignments.clear();
        self.scouting_reports.clear();
        self.last_matchday_preview_fixture = None;
        self.deadline_day = None;
        self.job_offers.clear();
        self.season_record_breaks.clear();
        self.academy_stats.clear();
        self.mentor_assignments.clear();
        self.reconcile_iconic_numbers();
        let entities = vec![
            InboxEntity::club(new_club_id, club_name.clone()),
            InboxEntity::club(old_club_id, old_club_name.clone()),
        ];
        self.push_inbox_direct(
            InboxKind::JobOffer,
            format!("New chapter — appointed {club_name} manager"),
            vec![
                format!("You have left {old_club_name} to take charge of {club_name}."),
                offer.narrative.clone(),
            ],
            entities,
        );
        if let Some(manager) = promoted_assistant {
            if self.world.club(old_club_id).is_some() {
                let identity_label = self.club_identity(old_club_id).preset.label().to_string();
                self.push_inbox_direct(
                    InboxKind::ManagerNews,
                    format!(
                        "Dynasty handover — {} takes charge at {old_club_name}",
                        manager.name
                    ),
                    vec![
                        format!(
                            "{} steps up from assistant manager to replace you at {old_club_name}.",
                            manager.name
                        ),
                        format!("He carries the club's {identity_label} identity into the dugout."),
                    ],
                    vec![InboxEntity::club(old_club_id, old_club_name)],
                );
            }
        }
        self.former_club_players
            .retain(|record| self.world.club(record.club_id).is_some());
        self.active_chapter = None;
        self.pending_board_chapters.clear();
        self.pending_stadium_discount_pct = 0;
        let mut chapter_report = crate::career::DayReport::new(self.date, self.date);
        self.offer_board_chapters(&mut chapter_report, true);
        Ok(true)
    }

    fn dynasty_clubs(&self) -> Vec<ClubId> {
        let mut clubs: Vec<ClubId> = self
            .user_managed_clubs
            .iter()
            .copied()
            .filter(|club_id| self.club_had_strong_success(*club_id))
            .collect();
        clubs.sort_unstable();
        clubs.dedup();
        clubs
    }

    fn club_had_strong_success(&self, club_id: ClubId) -> bool {
        self.season_wrapped_summaries
            .iter()
            .filter(|summary| {
                summary.club_id == Some(club_id)
                    || (summary.club_id.is_none() && club_id == self.user_club_id)
            })
            .rev()
            .take(2)
            .any(|summary| {
                summary.league_position <= 4
                    || summary.domestic_cup_run == "Winners"
                    || summary.continental_cup_run == "Winners"
            })
    }
}

fn snapshot_is_notable(snapshot: &RetiredPlayerSnapshot) -> bool {
    snapshot.squad_tier == SquadTier::Senior
        && (snapshot.club_apps >= RETIRING_NOTABLE_MIN_APPS
            || snapshot.was_captain
            || snapshot.leadership >= 14
            || snapshot.traits.contains(&PlayerTrait::ModelPro)
            || snapshot.traits.contains(&PlayerTrait::CultHero))
}

fn count_summary_trophies(summary: &crate::SeasonWrappedSummary) -> u8 {
    u8::from(summary.league_position == 1)
        + u8::from(summary.domestic_cup_run == "Winners")
        + u8::from(summary.continental_cup_run == "Winners")
}

fn fee_for_departure(game: &Game, club_id: ClubId, player_id: PlayerId) -> i64 {
    game.transfer_history
        .iter()
        .filter(|record| record.player_id == player_id && record.from_club_id == Some(club_id))
        .map(|record| record.fee)
        .max()
        .unwrap_or(0)
}

fn aggregate_history_for_club(
    game: &Game,
    player_id: PlayerId,
    club_id: ClubId,
) -> (u32, u32, f64) {
    let mut assists = 0u32;
    let mut clean_sheets = 0u32;
    let mut rating_weighted = 0f64;
    let mut rating_apps = 0u32;
    for row in game.player_career_history_for(player_id) {
        if row.club_id != Some(club_id) {
            continue;
        }
        let apps = u32::from(row.apps);
        assists = assists.saturating_add(u32::from(row.assists));
        clean_sheets = clean_sheets.saturating_add(u32::from(row.clean_sheets));
        if row.avg_rating > 0.0 && apps > 0 {
            rating_weighted += row.avg_rating * f64::from(apps);
            rating_apps = rating_apps.saturating_add(apps);
        }
    }
    let avg_rating = if rating_apps > 0 {
        rating_weighted / f64::from(rating_apps)
    } else {
        0.0
    };
    (assists, clean_sheets, avg_rating)
}

fn narrative_for_hook(hook: StorylineHook, dynasty_name: &str, club_name: &str) -> String {
    match hook {
        StorylineHook::DethroneYourDynasty => {
            format!("Challenge the dynasty you built at {dynasty_name}")
        }
        StorylineHook::FallenGiantRebuild => {
            "Relegated giant rebuilding on a tight budget — return to Tier 1 in 1 season"
                .to_string()
        }
        StorylineHook::PostTakeoverContender => {
            format!("New owners at {club_name} want a statement appointment — crack the top four")
        }
        StorylineHook::Tier2PromotionProject => {
            format!("Win promotion with {club_name} — a hungry Tier 2 project with room to grow")
        }
        StorylineHook::ContinentalContender => {
            format!("Take {club_name} into continental contention")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::DayReport;
    use crate::identity::{IdentityPreset, SquadEthos};
    use crate::season_wrapped::SeasonWrappedSummary;
    use crate::{NewGameConfig, Season, World};
    use serde_json::{json, Value};

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    fn summary(
        game: &Game,
        year: u16,
        tier: u8,
        position: u16,
        domestic_cup: &str,
        continental_cup: &str,
    ) -> SeasonWrappedSummary {
        SeasonWrappedSummary {
            season_label: Season::new(year).label(),
            season_start_year: year,
            club_id: Some(game.user_club_id),
            league_name: if tier == 2 {
                "Second Tier".to_string()
            } else {
                game.user_league().name.clone()
            },
            league_tier: tier,
            league_position: position,
            board_expectation: 10,
            played: 38,
            won: 20,
            drawn: 10,
            lost: 8,
            points: 70,
            goals_for: 60,
            goals_against: 30,
            domestic_cup_run: domestic_cup.to_string(),
            continental_cup_run: continental_cup.to_string(),
            identity_preset: IdentityPreset::PragmaticGrind,
            identity_preset_label: "Pragmatic Grind".to_string(),
            squad_ethos: SquadEthos::BalancedCore,
            squad_ethos_label: "Balanced core".to_string(),
            identity_alignment: 70,
            identity_verdict: "Mostly on plan".to_string(),
            biggest_win: None,
            top_scorer: None,
            player_of_season: None,
            signing_of_season: None,
            breakthrough_youth: None,
            records_broken: Vec::new(),
            board_verdict: if position <= 4 {
                "Delighted".to_string()
            } else if position >= 14 {
                "Furious".to_string()
            } else {
                "Satisfied".to_string()
            },
            reputation_delta: 1,
            manager_reputation: 12,
            board_confidence: 54,
            chapter_readout: None,
        }
    }

    fn add_old_club_player(
        game: &mut Game,
        index: u32,
        age: u8,
        position: Position,
        apps: u32,
        goals: u32,
    ) -> PlayerId {
        let club_id = game.user_club_id;
        let template = game
            .world
            .players
            .iter()
            .find(|player| player.club_id == Some(club_id))
            .cloned()
            .expect("user squad player");
        let id = game
            .world
            .players
            .iter()
            .map(|player| player.id)
            .max()
            .unwrap_or(0)
            + 1
            + index;
        let mut player = template;
        player.id = id;
        player.club_id = Some(club_id);
        player.name = format!("Legend Test {index}");
        player.age = age;
        player.position = position;
        player.squad_number = None;
        player.squad_tier = SquadTier::Senior;
        player.attributes.leadership = 15;
        player.traits = vec![PlayerTrait::ModelPro];
        game.world.players.push(player);
        game.player_club_totals.entry(club_id).or_default().insert(
            id,
            crate::PlayerClubTotal {
                player_id: id,
                player_name: format!("Legend Test {index}"),
                apps,
                goals,
            },
        );
        id
    }

    #[test]
    fn retiring_legends_enter_bounded_manager_and_staff_pools_with_lineage() {
        let mut game = game();
        let mut retiring_ids = Vec::new();
        for index in 0..32u32 {
            let id = add_old_club_player(
                &mut game,
                index,
                38,
                if index % 2 == 0 {
                    Position::Striker
                } else {
                    Position::Goalkeeper
                },
                260,
                90,
            );
            retiring_ids.push(id);
        }
        let mut report = DayReport::new(game.date, game.date);
        let before_managers = game.ai_managers.len();
        let before_staff = game.world.staff.len();
        game.retire_players(&mut report);
        assert!(!retiring_ids.is_empty());
        let managers: Vec<_> = game
            .ai_managers
            .iter()
            .filter(|manager| {
                manager
                    .former_player_id
                    .is_some_and(|id| retiring_ids.contains(&id))
            })
            .collect();
        let staff: Vec<_> = game
            .world
            .staff
            .iter()
            .filter(|member| {
                member
                    .former_player_id
                    .is_some_and(|id| retiring_ids.contains(&id))
            })
            .collect();
        assert!(!managers.is_empty(), "expected at least one legend manager");
        assert!(!staff.is_empty(), "expected at least one legend coach");
        for manager in &managers {
            assert!(manager.former_player_of_user);
            assert_eq!(manager.career_apps_for_user, 260);
            assert_eq!(manager.mentor_club_id, Some(game.user_club_id));
            assert_eq!(manager.club_id, None);
        }
        for member in &staff {
            assert!(member.former_player_of_user);
            assert_eq!(member.career_apps_for_user, 260);
            assert_eq!(member.mentor_club_id, Some(game.user_club_id));
            assert_eq!(member.club_id, None);
        }
        assert!(game.ai_managers.len() >= before_managers);
        assert!(game.world.staff.len() >= before_staff);
        let free_managers = game
            .ai_managers
            .iter()
            .filter(|manager| manager.club_id.is_none())
            .count();
        let free_backroom = game
            .world
            .staff
            .iter()
            .filter(|member| member.club_id.is_none() && member.role != StaffRole::Scout)
            .count();
        assert!(free_managers <= AI_MANAGER_FREE_AGENT_CAP);
        assert!(free_backroom <= FREE_BACKROOM_STAFF_CAP);
        // The bounded pools stay bounded even after many more transitions.
        for extra in 0..60u32 {
            let id = game
                .ai_managers
                .iter()
                .map(|manager| manager.id)
                .max()
                .unwrap_or(0)
                + 1;
            let mut copy = game.ai_managers[0].clone();
            copy.id = id;
            copy.club_id = None;
            copy.former_player_id = Some(900_000 + extra);
            copy.reputation = extra as u8 % 18 + 1;
            game.ai_managers.push(copy);
        }
        game.cap_free_agent_pools();
        assert!(
            game.ai_managers
                .iter()
                .filter(|manager| manager.club_id.is_none())
                .count()
                <= AI_MANAGER_FREE_AGENT_CAP
        );
        assert!(
            game.world
                .staff
                .iter()
                .filter(|member| member.club_id.is_none() && member.role != StaffRole::Scout)
                .count()
                <= FREE_BACKROOM_STAFF_CAP
        );
    }

    #[test]
    fn iconic_numbers_are_created_assigned_and_cleaned_up() {
        let mut game = game();
        let legend_id = add_old_club_player(&mut game, 0, 38, Position::Striker, 150, 70);
        let young_id = game
            .world
            .players
            .iter()
            .filter(|player| player.club_id == Some(game.user_club_id))
            .find(|player| player.age <= 23)
            .map(|player| player.id)
            .unwrap_or_else(|| {
                let player = game
                    .world
                    .players
                    .iter_mut()
                    .find(|player| player.club_id == Some(game.user_club_id))
                    .expect("squad player");
                player.age = 20;
                player.id
            });
        let mut report = DayReport::new(game.date, game.date);
        game.retire_players(&mut report);
        let record = game
            .world
            .club(game.user_club_id)
            .expect("club")
            .iconic_numbers
            .iter()
            .find(|record| record.legend_player_id == legend_id)
            .cloned()
            .expect("iconic number created for retiring striker");
        assert_eq!(record.number, 9);
        assert_eq!(record.holder_player_id, None);
        assert!(report.new_inbox.iter().any(|item| {
            item.kind == InboxKind::IconicNumber
                && item
                    .body
                    .iter()
                    .any(|line| line.contains("Pass Down Shirt Number"))
        }));
        let morale_before = game.world.player(young_id).expect("young player").morale;
        let assigned = game.assign_iconic_number(9, young_id).expect("assign");
        assert_eq!(assigned.holder_player_id, Some(young_id));
        let morale_after = game.world.player(young_id).expect("young player").morale;
        assert!(morale_after >= morale_before);
        assert!(game
            .world
            .player(young_id)
            .is_some_and(|player| player.morale > 15 || player.morale == 20));
        // Holder leaves the club -> the record clears cleanly for reassignment.
        if let Some(player) = game.world.players.iter_mut().find(|p| p.id == young_id) {
            player.club_id = None;
        }
        game.reconcile_iconic_numbers();
        let cleared = game
            .world
            .club(game.user_club_id)
            .expect("club")
            .iconic_numbers
            .iter()
            .find(|record| record.number == 9)
            .expect("record remains")
            .clone();
        assert_eq!(cleared.holder_player_id, None);
        assert!(game.assign_iconic_number(9, young_id).is_err());
        // Older player rejected.
        let old_id = game
            .world
            .players
            .iter()
            .find(|player| player.club_id == Some(game.user_club_id) && player.age > 23)
            .map(|player| player.id)
            .expect("older player");
        assert!(game.assign_iconic_number(9, old_id).is_err());
    }

    #[test]
    fn club_eras_best_xi_and_former_players_are_tracked() {
        let mut game = game();
        let user_club = game.user_club_id;
        game.season_wrapped_summaries = vec![
            summary(&game, 2025, 2, 3, "Did not enter", "Did not qualify"),
            summary(&game, 2026, 1, 2, "Winners", "Did not qualify"),
            summary(&game, 2027, 1, 1, "Did not enter", "Winners"),
            summary(
                &game,
                2028,
                1,
                16,
                "Eliminated in Round of 32",
                "Did not qualify",
            ),
            summary(
                &game,
                2029,
                1,
                18,
                "Eliminated in Round of 32",
                "Did not qualify",
            ),
        ];
        game.identity_history = vec![crate::ClubIdentityHistoryEntry {
            season_start_year: 2025,
            season_label: "2025/26".to_string(),
            club_id: Some(user_club),
            preset: IdentityPreset::ControlledPossession,
            target_axes: crate::TacticalAxes::balanced(),
            actual_axes: crate::TacticalAxes::balanced(),
            squad_ethos: SquadEthos::BalancedCore,
            alignment_score: 80,
            league_position: Some(3),
        }];
        let eras = game.club_eras(user_club);
        assert!(eras.len() >= 3, "expected climb, dynasty, rebuild eras");
        assert!(eras.iter().any(|era| era.label == "The Climb"));
        assert!(eras.iter().any(|era| era.label == "The Dynasty"));
        assert!(eras.iter().any(|era| era.label == "The Rebuild"));
        let climb = eras.iter().find(|era| era.label == "The Climb").unwrap();
        assert_eq!(climb.start_year, 2025);
        assert_eq!(
            climb.seasons[0].identity_preset_label,
            "Controlled Possession"
        );
        let dynasty = eras.iter().find(|era| era.label == "The Dynasty").unwrap();
        assert_eq!(dynasty.trophy_count, 3);
        assert_eq!(dynasty.start_year, 2026);

        // Build all-time XI candidates from the current squad.
        let squad: Vec<(u32, String, Position)> = game
            .world
            .players_of_club(user_club)
            .map(|player| (player.id, player.name.clone(), player.position))
            .collect();
        assert!(squad.len() >= 11);
        for (index, (player_id, name, position)) in squad.iter().enumerate() {
            let goals = if position.group() == crate::PositionGroup::Attack {
                80 + index as u32
            } else {
                index as u32
            };
            game.player_club_totals
                .entry(user_club)
                .or_default()
                .insert(
                    *player_id,
                    crate::PlayerClubTotal {
                        player_id: *player_id,
                        player_name: name.clone(),
                        apps: 200 + index as u32,
                        goals,
                    },
                );
        }
        let best = game.all_time_best_xi(user_club);
        assert_eq!(best.players.len(), 11);
        assert_eq!(best.players[0].slot_position, Position::Goalkeeper);
        let mut ids = HashSet::new();
        for player in &best.players {
            assert!(ids.insert(player.player_id));
        }
        assert!(best
            .players
            .iter()
            .any(|player| player.position == Position::Striker && player.goals >= 80));

        // Former players: leave, then retire / move into management.
        let departed_id = squad[0].0;
        let departed_name = squad[0].1.clone();
        let departed_position = squad[0].2;
        if let Some(player) = game
            .world
            .players
            .iter_mut()
            .find(|player| player.id == departed_id)
        {
            player.club_id = Some(2);
        }
        game.sync_former_club_players(&[user_club]);
        let record = game
            .former_club_players
            .iter()
            .find(|record| record.club_id == user_club && record.player_id == departed_id)
            .cloned()
            .expect("notable departed player indexed");
        assert_eq!(record.player_name, departed_name);
        assert_eq!(record.position, departed_position);
        assert!(record.apps >= 25);
        match game.former_player_status(departed_id) {
            FormerClubPlayerStatus::Active { club_id } => assert_eq!(club_id, Some(2)),
            other => panic!("expected active status, got {other:?}"),
        }
        // Remove from world and convert into a manager -> status becomes Managing.
        game.world.players.retain(|player| player.id != departed_id);
        let manager_id = game
            .ai_managers
            .iter()
            .map(|manager| manager.id)
            .max()
            .unwrap_or(0)
            + 1;
        let mut former_manager = game.ai_managers[0].clone();
        former_manager.id = manager_id;
        former_manager.club_id = Some(3);
        former_manager.former_player_id = Some(departed_id);
        game.ai_managers.push(former_manager);
        match game.former_player_status(departed_id) {
            FormerClubPlayerStatus::Managing { club_id, .. } => assert_eq!(club_id, Some(3)),
            other => panic!("expected managing status, got {other:?}"),
        }
        assert_eq!(
            game.former_player_status(departed_id.saturating_add(99_999)),
            FormerClubPlayerStatus::Retired
        );
    }

    #[test]
    fn leaving_a_successful_club_promotes_the_assistant_to_rival_manager() {
        let mut game = game();
        let old_club = game.user_club_id;
        let assistant = game
            .world
            .staff_of_club(old_club)
            .find(|member| member.role == StaffRole::AssistantManager)
            .cloned()
            .expect("assistant manager seeded");
        game.season_wrapped_summaries =
            vec![summary(&game, 2024, 1, 1, "Winners", "Did not qualify")];
        let new_club = game
            .world
            .clubs
            .iter()
            .find(|club| club.id != old_club)
            .map(|club| club.id)
            .expect("other club");
        game.job_offers.push(JobOffer {
            id: 1,
            club_id: new_club,
            offered_on: game.date,
            expires_on: game.date.add_days(21),
            window: JobOfferWindow::Summer,
            storyline_hook: StorylineHook::ContinentalContender,
            narrative: "Take a top-flight side into continental contention".to_string(),
            former_club_id: None,
        });
        game.next_job_offer_id = 2;
        assert!(game.respond_to_job_offer(1, true).expect("accept job"));
        assert_eq!(game.user_club_id, new_club);
        assert!(game.user_managed_clubs.contains(&old_club));
        assert!(game.user_managed_clubs.contains(&new_club));
        let rival = game
            .ai_manager_for_club(old_club)
            .cloned()
            .expect("old club filled by assistant");
        assert_eq!(rival.name, assistant.name);
        assert_eq!(rival.mentor_club_id, Some(old_club));
        assert_eq!(
            rival.preferred_identity,
            game.club_identity(old_club).preset
        );
        assert!(game.ai_manager_for_club(new_club).is_none());
        assert!(!game.world.staff.iter().any(|member| {
            member.club_id == Some(old_club) && member.role == StaffRole::AssistantManager
        }));
        game.validate().expect("game valid after switching clubs");
    }

    #[test]
    fn legacy_payload_and_v1_world_pack_load_without_new_storyline_fields() {
        let mut game = game();
        game.season_wrapped_summaries = vec![summary(
            &game,
            2024,
            1,
            3,
            "Did not enter",
            "Did not qualify",
        )];
        let mut value = serde_json::to_value(&game).expect("serialize");
        let object = value.as_object_mut().expect("game object");
        for key in [
            "user_managed_clubs",
            "former_club_players",
            "job_offers",
            "next_job_offer_id",
            "job_offer_january_season",
            "job_offer_summer_season",
            "club_captain_seasons",
        ] {
            object.remove(key);
        }
        for club in value
            .get_mut("world")
            .and_then(|world| world.get_mut("clubs"))
            .and_then(Value::as_array_mut)
            .expect("clubs")
        {
            club.as_object_mut().expect("club").remove("iconic_numbers");
        }
        for manager in value
            .get_mut("ai_managers")
            .and_then(Value::as_array_mut)
            .expect("managers")
        {
            for key in [
                "former_player_id",
                "mentor_club_id",
                "former_player_of_user",
                "career_apps_for_user",
            ] {
                manager.as_object_mut().expect("manager").remove(key);
            }
        }
        for staff in value
            .get_mut("world")
            .and_then(|world| world.get_mut("staff"))
            .and_then(Value::as_array_mut)
            .expect("staff")
        {
            for key in [
                "former_player_id",
                "mentor_club_id",
                "former_player_of_user",
                "career_apps_for_user",
            ] {
                staff.as_object_mut().expect("staff").remove(key);
            }
        }
        for summary in value
            .get_mut("season_wrapped_summaries")
            .and_then(Value::as_array_mut)
            .expect("summaries")
        {
            summary.as_object_mut().expect("summary").remove("club_id");
            summary
                .as_object_mut()
                .expect("summary")
                .remove("league_tier");
        }
        for entry in value["identity_history"].as_array_mut().expect("identity") {
            entry.as_object_mut().expect("identity").remove("club_id");
        }
        let mut legacy: Game = serde_json::from_value(value).expect("legacy save loads");
        legacy.ensure_support_data();
        legacy.validate().expect("backfilled legacy save valid");
        assert_eq!(legacy.user_managed_clubs, vec![legacy.user_club_id]);
        assert_eq!(
            legacy.season_wrapped_summaries[0].club_id,
            Some(legacy.user_club_id)
        );
        assert_eq!(legacy.season_wrapped_summaries[0].league_tier, 1);
        assert!(legacy
            .world
            .clubs
            .iter()
            .all(|club| club.iconic_numbers.is_empty()));
        assert!(legacy
            .ai_managers
            .iter()
            .all(|manager| !manager.former_player_of_user));
        assert!(legacy
            .world
            .staff
            .iter()
            .all(|member| !member.former_player_of_user));

        // A v1 world pack exported before iconic numbers/lineage still parses.
        let mut world_value: Value =
            serde_json::from_str(&game.world.to_json().expect("world json")).expect("world value");
        for club in world_value["world"]["clubs"]
            .as_array_mut()
            .expect("world clubs")
        {
            club.as_object_mut().expect("club").remove("iconic_numbers");
        }
        for staff in world_value["world"]["staff"]
            .as_array_mut()
            .expect("world staff")
        {
            for key in [
                "former_player_id",
                "mentor_club_id",
                "former_player_of_user",
                "career_apps_for_user",
            ] {
                staff.as_object_mut().expect("staff").remove(key);
            }
        }
        let pack_json = serde_json::to_string(&json!({
            "format_version": 1,
            "world": world_value["world"],
        }))
        .expect("pack json");
        let world = World::from_json(&pack_json).expect("v1 world pack still loads");
        assert!(world
            .clubs
            .iter()
            .all(|club| club.iconic_numbers.is_empty()));
        assert!(world
            .staff
            .iter()
            .all(|member| !member.former_player_of_user));
    }
}
