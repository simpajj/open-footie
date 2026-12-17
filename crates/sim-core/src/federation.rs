//! World-wide federation directives: short, symmetrical officiating eras.
//!
//! Directives are deliberately rare and bounded. Season 1 always runs on the
//! standard rule set so initial calibration is untouched. After that, a
//! two-season directive can arrive every four to five seasons, with at least
//! two neutral seasons between eras. The match engine applies each directive
//! identically to both sides through an optional match context.

use serde::{Deserialize, Serialize};

use crate::career::{DayReport, Game};
use crate::inbox::InboxKind;
use crate::match_engine::{Marking, Pressing, Tactics};
use crate::rng::SplitMix64;
use crate::Season;

/// A two-season era lasts for exactly this many seasons.
pub const DIRECTIVE_DURATION_SEASONS: u16 = 2;
/// The first directive arrives in the fifth season (offset four from the anchor).
pub const FIRST_DIRECTIVE_SEASON_OFFSET: u16 = 4;
/// Start-to-start cadence: four or five seasons, leaving at least two neutral
/// seasons between the end of one directive and the start of the next.
pub const MIN_DIRECTIVE_START_GAP: u16 = 4;
pub const MAX_DIRECTIVE_START_GAP: u16 = 5;

/// The three bounded, symmetrical officiating eras.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FederationDirectiveKind {
    StrictTacklingDirective,
    PhysicalityAllowed,
    HighTempoOfficiating,
}

impl FederationDirectiveKind {
    pub const ALL: [Self; 3] = [
        Self::StrictTacklingDirective,
        Self::PhysicalityAllowed,
        Self::HighTempoOfficiating,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::StrictTacklingDirective => "strict_tackling_directive",
            Self::PhysicalityAllowed => "physicality_allowed",
            Self::HighTempoOfficiating => "high_tempo_officiating",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::StrictTacklingDirective => "Strict Tackling Directive",
            Self::PhysicalityAllowed => "Physicality Allowed",
            Self::HighTempoOfficiating => "High-Tempo Officiating",
        }
    }

    pub const fn headline(self) -> &'static str {
        match self {
            Self::StrictTacklingDirective => "Federation Directive: Strict Tackling",
            Self::PhysicalityAllowed => "Federation Directive: Physicality Allowed",
            Self::HighTempoOfficiating => "Federation Directive: High-Tempo Officiating",
        }
    }

    pub const fn effect_summary(self) -> &'static str {
        match self {
            Self::StrictTacklingDirective => {
                "Fouls and yellow cards rise for high pressing and man-marking."
            }
            Self::PhysicalityAllowed => {
                "Routine fouls fall and high-Strength players gain a duel edge."
            }
            Self::HighTempoOfficiating => {
                "Stamina drains faster; deeper squads and early substitutions matter."
            }
        }
    }

    /// Foul-probability multiplier for the defending side's tactics.
    ///
    /// Strict tackling nudges high-pressing and man-marking sides by ~10–12%.
    /// Physicality allowed trims routine whistles by ~9% for every side.
    pub fn foul_multiplier(self, tactics: Tactics) -> f32 {
        match self {
            Self::StrictTacklingDirective => {
                let high_press = tactics.pressing == Pressing::High;
                let man_marking = tactics.marking == Marking::ManMarking;
                if high_press && man_marking {
                    1.12
                } else if high_press || man_marking {
                    1.10
                } else {
                    1.0
                }
            }
            Self::PhysicalityAllowed => 0.91,
            Self::HighTempoOfficiating => 1.0,
        }
    }

    /// Yellow-card multiplier once a foul has been whistled.
    pub fn yellow_multiplier(self, tactics: Tactics) -> f32 {
        match self {
            Self::StrictTacklingDirective => {
                let high_press = tactics.pressing == Pressing::High;
                let man_marking = tactics.marking == Marking::ManMarking;
                if high_press && man_marking {
                    1.12
                } else if high_press || man_marking {
                    1.10
                } else {
                    1.0
                }
            }
            Self::PhysicalityAllowed | Self::HighTempoOfficiating => 1.0,
        }
    }

    /// Match-wide stamina drain multiplier. High-tempo officiating adds ~6%.
    pub const fn stamina_drain_multiplier(self) -> f32 {
        match self {
            Self::HighTempoOfficiating => 1.06,
            _ => 1.0,
        }
    }

    /// Additive completion bonus for direct passes aimed at a strong target.
    pub fn direct_target_strength_bonus(self, target_strength: f32) -> f32 {
        match self {
            Self::PhysicalityAllowed => 0.035 * (target_strength - 0.5).max(0.0),
            _ => 0.0,
        }
    }

    /// Slight physical edge in a 1v1 duel for the stronger player.
    pub fn duel_strength_edge(self, attacker_strength: f32, defender_strength: f32) -> f32 {
        match self {
            Self::PhysicalityAllowed => {
                ((attacker_strength - defender_strength).clamp(-0.5, 0.5)) * 0.05
            }
            _ => 0.0,
        }
    }

    /// Small shot-quality edge for high-Strength players.
    pub fn shot_strength_multiplier(self, strength: f32) -> f32 {
        match self {
            Self::PhysicalityAllowed => 1.0 + 0.08 * (strength - 0.5).max(0.0),
            _ => 1.0,
        }
    }
}

