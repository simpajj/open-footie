//! Three-year board chapters: fresh multi-season goals layered over the
//! season-to-season board review.
//!
//! Chapters are optional and serde-defaulted so legacy saves load unchanged.
//! An offer is sent as a crisp inbox decision card at the start of Season 2,
//! whenever a chapter finishes, when a manager takes over a new club, or after
//! winning promotion.

use serde::{Deserialize, Serialize};

use crate::career::{CareerError, DayReport, Game, SeasonSummary};
use crate::identity::IdentityPreset;
use crate::inbox::{InboxEntity, InboxKind};
use crate::operations::{facility_upgrade_preview, FacilityTrack, MAX_FACILITY_LEVEL};
use crate::{ClubId, Season};

pub const BOARD_CHAPTER_SEASONS: u16 = 3;
pub const YOUTH_TRANSITION_MIN_STARTERS: usize = 3;
pub const YOUTH_TRANSITION_TARGET_PERCENT: u8 = 45;
pub const IDENTITY_PIVOT_TARGET_ALIGNMENT: u8 = 75;
pub const IDENTITY_PIVOT_REQUIRED_SEASONS: u8 = 2;
pub const STADIUM_FUNDING_DISCOUNT_PERCENT: u8 = 25;
pub const SQUAD_REFRESH_MAX_XI_AGE: f32 = 26.5;
pub const SQUAD_REFRESH_REQUIRED_SEASONS: u8 = 2;
pub const CHAPTER_COMPLETION_REPUTATION_BONUS: u8 = 1;
pub const CHAPTER_COMPLETION_CONFIDENCE_BONUS: i8 = 8;

/// The five context-aware chapter archetypes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardChapterKind {
    YouthTransition,
    StadiumFundingPush,
    IdentityPivot,
    ContinentalPush,
    SquadRefresh,
}

impl BoardChapterKind {
    pub const ALL: [Self; 5] = [
        Self::YouthTransition,
        Self::StadiumFundingPush,
        Self::IdentityPivot,
        Self::ContinentalPush,
        Self::SquadRefresh,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::YouthTransition => "youth_transition",
            Self::StadiumFundingPush => "stadium_funding_push",
            Self::IdentityPivot => "identity_pivot",
            Self::ContinentalPush => "continental_push",
            Self::SquadRefresh => "squad_refresh",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::YouthTransition => "Youth Transition",
            Self::StadiumFundingPush => "Stadium Funding Push",
            Self::IdentityPivot => "Identity Pivot",
            Self::ContinentalPush => "Continental Push",
            Self::SquadRefresh => "Squad Refresh",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "youth_transition" => Some(Self::YouthTransition),
            "stadium_funding_push" => Some(Self::StadiumFundingPush),
            "identity_pivot" => Some(Self::IdentityPivot),
            "continental_push" => Some(Self::ContinentalPush),
            "squad_refresh" => Some(Self::SquadRefresh),
            _ => None,
        }
    }
}

/// Internal counters for one in-flight chapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ChapterTrackers {
    #[serde(default)]
    pub league_matches: u32,
    #[serde(default)]
    pub youth_start_matches: u32,
    #[serde(default)]
    pub transfer_profit: i64,
    #[serde(default)]
    pub seasons_tracked: u8,
    #[serde(default)]
    pub seasons_met: u8,
    #[serde(default)]
    pub seasons_qualified: u8,
    #[serde(default)]
    pub continental_knockout_reached: bool,
}

/// One active three-year board chapter.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardChapter {
    pub kind: BoardChapterKind,
    pub title: String,
    pub start_season: u16,
    pub end_season: u16,
    pub target_summary: String,
    pub progress_pct: u8,
    pub milestones: Vec<String>,
    pub reward_summary: String,
    /// Committed preset for IdentityPivot chapters.
    #[serde(default)]
    pub identity_preset: Option<IdentityPreset>,
    /// Net transfer profit target for StadiumFundingPush chapters.
    #[serde(default)]
    pub target_transfer_profit: i64,
    #[serde(default)]
    pub trackers: ChapterTrackers,
}

/// Historical chapter outcome, kept forever on the career.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardChapterRecord {
    pub kind: BoardChapterKind,
    pub title: String,
    pub start_season: u16,
    pub end_season: u16,
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub progress_pct: u8,
    #[serde(default)]
    pub target_summary: String,
    #[serde(default)]
    pub reward_summary: String,
    #[serde(default)]
    pub identity_preset: Option<IdentityPreset>,
}

/// Persistent board confidence score (0–100) fed by season reviews and chapter
/// progress nudges.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BoardConfidence {
    pub score: i8,
    #[serde(default)]
    pub last_delta: i8,
}

impl Default for BoardConfidence {
    fn default() -> Self {
        Self {
            score: 50,
            last_delta: 0,
        }
    }
}

