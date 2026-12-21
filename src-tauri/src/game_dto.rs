//! Typed career DTOs at the IPC boundary.
//!
//! `sim-core` stays free of Specta. These mirrors exist only to give React
//! generated, camelCase, serialisable shapes with enum unions where the core
//! uses Rust enums.

use db::SaveSummary;
use serde::{Deserialize, Serialize};
use sim_core::{
    AdvanceReport, EntityKind, Game, InboxItem, InboxKind, LeagueTable, MatchSummary,
    NextUserFixture, StopReason,
};
use specta::Type;

use crate::federation_dto::{self, FederationDirectiveView};
use crate::status::SeasonPhase;
use crate::visual_dto::{
    BadgeMotifView, BadgePatternView, BadgeShapeView, ClubVisualView, KitPatternView,
};

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NewGameRequest {
    pub manager_name: String,
    /// Manager nationality shown in the shell. Presentation metadata only.
    #[serde(default = "default_manager_nationality")]
    pub manager_nationality: String,
    pub club_id: u32,
    pub seed: u64,
    pub season_start_year: u16,
    /// Ironman lock chosen on the New Game screen. Locked saves reject every
    /// editor command for their whole lifetime.
    #[serde(default = "default_editor_enabled")]
    pub editor_enabled: bool,
}

impl Default for NewGameRequest {
    fn default() -> Self {
        Self {
            manager_name: "A. Newman".to_string(),
            manager_nationality: default_manager_nationality(),
            club_id: 1,
            seed: 42,
            season_start_year: 2025,
            editor_enabled: true,
        }
    }
}

fn default_editor_enabled() -> bool {
    true
}

