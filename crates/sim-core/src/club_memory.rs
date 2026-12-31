//! Club records, rivalries, stakes, and player milestones.
//!
//! Everything here is plain data plus deterministic helpers. The career loop
//! folds match, transfer, and season events into these records; the IPC layer
//! mirrors them for the Club panel and pre-match callouts. Nothing in this
//! module changes match-engine probabilities or transfer economy maths.

use std::collections::{BTreeMap, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::match_engine::{MatchEvent, TeamSide};
use crate::stats::PlayerSeasonStats;
use crate::world::{
    ClubId, ClubRivalry, Fixture, FixtureCompetition, LeagueId, PlayerId, RivalryKind, World,
};
use crate::{CupStage, Game, GameDate, Season};

/// One player's cumulative record for a single club.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClubScorerRecord {
    pub player_id: PlayerId,
    pub player_name: String,
    pub goals: u32,
}

/// One player's appearance record for a single club.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClubAppearanceRecord {
    pub player_id: PlayerId,
    pub player_name: String,
    pub apps: u32,
}

/// Most goals scored by one player for a club in a single season.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClubSeasonGoalRecord {
    pub player_id: PlayerId,
    pub player_name: String,
    pub goals: u32,
    pub season: String,
}

/// Record transfer paid or received by a club.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClubTransferRecord {
    pub player_id: Option<PlayerId>,
    pub player_name: String,
    pub fee: i64,
    pub season: String,
    pub counterparty_club_id: Option<ClubId>,
    pub counterparty_club_name: String,
}

/// Biggest win or heaviest defeat for a club.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClubMatchRecord {
    pub scoreline: String,
    pub goals_for: u8,
    pub goals_against: u8,
    pub opponent_club_id: ClubId,
    pub opponent_name: String,
    pub competition: String,
    pub date: GameDate,
}

/// Highest league finish achieved by a club.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClubLeagueFinishRecord {
    pub tier: u8,
    pub position: u16,
    pub season: String,
}

/// Trophy cabinet counts for a club.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ClubTrophyCount {
    pub league_titles: u32,
    pub domestic_cups: u32,
    pub continental_cups: u32,
}

impl ClubTrophyCount {
    pub fn total(self) -> u32 {
        self.league_titles
            .saturating_add(self.domestic_cups)
            .saturating_add(self.continental_cups)
    }
}

/// Per-club record book, updated after matches, transfers, and season rollovers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ClubRecords {
    pub top_scorer: Option<ClubScorerRecord>,
    pub appearance_leader: Option<ClubAppearanceRecord>,
    pub most_goals_in_season: Option<ClubSeasonGoalRecord>,
    pub record_transfer_paid: Option<ClubTransferRecord>,
    pub record_transfer_received: Option<ClubTransferRecord>,
    pub biggest_win: Option<ClubMatchRecord>,
    pub heaviest_defeat: Option<ClubMatchRecord>,
    pub highest_league_finish: Option<ClubLeagueFinishRecord>,
    pub trophies: ClubTrophyCount,
}

/// Why a club record changed. Used to build the manager inbox story.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClubRecordChangeKind {
    TopScorer,
    AppearanceLeader,
    MostGoalsInSeason,
    TransferPaid,
    TransferReceived,
    BiggestWin,
    HeaviestDefeat,
    HighestLeagueFinish,
}

/// One record broken by the managed club, ready for inbox formatting.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubRecordChange {
    pub kind: ClubRecordChangeKind,
    pub club_id: ClubId,
    pub player_id: Option<PlayerId>,
    pub player_name: Option<String>,
    pub headline: String,
    pub detail: String,
    pub context: String,
    pub opponent_club_id: Option<ClubId>,
    pub opponent_name: Option<String>,
    pub fixture_id: Option<u32>,
}

impl ClubRecords {
    /// Update the all-time top scorer with one player's new total.
    pub fn record_goal_total(
        &mut self,
        club_id: ClubId,
        player_id: PlayerId,
        player_name: &str,
        goals: u32,
    ) -> Option<ClubRecordChange> {
        if goals == 0 {
            return None;
        }
        let old = self.top_scorer.clone();
        match old {
            None => {
                self.top_scorer = Some(ClubScorerRecord {
                    player_id,
                    player_name: player_name.to_string(),
                    goals,
                });
                None
            }
            Some(previous) if previous.player_id == player_id => {
                if goals > previous.goals {
                    self.top_scorer = Some(ClubScorerRecord {
                        player_id,
                        player_name: player_name.to_string(),
                        goals,
                    });
                }
                None
            }
            Some(previous) if goals > previous.goals => {
                self.top_scorer = Some(ClubScorerRecord {
                    player_id,
                    player_name: player_name.to_string(),
                    goals,
                });
                Some(ClubRecordChange {
                    kind: ClubRecordChangeKind::TopScorer,
                    club_id,
                    player_id: Some(player_id),
                    player_name: Some(player_name.to_string()),
                    headline: "All-time top scorer".to_string(),
                    detail: format!(
                        "{player_name} reached {goals} goals, passing {} ({}).",
                        previous.player_name, previous.goals
                    ),
                    context: format!("{goals} career goals for the club."),
                    opponent_club_id: None,
                    opponent_name: None,
                    fixture_id: None,
                })
            }
            Some(_) => None,
        }
    }