impl BoardConfidence {
    pub fn adjust(&mut self, delta: i8) {
        self.last_delta = delta;
        self.score = (i16::from(self.score) + i16::from(delta)).clamp(0, 100) as i8;
    }

    pub fn label(&self) -> &'static str {
        match self.score {
            0..=24 => "Furious",
            25..=39 => "Under pressure",
            40..=59 => "Stable",
            60..=79 => "Satisfied",
            _ => "Delighted",
        }
    }
}

/// Result of evaluating a chapter at season rollover.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct ChapterOutcome {
    pub finished: bool,
    pub completed: bool,
}

/// Realistic cumulative net transfer profit target for a club.
pub fn stadium_funding_target(club: &crate::Club, tier: u8) -> i64 {
    let reputation = i64::from(club.reputation.clamp(1, 20));
    if tier == 1 {
        (8_000_000 + reputation * 1_000_000).max(10_000_000)
    } else {
        (3_000_000 + reputation * 500_000).max(4_000_000)
    }
}

fn chapter_reward_summary(kind: BoardChapterKind) -> &'static str {
    match kind {
        BoardChapterKind::YouthTransition => {
            "Manager Reputation +1 · Board Confidence lift · Youth Academy +1 level"
        }
        BoardChapterKind::StadiumFundingPush => {
            "Manager Reputation +1 · Board Confidence lift · 25% off next Stadium expansion"
        }
        BoardChapterKind::IdentityPivot => {
            "Manager Reputation +1 · Board Confidence lift · +5% commercial income"
        }
        BoardChapterKind::ContinentalPush => {
            "Manager Reputation +1 · Board Confidence lift · Club reputation +1"
        }
        BoardChapterKind::SquadRefresh => {
            "Manager Reputation +1 · Board Confidence lift · Wage budget +5%"
        }
    }
}

fn initial_milestones() -> Vec<String> {
    vec![
        "Year 1 — in progress".to_string(),
        "Year 2 — to come".to_string(),
        "Year 3 — to come".to_string(),
    ]
}

/// Preview copy for one chapter offer card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardChapterPreview {
    pub kind: BoardChapterKind,
    pub title: String,
    pub target_summary: String,
    pub reward_summary: String,
}

/// Context copy for one chapter offer, before selection.
pub fn board_chapter_preview(game: &Game, kind: BoardChapterKind) -> BoardChapterPreview {
    let club = game.user_club();
    let tier = game.user_league().tier;
    let target_summary = match kind {
        BoardChapterKind::YouthTransition => format!(
            "Start {YOUTH_TRANSITION_MIN_STARTERS}+ U21/Academy graduates in at least {YOUTH_TRANSITION_TARGET_PERCENT}% of league matches across three seasons."
        ),
        BoardChapterKind::StadiumFundingPush => {
            let target = stadium_funding_target(club, tier);
            format!(
                "Generate a cumulative {} net transfer profit over three seasons to unlock a {STADIUM_FUNDING_DISCOUNT_PERCENT}% discount on the next Stadium expansion.",
                crate::finance::compact_money_for_copy(target)
            )
        }
        BoardChapterKind::IdentityPivot => {
            let preset = game.club_identity(game.user_club_id).preset;
            format!(
                "Commit to {} and hold at least {IDENTITY_PIVOT_TARGET_ALIGNMENT}% season alignment in {IDENTITY_PIVOT_REQUIRED_SEASONS} of 3 seasons.",
                preset.label()
            )
        }
        BoardChapterKind::ContinentalPush => {
            "Reach the Continental Cup knockout stage within three seasons.".to_string()
        }
        BoardChapterKind::SquadRefresh => format!(
            "Finish top 2 in at least {SQUAD_REFRESH_REQUIRED_SEASONS} of 3 seasons with a starting XI average age of {SQUAD_REFRESH_MAX_XI_AGE:.1} or younger."
        ),
    };
    BoardChapterPreview {
        kind,
        title: kind.label().to_string(),
        target_summary,
        reward_summary: chapter_reward_summary(kind).to_string(),
    }
}

impl Game {
    /// Chapter-adjusted facility upgrade preview for UI cards and start logic.
    pub fn facility_upgrade_preview_for(
        &self,
        club_id: ClubId,
        track: FacilityTrack,
    ) -> Option<(u8, u32, i64, u32)> {
        let club = self.world.club(club_id)?;
        let facilities = self.club_facilities(club_id);
        let preview =
            facility_upgrade_preview(&facilities, club.reputation, club.stadium.capacity, track);
        Some(discounted_stadium_preview(self, club_id, track, preview))
    }

    pub fn board_chapter_offers(&self) -> &[BoardChapterKind] {
        &self.pending_board_chapters
    }

    pub fn active_board_chapter(&self) -> Option<&BoardChapter> {
        self.active_chapter.as_ref()
    }