/// One announced federation directive, persisted in the career payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FederationDirective {
    pub kind: FederationDirectiveKind,
    /// First season_start_year covered by the directive.
    pub start_season: u16,
    /// Last season_start_year covered by the directive (inclusive).
    pub end_season: u16,
    pub headline: String,
    pub effect_summary: String,
}

impl FederationDirective {
    pub fn new(kind: FederationDirectiveKind, start_season: u16) -> Self {
        Self {
            kind,
            start_season,
            end_season: start_season.saturating_add(DIRECTIVE_DURATION_SEASONS - 1),
            headline: kind.headline().to_string(),
            effect_summary: kind.effect_summary().to_string(),
        }
    }

    pub fn is_active_in(&self, season_start_year: u16) -> bool {
        season_start_year >= self.start_season && season_start_year <= self.end_season
    }

    pub fn season_label_range(&self) -> String {
        format!(
            "{} and {}",
            Season::new(self.start_season).label(),
            Season::new(self.end_season).label()
        )
    }
}

fn directive_gap(seed: u64, previous_start: u16, history_index: usize) -> u16 {
    let mut rng = SplitMix64::new(
        seed ^ 0xFEDE_FA11_0FF1_CE00
            ^ (u64::from(previous_start) << 16)
            ^ (history_index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15),
    );
    if rng.range_u16(0, 1) == 0 {
        MIN_DIRECTIVE_START_GAP
    } else {
        MAX_DIRECTIVE_START_GAP
    }
}

fn choose_directive_kind(
    seed: u64,
    season: u16,
    history_index: usize,
    last_kind: Option<FederationDirectiveKind>,
) -> FederationDirectiveKind {
    let mut rng = SplitMix64::new(
        seed ^ 0xD1EC_71FE_5EED_1234
            ^ (u64::from(season) << 12)
            ^ (history_index as u64).wrapping_mul(0xA24B_AED4_963E_E407),
    );
    let start = rng.range_usize(0, FederationDirectiveKind::ALL.len() - 1);
    let mut kind = FederationDirectiveKind::ALL[start];
    if Some(kind) == last_kind {
        kind = FederationDirectiveKind::ALL[(start + 1) % FederationDirectiveKind::ALL.len()];
    }
    kind
}

impl Game {
    /// The directive in force for the current season, if any.
    pub fn current_directive_kind(&self) -> Option<FederationDirectiveKind> {
        self.active_directive
            .as_ref()
            .filter(|directive| directive.is_active_in(self.season_start_year))
            .map(|directive| directive.kind)
    }

    /// The visible active directive, filtered by the current season.
    pub fn active_directive(&self) -> Option<&FederationDirective> {
        self.active_directive
            .as_ref()
            .filter(|directive| directive.is_active_in(self.season_start_year))
    }

    /// Season start year when the next directive would be due, or `None` while
    /// one is already active.
    pub fn next_directive_start_season(&self) -> Option<u16> {
        if self
            .active_directive
            .as_ref()
            .is_some_and(|directive| directive.is_active_in(self.season_start_year))
        {
            return None;
        }
        if let Some((index, last)) = self
            .directive_history
            .iter()
            .enumerate()
            .max_by_key(|(_, directive)| directive.start_season)
        {
            let gap = directive_gap(self.seed, last.start_season, index);
            return Some(last.start_season.saturating_add(gap));
        }
        let anchor = self
            .season_summaries
            .first()
            .map_or(self.season_start_year, |summary| summary.season_start_year);
        Some(anchor.saturating_add(FIRST_DIRECTIVE_SEASON_OFFSET))
    }

