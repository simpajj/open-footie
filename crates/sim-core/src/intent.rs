//! Read-only tactical intelligence for the pre-match screen.
//!
//! `analyze_enemy_intent` reads the opponent's seeded identity, actual matchday
//! tactics, and projected XI. It never touches the match engine, never rolls
//! dice, and returns at most three short tactical badges. The pre-match screen
//! turns these into readable threats and exploitable weaknesses before kick-off.

use serde::{Deserialize, Serialize};

use crate::attributes::Position;
use crate::familiarity::{positional_familiarity_for, PositionalFamiliarityTier};
use crate::identity::{ClubIdentity, IdentityPreset};
use crate::match_engine::{Marking, MatchPlayer, PassingStyle, Pressing, Tactics};
use crate::world::{Club, PlayerId};

/// Tone attached to an enemy-intent badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnemyIntentTone {
    Danger,
    Opportunity,
    Info,
}

impl EnemyIntentTone {
    pub const fn code(self) -> &'static str {
        match self {
            Self::Danger => "danger",
            Self::Opportunity => "opportunity",
            Self::Info => "info",
        }
    }
}

/// One concrete, pre-match tactical read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EnemyIntent {
    /// Stable machine key, e.g. `high_press_trap`.
    pub kind: String,
    pub title: String,
    pub tone: EnemyIntentTone,
    /// One crisp, football-authentic line.
    pub note: String,
}

impl EnemyIntent {
    fn new(kind: &str, title: &str, tone: EnemyIntentTone, note: impl Into<String>) -> Self {
        Self {
            kind: kind.to_string(),
            title: title.to_string(),
            tone,
            note: note.into(),
        }
    }
}

/// Inspect an opponent and return 2–3 deterministic pre-match intent badges.
///
/// `projected_xi` is ordered by formation slot. `opponent_club.identity` is the
/// seeded style if present; otherwise a neutral default identity is used.
/// Nothing here reads mutable state or consumes RNG.
pub fn analyze_enemy_intent(
    opponent_club: &Club,
    projected_xi: &[MatchPlayer],
    opponent_tactics: &Tactics,
) -> Vec<EnemyIntent> {
    analyze_enemy_intent_with_goals(opponent_club, projected_xi, opponent_tactics, |_| 0)
}