    pub fn adjust_board_confidence(&mut self, delta: i8) {
        self.board_confidence.adjust(delta);
    }

    /// Context-appropriate three-chapter menu for the current club.
    pub fn chapter_offer_kinds(&self) -> Vec<BoardChapterKind> {
        let defending_champion = self
            .season_wrapped_summaries
            .iter()
            .rev()
            .find(|summary| summary.club_id == Some(self.user_club_id))
            .is_some_and(|summary| summary.league_position == 1)
            || self
                .season_summaries
                .last()
                .is_some_and(|summary| summary.user_position == 1);
        let tier_one = self.user_league().tier == 1;
        let mut offers = Vec::with_capacity(3);
        if defending_champion {
            offers.push(BoardChapterKind::SquadRefresh);
        }
        if tier_one {
            offers.push(BoardChapterKind::ContinentalPush);
        }
        for kind in [
            BoardChapterKind::YouthTransition,
            BoardChapterKind::StadiumFundingPush,
            BoardChapterKind::IdentityPivot,
        ] {
            if offers.len() >= 3 {
                break;
            }
            if !offers.contains(&kind) {
                offers.push(kind);
            }
        }
        offers.truncate(3);
        offers
    }

    /// Send the inbox decision card. With `force`, a job takeover or promotion
    /// can reset the cycle even if an old chapter is still active.
    pub fn offer_board_chapters(&mut self, report: &mut DayReport, force: bool) {
        if !self.pending_board_chapters.is_empty() {
            return;
        }
        if self.active_chapter.is_some() && !force {
            return;
        }
        if force {
            self.active_chapter = None;
        }
        let kinds = self.chapter_offer_kinds();
        if kinds.is_empty() {
            return;
        }
        self.pending_board_chapters = kinds.clone();
        let club_name = self.user_club().name.clone();
        let options = kinds
            .iter()
            .map(|kind| kind.label())
            .collect::<Vec<_>>()
            .join(" · ");
        self.push_inbox(
            report,
            InboxKind::BoardChapterOffer,
            format!("Board chapter offer — {club_name}"),
            vec![
                "The board has drawn up three three-year chapters and wants your choice."
                    .to_string(),
                format!("Options: {options}."),
                "Pick one in this card to lock in the target and reward.".to_string(),
            ],
            vec![InboxEntity::club(self.user_club_id, club_name)],
        );
    }

    /// One-click chapter selection from the inbox decision card.
    pub fn select_board_chapter(
        &mut self,
        kind: BoardChapterKind,
    ) -> Result<BoardChapter, CareerError> {
        if !self.pending_board_chapters.contains(&kind) {
            return Err(CareerError::InvalidState(format!(
                "{} is not one of the pending board chapters",
                kind.label()
            )));
        }
        let start_season = self.season_start_year;
        let end_season = start_season.saturating_add(BOARD_CHAPTER_SEASONS - 1);
        let club = self.user_club().clone();
        let tier = self.user_league().tier;
        let identity_preset = match kind {
            BoardChapterKind::IdentityPivot => Some(self.club_identity(self.user_club_id).preset),
            _ => None,
        };
        let preview = board_chapter_preview(self, kind);
        let target_transfer_profit = if kind == BoardChapterKind::StadiumFundingPush {
            stadium_funding_target(&club, tier)
        } else {
            0
        };
        let chapter = BoardChapter {
            kind,
            title: preview.title,
            start_season,
            end_season,
            target_summary: preview.target_summary,
            progress_pct: 0,
            milestones: initial_milestones(),
            reward_summary: preview.reward_summary,
            identity_preset,
            target_transfer_profit,
            trackers: ChapterTrackers::default(),
        };
        self.pending_board_chapters.clear();
        self.active_chapter = Some(chapter.clone());
        Ok(chapter)
    }

    /// Compact one-line readout for Club → Overview and Season Wrapped.
    pub fn chapter_readout(&self) -> Option<String> {
        if let Some(chapter) = &self.active_chapter {
            return Some(format!(
                "Board Chapter · {} — {}% · ends {}",
                chapter.title,
                chapter.progress_pct,
                Season::new(chapter.end_season).label()
            ));
        }
        if let Some(record) = self.completed_chapters.last() {
            return Some(format!(
                "Board Chapter · {} — {} · {}%",
                record.title,
                if record.completed {
                    "complete"
                } else {
                    "closed"
                },
                record.progress_pct
            ));
        }
        if !self.pending_board_chapters.is_empty() {
            return Some("Board Chapter offer awaiting your choice".to_string());
        }
        None
    }

    pub(crate) fn record_chapter_youth_match(&mut self, league_match: bool, youth_starters: usize) {
        if !league_match {
            return;
        }
        let Some(chapter) = &mut self.active_chapter else {
            return;
        };
        if chapter.kind != BoardChapterKind::YouthTransition {
            return;
        }
        chapter.trackers.league_matches = chapter.trackers.league_matches.saturating_add(1);
        if youth_starters >= YOUTH_TRANSITION_MIN_STARTERS {
            chapter.trackers.youth_start_matches =
                chapter.trackers.youth_start_matches.saturating_add(1);
        }
        chapter.progress_pct = youth_transition_progress(&chapter.trackers);
    }

