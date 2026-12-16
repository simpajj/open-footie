//! Player Search filters and scouting-status classification.
//!
//! The search screen loads the full player database once in the desktop app,
//! but the same filter semantics live here so the Tauri command and core tests
//! share one source of truth.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::attributes::PositionGroup;
use crate::identity::IdentityFitTier;
use crate::interest::{contract_expiry_status, ContractExpiryFilter, TransferInterestModel};
use crate::world::{ClubId, LeagueId, NationId, Player, PlayerId};
use crate::Game;

/// Whether the player is fully known, scouted via a brief, or still a range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayerScoutStatus {
    Known,
    Scouted,
    InProgress,
    Unscouted,
}

impl PlayerScoutStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::Known => "Known",
            Self::Scouted => "Scouted",
            Self::InProgress => "InProgress",
            Self::Unscouted => "Unscouted",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Known => "known",
            Self::Scouted => "scouted",
            Self::InProgress => "in_progress",
            Self::Unscouted => "unscouted",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "known" => Some(Self::Known),
            "scouted" => Some(Self::Scouted),
            "in_progress" | "inprogress" => Some(Self::InProgress),
            "unscouted" => Some(Self::Unscouted),
            _ => None,
        }
    }

    /// Own-league and completed reports both count as fully scouted.
    pub fn is_scouted(self) -> bool {
        matches!(self, Self::Known | Self::Scouted)
    }

    pub fn is_in_progress(self) -> bool {
        self == Self::InProgress
    }
}

/// Player Search scout-status filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ScoutStatusFilter {
    #[default]
    All,
    Scouted,
    Unscouted,
}

impl ScoutStatusFilter {
    pub const ALL: [Self; 3] = [Self::All, Self::Scouted, Self::Unscouted];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Scouted => "Scouted",
            Self::Unscouted => "Unscouted",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Scouted => "scouted",
            Self::Unscouted => "unscouted",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "all" => Some(Self::All),
            "scouted" => Some(Self::Scouted),
            "unscouted" => Some(Self::Unscouted),
            _ => None,
        }
    }

    pub fn matches(self, status: PlayerScoutStatus) -> bool {
        match self {
            Self::All => true,
            Self::Scouted => status.is_scouted(),
            Self::Unscouted => !status.is_scouted(),
        }
    }
}

/// Every filter accepted by Player Search. Defaults match the full open pool;
/// the UI turns Realistic ON by default.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PlayerSearchFilter {
    pub query: String,
    pub position: Option<String>,
    pub min_age: u8,
    pub max_age: u8,
    pub max_value: Option<i64>,
    pub min_ability: u8,
    pub min_finishing: u8,
    pub min_passing: u8,
    pub min_tackling: u8,
    pub min_pace: u8,
    pub min_goalkeeping: u8,
    pub free_agents_only: bool,
    pub transfer_listed_only: bool,
    pub fits_identity_only: bool,
    pub realistic_only: bool,
    pub contract_expiry: ContractExpiryFilter,
    pub nation_id: Option<NationId>,
    pub league_id: Option<LeagueId>,
    pub scout_status: ScoutStatusFilter,
}

impl Default for PlayerSearchFilter {
    fn default() -> Self {
        Self {
            query: String::new(),
            position: None,
            min_age: 15,
            max_age: 50,
            max_value: None,
            min_ability: 0,
            min_finishing: 0,
            min_passing: 0,
            min_tackling: 0,
            min_pace: 0,
            min_goalkeeping: 0,
            free_agents_only: false,
            transfer_listed_only: false,
            fits_identity_only: false,
            realistic_only: false,
            contract_expiry: ContractExpiryFilter::Any,
            nation_id: None,
            league_id: None,
            scout_status: ScoutStatusFilter::All,
        }
    }
}

fn position_group_code(player: &Player) -> &'static str {
    match player.position.group() {
        PositionGroup::Goalkeeper => "GK",
        PositionGroup::Defence => "DEF",
        PositionGroup::Midfield => "MID",
        PositionGroup::Attack => "ATT",
    }
}

fn matches_position(position: &str, player: &Player) -> bool {
    let wanted = position.trim().to_ascii_uppercase();
    if wanted.is_empty() {
        return true;
    }
    if matches!(wanted.as_str(), "GK" | "DEF" | "MID" | "ATT") {
        return position_group_code(player).eq_ignore_ascii_case(&wanted);
    }
    player.position.code().eq_ignore_ascii_case(&wanted)
}