fn default_manager_nationality() -> String {
    "England".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GameView {
    pub manager_name: String,
    pub manager_nationality: String,
    pub club_id: u32,
    pub club_name: String,
    pub league_id: u32,
    pub league_name: String,
    pub date: String,
    pub date_iso: String,
    pub season: String,
    pub phase: SeasonPhase,
    pub editor_enabled: bool,
    pub days_simulated: u32,
    pub matches_played: u32,
    pub goals_scored: u32,
    pub goals_per_match: f64,
    pub user_position: Option<u16>,
    pub unread_inbox: u32,
}

impl From<&Game> for GameView {
    fn from(game: &Game) -> Self {
        let club = game.user_club();
        let league = game.user_league();
        Self {
            manager_name: game.manager_name.clone(),
            manager_nationality: game.manager_nationality.clone(),
            club_id: club.id,
            club_name: club.name.clone(),
            league_id: league.id,
            league_name: league.name.clone(),
            date: game.date.to_string(),
            date_iso: game.date.to_iso(),
            season: game.season_label(),
            phase: SeasonPhase::from(game.phase()),
            editor_enabled: game.editor_enabled,
            days_simulated: game.days_simulated,
            matches_played: game.matches_played,
            goals_scored: game.goals_scored,
            goals_per_match: game.goals_per_match(),
            user_position: game.user_position(),
            unread_inbox: game.unread_inbox_count(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MatchSummaryView {
    pub fixture_id: u32,
    pub date: String,
    pub league_id: u32,
    pub league_name: String,
    pub matchday: u16,
    pub home_club_id: u32,
    pub home_name: String,
    pub away_club_id: u32,
    pub away_name: String,
    pub home_goals: u8,
    pub away_goals: u8,
    pub scoreline: String,
}

impl From<MatchSummary> for MatchSummaryView {
    fn from(summary: MatchSummary) -> Self {
        let scoreline = summary.scoreline();
        Self {
            fixture_id: summary.fixture_id,
            date: summary.date.to_iso(),
            league_id: summary.league_id,
            league_name: summary.league_name,
            matchday: summary.matchday,
            home_club_id: summary.home_club_id,
            home_name: summary.home_name,
            away_club_id: summary.away_club_id,
            away_name: summary.away_name,
            home_goals: summary.home_goals,
            away_goals: summary.away_goals,
            scoreline,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PendingFixtureView {
    pub fixture_id: u32,
    pub matchday: u16,
    pub date_iso: String,
    pub home_club_id: u32,
    pub home_name: String,
    pub home_short: String,
    pub away_club_id: u32,
    pub away_name: String,
    pub away_short: String,
    pub league_name: String,
    /// `league`, `domestic_cup`, or `continental_cup`.
    pub competition: String,
    pub is_cup: bool,
    pub stage_label: Option<String>,
    pub round_label: String,
    pub opponent_club_id: u32,
    pub opponent_name: String,
    pub opponent_short: String,
    pub is_home: bool,
}

impl From<NextUserFixture> for PendingFixtureView {
    fn from(next: NextUserFixture) -> Self {
        Self {
            fixture_id: next.fixture_id,
            matchday: next.matchday,
            date_iso: next.date.to_iso(),
            home_club_id: next.home_club_id,
            home_name: next.home_name,
            home_short: next.home_short,
            away_club_id: next.away_club_id,
            away_name: next.away_name,
            away_short: next.away_short,
            league_name: next.competition_label,
            competition: match next.competition {
                sim_core::FixtureCompetition::League => "league",
                sim_core::FixtureCompetition::DomesticCup => "domestic_cup",
                sim_core::FixtureCompetition::ContinentalCup => "continental_cup",
            }
            .to_string(),
            is_cup: next.is_cup,
            stage_label: next.stage_label,
            round_label: next.round_label,
            opponent_club_id: next.opponent_club_id,
            opponent_name: next.opponent_name,
            opponent_short: next.opponent_short,
            is_home: next.is_home,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum StopReasonView {
    UserMatch,
    InjuryToStarter,
    TransferOffer,
    TransferDeadline,
    MonthEnd,
    SeasonEnd,
}

impl From<StopReason> for StopReasonView {
    fn from(reason: StopReason) -> Self {
        match reason {
            StopReason::UserMatch => Self::UserMatch,
            StopReason::InjuryToStarter => Self::InjuryToStarter,
            StopReason::TransferOffer => Self::TransferOffer,
            StopReason::TransferDeadline => Self::TransferDeadline,
            StopReason::MonthEnd => Self::MonthEnd,
            StopReason::SeasonEnd => Self::SeasonEnd,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AdvanceReportView {
    pub from_date: String,
    pub to_date: String,
    pub to_date_iso: String,
    pub days_advanced: u32,
    pub matches_played: u32,
    pub goals_scored: u32,
    pub stop: Option<StopReasonView>,
    pub user_match: Option<MatchSummaryView>,
    pub pending_match: Option<PendingFixtureView>,
    pub new_inbox: Vec<InboxItemView>,
    pub month_changed: bool,
    pub season_changed: bool,
    pub season_wrapped: Option<crate::living_dto::SeasonWrappedView>,
    pub auto_saved: Option<SaveSummaryView>,
}

impl AdvanceReportView {
    pub fn from_report(
        game: &Game,
        report: AdvanceReport,
        auto_saved: Option<SaveSummaryView>,
        pending_match: Option<PendingFixtureView>,
    ) -> Self {
        let to_date_iso = report.to.to_iso();
        Self {
            from_date: report.from.to_string(),
            to_date: report.to.to_string(),
            to_date_iso,
            days_advanced: report.days_advanced,
            matches_played: report.matches_played,
            goals_scored: report.goals_scored,
            stop: report.stop.map(StopReasonView::from),
            user_match: report.user_match.map(MatchSummaryView::from),
            pending_match,
            new_inbox: report
                .new_inbox
                .into_iter()
                .map(|item| InboxItemView::from_game(game, item))
                .collect(),
            month_changed: report.month_changed,
            season_changed: report.season_changed,
            season_wrapped: if report.season_changed {
                game.season_wrapped_summaries.last().map(Into::into)
            } else {
                None
            },
            auto_saved,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum InboxKindView {
    MatchReport,
    LeagueRoundup,
    WonderkidDebut,
    InjuryReport,
    BoardUpdate,
    TransferBid,
    TransferNews,
    ScoutingReport,
    SeasonReview,
    SeasonAwards,
    MonthlyAwards,
    FacilityUpdate,
    AcademyUpdate,
    StaffNews,
    IdentityReview,
    SponsorOffer,
    CupRoundup,
    ClubRecord,
    MatchMilestones,
    MatchdayPreview,
    PlayerDevelopment,
    ManagerNews,
    WorldNews,
    IconicNumber,
    JobOffer,
    TacticalTrend,
    FederationDirective,
    BoardChapterOffer,
}

impl From<InboxKind> for InboxKindView {
    fn from(kind: InboxKind) -> Self {
        match kind {
            InboxKind::MatchReport => Self::MatchReport,
            InboxKind::LeagueRoundup => Self::LeagueRoundup,
            InboxKind::WonderkidDebut => Self::WonderkidDebut,
            InboxKind::InjuryReport => Self::InjuryReport,
            InboxKind::BoardUpdate => Self::BoardUpdate,
            InboxKind::TransferBid => Self::TransferBid,
            InboxKind::TransferNews => Self::TransferNews,
            InboxKind::ScoutingReport => Self::ScoutingReport,
            InboxKind::SeasonReview => Self::SeasonReview,
            InboxKind::SeasonAwards => Self::SeasonAwards,
            InboxKind::MonthlyAwards => Self::MonthlyAwards,
            InboxKind::FacilityUpdate => Self::FacilityUpdate,
            InboxKind::AcademyUpdate => Self::AcademyUpdate,
            InboxKind::StaffNews => Self::StaffNews,
            InboxKind::IdentityReview => Self::IdentityReview,
            InboxKind::SponsorOffer => Self::SponsorOffer,
            InboxKind::CupRoundup => Self::CupRoundup,
            InboxKind::ClubRecord => Self::ClubRecord,
            InboxKind::MatchMilestones => Self::MatchMilestones,
            InboxKind::MatchdayPreview => Self::MatchdayPreview,
            InboxKind::PlayerDevelopment => Self::PlayerDevelopment,
            InboxKind::ManagerNews => Self::ManagerNews,
            InboxKind::WorldNews => Self::WorldNews,
            InboxKind::IconicNumber => Self::IconicNumber,
            InboxKind::JobOffer => Self::JobOffer,
            InboxKind::TacticalTrend => Self::TacticalTrend,
            InboxKind::FederationDirective => Self::FederationDirective,
            InboxKind::BoardChapterOffer => Self::BoardChapterOffer,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum EntityKindView {
    Player,
    Club,
    Match,
    Staff,
}

impl From<EntityKind> for EntityKindView {
    fn from(kind: EntityKind) -> Self {
        match kind {
            EntityKind::Player => Self::Player,
            EntityKind::Club => Self::Club,
            EntityKind::Match => Self::Match,
            EntityKind::Staff => Self::Staff,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct InboxEntityView {
    pub kind: EntityKindView,
    pub id: u32,
    pub label: String,
    /// Visual identity for club entities, when the entity points at a club.
    pub club_visual: Option<ClubVisualView>,
    /// Three-letter club code for monogram badges on club entities.
    pub club_short_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct InboxItemView {
    pub id: u64,
    pub date: String,
    pub kind: InboxKindView,
    pub headline: String,
    pub body: Vec<String>,
    pub entities: Vec<InboxEntityView>,
    pub read: bool,
}

impl InboxItemView {
    pub fn from_game(game: &Game, item: InboxItem) -> Self {
        let entities = item
            .entities
            .into_iter()
            .map(|entity| {
                let club = if entity.kind == EntityKind::Club {
                    game.world.club(entity.id)
                } else {
                    None
                };
                InboxEntityView {
                    kind: EntityKindView::from(entity.kind),
                    id: entity.id,
                    label: entity.label,
                    club_visual: club.map(ClubVisualView::from),
                    club_short_name: club.map(|club| club.short_name.clone()),
                }
            })
            .collect();
        Self {
            id: item.id,
            date: item.date.to_iso(),
            kind: InboxKindView::from(item.kind),
            headline: item.headline,
            body: item.body,
            entities,
            read: item.read,
        }
    }
}

impl From<InboxItem> for InboxItemView {
    fn from(item: InboxItem) -> Self {
        Self {
            id: item.id,
            date: item.date.to_iso(),
            kind: InboxKindView::from(item.kind),
            headline: item.headline,
            body: item.body,
            entities: item
                .entities
                .into_iter()
                .map(|entity| InboxEntityView {
                    kind: EntityKindView::from(entity.kind),
                    id: entity.id,
                    label: entity.label,
                    club_visual: None,
                    club_short_name: None,
                })
                .collect(),
            read: item.read,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LeagueTableRowView {
    pub position: u16,
    pub club_id: u32,
    pub club_name: String,
    pub short_name: String,
    pub played: u16,
    pub won: u16,
    pub drawn: u16,
    pub lost: u16,
    pub goals_for: u16,
    pub goals_against: u16,
    pub goal_difference: i16,
    pub points: u16,
    pub primary_color: String,
    pub secondary_color: String,
    pub badge_shape: BadgeShapeView,
    pub badge_pattern: BadgePatternView,
    pub badge_motif: BadgeMotifView,
    pub home_kit_pattern: KitPatternView,
    pub away_primary_color: String,
    pub away_secondary_color: String,
    pub away_kit_pattern: KitPatternView,
    pub badge_established: Option<u16>,
    pub badge_text: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LeagueTableView {
    pub league_id: u32,
    pub league_name: String,
    pub season_label: String,
    pub rows: Vec<LeagueTableRowView>,
    #[serde(default)]
    pub active_directive: Option<FederationDirectiveView>,
}

impl LeagueTableView {
    pub fn from_game(game: &Game, table: &LeagueTable) -> Self {
        Self {
            league_id: table.league_id,
            league_name: table.league_name.clone(),
            season_label: table.season_label.clone(),
            active_directive: federation_dto::active_directive_view(game),
            rows: table
                .rows
                .iter()
                .map(|row| {
                    let (primary, secondary, visual) = game
                        .world
                        .club(row.club_id)
                        .map(|club| {
                            (
                                club.colors.primary,
                                club.colors.secondary,
                                club.visual_identity(),
                            )
                        })
                        .unwrap_or_else(|| {
                            let fallback = sim_core::ClubColors {
                                primary: sim_core::Color::rgb(51, 65, 85),
                                secondary: sim_core::Color::rgb(15, 23, 42),
                            };
                            (
                                fallback.primary,
                                fallback.secondary,
                                sim_core::derive_club_visual_identity(row.club_id, fallback),
                            )
                        });
                    LeagueTableRowView {
                        position: row.position,
                        club_id: row.club_id,
                        club_name: row.club_name.clone(),
                        short_name: row.short_name.clone(),
                        played: row.played,
                        won: row.won,
                        drawn: row.drawn,
                        lost: row.lost,
                        goals_for: row.goals_for,
                        goals_against: row.goals_against,
                        goal_difference: row.goal_difference,
                        points: row.points,
                        primary_color: primary.to_hex(),
                        secondary_color: secondary.to_hex(),
                        badge_shape: visual.badge_shape.into(),
                        badge_pattern: visual.badge_pattern.into(),
                        badge_motif: visual.badge_motif.into(),
                        home_kit_pattern: visual.home_kit_pattern.into(),
                        away_primary_color: visual.away_primary_color.to_hex(),
                        away_secondary_color: visual.away_secondary_color.to_hex(),
                        away_kit_pattern: visual.away_kit_pattern.into(),
                        badge_established: visual.badge_established,
                        badge_text: visual.badge_text,
                    }
                })
                .collect(),
        }
    }
}

impl From<&LeagueTable> for LeagueTableView {
    fn from(table: &LeagueTable) -> Self {
        let visual = sim_core::ClubVisualIdentity::default();
        Self {
            league_id: table.league_id,
            league_name: table.league_name.clone(),
            season_label: table.season_label.clone(),
            active_directive: None,
            rows: table
                .rows
                .iter()
                .map(|row| LeagueTableRowView {
                    position: row.position,
                    club_id: row.club_id,
                    club_name: row.club_name.clone(),
                    short_name: row.short_name.clone(),
                    played: row.played,
                    won: row.won,
                    drawn: row.drawn,
                    lost: row.lost,
                    goals_for: row.goals_for,
                    goals_against: row.goals_against,
                    goal_difference: row.goal_difference,
                    points: row.points,
                    primary_color: "#334155".to_string(),
                    secondary_color: "#0B0F14".to_string(),
                    badge_shape: visual.badge_shape.into(),
                    badge_pattern: visual.badge_pattern.into(),
                    badge_motif: visual.badge_motif.into(),
                    home_kit_pattern: visual.home_kit_pattern.into(),
                    away_primary_color: visual.away_primary_color.to_hex(),
                    away_secondary_color: visual.away_secondary_color.to_hex(),
                    away_kit_pattern: visual.away_kit_pattern.into(),
                    badge_established: visual.badge_established,
                    badge_text: visual.badge_text.clone(),
                })
                .collect(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SaveSummaryView {
    pub id: i64,
    pub name: String,
    pub manager_name: String,
    pub club_id: u32,
    pub club_name: String,
    pub season_label: String,
    pub game_date: String,
    pub auto_save: bool,
    pub editor_enabled: bool,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeleteSaveResultView {
    pub save_id: i64,
    pub deleted: bool,
    pub active_save_cleared: bool,
}

impl From<SaveSummary> for SaveSummaryView {
    fn from(summary: SaveSummary) -> Self {
        Self {
            id: summary.id,
            name: summary.name,
            manager_name: summary.manager_name,
            club_id: summary.club_id,
            club_name: summary.club_name,
            season_label: summary.season_label,
            game_date: summary.game_date,
            auto_save: summary.auto_save,
            editor_enabled: summary.editor_enabled,
            updated_at: summary.updated_at,
        }
    }
}

/// A headline player inside the club picker. Mirrors the numeric ids used by
/// the imported world so the profile link works immediately after kick-off.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubPreviewPlayerView {
    pub id: u32,
    pub name: String,
    pub position: String,
    pub position_group: String,
    pub current_ability: u8,
}

/// One club in a selector. Used by the New Game screen, force-transfer modal,
/// and the packed-world preview. The preview fields make the three-pane club
/// picker useful without loading a whole club payload per selection.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubOptionView {
    pub id: u32,
    pub name: String,
    pub short_name: String,
    pub league_id: u32,
    pub league_name: String,
    pub nation: String,
    pub reputation: u8,
    pub primary_color: String,
    pub secondary_color: String,
    pub badge_shape: BadgeShapeView,
    pub badge_pattern: BadgePatternView,
    pub badge_motif: BadgeMotifView,
    pub home_kit_pattern: KitPatternView,
    pub away_primary_color: String,
    pub away_secondary_color: String,
    pub away_kit_pattern: KitPatternView,
    pub badge_established: Option<u16>,
    pub badge_text: Option<String>,
    pub stadium_name: String,
    pub stadium_capacity: u32,
    pub balance: i64,
    pub wage_budget: u32,
    pub board_expectation: String,
    pub top_players: Vec<ClubPreviewPlayerView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NationOptionView {
    pub id: u32,
    pub name: String,
    pub code: String,
}

/// Lists the current world's selector data for editor and new-game screens.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WorldOptionsView {
    pub nations: Vec<NationOptionView>,
    pub clubs: Vec<ClubOptionView>,
}

/// One row in the command palette world search.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WorldSearchResultView {
    /// `player`, `club`, or `league`.
    pub kind: String,
    pub id: u32,
    pub label: String,
    pub sublabel: String,
    /// Short context chip: position code, club code, or division tier.
    pub badge: String,
}

/// A league scoring/assists/rating leader for the Division Summary panel.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LeagueLeaderView {
    pub player_id: u32,
    pub player_name: String,
    pub club_id: u32,
    pub club_name: String,
    pub position: String,
    pub position_group: String,
    pub value: f64,
    pub secondary: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyPlayerAwardView {
    pub player_id: u32,
    pub player_name: String,
    pub club_id: Option<u32>,
    pub club_name: String,
    pub detail: String,
    pub goals: u16,
}

impl From<sim_core::MonthlyPlayerAward> for MonthlyPlayerAwardView {
    fn from(award: sim_core::MonthlyPlayerAward) -> Self {
        Self {
            player_id: award.player_id,
            player_name: award.player_name,
            club_id: award.club_id,
            club_name: award.club_name,
            detail: award.detail,
            goals: award.goals,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyManagerAwardView {
    pub club_id: u32,
    pub club_name: String,
    pub detail: String,
}

impl From<sim_core::MonthlyManagerAward> for MonthlyManagerAwardView {
    fn from(award: sim_core::MonthlyManagerAward) -> Self {
        Self {
            club_id: award.club_id,
            club_name: award.club_name,
            detail: award.detail,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MonthlyAwardsView {
    pub month_label: String,
    pub year: u16,
    pub month: u8,
    pub player_of_month: Option<MonthlyPlayerAwardView>,
    pub player_shortlist: Vec<MonthlyPlayerAwardView>,
    pub manager_of_month: Option<MonthlyManagerAwardView>,
    pub manager_runner_up: Option<MonthlyManagerAwardView>,
}

impl From<&sim_core::MonthlyAwards> for MonthlyAwardsView {
    fn from(awards: &sim_core::MonthlyAwards) -> Self {
        Self {
            month_label: awards.month_label.clone(),
            year: awards.year,
            month: awards.month,
            player_of_month: awards.player_of_month.clone().map(Into::into),
            player_shortlist: awards
                .player_shortlist
                .iter()
                .cloned()
                .map(Into::into)
                .collect(),
            manager_of_month: awards.manager_of_month.clone().map(Into::into),
            manager_runner_up: awards.manager_runner_up.clone().map(Into::into),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LeagueLeadersView {
    pub league_id: u32,
    pub league_name: String,
    pub season_label: String,
    pub top_scorers: Vec<LeagueLeaderView>,
    pub top_assists: Vec<LeagueLeaderView>,
    pub top_rated: Vec<LeagueLeaderView>,
    pub monthly_award: Option<MonthlyAwardsView>,
}

/// One line of the season-to-date cash-flow estimate.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FinanceLineView {
    pub label: String,
    pub amount: i64,
    pub hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SponsorOfferView {
    pub kind: String,
    pub label: String,
    pub name: String,
    pub base_seasonal: i64,
    pub seasons: u8,
    pub headline: String,
    pub detail: String,
    pub performance_bonus: i64,
    pub cup_bonus: i64,
    pub identity_bonus: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SponsorContractView {
    pub kind: String,
    pub label: String,
    pub name: String,
    pub base_seasonal: i64,
    pub seasons_remaining: u8,
    pub has_bonuses: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TicketPolicyImpactView {
    pub policy: String,
    pub label: String,
    pub ticket_price: i64,
    pub projected_attendance: u32,
    pub per_home_match_gate: i64,
    pub projected_season_gate: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SponsorProgressView {
    pub performance_target_label: String,
    pub performance_met: bool,
    pub cup_met: bool,
    pub identity_alignment: u8,
    pub identity_u23_percent: u8,
    pub identity_met: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubFinanceSummaryView {
    pub season_label: String,
    pub weeks_elapsed: u32,
    pub home_matches_played: u32,
    pub income: Vec<FinanceLineView>,
    pub expenditure: Vec<FinanceLineView>,
    pub total_income: i64,
    pub total_expenditure: i64,
    pub operating_margin: i64,
    pub net: i64,
    pub annual_wage_bill: i64,
    pub projected_income: Vec<FinanceLineView>,
    pub projected_expenditure: Vec<FinanceLineView>,
    pub projected_total_income: i64,
    pub projected_total_expenditure: i64,
    pub projected_net: i64,
    pub projected_operating_margin: i64,
    pub ticket_pricing: String,
    pub ticket_policy_hint: String,
    pub ticket_policy_lock_reason: Option<String>,
    pub sponsor_contract: SponsorContractView,
    pub sponsor_offer_active: bool,
    pub sponsor_offers: Vec<SponsorOfferView>,
    pub ledger_backfilled: bool,
    pub ticket_policy_options: Vec<TicketPolicyImpactView>,
    pub sponsor_progress: SponsorProgressView,
}