    /// Update the all-time appearance leader with one player's new total.
    pub fn record_appearance(
        &mut self,
        club_id: ClubId,
        player_id: PlayerId,
        player_name: &str,
        apps: u32,
    ) -> Option<ClubRecordChange> {
        if apps == 0 {
            return None;
        }
        let old = self.appearance_leader.clone();
        match old {
            None => {
                self.appearance_leader = Some(ClubAppearanceRecord {
                    player_id,
                    player_name: player_name.to_string(),
                    apps,
                });
                None
            }
            Some(previous) if previous.player_id == player_id => {
                if apps > previous.apps {
                    self.appearance_leader = Some(ClubAppearanceRecord {
                        player_id,
                        player_name: player_name.to_string(),
                        apps,
                    });
                }
                None
            }
            Some(previous) if apps > previous.apps => {
                self.appearance_leader = Some(ClubAppearanceRecord {
                    player_id,
                    player_name: player_name.to_string(),
                    apps,
                });
                Some(ClubRecordChange {
                    kind: ClubRecordChangeKind::AppearanceLeader,
                    club_id,
                    player_id: Some(player_id),
                    player_name: Some(player_name.to_string()),
                    headline: "All-time appearance leader".to_string(),
                    detail: format!(
                        "{player_name} made {apps} appearances, passing {} ({}).",
                        previous.player_name, previous.apps
                    ),
                    context: format!("{apps} career appearances for the club."),
                    opponent_club_id: None,
                    opponent_name: None,
                    fixture_id: None,
                })
            }
            Some(_) => None,
        }
    }

    /// Update the most goals in a single season.
    pub fn record_season_goals(
        &mut self,
        club_id: ClubId,
        player_id: PlayerId,
        player_name: &str,
        goals: u32,
        season: &str,
    ) -> Option<ClubRecordChange> {
        if goals == 0 {
            return None;
        }
        let old = self.most_goals_in_season.clone();
        match old {
            None => {
                self.most_goals_in_season = Some(ClubSeasonGoalRecord {
                    player_id,
                    player_name: player_name.to_string(),
                    goals,
                    season: season.to_string(),
                });
                None
            }
            Some(previous) if previous.player_id == player_id && previous.season == season => {
                if goals > previous.goals {
                    self.most_goals_in_season = Some(ClubSeasonGoalRecord {
                        player_id,
                        player_name: player_name.to_string(),
                        goals,
                        season: season.to_string(),
                    });
                }
                None
            }
            Some(previous) if goals > previous.goals => {
                self.most_goals_in_season = Some(ClubSeasonGoalRecord {
                    player_id,
                    player_name: player_name.to_string(),
                    goals,
                    season: season.to_string(),
                });
                Some(ClubRecordChange {
                    kind: ClubRecordChangeKind::MostGoalsInSeason,
                    club_id,
                    player_id: Some(player_id),
                    player_name: Some(player_name.to_string()),
                    headline: format!("Most goals in a season ({season})"),
                    detail: format!(
                        "{player_name} reached {goals} league and cup goals, passing {} ({} in {}).",
                        previous.player_name, previous.goals, previous.season
                    ),
                    context: format!("{goals} goals in the {season} season."),
                    opponent_club_id: None,
                    opponent_name: None,
                    fixture_id: None,
                })
            }
            Some(_) => None,
        }
    }

    /// Update the record transfer paid by this club.
    #[allow(clippy::too_many_arguments)]
    pub fn record_transfer_paid(
        &mut self,
        club_id: ClubId,
        player_id: PlayerId,
        player_name: &str,
        fee: i64,
        season: &str,
        counterparty_club_id: Option<ClubId>,
        counterparty_club_name: &str,
    ) -> Option<ClubRecordChange> {
        if fee <= 0 {
            return None;
        }
        let previous = self.record_transfer_paid.clone();
        if previous.as_ref().is_some_and(|old| fee <= old.fee) {
            return None;
        }
        self.record_transfer_paid = Some(ClubTransferRecord {
            player_id: Some(player_id),
            player_name: player_name.to_string(),
            fee,
            season: season.to_string(),
            counterparty_club_id,
            counterparty_club_name: counterparty_club_name.to_string(),
        });
        previous.map(|old| ClubRecordChange {
            kind: ClubRecordChangeKind::TransferPaid,
            club_id,
            player_id: Some(player_id),
            player_name: Some(player_name.to_string()),
            headline: "Record signing".to_string(),
            detail: format!(
                "Signed {player_name} for {} from {}, passing {} ({}).",
                money_label(fee),
                counterparty_club_name,
                old.player_name,
                money_label(old.fee)
            ),
            context: format!("Record fee paid in {season}."),
            opponent_club_id: counterparty_club_id,
            opponent_name: Some(counterparty_club_name.to_string()),
            fixture_id: None,
        })
    }

    /// Update the record transfer received by this club.
    #[allow(clippy::too_many_arguments)]
    pub fn record_transfer_received(
        &mut self,
        club_id: ClubId,
        player_id: PlayerId,
        player_name: &str,
        fee: i64,
        season: &str,
        counterparty_club_id: Option<ClubId>,
        counterparty_club_name: &str,
    ) -> Option<ClubRecordChange> {
        if fee <= 0 {
            return None;
        }
        let previous = self.record_transfer_received.clone();
        if previous.as_ref().is_some_and(|old| fee <= old.fee) {
            return None;
        }
        self.record_transfer_received = Some(ClubTransferRecord {
            player_id: Some(player_id),
            player_name: player_name.to_string(),
            fee,
            season: season.to_string(),
            counterparty_club_id,
            counterparty_club_name: counterparty_club_name.to_string(),
        });
        previous.map(|old| ClubRecordChange {
            kind: ClubRecordChangeKind::TransferReceived,
            club_id,
            player_id: Some(player_id),
            player_name: Some(player_name.to_string()),
            headline: "Record sale".to_string(),
            detail: format!(
                "Sold {player_name} for {} to {}, passing {} ({}).",
                money_label(fee),
                counterparty_club_name,
                old.player_name,
                money_label(old.fee)
            ),
            context: format!("Record fee received in {season}."),
            opponent_club_id: counterparty_club_id,
            opponent_name: Some(counterparty_club_name.to_string()),
            fixture_id: None,
        })
    }