/// Classify a player's scouting knowledge for the purchasing user's club.
pub fn scout_status_for_player(game: &Game, player: &Player) -> PlayerScoutStatus {
    let local = player
        .club_id
        .and_then(|club_id| game.world.club(club_id))
        .is_some_and(|club| club.league_id == game.user_league_id());
    if local {
        PlayerScoutStatus::Known
    } else if game.scouted_players.contains(&player.id) {
        PlayerScoutStatus::Scouted
    } else if game.scout_assignments.contains_key(&player.id) {
        PlayerScoutStatus::InProgress
    } else {
        PlayerScoutStatus::Unscouted
    }
}

impl Game {
    /// Apply the full Player Search filter to the world and return matching
    /// player ids ordered by current ability descending, then name and id.
    pub fn search_players(&self, filter: &PlayerSearchFilter) -> Vec<PlayerId> {
        let Some(model) = TransferInterestModel::for_game(self, self.user_club_id) else {
            return Vec::new();
        };
        let identity = self.club_identity(self.user_club_id);
        let baseline = self.identity_fit_baseline();
        let league_by_club: HashMap<ClubId, LeagueId> = self
            .world
            .clubs
            .iter()
            .map(|club| (club.id, club.league_id))
            .collect();
        let club_by_id: HashMap<ClubId, &crate::Club> = self
            .world
            .clubs
            .iter()
            .map(|club| (club.id, club))
            .collect();
        let nation_by_id: HashMap<NationId, &crate::Nation> = self
            .world
            .nations
            .iter()
            .map(|nation| (nation.id, nation))
            .collect();
        let needle = filter.query.trim().to_lowercase();
        let user_league_id = self.user_league_id();
        let mut known_attributes = None;

        let mut matches: Vec<&Player> = self
            .world
            .players
            .iter()
            .filter(|player| {
                if player.age < filter.min_age || player.age > filter.max_age {
                    return false;
                }
                if let Some(max_value) = filter.max_value {
                    if crate::market::player_value(player) > max_value {
                        return false;
                    }
                }
                if player.hidden.current_ability < filter.min_ability {
                    return false;
                }
                let attrs = if game_fully_scouted(self, player, user_league_id) {
                    &player.attributes
                } else {
                    // Visible lower-bound band for unscouted attributes, matching
                    // the existing Player Search screen behaviour.
                    known_attributes = Some(self.player_knowledge_for(player).attributes_low);
                    known_attributes.as_ref().expect("just assigned")
                };
                if attrs.finishing < filter.min_finishing
                    || attrs.passing < filter.min_passing
                    || attrs.tackling < filter.min_tackling
                    || attrs.pace < filter.min_pace
                    || attrs.goalkeeping < filter.min_goalkeeping
                {
                    return false;
                }
                if filter.free_agents_only && player.club_id.is_some() {
                    return false;
                }
                if filter.transfer_listed_only && !self.transfer_list.contains(&player.id) {
                    return false;
                }
                if let Some(position) = filter.position.as_deref() {
                    if !matches_position(position, player) {
                        return false;
                    }
                }
                if let Some(nation_id) = filter.nation_id {
                    if player.nation_id != nation_id {
                        return false;
                    }
                }
                if let Some(league_id) = filter.league_id {
                    let player_league = player
                        .club_id
                        .and_then(|club_id| league_by_club.get(&club_id).copied());
                    if player_league != Some(league_id) {
                        return false;
                    }
                }
                let status = if player
                    .club_id
                    .and_then(|club_id| league_by_club.get(&club_id).copied())
                    .is_some_and(|league_id| league_id == user_league_id)
                {
                    PlayerScoutStatus::Known
                } else if self.scouted_players.contains(&player.id) {
                    PlayerScoutStatus::Scouted
                } else if self.scout_assignments.contains_key(&player.id) {
                    PlayerScoutStatus::InProgress
                } else {
                    PlayerScoutStatus::Unscouted
                };
                if !filter.scout_status.matches(status) {
                    return false;
                }
                let expiry = contract_expiry_status(player, self.date);
                if !filter.contract_expiry.matches(expiry) {
                    return false;
                }
                if filter.fits_identity_only
                    && crate::identity::evaluate_identity_fit_with_baseline(
                        player, &identity, &baseline,
                    )
                    .tier
                        == IdentityFitTier::Neutral
                {
                    return false;
                }
                let interest = model.evaluate(&self.world, player);
                if filter.realistic_only && !interest.tier.is_realistic() {
                    return false;
                }
                if !needle.is_empty() {
                    let name = player.name.to_lowercase();
                    let club_name = player
                        .club_id
                        .and_then(|club_id| club_by_id.get(&club_id).copied())
                        .map_or("free agent", |club| club.name.as_str())
                        .to_lowercase();
                    let nation = nation_by_id
                        .get(&player.nation_id)
                        .map_or("", |nation| nation.name.as_str())
                        .to_lowercase();
                    let position = player.position.code().to_lowercase();
                    if !name.contains(&needle)
                        && !club_name.contains(&needle)
                        && !nation.contains(&needle)
                        && !position.contains(&needle)
                    {
                        return false;
                    }
                }
                true
            })
            .collect();
        matches.sort_by(|first, second| {
            second
                .hidden
                .current_ability
                .cmp(&first.hidden.current_ability)
                .then_with(|| first.name.cmp(&second.name))
                .then_with(|| first.id.cmp(&second.id))
        });
        matches.into_iter().map(|player| player.id).collect()
    }
}