    pub(crate) fn refresh_chapter_transfer_profit(&mut self) {
        let Some(chapter) = &self.active_chapter else {
            return;
        };
        if chapter.kind != BoardChapterKind::StadiumFundingPush {
            return;
        }
        let user_club_id = self.user_club_id;
        let start = chapter.start_season;
        let end = self.season_start_year;
        let profit: i64 = self
            .transfer_history
            .iter()
            .filter(|record| {
                record.season_start_year >= start
                    && record.season_start_year <= end
                    && record.fee > 0
            })
            .map(|record| {
                if record.from_club_id == Some(user_club_id) {
                    record.fee
                } else if record.to_club_id == user_club_id {
                    -record.fee
                } else {
                    0
                }
            })
            .sum();
        let target = if chapter.target_transfer_profit > 0 {
            chapter.target_transfer_profit
        } else {
            let tier = self.user_league().tier;
            stadium_funding_target(self.user_club(), tier)
        };
        if let Some(chapter) = &mut self.active_chapter {
            chapter.trackers.transfer_profit = profit;
            chapter.progress_pct = profit_progress(profit, target);
        }
    }

    /// Update annual progress, gentle confidence nudge, and archive a finished
    /// chapter. Completion rewards are applied by the caller after Season
    /// Wrapped is built so the recap shows the final state.
    pub(crate) fn evaluate_board_chapter_at_rollover(
        &mut self,
        summary: &SeasonSummary,
        _report: &mut DayReport,
    ) -> ChapterOutcome {
        let Some(mut chapter) = self.active_chapter.clone() else {
            return ChapterOutcome::default();
        };
        let season = self.season_start_year;
        if season < chapter.start_season {
            return ChapterOutcome::default();
        }
        let year_index = (season.saturating_sub(chapter.start_season) as usize).min(2);
        let user_club_id = self.user_club_id;
        let trackers = &mut chapter.trackers;

        match chapter.kind {
            BoardChapterKind::YouthTransition => {
                chapter.progress_pct = youth_transition_progress(trackers);
            }
            BoardChapterKind::StadiumFundingPush => {
                if chapter.target_transfer_profit <= 0 {
                    let tier = self.user_league().tier;
                    chapter.target_transfer_profit = stadium_funding_target(self.user_club(), tier);
                }
                let profit: i64 = self
                    .transfer_history
                    .iter()
                    .filter(|record| {
                        record.season_start_year >= chapter.start_season
                            && record.season_start_year <= season
                            && record.fee > 0
                    })
                    .map(|record| {
                        if record.from_club_id == Some(user_club_id) {
                            record.fee
                        } else if record.to_club_id == user_club_id {
                            -record.fee
                        } else {
                            0
                        }
                    })
                    .sum();
                trackers.transfer_profit = profit;
                chapter.progress_pct = profit_progress(profit, chapter.target_transfer_profit);
            }
            BoardChapterKind::IdentityPivot => {
                let committed = chapter
                    .identity_preset
                    .unwrap_or(IdentityPreset::PragmaticGrind);
                let current_preset = self.club_identity(user_club_id).preset;
                let profile = self.club_style_profile(user_club_id);
                trackers.seasons_tracked = trackers.seasons_tracked.saturating_add(1);
                if current_preset == committed
                    && profile.matches >= 5
                    && profile.alignment_score >= IDENTITY_PIVOT_TARGET_ALIGNMENT
                {
                    trackers.seasons_met = trackers.seasons_met.saturating_add(1);
                }
                chapter.progress_pct = (trackers
                    .seasons_met
                    .saturating_mul(100 / IDENTITY_PIVOT_REQUIRED_SEASONS.max(1)))
                .min(100);
            }
            BoardChapterKind::ContinentalPush => {
                if self.user_reached_continental_knockout(season) {
                    trackers.continental_knockout_reached = true;
                }
                let qualified = self
                    .cups
                    .continental
                    .as_ref()
                    .filter(|cup| cup.season_start_year == season)
                    .is_some_and(|cup| cup.entrants.contains(&user_club_id));
                chapter.progress_pct = if trackers.continental_knockout_reached {
                    100
                } else if qualified {
                    25
                } else {
                    0
                };
            }
            BoardChapterKind::SquadRefresh => {
                let profile = self.club_style_profile(user_club_id);
                let average_age = if profile.matches > 0 {
                    profile.average_xi_age
                } else {
                    self.season_style
                        .get(&user_club_id)
                        .map_or(0.0, |accumulator| accumulator.average_xi_age())
                };
                trackers.seasons_tracked = trackers.seasons_tracked.saturating_add(1);
                if summary.user_position > 0
                    && summary.user_position <= 2
                    && average_age > 0.0
                    && average_age <= SQUAD_REFRESH_MAX_XI_AGE
                {
                    trackers.seasons_qualified = trackers.seasons_qualified.saturating_add(1);
                }
                chapter.progress_pct = trackers
                    .seasons_qualified
                    .saturating_mul(100 / SQUAD_REFRESH_REQUIRED_SEASONS.max(1))
                    .min(100);
            }
        }

        let milestone = format!(
            "{} — {}% · {}",
            Season::new(season).label(),
            chapter.progress_pct,
            chapter_milestone_note(chapter.kind, &chapter.trackers)
        );
        if chapter.milestones.len() < 3 {
            chapter.milestones.resize(3, "Year — to come".to_string());
        }
        chapter.milestones[year_index] = milestone;

        // Gentle board confidence nudge while the chapter is in flight.
        let nudge = if chapter.progress_pct >= 75 {
            2
        } else if chapter.progress_pct >= 50 {
            1
        } else if chapter.progress_pct < 25 && year_index > 0 {
            -1
        } else {
            0
        };
        if nudge != 0 {
            self.adjust_board_confidence(nudge);
        }

        if season < chapter.end_season {
            self.active_chapter = Some(chapter);
            return ChapterOutcome::default();
        }

        let completed = match chapter.kind {
            BoardChapterKind::YouthTransition => {
                let matches = chapter.trackers.league_matches;
                let youth = chapter.trackers.youth_start_matches;
                matches > 0 && u32::from(YOUTH_TRANSITION_TARGET_PERCENT) * matches <= 100 * youth
            }
            BoardChapterKind::StadiumFundingPush => {
                chapter.trackers.transfer_profit >= chapter.target_transfer_profit
                    && chapter.target_transfer_profit > 0
            }
            BoardChapterKind::IdentityPivot => {
                chapter.trackers.seasons_met >= IDENTITY_PIVOT_REQUIRED_SEASONS
            }
            BoardChapterKind::ContinentalPush => chapter.trackers.continental_knockout_reached,
            BoardChapterKind::SquadRefresh => {
                chapter.trackers.seasons_qualified >= SQUAD_REFRESH_REQUIRED_SEASONS
            }
        };
        let record = BoardChapterRecord {
            kind: chapter.kind,
            title: chapter.title.clone(),
            start_season: chapter.start_season,
            end_season: chapter.end_season,
            completed,
            progress_pct: if completed { 100 } else { chapter.progress_pct },
            target_summary: chapter.target_summary.clone(),
            reward_summary: chapter.reward_summary.clone(),
            identity_preset: chapter.identity_preset,
        };
        self.completed_chapters.push(record);
        self.active_chapter = None;
        ChapterOutcome {
            finished: true,
            completed,
        }
    }

