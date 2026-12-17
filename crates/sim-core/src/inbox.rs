//! The punchy manager inbox.
//!
//! One news item answers three questions at a glance: what happened, why it
//! matters, and which player/club/match to open next. Items carry ids rather than
//! UI state so the same payload can drive a list, a notification, or a test.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::match_engine::MatchEvent;
use crate::{ClubId, FixtureId, GameDate, PlayerId};

/// Inbox growth is capped so a five-season career cannot quietly balloon a save.
pub const MAX_INBOX_ITEMS: usize = 250;

/// Most linked entities one story can carry. Long enough to link every club or
/// player named in a round-up, still bounded.
pub const MAX_INBOX_ENTITIES: usize = 16;

/// The kind of story. The UI can use this for an icon or a filter chip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InboxKind {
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

/// Which screen an entity id belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    Player,
    Club,
    Match,
    Staff,
}

/// A clickable entity reference. The label is display sugar; the id is the
/// stable link the frontend routes on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxEntity {
    pub kind: EntityKind,
    pub id: u32,
    pub label: String,
}

impl InboxEntity {
    pub fn player(id: PlayerId, label: impl Into<String>) -> Self {
        Self {
            kind: EntityKind::Player,
            id,
            label: label.into(),
        }
    }

    pub fn club(id: ClubId, label: impl Into<String>) -> Self {
        Self {
            kind: EntityKind::Club,
            id,
            label: label.into(),
        }
    }

    pub fn match_item(id: FixtureId, label: impl Into<String>) -> Self {
        Self {
            kind: EntityKind::Match,
            id,
            label: label.into(),
        }
    }

    pub fn staff(id: u32, label: impl Into<String>) -> Self {
        Self {
            kind: EntityKind::Staff,
            id,
            label: label.into(),
        }
    }
}

/// Two or three lines of news, never a press conference.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InboxItem {
    pub id: u64,
    pub date: GameDate,
    pub kind: InboxKind,
    pub headline: String,
    pub body: Vec<String>,
    pub entities: Vec<InboxEntity>,
    pub read: bool,
}

/// One player's goals in a match, with every minute in chronological order.
///
/// Inbox reports, Live Match, and Match Report all group repeat scorers through
/// this shape so a brace reads `Callum Bailey 45', 74'` instead of listing the
/// same name twice (or dropping the third and fourth goals).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GroupedGoalScorer {
    pub player_id: PlayerId,
    pub player_name: String,
    pub minutes: Vec<u8>,
}

impl GroupedGoalScorer {
    pub fn label(&self) -> String {
        let minutes = self
            .minutes
            .iter()
            .map(|minute| format!("{minute}'"))
            .collect::<Vec<_>>()
            .join(", ");
        format!("{} {minutes}", self.player_name)
    }
}

/// Group goal events by scorer, keeping every minute in chronological order.
///
/// Scorers are ordered by first goal minute, then by name, matching the Live
/// Match and Match Report panels.
pub fn group_goal_scorers(
    events: &[MatchEvent],
    name_for: impl Fn(PlayerId) -> String,
) -> Vec<GroupedGoalScorer> {
    let mut grouped: BTreeMap<PlayerId, (String, Vec<u8>)> = BTreeMap::new();
    for event in events {
        if let MatchEvent::Goal { ctx, scorer, .. } = event {
            let entry = grouped
                .entry(*scorer)
                .or_insert_with(|| (name_for(*scorer), Vec::new()));
            entry.1.push(ctx.minute);
        }
    }
    let mut scorers: Vec<GroupedGoalScorer> = grouped
        .into_iter()
        .map(|(player_id, (player_name, mut minutes))| {
            minutes.sort_unstable();
            GroupedGoalScorer {
                player_id,
                player_name,
                minutes,
            }
        })
        .collect();
    scorers.sort_by(|first, second| {
        first
            .minutes
            .first()
            .copied()
            .unwrap_or(u8::MAX)
            .cmp(&second.minutes.first().copied().unwrap_or(u8::MAX))
            .then_with(|| first.player_name.cmp(&second.player_name))
            .then_with(|| first.player_id.cmp(&second.player_id))
    });
    scorers
}