    /// Update biggest win and heaviest defeat from one completed fixture.
    #[allow(clippy::too_many_arguments)]
    pub fn record_match_result(
        &mut self,
        club_id: ClubId,
        opponent_club_id: ClubId,
        opponent_name: &str,
        goals_for: u8,
        goals_against: u8,
        competition: &str,
        date: GameDate,
        fixture_id: Option<u32>,
    ) -> Vec<ClubRecordChange> {
        let mut changes = Vec::new();
        let scoreline = format!("{goals_for}-{goals_against}");
        if goals_for > goals_against {
            let margin = i16::from(goals_for) - i16::from(goals_against);
            let better = match &self.biggest_win {
                None => true,
                Some(old) => {
                    let old_margin = i16::from(old.goals_for) - i16::from(old.goals_against);
                    margin > old_margin || (margin == old_margin && goals_for > old.goals_for)
                }
            };
            if better {
                let previous = self.biggest_win.clone();
                self.biggest_win = Some(ClubMatchRecord {
                    scoreline: scoreline.clone(),
                    goals_for,
                    goals_against,
                    opponent_club_id,
                    opponent_name: opponent_name.to_string(),
                    competition: competition.to_string(),
                    date,
                });
                if let Some(old) = previous {
                    changes.push(ClubRecordChange {
                        kind: ClubRecordChangeKind::BiggestWin,
                        club_id,
                        player_id: None,
                        player_name: None,
                        headline: "Biggest win".to_string(),
                        detail: format!(
                            "{scoreline} against {opponent_name} beat the previous {}-{} against {}.",
                            old.goals_for, old.goals_against, old.opponent_name
                        ),
                        context: format!("{competition} · {date}."),
                        opponent_club_id: Some(opponent_club_id),
                        opponent_name: Some(opponent_name.to_string()),
                        fixture_id,
                    });
                }
            }
        } else if goals_for < goals_against {
            let margin = i16::from(goals_against) - i16::from(goals_for);
            let worse = match &self.heaviest_defeat {
                None => true,
                Some(old) => {
                    let old_margin = i16::from(old.goals_against) - i16::from(old.goals_for);
                    margin > old_margin
                        || (margin == old_margin && goals_against > old.goals_against)
                }
            };
            if worse {
                let previous = self.heaviest_defeat.clone();
                self.heaviest_defeat = Some(ClubMatchRecord {
                    scoreline: scoreline.clone(),
                    goals_for,
                    goals_against,
                    opponent_club_id,
                    opponent_name: opponent_name.to_string(),
                    competition: competition.to_string(),
                    date,
                });
                if let Some(old) = previous {
                    changes.push(ClubRecordChange {
                        kind: ClubRecordChangeKind::HeaviestDefeat,
                        club_id,
                        player_id: None,
                        player_name: None,
                        headline: "Heaviest defeat".to_string(),
                        detail: format!(
                            "{scoreline} against {opponent_name} went past the previous {}-{} against {}.",
                            old.goals_for, old.goals_against, old.opponent_name
                        ),
                        context: format!("{competition} · {date}."),
                        opponent_club_id: Some(opponent_club_id),
                        opponent_name: Some(opponent_name.to_string()),
                        fixture_id,
                    });
                }
            }
        }
        changes
    }

    /// Update the highest league finish for this club.
    pub fn record_league_finish(
        &mut self,
        club_id: ClubId,
        tier: u8,
        position: u16,
        season: &str,
    ) -> Option<ClubRecordChange> {
        if tier == 0 || position == 0 {
            return None;
        }
        let better = match &self.highest_league_finish {
            None => true,
            Some(old) => tier < old.tier || (tier == old.tier && position < old.position),
        };
        if !better {
            return None;
        }
        let previous = self.highest_league_finish.clone();
        self.highest_league_finish = Some(ClubLeagueFinishRecord {
            tier,
            position,
            season: season.to_string(),
        });
        previous.map(|old| ClubRecordChange {
            kind: ClubRecordChangeKind::HighestLeagueFinish,
            club_id,
            player_id: None,
            player_name: None,
            headline: "Highest league finish".to_string(),
            detail: format!(
                "Finished {} in Tier {} ({season}), improving on {} in Tier {} ({}).",
                ordinal_label(position),
                tier,
                ordinal_label(old.position),
                old.tier,
                old.season
            ),
            context: format!("Tier {tier} · {season}."),
            opponent_club_id: None,
            opponent_name: None,
            fixture_id: None,
        })
    }

    pub fn add_league_title(&mut self) {
        self.trophies.league_titles = self.trophies.league_titles.saturating_add(1);
    }

    pub fn add_domestic_cup(&mut self) {
        self.trophies.domestic_cups = self.trophies.domestic_cups.saturating_add(1);
    }

    pub fn add_continental_cup(&mut self) {
        self.trophies.continental_cups = self.trophies.continental_cups.saturating_add(1);
    }
}

/// One player's cumulative appearances and goals for a club.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerClubTotal {
    pub player_id: PlayerId,
    pub player_name: String,
    pub apps: u32,
    pub goals: u32,
}

/// Player milestone category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerMilestoneKind {
    SeniorDebut,
    DebutGoal,
    ClubAppearances,
    ClubGoals,
    HatTrick,
}