/// Variant that also enriches the Star Man note with the player's season goals.
pub fn analyze_enemy_intent_with_goals(
    opponent_club: &Club,
    projected_xi: &[MatchPlayer],
    opponent_tactics: &Tactics,
    goals_for: impl Fn(PlayerId) -> u16,
) -> Vec<EnemyIntent> {
    let identity = opponent_club.identity.clone().unwrap_or_default();
    let slots = opponent_tactics.formation.slots();
    let mut candidates: Vec<(u8, EnemyIntent)> = Vec::new();

    // 1. Exhausted flank — lowest-condition wide defender / wide attacker.
    if let Some((slot, player)) = slots
        .iter()
        .zip(projected_xi.iter())
        .filter(|(slot, _)| {
            matches!(
                slot.position,
                Position::LeftBack | Position::RightBack | Position::LeftWing | Position::RightWing
            )
        })
        .filter(|(_, player)| player.fitness < 75)
        .min_by_key(|(slot, player)| (player.fitness, slot.position.code()))
    {
        candidates.push((
            0,
            EnemyIntent::new(
                "exhausted_flank",
                "Exhausted Flank",
                EnemyIntentTone::Opportunity,
                format!(
                    "Starting {} enters at {}% condition — test that flank early.",
                    slot.position.code(),
                    player.fitness
                ),
            ),
        ));
    }

    // 2. Out-of-position cover — an unfamiliar/adjacent starter in a key slot.
    if let Some((slot, player, _tier)) = slots
        .iter()
        .zip(projected_xi.iter())
        .filter_map(|(slot, player)| {
            let familiarity = positional_familiarity_for(
                player.position,
                &player.secondary_positions,
                slot.position,
            );
            matches!(
                familiarity.tier,
                PositionalFamiliarityTier::Adjacent | PositionalFamiliarityTier::Unfamiliar
            )
            .then_some((slot, player, familiarity.tier))
        })
        .min_by_key(|(slot, _, tier)| {
            (
                if *tier == PositionalFamiliarityTier::Unfamiliar {
                    0
                } else {
                    1
                },
                slot.position.code(),
            )
        })
    {
        candidates.push((
            1,
            EnemyIntent::new(
                "out_of_position_cover",
                "Out-of-Position Cover",
                EnemyIntentTone::Opportunity,
                format!(
                    "{} is filling in out of position at {}.",
                    player.name,
                    slot.position.code()
                ),
            ),
        ));
    }

    // 3. High-press trap — high press combined with man-marking or an
    // aggressive front-foot setup.
    if opponent_tactics.pressing == Pressing::High
        && (opponent_tactics.marking == Marking::ManMarking
            || opponent_tactics.mentality.is_aggressive()
            || matches!(
                identity.preset,
                IdentityPreset::VerticalGegenpress | IdentityPreset::RelentlessAttack
            ))
    {
        let detail = if opponent_tactics.marking == Marking::ManMarking {
            "Runs High Press + Man-Marking; expect pressure in midfield and space in behind."
        } else {
            "Runs High Press with an aggressive shape; expect pressure and space in behind."
        };
        candidates.push((
            2,
            EnemyIntent::new(
                "high_press_trap",
                "High-Press Trap",
                EnemyIntentTone::Danger,
                detail,
            ),
        ));
    }

    // 4. Counter-attack danger — deep/direct side with genuine pace up top.
    let fastest_attacker = projected_xi
        .iter()
        .filter(|player| {
            matches!(
                player.position,
                Position::Striker
                    | Position::LeftWing
                    | Position::RightWing
                    | Position::AttackingMidfielder
            )
        })
        .max_by_key(|player| (player.attributes.pace, player.id));
    let direct_counter = opponent_tactics.passing == PassingStyle::Direct
        && (opponent_tactics.mentality.is_counter_ready()
            || opponent_tactics.pressing == Pressing::Low
            || identity.preset == IdentityPreset::AbsorbAndAmbush);
    if direct_counter {
        if let Some(fast) = fastest_attacker.filter(|player| player.attributes.pace >= 16) {
            candidates.push((
                3,
                EnemyIntent::new(
                    "counter_attack_danger",
                    "Counter-Attack Danger",
                    EnemyIntentTone::Danger,
                    format!(
                        "Deep block with Direct balls toward pacey forwards ({} Pace).",
                        fast.attributes.pace
                    ),
                ),
            ));
        }
    }

    // 5. Possession squeeze — short passing with an attacking/territorial shape.
    let dominating_shape = matches!(
        identity.preset,
        IdentityPreset::FullPitchDomination | IdentityPreset::ControlledPossession
    );
    if opponent_tactics.passing == PassingStyle::Short
        && (opponent_tactics.mentality.is_aggressive() || dominating_shape)
    {
        let shape = if opponent_tactics.mentality.is_aggressive() {
            format!("{} shape", opponent_tactics.mentality.label())
        } else {
            "territorial shape".to_string()
        };
        candidates.push((
            4,
            EnemyIntent::new(
                "possession_squeeze",
                "Possession Squeeze",
                EnemyIntentTone::Danger,
                format!("Short passing + {shape} built to pin you in your own third."),
            ),
        ));
    }

    // 6. Star Man Alert — everything runs through one in-form starter.
    if let Some(star) = projected_xi.iter().max_by_key(|player| {
        (
            player.form,
            player.attributes.position_ability(player.position),
            player.id,
        )
    }) {
        if star.form >= 15 {
            let goals = goals_for(star.id);
            let note = if goals > 0 {
                format!(
                    "Everything flows through {} (Form {}, {} goals).",
                    star.name, star.form, goals
                )
            } else {
                format!(
                    "Everything flows through {} (Form {}).",
                    star.name, star.form
                )
            };
            candidates.push((
                5,
                EnemyIntent::new(
                    "star_man_alert",
                    "Star Man Alert",
                    EnemyIntentTone::Danger,
                    note,
                ),
            ));
        }
    }

    // 7. Aerial / set-piece threat — physical spine in the centre.
    let spine_strength: Vec<&MatchPlayer> = projected_xi
        .iter()
        .filter(|player| {
            matches!(
                player.position,
                Position::CentreBack
                    | Position::DefensiveMidfielder
                    | Position::CentreMidfielder
                    | Position::Striker
            ) && player.attributes.strength >= 15
        })
        .collect();
    if spine_strength.len() >= 3 {
        let highest = spine_strength
            .iter()
            .map(|player| player.attributes.strength)
            .max()
            .unwrap_or(15);
        candidates.push((
            6,
            EnemyIntent::new(
                "aerial_set_piece_threat",
                "Aerial / Set-Piece Threat",
                EnemyIntentTone::Danger,
                format!(
                    "Tall, physical spine (Strength up to {highest}) — expect a threat from crosses and set pieces."
                ),
            ),
        ));
    }

    // 8. High-line vulnerability — pressing high with an aggressive mentality
    // concedes space behind for direct pace.
    if opponent_tactics.pressing == Pressing::High && opponent_tactics.mentality.is_aggressive() {
        candidates.push((
            7,
            EnemyIntent::new(
                "high_line_vulnerability",
                "High-Line Vulnerability",
                EnemyIntentTone::Opportunity,
                format!(
                    "Aggressive pressing + {} mentality leaves space in behind for Direct pace.",
                    opponent_tactics.mentality.label()
                ),
            ),
        ));
    }

    candidates.sort_by_key(|(rank, _)| *rank);
    let mut result: Vec<EnemyIntent> = candidates.into_iter().map(|(_, intent)| intent).collect();
    result.truncate(3);

    // Guarantee at least two readable badges even for the most anonymous side.
    if result.len() < 2 {
        let identity_note = identity_fallback(&identity);
        if !result.iter().any(|intent| intent.kind == "identity_read") {
            result.push(EnemyIntent::new(
                "identity_read",
                identity.preset.label(),
                EnemyIntentTone::Info,
                identity_note,
            ));
        }
    }
    if result.len() < 2 {
        result.push(EnemyIntent::new(
            "formation_read",
            "Shape Read",
            EnemyIntentTone::Info,
            formation_fallback(opponent_tactics.formation.code()),
        ));
    }
    result
}