/// Render the one-line scorer summary used by Inbox match reports.
pub fn format_scorer_summary(scorers: &[GroupedGoalScorer]) -> String {
    match scorers.len() {
        0 => "A goalless afternoon; clear chances were scarce.".to_string(),
        1 => format!("Scorer: {}.", scorers[0].label()),
        _ => format!(
            "Scorers: {}.",
            scorers
                .iter()
                .map(GroupedGoalScorer::label)
                .collect::<Vec<_>>()
                .join(" · ")
        ),
    }
}

impl InboxItem {
    pub fn new(
        id: u64,
        date: GameDate,
        kind: InboxKind,
        headline: impl Into<String>,
        body: Vec<String>,
        entities: Vec<InboxEntity>,
    ) -> Self {
        Self {
            id,
            date,
            kind,
            headline: headline.into(),
            body: body.into_iter().take(3).collect(),
            entities,
            read: false,
        }
    }

    pub fn mark_read(&mut self) {
        self.read = true;
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.headline.trim().is_empty() {
            return Err(format!("inbox item {} has an empty headline", self.id));
        }
        if self.body.is_empty() || self.body.len() > 3 {
            return Err(format!(
                "inbox item {} has {} body lines; news must be 1-3 lines",
                self.id,
                self.body.len()
            ));
        }
        if self.body.iter().any(|line| line.trim().is_empty()) {
            return Err(format!("inbox item {} has an empty body line", self.id));
        }
        if self.entities.len() > MAX_INBOX_ENTITIES {
            return Err(format!(
                "inbox item {} carries {} entities; keep it scannable",
                self.id,
                self.entities.len()
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date() -> GameDate {
        GameDate::new(2025, 8, 9).expect("valid date")
    }

    #[test]
    fn news_is_capped_at_three_lines() {
        let item = InboxItem::new(
            1,
            date(),
            InboxKind::MatchReport,
            "Kingsbury City 2-1 Ashford United",
            vec![
                "Scorers: Charlie Clarke 23', Ben Doyle 67'.".to_string(),
                "Star man: Charlie Clarke (8.7).".to_string(),
                "League position: 4th.".to_string(),
                "This line must be dropped.".to_string(),
            ],
            vec![InboxEntity::match_item(
                9,
                "Kingsbury City 2-1 Ashford United",
            )],
        );
        assert_eq!(item.body.len(), 3);
        item.validate().expect("news item is valid");
    }

    #[test]
    fn repeat_scorers_are_grouped_with_every_minute() {
        use crate::match_engine::{EventContext, Zone};
        use crate::TeamSide;

        let goal = |minute: u8, scorer: PlayerId| MatchEvent::Goal {
            ctx: EventContext::new(minute, Zone::new(4, 1).expect("zone"), Some(TeamSide::Home)),
            scorer,
            assist: None,
            score: (1, 0),
            xg: 0.2,
        };
        let events = vec![goal(12, 7), goal(45, 10), goal(74, 10), goal(88, 10)];
        let scorers = group_goal_scorers(&events, |id| match id {
            10 => "Callum Bailey".to_string(),
            7 => "Noah Reid".to_string(),
            other => format!("Player {other}"),
        });
        assert_eq!(scorers.len(), 2);
        assert_eq!(scorers[0].label(), "Noah Reid 12'");
        assert_eq!(scorers[1].label(), "Callum Bailey 45', 74', 88'");
        let summary = format_scorer_summary(&scorers);
        assert!(summary.contains("Noah Reid 12'"));
        assert!(summary.contains("Callum Bailey 45', 74', 88'"));
    }

    #[test]
    fn empty_or_rambling_news_is_rejected() {
        let item = InboxItem::new(
            2,
            date(),
            InboxKind::InjuryReport,
            "",
            vec!["Out for 10 days.".to_string()],
            Vec::new(),
        );
        assert!(item.validate().is_err());

        let item = InboxItem::new(
            3,
            date(),
            InboxKind::BoardUpdate,
            "Board update",
            Vec::new(),
            Vec::new(),
        );
        assert!(item.validate().is_err());
    }
}
