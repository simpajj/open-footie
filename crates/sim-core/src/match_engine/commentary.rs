//! Optional English commentary for a finished or live event stream.
//!
//! This is the only place in `sim-core` that produces prose. Keeping it outside
//! the simulation means the same engine can power a silent background soak, a
//! text ticker, a translated UI, or a pundit mode without touching the maths.

use std::collections::HashMap;

use crate::world::RivalryKind;
use crate::PlayerId;

use super::event::{InjurySeverity, MatchEvent, StatTag, TeamSide};
use super::pressure::{PressureState, PressureTrigger};
use super::team::MatchTeam;

/// Names needed to turn ids into readable commentary.
#[derive(Debug, Clone, Default)]
pub struct Commentary {
    home_name: String,
    away_name: String,
    player_names: HashMap<PlayerId, String>,
    rivalry: Option<RivalryKind>,
}

impl Commentary {
    pub fn from_teams(home: &MatchTeam, away: &MatchTeam) -> Self {
        let mut player_names = HashMap::with_capacity(home.players.len() + away.players.len());
        for player in home.players.iter().chain(away.players.iter()) {
            player_names.insert(player.id, player.name.clone());
        }
        Self {
            home_name: home.name.clone(),
            away_name: away.name.clone(),
            player_names,
            rivalry: None,
        }
    }

    /// Attach seeded rivalry flavour lines without changing simulation events.
    pub fn with_rivalry(mut self, rivalry: RivalryKind) -> Self {
        self.rivalry = Some(rivalry);
        self
    }

    pub fn from_teams_with_rivalry(
        home: &MatchTeam,
        away: &MatchTeam,
        rivalry: Option<RivalryKind>,
    ) -> Self {
        let mut commentary = Self::from_teams(home, away);
        commentary.rivalry = rivalry;
        commentary
    }

    pub fn describe_all(&self, events: &[MatchEvent]) -> Vec<String> {
        events.iter().map(|event| self.describe(event)).collect()
    }

    pub fn describe(&self, event: &MatchEvent) -> String {
        let minute = event.minute();
        match event {
            MatchEvent::KickOff { .. } => {
                if minute == 0 {
                    if let Some(rivalry) = self.rivalry {
                        format!(
                            "[{minute}'] {} day — {} and {} get us under way.",
                            rivalry.label(),
                            self.home_name,
                            self.away_name
                        )
                    } else {
                        format!(
                            "[{minute}'] We are under way: {} get us started.",
                            self.team(event.side())
                        )
                    }
                } else {
                    format!("[{minute}'] The second half is under way.")
                }
            }
            MatchEvent::HighlightStart { .. } => {
                format!(
                    "[{minute}'] {} build a promising attack.",
                    self.team(event.side())
                )
            }
            MatchEvent::Pass {
                from,
                to,
                completed,
                interceptor,
                ..
            } => {
                let passer = self.player(*from);
                let target = self.player(*to);
                if *completed {
                    let mut line = format!("[{minute}'] {passer} finds {target}.");
                    if event.tags().contains(&StatTag::KeyPass) {
                        line.push_str(" That is a key pass.");
                    } else if event.tags().contains(&StatTag::ThroughBall) {
                        line.push_str(" A defence-splitting ball.");
                    }
                    line
                } else if let Some(interceptor) = interceptor {
                    if event.tags().contains(&StatTag::Foul) {
                        format!(
                            "[{minute}'] A free kick for {passer} after a foul by {}.",
                            self.player(*interceptor)
                        )
                    } else {
                        format!(
                            "[{minute}'] {passer}'s pass is cut out by {}.",
                            self.player(*interceptor)
                        )
                    }
                } else {
                    format!("[{minute}'] {passer}'s pass goes astray.")
                }
            }
            MatchEvent::Dribble {
                player,
                completed,
                tackler,
                ..
            } => {
                let runner = self.player(*player);
                if *completed {
                    format!("[{minute}'] {runner} carries the ball forward.")
                } else if let Some(tackler) = tackler {
                    format!(
                        "[{minute}'] {runner} is stopped by {}.",
                        self.player(*tackler)
                    )
                } else {
                    format!("[{minute}'] {runner} loses the ball.")
                }
            }
            MatchEvent::ShotOnTarget { shooter, .. } => {
                format!(
                    "[{minute}'] {} gets a shot on target.",
                    self.player(*shooter)
                )
            }
            MatchEvent::ShotOffTarget { shooter, .. } => {
                format!("[{minute}'] {} shoots wide.", self.player(*shooter))
            }
            MatchEvent::Save {
                keeper, shooter, ..
            } => format!(
                "[{minute}'] {} saves from {}.",
                self.player(*keeper),
                self.player(*shooter)
            ),
            MatchEvent::Goal {
                scorer,
                assist,
                score,
                ..
            } => {
                let mut line = format!(
                    "[{minute}'] GOAL! {} scores for {}.",
                    self.player(*scorer),
                    self.team(event.side())
                );
                if let Some(assist) = assist {
                    line.push_str(&format!(" Assisted by {}.", self.player(*assist)));
                }
                line.push_str(&format!(" It is {}-{}.", score.0, score.1));
                if let Some(rivalry) = self.rivalry {
                    line.push_str(&format!(
                        " The {} crowd erupts.",
                        rivalry.label().to_lowercase()
                    ));
                }
                line
            }
            MatchEvent::Woodwork { shooter, .. } => {
                format!(
                    "[{minute}'] Off the woodwork from {}!",
                    self.player(*shooter)
                )
            }
            MatchEvent::YellowCard { player, reason, .. } => format!(
                "[{minute}'] Yellow card for {} ({reason}).",
                self.player(*player),
                reason = reason.label()
            ),
            MatchEvent::RedCard { player, reason, .. } => format!(
                "[{minute}'] Red card! {} is off ({reason}).",
                self.player(*player),
                reason = reason.label()
            ),
            MatchEvent::Injury {
                player, severity, ..
            } => format!(
                "[{minute}'] {} is down after a {}.",
                self.player(*player),
                severity_label(*severity)
            ),
            MatchEvent::Substitution {
                player_off,
                player_on,
                ..
            } => format!(
                "[{minute}'] {} replaces {} for {}.",
                self.player(*player_on),
                self.player(*player_off),
                self.team(event.side())
            ),
            MatchEvent::FullTime {
                home_goals,
                away_goals,
                ..
            } => {
                let mut line = format!(
                    "[{minute}'] Full time: {} {}–{} {}.",
                    self.home_name, home_goals, away_goals, self.away_name
                );
                if let Some(rivalry) = self.rivalry {
                    line.push_str(&format!(
                        " Bragging rights in the {} go to the stronger side.",
                        rivalry.label().to_lowercase()
                    ));
                }
                line
            }
            MatchEvent::PressureShift {
                player,
                state,
                trigger,
                ..
            } => {
                let name = self.player(*player);
                match state {
                    PressureState::LockedIn => {
                        let reason = match trigger {
                            PressureTrigger::BigSave => "after another huge save".to_string(),
                            PressureTrigger::Goal | PressureTrigger::Assist => {
                                "after that moment of magic".to_string()
                            }
                            PressureTrigger::DuelsWon => {
                                "after winning everything at the back".to_string()
                            }
                            PressureTrigger::TeamGoal => "as the team clicks into gear".to_string(),
                            _ => "with everything clicking".to_string(),
                        };
                        format!("[{minute}'] {name} is locked in {reason}.")
                    }
                    PressureState::Rattled => {
                        let reason = match trigger {
                            PressureTrigger::YellowCard => "after that booking".to_string(),
                            PressureTrigger::BigChanceMissed => {
                                "after spurning that big chance".to_string()
                            }
                            PressureTrigger::QuickGoalsConceded => {
                                "after conceding in quick succession".to_string()
                            }
                            PressureTrigger::ConcededGoal => "after that goal went in".to_string(),
                            PressureTrigger::DuelsLost => "after losing another duel".to_string(),
                            _ => "with the pressure telling".to_string(),
                        };
                        format!("[{minute}'] {name} looks rattled {reason}.")
                    }
                    PressureState::Composed => {
                        format!("[{minute}'] {name} settles back into the game.")
                    }
                }
            }
        }
    }