impl PlayerMilestoneKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::SeniorDebut => "senior_debut",
            Self::DebutGoal => "debut_goal",
            Self::ClubAppearances => "club_appearances",
            Self::ClubGoals => "club_goals",
            Self::HatTrick => "hat_trick",
        }
    }
}

/// One milestone reached by a managed-club player in a match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerMilestone {
    pub player_id: PlayerId,
    pub player_name: String,
    pub club_id: ClubId,
    pub kind: PlayerMilestoneKind,
    pub label: String,
    pub value: u32,
}

/// Detect debut, appearance, goal, and hat-trick milestones from a match update.
#[allow(clippy::too_many_arguments)]
pub fn detect_player_milestones(
    player_id: PlayerId,
    player_name: &str,
    club_id: ClubId,
    old_apps: u32,
    old_goals: u32,
    new_apps: u32,
    new_goals: u32,
    match_goals: u16,
) -> Vec<PlayerMilestone> {
    let mut milestones = Vec::new();
    let push = |milestones: &mut Vec<PlayerMilestone>,
                kind: PlayerMilestoneKind,
                label: String,
                value: u32| {
        milestones.push(PlayerMilestone {
            player_id,
            player_name: player_name.to_string(),
            club_id,
            kind,
            label,
            value,
        });
    };
    if old_apps == 0 && new_apps > 0 {
        push(
            &mut milestones,
            PlayerMilestoneKind::SeniorDebut,
            "Senior debut".to_string(),
            new_apps,
        );
    }
    if old_goals == 0 && new_goals > 0 && match_goals > 0 {
        push(
            &mut milestones,
            PlayerMilestoneKind::DebutGoal,
            "Debut goal".to_string(),
            new_goals,
        );
    }
    for threshold in [50u32, 100, 200, 300] {
        if old_apps < threshold && new_apps >= threshold {
            push(
                &mut milestones,
                PlayerMilestoneKind::ClubAppearances,
                format!("{threshold} appearances"),
                threshold,
            );
        }
    }
    for threshold in [25u32, 50, 100] {
        if old_goals < threshold && new_goals >= threshold {
            push(
                &mut milestones,
                PlayerMilestoneKind::ClubGoals,
                format!("{threshold} goals"),
                threshold,
            );
        }
    }
    if match_goals >= 3 {
        push(
            &mut milestones,
            PlayerMilestoneKind::HatTrick,
            "Hat-trick".to_string(),
            u32::from(match_goals),
        );
    }
    milestones
}

/// Presentation-layer live note for a goal milestone or hat-trick.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveGoalMilestone {
    pub minute: u8,
    pub player_id: PlayerId,
    pub player_name: String,
    pub label: String,
    pub text: String,
}

/// Scan a live event stream for managed-club goal milestones and hat-tricks.
pub fn goal_milestone_notes(
    events: &[MatchEvent],
    user_side: TeamSide,
    baseline: &BTreeMap<PlayerId, u32>,
    name_for: impl Fn(PlayerId) -> String,
) -> Vec<LiveGoalMilestone> {
    let mut notes = Vec::new();
    let mut match_goals: HashMap<PlayerId, u16> = HashMap::new();
    for event in events {
        if event.side() != Some(user_side) {
            continue;
        }
        let MatchEvent::Goal { scorer, ctx, .. } = event else {
            continue;
        };
        let count = match_goals.entry(*scorer).or_insert(0);
        *count = count.saturating_add(1);
        let name = name_for(*scorer);
        let cumulative = baseline.get(scorer).copied().unwrap_or(0) + u32::from(*count);
        for threshold in [25u32, 50, 100] {
            if cumulative == threshold {
                notes.push(LiveGoalMilestone {
                    minute: ctx.minute,
                    player_id: *scorer,
                    player_name: name.clone(),
                    label: format!("{threshold} GOALS"),
                    text: format!("{name} reaches {threshold} club goals!"),
                });
            }
        }
        if *count == 3 {
            notes.push(LiveGoalMilestone {
                minute: ctx.minute,
                player_id: *scorer,
                player_name: name.clone(),
                label: "HAT-TRICK".to_string(),
                text: format!("Hat-trick for {name}!"),
            });
        }
    }
    notes
}

/// Contextual stake tag for a fixture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatchStakeKind {
    Derby,
    Rivalry,
    TitleSixPointer,
    PromotionBattle,
    RelegationSixPointer,
    CupKnockout,
    GiantKilling,
}

impl MatchStakeKind {
    pub fn code(self) -> &'static str {
        match self {
            Self::Derby => "derby",
            Self::Rivalry => "rivalry",
            Self::TitleSixPointer => "title_six_pointer",
            Self::PromotionBattle => "promotion_battle",
            Self::RelegationSixPointer => "relegation_six_pointer",
            Self::CupKnockout => "cup_knockout",
            Self::GiantKilling => "giant_killing",
        }
    }
}

/// A crisp callout shown on the pre-match header and inbox previews.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MatchStake {
    pub kind: MatchStakeKind,
    pub label: String,
    pub note: String,
}