    /// Apply the concrete completion reward once the chapter record is filed.
    pub(crate) fn apply_board_chapter_completion_reward(
        &mut self,
        kind: BoardChapterKind,
        record: &BoardChapterRecord,
        report: &mut DayReport,
    ) {
        self.manager_reputation = self
            .manager_reputation
            .saturating_add(CHAPTER_COMPLETION_REPUTATION_BONUS)
            .min(20);
        self.adjust_board_confidence(CHAPTER_COMPLETION_CONFIDENCE_BONUS);
        let user_club_id = self.user_club_id;
        let perk_label = match kind {
            BoardChapterKind::YouthTransition => {
                let mut facilities = self.club_facilities(user_club_id);
                if facilities.youth_level < MAX_FACILITY_LEVEL {
                    facilities.youth_level = facilities.youth_level.saturating_add(1);
                    if let Some(stored) = self
                        .world
                        .facilities
                        .iter_mut()
                        .find(|entry| entry.club_id == user_club_id)
                    {
                        stored.youth_level = facilities.youth_level;
                    } else {
                        self.world.facilities.push(facilities.clone());
                    }
                    format!("Youth Academy raised to level {}.", facilities.youth_level)
                } else {
                    self.adjust_board_confidence(2);
                    "Academy already elite; the board added a confidence bonus.".to_string()
                }
            }
            BoardChapterKind::StadiumFundingPush => {
                self.pending_stadium_discount_pct = STADIUM_FUNDING_DISCOUNT_PERCENT;
                "Next Stadium expansion is 25% cheaper.".to_string()
            }
            BoardChapterKind::IdentityPivot => {
                self.chapter_commercial_bonus_pct =
                    self.chapter_commercial_bonus_pct.saturating_add(5).min(25);
                format!(
                    "Commercial income gains +{}% on future ledgers.",
                    self.chapter_commercial_bonus_pct
                )
            }
            BoardChapterKind::ContinentalPush => {
                if let Some(club) = self
                    .world
                    .clubs
                    .iter_mut()
                    .find(|club| club.id == user_club_id)
                {
                    club.reputation = club.reputation.saturating_add(1).min(20);
                }
                "Club reputation grew by +1.".to_string()
            }
            BoardChapterKind::SquadRefresh => {
                if let Some(club) = self
                    .world
                    .clubs
                    .iter_mut()
                    .find(|club| club.id == user_club_id)
                {
                    let raise = (club.wage_budget / 20).max(1);
                    club.wage_budget = club.wage_budget.saturating_add(raise);
                    format!(
                        "Wage budget increased by {}.",
                        crate::finance::compact_money_for_copy(i64::from(raise))
                    )
                } else {
                    "Wage budget adjusted.".to_string()
                }
            }
        };
        let club_name = self.user_club().name.clone();
        self.push_inbox(
            report,
            InboxKind::BoardUpdate,
            format!("Chapter complete — {}", record.title),
            vec![
                format!("Target achieved: {}.", record.target_summary),
                format!("Reward: {}. {perk_label}", record.reward_summary),
            ],
            vec![InboxEntity::club(user_club_id, club_name)],
        );
    }