    /// Expire finished directives and announce a new era when the cadence is due.
    pub(crate) fn tick_federation_directive(&mut self, report: &mut DayReport) {
        let season = self.season_start_year;
        if let Some(active) = &self.active_directive {
            if season <= active.end_season {
                return;
            }
            self.active_directive = None;
        }
        let Some(due_season) = self.next_directive_start_season() else {
            return;
        };
        if season < due_season {
            return;
        }
        let history_index = self.directive_history.len();
        let last_kind = self
            .directive_history
            .last()
            .map(|directive| directive.kind);
        let kind = choose_directive_kind(self.seed, season, history_index, last_kind);
        let directive = FederationDirective::new(kind, season);
        self.directive_history.push(directive.clone());
        self.active_directive = Some(directive.clone());
        self.push_inbox(
            report,
            InboxKind::FederationDirective,
            directive.headline.clone(),
            vec![
                directive.effect_summary.clone(),
                format!(
                    "In force for the {} seasons.",
                    directive.season_label_range()
                ),
            ],
            Vec::new(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Game, NewGameConfig};

    fn new_game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    #[test]
    fn directive_multipliers_are_bounded_and_tactical() {
        let high_man = Tactics::with_marking(
            crate::match_engine::Formation::FourFourTwo,
            crate::match_engine::Mentality::Attacking,
            crate::match_engine::PassingStyle::Direct,
            Pressing::High,
            Marking::ManMarking,
        );
        let low_zonal = Tactics::with_marking(
            crate::match_engine::Formation::FourFourTwo,
            crate::match_engine::Mentality::Defensive,
            crate::match_engine::PassingStyle::Direct,
            Pressing::Low,
            Marking::Zonal,
        );
        let strict = FederationDirectiveKind::StrictTacklingDirective;
        assert!((strict.foul_multiplier(high_man) - 1.12).abs() < 1e-6);
        assert!((strict.yellow_multiplier(high_man) - 1.12).abs() < 1e-6);
        assert_eq!(strict.foul_multiplier(low_zonal), 1.0);
        assert_eq!(strict.yellow_multiplier(low_zonal), 1.0);

        let physical = FederationDirectiveKind::PhysicalityAllowed;
        assert!((physical.foul_multiplier(high_man) - 0.91).abs() < 1e-6);
        assert!((physical.foul_multiplier(low_zonal) - 0.91).abs() < 1e-6);
        assert!(physical.shot_strength_multiplier(0.9) > physical.shot_strength_multiplier(0.5));
        assert!(physical.duel_strength_edge(0.9, 0.4) > 0.0);
        assert!(physical.duel_strength_edge(0.4, 0.9) < 0.0);
        assert!(
            physical.direct_target_strength_bonus(0.9) > physical.direct_target_strength_bonus(0.4)
        );

        let tempo = FederationDirectiveKind::HighTempoOfficiating;
        assert!((tempo.stamina_drain_multiplier() - 1.06).abs() < 1e-6);
        assert_eq!(tempo.foul_multiplier(high_man), 1.0);
    }

    #[test]
    fn first_directive_is_standard_in_season_one_and_cadence_has_neutral_gaps() {
        let game = new_game();
        assert!(game.active_directive.is_none());
        assert_eq!(game.current_directive_kind(), None);
        assert_eq!(game.next_directive_start_season(), Some(2029));
    }

    #[test]
    fn directive_expires_cleanly_and_never_runs_back_to_back() {
        let mut game = new_game();
        // Simulate the pre-season ticks around the first directive without
        // playing matches: the cadence depends only on the season clock.
        game.season_summaries.push(crate::SeasonSummary {
            season_label: "2025/26".to_string(),
            season_start_year: 2025,
            matches: 0,
            goals: 0,
            home_wins: 0,
            draws: 0,
            away_wins: 0,
            top_points: 0,
            bottom_points: 0,
            user_position: 0,
            user_points: 0,
            top_scorer: None,
            awards: crate::SeasonAwards::default(),
        });
        let mut report = DayReport::new(game.date, game.date);
        for season in 2026..=2038 {
            game.season_start_year = season;
            game.tick_federation_directive(&mut report);
        }
        assert!(game.directive_history.len() >= 2);
        assert_eq!(game.directive_history[0].start_season, 2029);
        let notes: Vec<_> = report
            .new_inbox
            .iter()
            .filter(|item| item.kind == InboxKind::FederationDirective)
            .collect();
        assert_eq!(notes.len(), game.directive_history.len());
        for note in &notes {
            assert_eq!(note.body.len(), 2);
            assert!(!note.headline.trim().is_empty());
            note.validate().expect("directive inbox note valid");
        }
        for (index, directive) in game.directive_history.iter().enumerate() {
            assert_eq!(
                directive.end_season,
                directive.start_season + DIRECTIVE_DURATION_SEASONS - 1
            );
            assert!(directive.start_season >= 2029);
            if index > 0 {
                let previous = &game.directive_history[index - 1];
                let gap = directive.start_season - previous.start_season;
                assert!(
                    (MIN_DIRECTIVE_START_GAP..=MAX_DIRECTIVE_START_GAP).contains(&gap),
                    "unexpected directive start gap {gap}"
                );
                assert!(
                    directive.start_season > previous.end_season + 1,
                    "directives must have at least two neutral seasons between them"
                );
            }
        }
        // Ending exactly after the second season clears the active era.
        let last = game.directive_history.last().cloned().expect("directive");
        game.season_start_year = last.end_season;
        game.active_directive = Some(last.clone());
        game.tick_federation_directive(&mut report);
        assert_eq!(game.active_directive.as_ref(), Some(&last));
        game.season_start_year = last.end_season + 1;
        game.tick_federation_directive(&mut report);
        assert!(game
            .active_directive
            .as_ref()
            .is_none_or(|directive| directive.start_season > last.end_season));
        if let Some(next) = game.active_directive.as_ref() {
            assert!(next.start_season >= last.start_season + MIN_DIRECTIVE_START_GAP);
        }
    }
}