    fn team(&self, side: Option<TeamSide>) -> &str {
        match side {
            Some(TeamSide::Home) => &self.home_name,
            Some(TeamSide::Away) => &self.away_name,
            None => "The teams",
        }
    }

    fn player(&self, player_id: PlayerId) -> String {
        self.player_names
            .get(&player_id)
            .cloned()
            .unwrap_or_else(|| format!("Player {player_id}"))
    }
}

fn severity_label(severity: InjurySeverity) -> &'static str {
    severity.label()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::match_engine::{simulate_match, MatchConfig, MatchTeam, Tactics};

    fn team(club_id: u32, name: &str) -> MatchTeam {
        MatchTeam::uniform(club_id, name, 12, Tactics::default())
    }

    #[test]
    fn derby_commentary_adds_flavour_without_changing_events() {
        let home = team(1, "Ashford");
        let away = team(2, "Bramley");
        let ordinary = Commentary::from_teams(&home, &away);
        let derby = Commentary::from_teams_with_rivalry(&home, &away, Some(RivalryKind::Derby));
        let report = simulate_match(MatchConfig::new(21, home, away)).expect("match");
        let plain_lines = ordinary.describe_all(&report.events);
        let derby_lines = derby.describe_all(&report.events);
        assert_eq!(plain_lines.len(), derby_lines.len());
        assert!(derby_lines.iter().any(|line| line.contains("Derby")));
        assert_ne!(plain_lines[0], derby_lines[0]);
    }

    #[test]
    fn commentary_uses_names_not_ids() {
        let home = team(1, "Ashford");
        let away = team(2, "Bramley");
        let commentary = Commentary::from_teams(&home, &away);
        let report = simulate_match(MatchConfig::new(21, home, away)).expect("match");
        let lines = commentary.describe_all(&report.events);
        assert!(!lines.is_empty());
        assert!(lines
            .iter()
            .any(|line| line.contains("Ashford") || line.contains("Bramley")));
        assert!(lines.iter().any(|line| line.contains("Full time")));
    }
}