    fn user_reached_continental_knockout(&self, season: u16) -> bool {
        let Some(cup) = self
            .cups
            .continental
            .as_ref()
            .filter(|cup| cup.season_start_year == season)
        else {
            return false;
        };
        if cup.winner == Some(self.user_club_id) || cup.runner_up == Some(self.user_club_id) {
            return true;
        }
        cup.knockout.iter().any(|round| {
            round.fixture_ids.iter().any(|fixture_id| {
                self.world
                    .fixtures
                    .iter()
                    .find(|fixture| fixture.id == *fixture_id)
                    .is_some_and(|fixture| {
                        fixture.result.is_some()
                            && (fixture.home_club_id == self.user_club_id
                                || fixture.away_club_id == self.user_club_id)
                    })
            })
        })
    }
}

fn youth_transition_progress(trackers: &ChapterTrackers) -> u8 {
    if trackers.league_matches == 0 {
        return 0;
    }
    let ratio =
        100.0 * f64::from(trackers.youth_start_matches) / f64::from(trackers.league_matches);
    ((ratio / f64::from(YOUTH_TRANSITION_TARGET_PERCENT)) * 100.0)
        .round()
        .clamp(0.0, 100.0) as u8
}

fn profit_progress(profit: i64, target: i64) -> u8 {
    if target <= 0 {
        return 0;
    }
    let ratio = (profit.max(0) as f64 / target as f64) * 100.0;
    ratio.round().clamp(0.0, 100.0) as u8
}

fn chapter_milestone_note(kind: BoardChapterKind, trackers: &ChapterTrackers) -> String {
    match kind {
        BoardChapterKind::YouthTransition => format!(
            "{}/{} league matches with 3+ U21 starters",
            trackers.youth_start_matches, trackers.league_matches
        ),
        BoardChapterKind::StadiumFundingPush => format!(
            "net transfer profit {}",
            crate::finance::compact_money_for_copy(trackers.transfer_profit)
        ),
        BoardChapterKind::IdentityPivot => {
            format!(
                "{}/{} seasons at 75%+ alignment",
                trackers.seasons_met, IDENTITY_PIVOT_REQUIRED_SEASONS
            )
        }
        BoardChapterKind::ContinentalPush => {
            if trackers.continental_knockout_reached {
                "knockout stage reached".to_string()
            } else {
                "knockout stage not yet reached".to_string()
            }
        }
        BoardChapterKind::SquadRefresh => format!(
            "{}/{} seasons top 2 with XI age <= 26.5",
            trackers.seasons_qualified, SQUAD_REFRESH_REQUIRED_SEASONS
        ),
    }
}

/// League fixtures only count for YouthTransition; the caller passes whether
/// the match was a league fixture involving the managed club.
pub(crate) fn is_league_match_for_chapter(
    competition: crate::FixtureCompetition,
    home_club_id: ClubId,
    away_club_id: ClubId,
    user_club_id: ClubId,
) -> bool {
    competition == crate::FixtureCompetition::League
        && (home_club_id == user_club_id || away_club_id == user_club_id)
}