fn game_fully_scouted(game: &Game, player: &Player, user_league_id: LeagueId) -> bool {
    if game.scouted_players.contains(&player.id) {
        return true;
    }
    player
        .club_id
        .and_then(|club_id| game.world.club(club_id))
        .is_some_and(|club| club.league_id == user_league_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interest::{
        ContractExpiryFilter, ContractExpiryStatus, TransferInterest, TransferInterestAssessment,
    };
    use crate::NewGameConfig;

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    fn interest_of(game: &Game, player_id: PlayerId) -> TransferInterest {
        game.player_transfer_interest(player_id).tier
    }

    #[test]
    fn realistic_only_filter_keeps_keen_and_open_targets() {
        let game = game();
        let all = game.search_players(&PlayerSearchFilter::default());
        let realistic = game.search_players(&PlayerSearchFilter {
            realistic_only: true,
            ..Default::default()
        });
        assert!(!realistic.is_empty());
        assert!(realistic.len() <= all.len());
        for id in &realistic {
            assert!(
                interest_of(&game, *id).is_realistic(),
                "player {id} rated {:?}",
                game.player_transfer_interest(*id)
            );
        }
        assert!(
            all.iter().any(|id| !interest_of(&game, *id).is_realistic()),
            "full pool should include unrealistic targets"
        );
    }

    #[test]
    fn contract_expiry_filter_returns_accurate_subsets() {
        let mut game = game();
        let target_id = game
            .world
            .players
            .iter()
            .find(|player| {
                player.club_id.is_some()
                    && player
                        .club_id
                        .and_then(|id| game.world.club(id))
                        .is_some_and(|club| club.league_id != game.user_league_id())
            })
            .map(|player| player.id)
            .expect("foreign player");
        let player = game
            .world
            .players
            .iter_mut()
            .find(|p| p.id == target_id)
            .unwrap();
        player.contract_expires = game.date.add_days(90);

        let within_six = game.search_players(&PlayerSearchFilter {
            contract_expiry: ContractExpiryFilter::Within6Months,
            ..Default::default()
        });
        assert!(!within_six.is_empty());
        for id in &within_six {
            let player = game.world.player(*id).unwrap();
            let status = contract_expiry_status(player, game.date);
            assert!(matches!(
                status,
                ContractExpiryStatus::FreeAgent | ContractExpiryStatus::Within6Months
            ));
        }
        assert!(within_six.contains(&target_id));

        let within_year = game.search_players(&PlayerSearchFilter {
            contract_expiry: ContractExpiryFilter::Within1Year,
            ..Default::default()
        });
        assert!(within_year.len() >= within_six.len());
        assert!(within_year.contains(&target_id));
        for id in &within_year {
            let player = game.world.player(*id).unwrap();
            assert_ne!(
                contract_expiry_status(player, game.date),
                ContractExpiryStatus::Beyond
            );
        }
    }

    #[test]
    fn nation_and_league_filters_scope_players() {
        let game = game();
        let nation_id = game.world.nations[1].id;
        let nation_rows = game.search_players(&PlayerSearchFilter {
            nation_id: Some(nation_id),
            ..Default::default()
        });
        assert!(!nation_rows.is_empty());
        assert!(nation_rows
            .iter()
            .all(|id| game.world.player(*id).unwrap().nation_id == nation_id));

        let league = game
            .world
            .leagues
            .iter()
            .find(|league| league.nation_id == nation_id && league.tier == 2)
            .expect("tier 2 league");
        let league_rows = game.search_players(&PlayerSearchFilter {
            nation_id: Some(nation_id),
            league_id: Some(league.id),
            ..Default::default()
        });
        assert!(!league_rows.is_empty());
        assert!(league_rows.len() <= nation_rows.len());
        for id in &league_rows {
            let player = game.world.player(*id).unwrap();
            let club = player
                .club_id
                .and_then(|club_id| game.world.club(club_id))
                .expect("club player");
            assert_eq!(club.league_id, league.id);
        }
    }

    #[test]
    fn scout_status_filter_tracks_known_scouted_and_in_progress() {
        let mut game = game();
        let all = game.search_players(&PlayerSearchFilter::default());
        let foreign_target = game
            .world
            .players
            .iter()
            .find(|player| {
                player.club_id.is_some()
                    && player
                        .club_id
                        .and_then(|id| game.world.club(id))
                        .is_some_and(|club| club.league_id != game.user_league_id())
            })
            .map(|player| player.id)
            .expect("foreign player");

        let scouted = game.search_players(&PlayerSearchFilter {
            scout_status: ScoutStatusFilter::Scouted,
            ..Default::default()
        });
        assert!(!scouted.is_empty());
        assert!(scouted.len() < all.len());
        for id in &scouted {
            let player = game.world.player(*id).unwrap();
            assert!(scout_status_for_player(&game, player).is_scouted());
        }
        assert!(!scouted.contains(&foreign_target));

        let unscouted = game.search_players(&PlayerSearchFilter {
            scout_status: ScoutStatusFilter::Unscouted,
            ..Default::default()
        });
        assert!(unscouted.contains(&foreign_target));
        assert!(unscouted.iter().all(|id| !scout_status_for_player(
            &game,
            game.world.player(*id).unwrap()
        )
        .is_scouted()));

        let days = game.start_scouting(foreign_target).expect("scouting brief");
        assert_eq!(
            scout_status_for_player(&game, game.world.player(foreign_target).unwrap()),
            PlayerScoutStatus::InProgress
        );
        let while_scouting = game.search_players(&PlayerSearchFilter {
            scout_status: ScoutStatusFilter::Unscouted,
            ..Default::default()
        });
        assert!(while_scouting.contains(&foreign_target));

        game.advance_days(u32::from(days)).expect("scout completes");
        assert_eq!(
            scout_status_for_player(&game, game.world.player(foreign_target).unwrap()),
            PlayerScoutStatus::Scouted
        );
        let after = game.search_players(&PlayerSearchFilter {
            scout_status: ScoutStatusFilter::Scouted,
            ..Default::default()
        });
        assert!(after.contains(&foreign_target));
    }

    #[test]
    fn realistic_and_expiry_filters_compose_accurately() {
        let mut game = game();
        let target_id = game
            .world
            .players
            .iter()
            .filter(|player| {
                player
                    .club_id
                    .and_then(|id| game.world.club(id))
                    .is_some_and(|club| club.league_id == game.user_league_id())
                    && player.club_id != Some(game.user_club_id)
            })
            .map(|player| player.id)
            .next()
            .expect("league player");
        let player = game
            .world
            .players
            .iter_mut()
            .find(|p| p.id == target_id)
            .unwrap();
        player.contract_expires = game.date.add_days(60);
        let rows = game.search_players(&PlayerSearchFilter {
            realistic_only: true,
            contract_expiry: ContractExpiryFilter::Within6Months,
            ..Default::default()
        });
        assert!(rows.contains(&target_id));
        for id in rows {
            let player = game.world.player(id).unwrap();
            assert!(interest_of(&game, id).is_realistic());
            assert!(ContractExpiryFilter::Within6Months
                .matches(contract_expiry_status(player, game.date)));
        }
        let _ = TransferInterestAssessment::new(TransferInterest::Open, "");
    }
}