/// Compute contextual stakes for one fixture from the live table and cup state.
pub fn match_stakes(game: &Game, fixture: &Fixture) -> Vec<MatchStake> {
    let mut stakes = Vec::new();
    if let Some(rivalry) = game
        .world
        .rivalry_between(fixture.home_club_id, fixture.away_club_id)
    {
        match rivalry.kind {
            RivalryKind::Derby => stakes.push(MatchStake {
                kind: MatchStakeKind::Derby,
                label: "Derby".to_string(),
                note: "Derby day — local bragging rights are on the line.".to_string(),
            }),
            RivalryKind::Rivalry => stakes.push(MatchStake {
                kind: MatchStakeKind::Rivalry,
                label: "Rivalry".to_string(),
                note: "Old rivals meet with points and pride at stake.".to_string(),
            }),
        }
    }

    if fixture.is_cup() {
        let home = game.world.club(fixture.home_club_id);
        let away = game.world.club(fixture.away_club_id);
        let home_tier = home
            .and_then(|club| game.world.league(club.league_id))
            .map(|league| league.tier);
        let away_tier = away
            .and_then(|club| game.world.league(club.league_id))
            .map(|league| league.tier);
        let cup_name = game.cup_descriptor(fixture).0;
        if fixture.competition == FixtureCompetition::DomesticCup {
            if let (Some(home_club), Some(away_club), Some(home_tier), Some(away_tier)) =
                (home, away, home_tier, away_tier)
            {
                if home_tier != away_tier
                    && matches!(home_tier.min(away_tier), 1)
                    && matches!(home_tier.max(away_tier), 2)
                {
                    let (lower, higher) = if home_tier == 2 {
                        (&home_club.name, &away_club.name)
                    } else {
                        (&away_club.name, &home_club.name)
                    };
                    stakes.push(MatchStake {
                        kind: MatchStakeKind::GiantKilling,
                        label: "Giant-killing".to_string(),
                        note: format!("Tier 2 {lower} face Tier 1 {higher} in the {cup_name}."),
                    });
                }
            }
        }
        if let Some(stage) = fixture.stage {
            if matches!(
                stage,
                CupStage::QuarterFinal | CupStage::SemiFinal | CupStage::Final
            ) {
                let label = match stage {
                    CupStage::QuarterFinal => "Cup quarter-final",
                    CupStage::SemiFinal => "Cup semi-final",
                    CupStage::Final => "Cup final",
                    _ => "Cup knockout",
                };
                let note = if stage == CupStage::Final {
                    format!("Silverware is on the line in the {cup_name} final.")
                } else {
                    format!(
                        "{} tie — a place in the next round is on the line.",
                        stage.label()
                    )
                };
                stakes.push(MatchStake {
                    kind: MatchStakeKind::CupKnockout,
                    label: label.to_string(),
                    note,
                });
            }
        }
    }

    if fixture.is_league() && fixture.matchday >= 20 {
        if let Some(table) = game.league_table(fixture.league_id) {
            let home_row = table.row(fixture.home_club_id);
            let away_row = table.row(fixture.away_club_id);
            if let (Some(home_row), Some(away_row)) = (home_row, away_row) {
                let points_diff = i32::from(home_row.points) - i32::from(away_row.points);
                let within_four = points_diff.abs() <= 4;
                if within_four && home_row.position <= 3 && away_row.position <= 3 {
                    stakes.push(MatchStake {
                        kind: MatchStakeKind::TitleSixPointer,
                        label: "Title six-pointer".to_string(),
                        note: format!(
                            "Top-three clash: {} pts against {} pts, {} apart.",
                            home_row.points,
                            away_row.points,
                            points_diff.abs()
                        ),
                    });
                }
                let tier = game
                    .world
                    .league(fixture.league_id)
                    .map_or(0, |league| league.tier);
                if within_four && tier == 2 && home_row.position <= 6 && away_row.position <= 6 {
                    stakes.push(MatchStake {
                        kind: MatchStakeKind::PromotionBattle,
                        label: "Promotion battle".to_string(),
                        note: format!(
                            "Promotion race: both sides in the top six, {} pts apart.",
                            points_diff.abs()
                        ),
                    });
                }
                let bottom_cutoff = table.rows.len().saturating_sub(5);
                let home_bottom = usize::from(home_row.position) > bottom_cutoff;
                let away_bottom = usize::from(away_row.position) > bottom_cutoff;
                if within_four && home_bottom && away_bottom {
                    stakes.push(MatchStake {
                        kind: MatchStakeKind::RelegationSixPointer,
                        label: "Relegation six-pointer".to_string(),
                        note: format!(
                            "Bottom-five six-pointer: {} pts separate the sides.",
                            points_diff.abs()
                        ),
                    });
                }
            }
        }
    }

    stakes
}