fn identity_fallback(identity: &ClubIdentity) -> String {
    match identity.preset {
        IdentityPreset::FullPitchDomination => {
            "Short passing and a high line aim to squeeze the pitch.".to_string()
        }
        IdentityPreset::VerticalGegenpress => {
            "Direct balls and a relentless press hunt turnovers high up the pitch.".to_string()
        }
        IdentityPreset::ControlledPossession => {
            "Patient short passing looks to wear down your midfield shape.".to_string()
        }
        IdentityPreset::AbsorbAndAmbush => {
            "Sits in a deep block and looks to break at speed into space.".to_string()
        }
        IdentityPreset::RelentlessAttack => {
            "Commits numbers forward with a high press and aggressive overlaps.".to_string()
        }
        IdentityPreset::PragmaticGrind => {
            "Keeps a balanced block and takes few risks in build-up.".to_string()
        }
        IdentityPreset::Custom => "Sets up around its manager's chosen tactical axes.".to_string(),
    }
}

fn formation_fallback(formation: &str) -> String {
    match formation {
        "4-3-3" => {
            "Front three stretches the pitch with wide runners and a central striker.".to_string()
        }
        "3-5-2" => "Wing-backs provide width while three centre-backs hold the base.".to_string(),
        "4-2-3-1" => {
            "A double pivot shields the back four behind an attacking midfield trio.".to_string()
        }
        _ => "Two banks of four look to stay compact and contest the middle third.".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;
    use crate::match_engine::{Formation, MatchTeam, Mentality};
    use crate::{Game, NewGameConfig, Position, Tactics};

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    fn projected(team: &MatchTeam) -> Vec<MatchPlayer> {
        team.starters
            .iter()
            .filter_map(|id| team.player(*id).cloned())
            .collect()
    }

    fn fixture_tactics(game: &Game, club_id: u32) -> Tactics {
        let formation = crate::identity::default_formation_for_club(club_id);
        let identity = game.club_identity(club_id);
        crate::identity::ai_tactics_for_identity(&identity, formation, 0)
    }

    fn titles(intents: &[EnemyIntent]) -> Vec<&str> {
        intents.iter().map(|intent| intent.title.as_str()).collect()
    }

    #[test]
    fn returns_two_to_three_badges_with_stable_order() {
        let game = game();
        let club = game.world.club(game.world.clubs[0].id).expect("club");
        let tactics = fixture_tactics(&game, club.id);
        let team = MatchTeam::from_world(&game.world, club.id, tactics).expect("team");
        let xi = projected(&team);
        let first = analyze_enemy_intent(club, &xi, &tactics);
        let second = analyze_enemy_intent(club, &xi, &tactics);
        assert!((2..=3).contains(&first.len()), "badges: {first:?}");
        assert_eq!(first, second);
    }

    #[test]
    fn reads_high_press_and_man_marking() {
        let game = game();
        let club = game.world.club(game.world.clubs[0].id).expect("club");
        let tactics = Tactics::with_marking(
            Formation::FourFourTwo,
            Mentality::Attacking,
            PassingStyle::Mixed,
            Pressing::High,
            Marking::ManMarking,
        );
        let team = MatchTeam::from_world(&game.world, club.id, tactics).expect("team");
        let xi = projected(&team);
        let intents = analyze_enemy_intent(club, &xi, &tactics);
        let found = titles(&intents);
        assert!(found.contains(&"High-Press Trap"), "badges: {intents:?}");
        assert!(intents
            .iter()
            .any(|intent| intent.note.contains("High Press + Man-Marking")));
    }

    #[test]
    fn reads_counter_attack_danger_for_direct_low_block() {
        let game = game();
        let mut club = game
            .world
            .club(game.world.clubs[0].id)
            .expect("club")
            .clone();
        club.identity = Some(crate::ClubIdentity::from_preset(
            IdentityPreset::AbsorbAndAmbush,
            crate::SquadEthos::BalancedCore,
        ));
        let tactics = Tactics::with_marking(
            Formation::FourFourTwo,
            Mentality::Defensive,
            PassingStyle::Direct,
            Pressing::Low,
            Marking::Zonal,
        );
        let team = MatchTeam::from_world(&game.world, club.id, tactics).expect("team");
        let mut xi = projected(&team);
        for player in &mut xi {
            if matches!(
                player.position,
                Position::Striker
                    | Position::LeftWing
                    | Position::RightWing
                    | Position::AttackingMidfielder
            ) {
                player.attributes.pace = 12;
            }
        }
        let striker_index = xi
            .iter()
            .position(|player| player.position == Position::Striker)
            .expect("striker");
        xi[striker_index].attributes.pace = 18;
        let intents = analyze_enemy_intent(&club, &xi, &tactics);
        let found = titles(&intents);
        assert!(
            found.contains(&"Counter-Attack Danger"),
            "badges: {intents:?}"
        );
        assert!(
            intents.iter().any(|intent| intent.note.contains("18 Pace")),
            "badges: {intents:?}"
        );
    }

    #[test]
    fn reads_exhausted_flank_and_out_of_position_cover() {
        let game = game();
        let club = game.world.club(game.world.clubs[0].id).expect("club");
        let tactics = Tactics::with_marking(
            Formation::FourFourTwo,
            Mentality::Balanced,
            PassingStyle::Mixed,
            Pressing::Normal,
            Marking::Mixed,
        );
        let team = MatchTeam::from_world(&game.world, club.id, tactics).expect("team");
        let mut xi = projected(&team);
        let slots = tactics.formation.slots();
        let left_back_index = slots
            .iter()
            .position(|slot| slot.position == Position::LeftBack)
            .expect("left back slot");
        // A central midfielder filling in at left-back is out of position.
        let midfielder = xi
            .iter()
            .find(|player| player.position == Position::CentreMidfielder)
            .cloned()
            .expect("midfielder");
        let mut cover = midfielder;
        cover.id = 999_999;
        cover.name = "Cover Man".to_string();
        cover.position = Position::CentreMidfielder;
        cover.secondary_positions.clear();
        xi[left_back_index] = cover;
        // A winger entering under 75% condition exposes the flank.
        if let Some(winger) = xi
            .iter_mut()
            .find(|player| player.position == Position::LeftWing)
        {
            winger.fitness = 61;
        }
        let intents = analyze_enemy_intent(&club, &xi, &tactics);
        let found = titles(&intents);
        assert!(found.contains(&"Exhausted Flank"), "badges: {intents:?}");
        assert!(
            found.contains(&"Out-of-Position Cover"),
            "badges: {intents:?}"
        );
        assert!(intents.iter().any(|intent| intent
            .note
            .contains("Cover Man is filling in out of position at DL")));
    }

    #[test]
    fn star_man_note_uses_supplied_goals_and_analysis_is_read_only() {
        let game = game();
        let club = game.world.club(game.world.clubs[0].id).expect("club");
        let tactics = Tactics::with_marking(
            Formation::FourFourTwo,
            Mentality::Balanced,
            PassingStyle::Mixed,
            Pressing::Normal,
            Marking::Mixed,
        );
        let team = MatchTeam::from_world(&game.world, club.id, tactics).expect("team");
        let mut xi = projected(&team);
        let star = xi.first_mut().expect("starter");
        star.name = "Alex Star".to_string();
        star.form = 18;
        star.id = 424_242;
        let goals: HashMap<PlayerId, u16> = [(424_242, 12)].into_iter().collect();
        let intents = analyze_enemy_intent_with_goals(club, &xi, &tactics, |id| {
            goals.get(&id).copied().unwrap_or(0)
        });
        assert!(
            intents.iter().any(|intent| {
                intent.title == "Star Man Alert"
                    && intent
                        .note
                        .contains("Everything flows through Alex Star (Form 18, 12 goals).")
            }),
            "badges: {intents:?}"
        );
        // The analyzer borrows everything immutably; two fresh games with the
        // same seed still advance identically after it runs.
        let mut first = game.clone();
        let mut second = game.clone();
        let _ = analyze_enemy_intent(&club, &xi, &tactics);
        let a = first.advance_day().expect("first advance");
        let b = second.advance_day().expect("second advance");
        assert_eq!(a.to, b.to);
        assert_eq!(a.stop, b.stop);
        assert_eq!(second.date, first.date);
    }
}