/// Stadium expansion preview after any unlocked chapter discount. The discount
/// is consumed when the project starts.
pub(crate) fn discounted_stadium_preview(
    game: &Game,
    club_id: ClubId,
    track: FacilityTrack,
    preview: (u8, u32, i64, u32),
) -> (u8, u32, i64, u32) {
    if track != FacilityTrack::Stadium
        || club_id != game.user_club_id
        || game.pending_stadium_discount_pct == 0
    {
        return preview;
    }
    let (target, seats, cost, days) = preview;
    let discounted = (cost as i128
        * i128::from(100u8.saturating_sub(game.pending_stadium_discount_pct))
        / 100) as i64;
    (target, seats, discounted, days)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inbox::InboxKind;
    use crate::market::{TransferKind, TransferRecord};
    use crate::{GameDate, NewGameConfig};

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    fn summary(game: &Game, position: u16) -> SeasonSummary {
        SeasonSummary {
            season_label: game.season_label(),
            season_start_year: game.season_start_year,
            matches: 38,
            goals: 100,
            home_wins: 15,
            draws: 10,
            away_wins: 13,
            top_points: 80,
            bottom_points: 20,
            user_position: position,
            user_points: 70,
            top_scorer: None,
            awards: crate::SeasonAwards::default(),
        }
    }

    #[test]
    fn season_two_offer_has_three_context_chapters_and_selection_locks_one() {
        let mut game = game();
        assert!(game.pending_board_chapters.is_empty());
        let mut report = DayReport::new(game.date, game.date);
        game.offer_board_chapters(&mut report, false);
        assert_eq!(game.pending_board_chapters.len(), 3);
        assert!(report
            .new_inbox
            .iter()
            .any(|item| item.kind == InboxKind::BoardChapterOffer));
        // Tier 1 clubs receive the Continental Push option.
        assert!(game
            .pending_board_chapters
            .contains(&BoardChapterKind::ContinentalPush));
        let kind = game.pending_board_chapters[0];
        let chapter = game.select_board_chapter(kind).expect("select chapter");
        assert_eq!(chapter.start_season, game.season_start_year);
        assert_eq!(chapter.end_season, chapter.start_season + 2);
        assert_eq!(chapter.kind, kind);
        assert!(game.active_chapter.is_some());
        assert!(game.pending_board_chapters.is_empty());
        assert!(game
            .select_board_chapter(BoardChapterKind::YouthTransition)
            .is_err());
        assert!(game.chapter_readout().is_some());
    }

    #[test]
    fn defending_champions_receive_squad_refresh_offer() {
        let mut game = game();
        game.season_start_year = 2026;
        game.season_wrapped_summaries
            .push(crate::SeasonWrappedSummary {
                season_label: "2025/26".to_string(),
                season_start_year: 2025,
                club_id: Some(game.user_club_id),
                league_name: "League".to_string(),
                league_tier: 1,
                league_position: 1,
                board_expectation: 1,
                played: 38,
                won: 28,
                drawn: 5,
                lost: 5,
                points: 89,
                goals_for: 80,
                goals_against: 20,
                domestic_cup_run: "Winners".to_string(),
                continental_cup_run: "Winners".to_string(),
                identity_preset: IdentityPreset::PragmaticGrind,
                identity_preset_label: "Pragmatic Grind".to_string(),
                squad_ethos: crate::identity::SquadEthos::BalancedCore,
                squad_ethos_label: "Balanced core".to_string(),
                identity_alignment: 75,
                identity_verdict: "On plan".to_string(),
                biggest_win: None,
                top_scorer: None,
                player_of_season: None,
                signing_of_season: None,
                breakthrough_youth: None,
                records_broken: Vec::new(),
                board_verdict: "Delighted".to_string(),
                reputation_delta: 3,
                manager_reputation: 14,
                board_confidence: 65,
                chapter_readout: None,
            });
        let kinds = game.chapter_offer_kinds();
        assert!(kinds.contains(&BoardChapterKind::SquadRefresh));
        assert!(kinds.contains(&BoardChapterKind::ContinentalPush));
        assert_eq!(kinds.len(), 3);
    }

    #[test]
    fn youth_chapter_tracks_progress_annually_and_rewards_completion() {
        let mut game = game();
        let mut report = DayReport::new(game.date, game.date);
        game.offer_board_chapters(&mut report, false);
        game.pending_board_chapters = vec![BoardChapterKind::YouthTransition];
        let chapter = game
            .select_board_chapter(BoardChapterKind::YouthTransition)
            .expect("select youth chapter");
        assert_eq!(chapter.end_season, 2027);
        for _ in 0..10 {
            game.record_chapter_youth_match(true, 3);
        }
        assert_eq!(
            game.active_chapter.as_ref().expect("active").progress_pct,
            100
        );

        // Year 1: still active after the annual review.
        game.season_start_year = 2026;
        let outcome = game.evaluate_board_chapter_at_rollover(&summary(&game, 4), &mut report);
        assert!(!outcome.finished);
        assert!(game.active_chapter.is_some());
        assert!(game.active_chapter.as_ref().expect("active").progress_pct >= 90);

        // Year 3: finishes and completes.
        game.season_start_year = 2027;
        let outcome = game.evaluate_board_chapter_at_rollover(&summary(&game, 2), &mut report);
        assert!(outcome.finished);
        assert!(outcome.completed);
        assert!(game.active_chapter.is_none());
        let record = game.completed_chapters.last().cloned().expect("record");
        assert!(record.completed);
        assert_eq!(record.kind, BoardChapterKind::YouthTransition);

        let reputation_before = game.manager_reputation;
        let confidence_before = game.board_confidence.score;
        let youth_before = game.club_facilities(game.user_club_id).youth_level;
        game.apply_board_chapter_completion_reward(record.kind, &record, &mut report);
        assert_eq!(game.manager_reputation, reputation_before + 1);
        assert!(game.board_confidence.score > confidence_before);
        assert!(game.club_facilities(game.user_club_id).youth_level >= youth_before);
    }

    #[test]
    fn stadium_funding_chapter_unlocks_25_percent_discount_on_next_expansion() {
        let mut game = game();
        let mut report = DayReport::new(game.date, game.date);
        game.pending_board_chapters = vec![BoardChapterKind::StadiumFundingPush];
        let chapter = game
            .select_board_chapter(BoardChapterKind::StadiumFundingPush)
            .expect("select chapter");
        game.transfer_history.push(TransferRecord {
            player_id: 999_999,
            player_name: "Profit Sale".to_string(),
            age: 24,
            position: crate::Position::Striker,
            current_ability: 120,
            season_start_year: game.season_start_year,
            date: game.date,
            from_club_id: Some(game.user_club_id),
            from_club_name: game.user_club().name.clone(),
            from_tier: Some(1),
            to_club_id: 2,
            to_club_name: "Buyer".to_string(),
            to_tier: 1,
            fee: chapter.target_transfer_profit,
            value: chapter.target_transfer_profit,
            kind: TransferKind::Paid,
            was_listed: false,
        });
        game.refresh_chapter_transfer_profit();
        assert_eq!(
            game.active_chapter.as_ref().expect("active").progress_pct,
            100
        );
        game.season_start_year = chapter.end_season;
        let outcome = game.evaluate_board_chapter_at_rollover(&summary(&game, 1), &mut report);
        assert!(outcome.completed);
        let record = game.completed_chapters.last().cloned().expect("record");
        game.apply_board_chapter_completion_reward(record.kind, &record, &mut report);
        assert_eq!(game.pending_stadium_discount_pct, 25);

        // Starting the stadium project consumes the discount.
        let club = game.user_club().clone();
        let facilities = game.club_facilities(club.id);
        let preview = crate::operations::facility_upgrade_preview(
            &facilities,
            club.reputation,
            club.stadium.capacity,
            FacilityTrack::Stadium,
        );
        let expected = crate::board_chapter::discounted_stadium_preview(
            &game,
            club.id,
            FacilityTrack::Stadium,
            preview,
        );
        assert!(expected.2 < preview.2);
        if let Some(club_mut) = game.world.clubs.iter_mut().find(|c| c.id == club.id) {
            club_mut.balance = expected.2 + 1_000_000;
        }
        game.start_facility_upgrade(club.id, FacilityTrack::Stadium)
            .expect("start stadium expansion");
        assert_eq!(game.pending_stadium_discount_pct, 0);
    }

    #[test]
    fn legacy_save_backfills_board_chapter_and_dynamism_fields() {
        let game = game();
        let mut value = serde_json::to_value(&game).expect("serialize");
        let object = value.as_object_mut().expect("object");
        for key in [
            "active_chapter",
            "completed_chapters",
            "pending_board_chapters",
            "board_confidence",
            "pending_stadium_discount_pct",
            "chapter_commercial_bonus_pct",
            "initial_season_start_year",
            "nation_coefficients",
            "nation_dynamics",
            "nation_dynamics_history",
        ] {
            object.remove(key);
        }
        let clubs = value["world"]["clubs"].as_array_mut().expect("clubs");
        for club in clubs {
            club.as_object_mut().expect("club").remove("charter");
        }
        let nations = value["world"]["nations"].as_array_mut().expect("nations");
        for nation in nations {
            nation
                .as_object_mut()
                .expect("nation")
                .remove("regen_quality");
        }
        let mut legacy: Game = serde_json::from_value(value).expect("legacy parses");
        legacy.ensure_support_data();
        legacy.validate().expect("backfilled legacy save valid");
        assert!(legacy.active_chapter.is_none());
        assert_eq!(legacy.nation_dynamics.len(), 3);
        assert!(legacy
            .world
            .nations
            .iter()
            .all(|nation| nation.regen_quality >= 1));
        assert!((6..=8).contains(
            &legacy
                .world
                .clubs
                .iter()
                .filter(|club| club.charter.is_some())
                .count()
        ));
        assert_eq!(legacy.initial_season_start_year, legacy.season_start_year);
        let mut report = DayReport::new(
            GameDate::new(2025, 7, 1).expect("date"),
            GameDate::new(2025, 7, 1).expect("date"),
        );
        legacy.offer_board_chapters(&mut report, false);
        assert_eq!(legacy.pending_board_chapters.len(), 3);
    }
}