/// Seed deterministic, symmetric rivalries for every club in a world.
///
/// Each club is paired with its neighbouring clubs inside the same division,
/// sorted by reputation then id so similar clubs meet. Even ring edges are
/// Derbies and odd edges are Rivalries, giving every club in a 20-team division
/// one of each. The function is a no-op when rivalries already exist.
pub fn ensure_world_rivalries(world: &mut World) {
    if !world.rivalries.is_empty() {
        return;
    }
    let mut by_nation_league: BTreeMap<u32, BTreeMap<u32, Vec<(u8, ClubId)>>> = BTreeMap::new();
    for club in &world.clubs {
        by_nation_league
            .entry(club.nation_id)
            .or_default()
            .entry(club.league_id)
            .or_default()
            .push((club.reputation, club.id));
    }
    let mut edges: Vec<ClubRivalry> = Vec::new();
    let mut seen: HashSet<(ClubId, ClubId)> = HashSet::new();
    for leagues in by_nation_league.values() {
        for clubs in leagues.values() {
            let mut ordered = clubs.clone();
            ordered.sort_by(|first, second| {
                second.0.cmp(&first.0).then_with(|| first.1.cmp(&second.1))
            });
            let ids: Vec<ClubId> = ordered.into_iter().map(|(_, id)| id).collect();
            if ids.len() < 2 {
                continue;
            }
            if ids.len() == 2 {
                push_edge(&mut edges, &mut seen, ids[0], ids[1], RivalryKind::Derby);
                continue;
            }
            for index in 0..ids.len() {
                let a = ids[index];
                let b = ids[(index + 1) % ids.len()];
                let kind = if index % 2 == 0 {
                    RivalryKind::Derby
                } else {
                    RivalryKind::Rivalry
                };
                push_edge(&mut edges, &mut seen, a, b, kind);
            }
        }
    }

    // Imported worlds with tiny leagues can leave a club without a rival. Give
    // it the closest same-nation club by reputation.
    let clubs_by_nation: BTreeMap<u32, Vec<(u8, ClubId)>> = {
        let mut map: BTreeMap<u32, Vec<(u8, ClubId)>> = BTreeMap::new();
        for club in &world.clubs {
            map.entry(club.nation_id)
                .or_default()
                .push((club.reputation, club.id));
        }
        map
    };
    let mut counts: HashMap<ClubId, usize> = HashMap::new();
    for edge in &edges {
        *counts.entry(edge.club_a).or_insert(0) += 1;
        *counts.entry(edge.club_b).or_insert(0) += 1;
    }
    for club in &world.clubs {
        if counts.get(&club.id).copied().unwrap_or(0) > 0 {
            continue;
        }
        let Some(candidates) = clubs_by_nation.get(&club.nation_id) else {
            continue;
        };
        let mut sorted = candidates.clone();
        sorted.sort_by(|first, second| {
            (first.0 as i16 - club.reputation as i16)
                .abs()
                .cmp(&((second.0 as i16 - club.reputation as i16).abs()))
                .then_with(|| second.0.cmp(&first.0))
                .then_with(|| first.1.cmp(&second.1))
        });
        if let Some((_, other)) = sorted.into_iter().find(|(_, id)| *id != club.id) {
            push_edge(&mut edges, &mut seen, club.id, other, RivalryKind::Rivalry);
        }
    }

    edges.sort_by_key(|edge| (edge.club_a, edge.club_b));
    world.rivalries = edges;
}

fn push_edge(
    edges: &mut Vec<ClubRivalry>,
    seen: &mut HashSet<(ClubId, ClubId)>,
    a: ClubId,
    b: ClubId,
    kind: RivalryKind,
) {
    if a == b {
        return;
    }
    let (club_a, club_b) = if a < b { (a, b) } else { (b, a) };
    if seen.insert((club_a, club_b)) {
        edges.push(ClubRivalry {
            club_a,
            club_b,
            kind,
        });
    }
}

/// Build the canonical transfer season label for a season start year.
pub fn season_label(start_year: u16) -> String {
    Season::new(start_year).label()
}

/// Hall of fame records reconstructed from saved career history for legacy saves.
#[allow(clippy::too_many_arguments)]
pub fn backfill_player_totals(
    totals: &mut BTreeMap<ClubId, BTreeMap<PlayerId, PlayerClubTotal>>,
    career_history: &BTreeMap<PlayerId, Vec<crate::stats::PlayerCareerSeason>>,
    season_stints: &BTreeMap<PlayerId, Vec<crate::stats::PlayerCareerSeason>>,
    player_stats: &BTreeMap<PlayerId, PlayerSeasonStats>,
    current_season: u16,
    name_for: impl Fn(PlayerId) -> String,
) {
    let mut add = |player_id: PlayerId, club_id: Option<ClubId>, apps: u16, goals: u16| {
        let Some(club_id) = club_id else {
            return;
        };
        let entry = totals
            .entry(club_id)
            .or_default()
            .entry(player_id)
            .or_insert_with(|| PlayerClubTotal {
                player_id,
                player_name: name_for(player_id),
                apps: 0,
                goals: 0,
            });
        entry.apps = entry.apps.saturating_add(u32::from(apps));
        entry.goals = entry.goals.saturating_add(u32::from(goals));
    };
    let player_ids: HashSet<PlayerId> = career_history
        .keys()
        .chain(season_stints.keys())
        .chain(player_stats.keys())
        .copied()
        .collect();
    for player_id in player_ids {
        let history = career_history
            .get(&player_id)
            .map_or(&[][..], Vec::as_slice);
        let has_current_history = history
            .iter()
            .any(|row| row.season_start_year == current_season);
        for row in history {
            add(player_id, row.club_id, row.apps, row.goals);
        }
        if has_current_history {
            continue;
        }
        let stints: Vec<&crate::stats::PlayerCareerSeason> = season_stints
            .get(&player_id)
            .map(|rows| {
                rows.iter()
                    .filter(|row| row.season_start_year == current_season)
                    .collect()
            })
            .unwrap_or_default();
        if !stints.is_empty() {
            for row in stints {
                add(player_id, row.club_id, row.apps, row.goals);
            }
        } else if let Some(stats) = player_stats.get(&player_id) {
            add(player_id, stats.club_id, stats.apps, stats.goals);
        }
    }
}

fn money_label(amount: i64) -> String {
    if amount >= 1_000_000 {
        format!("£{:.1}M", amount as f64 / 1_000_000.0)
    } else if amount >= 1_000 {
        format!("£{}K", amount / 1_000)
    } else {
        format!("£{amount}")
    }
}

fn ordinal_label(value: u16) -> String {
    let suffix = match value % 100 {
        11..=13 => "th",
        _ => match value % 10 {
            1 => "st",
            2 => "nd",
            3 => "rd",
            _ => "th",
        },
    };
    format!("{value}{suffix}")
}

/// Convenience wrapper used by the DTO layer.
pub fn season_rows_for_club(
    rows: &[crate::stats::PlayerCareerSeason],
    club_id: ClubId,
) -> impl Iterator<Item = &crate::stats::PlayerCareerSeason> {
    rows.iter().filter(move |row| row.club_id == Some(club_id))
}

/// Helper for callers that need a league name with a fallback.
pub fn league_name(world: &World, league_id: LeagueId) -> String {
    world
        .league(league_id)
        .map_or_else(|| "League".to_string(), |league| league.name.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_track_players_matches_and_transfers() {
        let mut records = ClubRecords::default();
        assert!(records.record_goal_total(1, 10, "Alice", 1).is_none());
        assert!(records.record_appearance(1, 10, "Alice", 1).is_none());
        assert!(records
            .record_season_goals(1, 10, "Alice", 1, "2025/26")
            .is_none());
        let date = GameDate::new(2025, 8, 9).expect("date");
        assert!(records
            .record_match_result(1, 2, "Rivals", 3, 0, "League", date, Some(5))
            .is_empty());

        // Same player extending the record is silent.
        assert!(records.record_goal_total(1, 10, "Alice", 2).is_none());
        assert!(records
            .record_season_goals(1, 10, "Alice", 2, "2025/26")
            .is_none());
        // A different player overtaking the record emits a change.
        let change = records
            .record_goal_total(1, 11, "Bob", 3)
            .expect("top scorer broken");
        assert_eq!(change.kind, ClubRecordChangeKind::TopScorer);
        assert_eq!(records.top_scorer.as_ref().map(|r| r.player_id), Some(11));
        let change = records
            .record_appearance(1, 11, "Bob", 2)
            .expect("appearance record broken");
        assert_eq!(change.kind, ClubRecordChangeKind::AppearanceLeader);
        let change = records
            .record_season_goals(1, 11, "Bob", 3, "2025/26")
            .expect("season record broken");
        assert_eq!(change.kind, ClubRecordChangeKind::MostGoalsInSeason);
        let change = records
            .record_match_result(1, 2, "Rivals", 4, 1, "League", date, Some(6))
            .into_iter()
            .next()
            .expect("biggest win broken");
        assert_eq!(change.kind, ClubRecordChangeKind::BiggestWin);

        assert!(records
            .record_transfer_paid(1, 10, "Alice", 1_000_000, "2025/26", Some(2), "Rivals")
            .is_none());
        let change = records
            .record_transfer_paid(1, 11, "Bob", 2_000_000, "2025/26", Some(3), "Other")
            .expect("record signing broken");
        assert_eq!(change.kind, ClubRecordChangeKind::TransferPaid);
        assert_eq!(
            records
                .record_transfer_paid
                .as_ref()
                .map(|record| record.fee),
            Some(2_000_000)
        );
        assert!(records
            .record_transfer_received(1, 11, "Bob", 3_000_000, "2026/27", Some(4), "Buyer")
            .is_none());
        let change = records
            .record_transfer_received(1, 10, "Alice", 4_000_000, "2026/27", Some(5), "Big Club")
            .expect("record sale broken");
        assert_eq!(change.kind, ClubRecordChangeKind::TransferReceived);

        assert!(records.record_league_finish(1, 2, 4, "2025/26").is_none());
        let change = records
            .record_league_finish(1, 1, 10, "2026/27")
            .expect("higher tier finish");
        assert_eq!(change.kind, ClubRecordChangeKind::HighestLeagueFinish);
        records.add_league_title();
        records.add_domestic_cup();
        records.add_continental_cup();
        assert_eq!(records.trophies.total(), 3);
    }

    #[test]
    fn milestones_cover_debut_thresholds_and_hat_tricks() {
        let milestones = detect_player_milestones(7, "Alex", 1, 0, 0, 1, 0, 0);
        assert_eq!(milestones.len(), 1);
        assert_eq!(milestones[0].kind, PlayerMilestoneKind::SeniorDebut);
        let milestones = detect_player_milestones(7, "Alex", 1, 0, 0, 1, 1, 1);
        assert!(milestones
            .iter()
            .any(|item| item.kind == PlayerMilestoneKind::DebutGoal));
        let milestones = detect_player_milestones(7, "Alex", 1, 49, 24, 50, 27, 3);
        assert!(milestones
            .iter()
            .any(|item| item.kind == PlayerMilestoneKind::ClubAppearances && item.value == 50));
        assert!(milestones
            .iter()
            .any(|item| item.kind == PlayerMilestoneKind::ClubGoals && item.value == 25));
        assert!(milestones
            .iter()
            .any(|item| item.kind == PlayerMilestoneKind::HatTrick));
        let milestones = detect_player_milestones(7, "Alex", 1, 199, 99, 200, 100, 1);
        assert!(milestones
            .iter()
            .any(|item| item.kind == PlayerMilestoneKind::ClubAppearances && item.value == 200));
        assert!(milestones
            .iter()
            .any(|item| item.kind == PlayerMilestoneKind::ClubGoals && item.value == 100));
    }

    #[test]
    fn seeded_rivalries_are_symmetric_and_deterministic() {
        let world = crate::generate_world(&crate::WorldGenConfig::default());
        assert!(!world.rivalries.is_empty());
        for club in &world.clubs {
            let rivals = world.rivals_of(club.id);
            assert!((1..=2).contains(&rivals.len()), "club {} rivals", club.id);
            for (other, kind) in &rivals {
                let other_club = world.club(*other).expect("rival club exists");
                assert_eq!(other_club.nation_id, club.nation_id);
                assert!(world.rivals_of(*other).contains(&(club.id, *kind)));
            }
            assert!(rivals.iter().any(|(_, kind)| *kind == RivalryKind::Derby));
        }
        let original = world.rivalries.clone();
        let mut stripped = world;
        stripped.rivalries.clear();
        ensure_world_rivalries(&mut stripped);
        assert_eq!(stripped.rivalries, original);
        assert!(stripped.validate().is_ok());
    }

    #[test]
    fn stakes_detect_derby_league_and_cup_context() {
        let mut game = crate::Game::new(crate::NewGameConfig::default()).expect("game");
        let league_id = game.user_league_id();
        let fixture = game
            .world
            .fixtures
            .iter()
            .find(|fixture| {
                fixture.league_id == league_id
                    && fixture.season_start_year == game.season_start_year
            })
            .cloned()
            .expect("fixture");
        let home_id = fixture.home_club_id;
        let away_id = fixture.away_club_id;
        {
            let table = game.tables.get_mut(&league_id).expect("table");
            for row in &mut table.rows {
                row.points = 10;
            }
            for row in &mut table.rows {
                if row.club_id == home_id {
                    row.points = 60;
                } else if row.club_id == away_id {
                    row.points = 58;
                }
            }
            table.sort();
        }
        let mut league_fixture = fixture.clone();
        league_fixture.matchday = 20;
        let stakes = match_stakes(&game, &league_fixture);
        assert!(stakes
            .iter()
            .any(|stake| stake.kind == MatchStakeKind::TitleSixPointer));

        {
            let table = game.tables.get_mut(&league_id).expect("table");
            for row in &mut table.rows {
                row.points = 50;
            }
            for row in &mut table.rows {
                if row.club_id == home_id {
                    row.points = 10;
                } else if row.club_id == away_id {
                    row.points = 8;
                }
            }
            table.sort();
        }
        let stakes = match_stakes(&game, &league_fixture);
        assert!(stakes
            .iter()
            .any(|stake| stake.kind == MatchStakeKind::RelegationSixPointer));

        let tier_two = game
            .world
            .leagues
            .iter()
            .find(|league| league.tier == 2)
            .expect("tier two league")
            .id;
        let tier_two_fixture = game
            .world
            .fixtures
            .iter()
            .find(|fixture| fixture.league_id == tier_two)
            .cloned()
            .expect("tier two fixture");
        let home_two = tier_two_fixture.home_club_id;
        let away_two = tier_two_fixture.away_club_id;
        {
            let table = game.tables.get_mut(&tier_two).expect("table");
            for row in &mut table.rows {
                row.points = 10;
            }
            for row in &mut table.rows {
                if row.club_id == home_two {
                    row.points = 60;
                } else if row.club_id == away_two {
                    row.points = 58;
                }
            }
            table.sort();
        }
        let mut promotion_fixture = tier_two_fixture;
        promotion_fixture.matchday = 20;
        let stakes = match_stakes(&game, &promotion_fixture);
        assert!(stakes
            .iter()
            .any(|stake| stake.kind == MatchStakeKind::PromotionBattle));

        let rivalry = game.world.rivalries.first().cloned().expect("rivalry");
        let mut derby_fixture = fixture.clone();
        derby_fixture.home_club_id = rivalry.club_a;
        derby_fixture.away_club_id = rivalry.club_b;
        derby_fixture.matchday = 1;
        let stakes = match_stakes(&game, &derby_fixture);
        assert!(stakes.iter().any(|stake| matches!(
            (rivalry.kind, stake.kind),
            (RivalryKind::Derby, MatchStakeKind::Derby)
                | (RivalryKind::Rivalry, MatchStakeKind::Rivalry)
        )));

        let tier_one_club = game
            .world
            .clubs
            .iter()
            .find(|club| {
                club.nation_id == 1
                    && game
                        .world
                        .league(club.league_id)
                        .is_some_and(|league| league.tier == 1)
            })
            .expect("tier one club")
            .clone();
        let tier_two_club = game
            .world
            .clubs
            .iter()
            .find(|club| {
                club.nation_id == 1
                    && game
                        .world
                        .league(club.league_id)
                        .is_some_and(|league| league.tier == 2)
            })
            .expect("tier two club")
            .clone();
        let cup_id = game
            .cups
            .domestic
            .iter()
            .find(|cup| cup.nation_id == 1)
            .expect("domestic cup")
            .id;
        let mut cup_fixture = fixture;
        cup_fixture.competition = FixtureCompetition::DomesticCup;
        cup_fixture.cup_id = Some(cup_id);
        cup_fixture.stage = Some(CupStage::RoundOf32);
        cup_fixture.home_club_id = tier_one_club.id;
        cup_fixture.away_club_id = tier_two_club.id;
        let stakes = match_stakes(&game, &cup_fixture);
        assert!(stakes
            .iter()
            .any(|stake| stake.kind == MatchStakeKind::GiantKilling));
        cup_fixture.stage = Some(CupStage::QuarterFinal);
        let stakes = match_stakes(&game, &cup_fixture);
        assert!(stakes
            .iter()
            .any(|stake| stake.kind == MatchStakeKind::CupKnockout));
    }

    #[test]
    fn goal_milestones_use_club_baseline_and_hat_tricks() {
        use crate::match_engine::{EventContext, MatchEvent, Zone};
        let goal = |minute: u8, scorer: u32| MatchEvent::Goal {
            ctx: EventContext::new(minute, Zone::new(4, 1).expect("zone"), Some(TeamSide::Home)),
            scorer,
            assist: None,
            score: (1, 0),
            xg: 0.2,
        };
        let events = vec![goal(10, 1), goal(20, 1), goal(30, 1)];
        let baseline = BTreeMap::from([(1, 23u32)]);
        let notes =
            goal_milestone_notes(&events, TeamSide::Home, &baseline, |_| "Alex".to_string());
        assert!(notes.iter().any(|note| note.label == "HAT-TRICK"));
        assert!(notes.iter().any(|note| note.label == "25 GOALS"));
    }
}
