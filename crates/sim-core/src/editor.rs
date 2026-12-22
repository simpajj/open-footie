//! In-game editor domain writes.
//!
//! The editor is deliberately still a `sim-core` concern: every operation
//! validates the same invariants the generator and world importer guarantee,
//! then mutates the plain `Game` graph. SQLite persistence and Tauri DTOs live
//! above this module.
//!
//! All writes are gated by [`Game::editor_enabled`]. A save created with the
//! editor locked has no path back to editing, even if a caller bypasses the UI.

use std::collections::HashSet;

use crate::attributes::{Attributes, MAX_ABILITY, MAX_ATTRIBUTE, MIN_ATTRIBUTE};
use crate::market::{player_value, TransferKind, TransferRecord};
use crate::operations::StaffRole;
use crate::personality::{validate_player_traits, PlayerTrait};
use crate::visual::{BadgeMotif, BadgePattern, BadgeShape, KitPattern};
use crate::{CareerError, ClubId, Color, Game, GameDate, PlayerArchetype, PlayerId, Position};

/// Full replacement for the editable player fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerEdit {
    pub player_id: PlayerId,
    pub name: String,
    pub age: u8,
    pub nation_id: u32,
    pub position: Position,
    pub squad_number: Option<u8>,
    pub wage: u32,
    pub contract_expires: GameDate,
    pub morale: u8,
    pub form: u8,
    pub fitness: u8,
    pub attributes: Attributes,
    pub current_ability: u8,
    pub potential: u8,
    pub consistency: u8,
    pub injury_proneness: u8,
    pub archetype: PlayerArchetype,
    /// Visible personality traits; full replacement, capped at two.
    pub traits: Vec<PlayerTrait>,
}

/// A force-transfer request. `to_club_id: None` releases the player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForceTransfer {
    pub player_id: PlayerId,
    pub to_club_id: Option<ClubId>,
    pub fee: i64,
    pub wage: Option<u32>,
    pub contract_expires: Option<GameDate>,
    pub squad_number: Option<u8>,
}

/// One-click bulk editor action for a squad list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulkSquadAction {
    RestoreStamina,
    MaxMorale,
    HealInjuries,
}

/// Which part of the user's club a bulk editor action should touch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulkSquadScope {
    FirstTeam,
    Academy,
}

/// Editable club identity, finances, stadium, and colours.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClubEdit {
    pub club_id: ClubId,
    pub name: String,
    pub short_name: String,
    pub reputation: u8,
    pub balance: i64,
    pub wage_budget: u32,
    pub stadium_name: String,
    pub stadium_capacity: u32,
    pub primary_color: Color,
    pub secondary_color: Color,
    pub badge_shape: BadgeShape,
    pub badge_pattern: BadgePattern,
    pub badge_motif: BadgeMotif,
    pub home_kit_pattern: KitPattern,
    pub away_primary_color: Color,
    pub away_secondary_color: Color,
    pub away_kit_pattern: KitPattern,
    pub badge_established: Option<u16>,
    pub badge_text: Option<String>,
}

/// Editable facility levels and stadium capacity. Active construction is
/// intentionally not edited; the editor changes the current baseline, not a
/// project's completion date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FacilityEdit {
    pub club_id: ClubId,
    pub training_level: u8,
    pub youth_level: u8,
    pub scouting_level: u8,
    pub stadium_capacity: u32,
}

/// Full replacement for editable staff fields, including the employing club.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaffEdit {
    pub staff_id: u32,
    pub name: String,
    pub age: u8,
    pub nationality_id: u32,
    pub role: StaffRole,
    pub rating: u8,
    pub wage_weekly: u32,
    pub contract_expiry: GameDate,
    pub club_id: Option<ClubId>,
}

/// Lightweight league identity edit. The schema has no prize-money column, so
/// only persisted fields are exposed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeagueEdit {
    pub league_id: u32,
    pub name: String,
    pub reputation: u8,
}

impl Game {
    /// Reject every editor write when the save was created in ironman mode.
    pub fn require_editor(&self) -> Result<(), CareerError> {
        if self.editor_enabled {
            Ok(())
        } else {
            Err(CareerError::InvalidState(
                "the in-game editor is locked for this save".to_string(),
            ))
        }
    }

    /// Apply a full player edit after validating every range and reference.
    pub fn edit_player(&mut self, edit: PlayerEdit) -> Result<(), CareerError> {
        self.require_editor()?;

        let name = edit.name.trim();
        if name.is_empty() {
            return Err(CareerError::InvalidState(
                "a player name cannot be empty".to_string(),
            ));
        }
        if !(14..=50).contains(&edit.age) {
            return Err(CareerError::InvalidState(format!(
                "age {} is outside 14..=50",
                edit.age
            )));
        }
        if !(1..=20).contains(&edit.morale) || !(1..=20).contains(&edit.form) {
            return Err(CareerError::InvalidState(
                "morale and form must be 1-20".to_string(),
            ));
        }
        if edit.fitness > 100 {
            return Err(CareerError::InvalidState(
                "fitness must be 0-100".to_string(),
            ));
        }
        if edit.wage == 0 {
            return Err(CareerError::InvalidState(
                "a player must have a wage above zero".to_string(),
            ));
        }
        if let Some((name, value)) = edit.attributes.first_invalid() {
            return Err(CareerError::InvalidState(format!(
                "{name} {value} is outside {MIN_ATTRIBUTE}..={MAX_ATTRIBUTE}"
            )));
        }
        if !(1..=MAX_ABILITY).contains(&edit.current_ability) {
            return Err(CareerError::InvalidState(format!(
                "current ability {} is outside 1..={MAX_ABILITY}",
                edit.current_ability
            )));
        }
        if !(1..=MAX_ABILITY).contains(&edit.potential) {
            return Err(CareerError::InvalidState(format!(
                "potential {} is outside 1..={MAX_ABILITY}",
                edit.potential
            )));
        }
        if edit.potential < edit.current_ability {
            return Err(CareerError::InvalidState(
                "potential cannot be below current ability".to_string(),
            ));
        }
        if !(1..=MAX_ATTRIBUTE).contains(&edit.consistency)
            || !(1..=MAX_ATTRIBUTE).contains(&edit.injury_proneness)
        {
            return Err(CareerError::InvalidState(
                "consistency and injury proneness must be 1-20".to_string(),
            ));
        }
        if self.world.nation(edit.nation_id).is_none() {
            return Err(CareerError::InvalidState(format!(
                "nation {} does not exist",
                edit.nation_id
            )));
        }
        validate_player_traits(&edit.traits)
            .map_err(|message| CareerError::InvalidState(format!("player traits: {message}")))?;

        let index = self
            .world
            .players
            .iter()
            .position(|player| player.id == edit.player_id)
            .ok_or_else(|| {
                CareerError::InvalidState(format!("player {} does not exist", edit.player_id))
            })?;
        let club_id = self.world.players[index].club_id;
        if let (Some(club_id), Some(_)) = (club_id, Some(self.world.players[index].position)) {
            if self.world.players[index].position == Position::Goalkeeper
                && edit.position != Position::Goalkeeper
                && self
                    .world
                    .players_of_club(club_id)
                    .filter(|candidate| {
                        candidate.id != edit.player_id && candidate.position == Position::Goalkeeper
                    })
                    .count()
                    == 0
            {
                return Err(CareerError::InvalidState(
                    "a club must keep at least one goalkeeper".to_string(),
                ));
            }
        }

        if let Some(number) = edit.squad_number {
            if !(1..=99).contains(&number) {
                return Err(CareerError::InvalidState(
                    "squad number must be 1-99".to_string(),
                ));
            }
            if self.world.players.iter().any(|candidate| {
                candidate.id != edit.player_id
                    && candidate.club_id == club_id
                    && candidate.squad_number == Some(number)
            }) {
                return Err(CareerError::InvalidState(format!(
                    "squad number {number} is already used at this club"
                )));
            }
        }

        let player = &mut self.world.players[index];
        player.name = name.to_string();
        player.age = edit.age;
        player.nation_id = edit.nation_id;
        player.position = edit.position;
        player.squad_number = edit.squad_number;
        player.wage = edit.wage;
        player.contract_expires = edit.contract_expires;
        player.morale = edit.morale;
        player.form = edit.form;
        player.fitness = edit.fitness;
        player.attributes = edit.attributes;
        player.hidden.current_ability = edit.current_ability;
        player.hidden.potential = edit.potential;
        player.hidden.consistency = edit.consistency;
        player.hidden.injury_proneness = edit.injury_proneness;
        player.archetype = edit.archetype;
        player.traits = edit.traits;
        Ok(())
    }

    /// Apply one bulk editor action to every player in the requested squad.
    /// Returns the number of players whose state actually changed.
    pub fn bulk_edit_squad(
        &mut self,
        action: BulkSquadAction,
        scope: BulkSquadScope,
    ) -> Result<u32, CareerError> {
        self.require_editor()?;
        let user_club_id = self.user_club_id;
        let tier = match scope {
            BulkSquadScope::FirstTeam => crate::operations::SquadTier::Senior,
            BulkSquadScope::Academy => crate::operations::SquadTier::Academy,
        };
        let target_ids: Vec<PlayerId> = self
            .world
            .players
            .iter()
            .filter(|player| player.club_id == Some(user_club_id) && player.squad_tier == tier)
            .map(|player| player.id)
            .collect();
        let mut affected = 0u32;
        for player_id in target_ids {
            match action {
                BulkSquadAction::RestoreStamina => {
                    if let Some(player) = self.world.players.iter_mut().find(|p| p.id == player_id)
                    {
                        if player.fitness < 100 {
                            player.fitness = 100;
                            affected = affected.saturating_add(1);
                        }
                    }
                }
                BulkSquadAction::MaxMorale => {
                    if let Some(player) = self.world.players.iter_mut().find(|p| p.id == player_id)
                    {
                        if player.morale < 20 {
                            player.morale = 20;
                            affected = affected.saturating_add(1);
                        }
                    }
                }
                BulkSquadAction::HealInjuries => {
                    if self.injuries.remove(&player_id).is_some() {
                        affected = affected.saturating_add(1);
                    }
                }
            }
        }
        Ok(affected)
    }

    /// Rescale every player at `club_id` so their visible attributes describe
    /// their stored current ability again. This is the manual form of the
    /// save-load drift repair, exposed to the in-game editor so a manager can
    /// clean up a roster after hand-editing ability values. Returns the number
    /// of players whose attributes actually moved.
    pub fn sync_club_attributes_to_ca(&mut self, club_id: ClubId) -> Result<u32, CareerError> {
        self.require_editor()?;
        if self.world.club(club_id).is_none() {
            return Err(CareerError::UnknownClub { club_id });
        }
        let mut changed = 0u32;
        for player in self
            .world
            .players
            .iter_mut()
            .filter(|player| player.club_id == Some(club_id))
        {
            let target = player.hidden.current_ability;
            if crate::implied_ca_from_attributes(player) == target {
                continue;
            }
            crate::scale_attributes_to_ca(player, target);
            changed = changed.saturating_add(1);
        }
        Ok(changed)
    }

    /// Remove an injury record. Idempotent: a fit player stays fit.
    pub fn heal_player_injury(&mut self, player_id: PlayerId) -> Result<bool, CareerError> {
        self.require_editor()?;
        self.player_mut(player_id)?;
        Ok(self.injuries.remove(&player_id).is_some())
    }

    /// Restore condition to 100%.
    pub fn restore_player_fitness(&mut self, player_id: PlayerId) -> Result<(), CareerError> {
        self.require_editor()?;
        self.player_mut(player_id)?.fitness = 100;
        Ok(())
    }

    /// Set morale on the 1-20 CM scale.
    pub fn set_player_morale(
        &mut self,
        player_id: PlayerId,
        morale: u8,
    ) -> Result<(), CareerError> {
        self.require_editor()?;
        if !(1..=20).contains(&morale) {
            return Err(CareerError::InvalidState("morale must be 1-20".to_string()));
        }
        self.player_mut(player_id)?.morale = morale;
        Ok(())
    }

    /// Move a player instantly, bypassing the transfer window but not the
    /// domain invariants. The source club must retain a fieldable eleven.
    pub fn force_transfer(&mut self, request: ForceTransfer) -> Result<(), CareerError> {
        self.require_editor()?;
        if request.fee < 0 {
            return Err(CareerError::InvalidState(
                "a transfer fee cannot be negative".to_string(),
            ));
        }
        if let Some(wage) = request.wage {
            if wage == 0 {
                return Err(CareerError::InvalidState(
                    "a wage must be above zero".to_string(),
                ));
            }
        }
        if let Some(number) = request.squad_number {
            if !(1..=99).contains(&number) {
                return Err(CareerError::InvalidState(
                    "squad number must be 1-99".to_string(),
                ));
            }
        }

        let index = self
            .world
            .players
            .iter()
            .position(|player| player.id == request.player_id)
            .ok_or_else(|| {
                CareerError::InvalidState(format!("player {} does not exist", request.player_id))
            })?;
        let player = self.world.players[index].clone();
        let from_club_id = player.club_id;
        if from_club_id == request.to_club_id {
            return Err(CareerError::InvalidState(
                "a player cannot transfer to his own club".to_string(),
            ));
        }
        if request.to_club_id.is_none() && request.fee > 0 {
            return Err(CareerError::InvalidState(
                "releasing a player to free agency cannot involve a fee".to_string(),
            ));
        }
        if from_club_id.is_none() && request.fee > 0 {
            return Err(CareerError::InvalidState(
                "a free agent cannot command a transfer fee".to_string(),
            ));
        }

        if let Some(from_club_id) = from_club_id {
            let squad_size = self.world.players_of_club(from_club_id).count();
            if squad_size <= 11 {
                return Err(CareerError::InvalidState(format!(
                    "club {from_club_id} would be left with fewer than 11 players"
                )));
            }
            if player.position == Position::Goalkeeper
                && self
                    .world
                    .players_of_club(from_club_id)
                    .filter(|candidate| {
                        candidate.id != player.id && candidate.position == Position::Goalkeeper
                    })
                    .count()
                    == 0
            {
                return Err(CareerError::InvalidState(format!(
                    "club {from_club_id} would be left without a goalkeeper"
                )));
            }
        }

        let to_club = match request.to_club_id {
            Some(club_id) => {
                let club = self
                    .world
                    .club(club_id)
                    .ok_or(CareerError::UnknownClub { club_id })?;
                Some((club.id, club.name.clone(), club.balance))
            }
            None => None,
        };
        if request.fee > 0 {
            if let Some((_, club_name, balance)) = &to_club {
                if *balance < request.fee {
                    return Err(CareerError::InvalidState(format!(
                        "{} cannot afford the {fee} fee",
                        club_name,
                        fee = request.fee
                    )));
                }
            }
        }

        let squad_number = request
            .to_club_id
            .map(|club_id| {
                request.squad_number.or_else(|| {
                    (1..=99u8).find(|number| {
                        !self.world.players.iter().any(|candidate| {
                            candidate.id != request.player_id
                                && candidate.club_id == Some(club_id)
                                && candidate.squad_number == Some(*number)
                        })
                    })
                })
            })
            .flatten();

        if let (Some(club_id), Some(number)) = (request.to_club_id, squad_number) {
            if self.world.players.iter().any(|candidate| {
                candidate.id != request.player_id
                    && candidate.club_id == Some(club_id)
                    && candidate.squad_number == Some(number)
            }) {
                return Err(CareerError::InvalidState(format!(
                    "squad number {number} is already used at the destination club"
                )));
            }
        }

        let value = player_value(&player);
        let was_listed = self.transfer_list.contains(&request.player_id);
        let from_tier = from_club_id
            .and_then(|club_id| self.world.club(club_id))
            .and_then(|club| self.world.league(club.league_id))
            .map(|league| league.tier);
        let to_tier = request
            .to_club_id
            .and_then(|club_id| self.world.club(club_id))
            .and_then(|club| self.world.league(club.league_id))
            .map_or(0, |league| league.tier);

        if let Some(club_id) = from_club_id {
            if let Some(club) = self.world.clubs.iter_mut().find(|club| club.id == club_id) {
                club.balance = club.balance.saturating_add(request.fee);
            }
        }
        if let Some(club_id) = request.to_club_id {
            if let Some(club) = self.world.clubs.iter_mut().find(|club| club.id == club_id) {
                club.balance = club.balance.saturating_sub(request.fee);
            }
        }

        let player = &mut self.world.players[index];
        player.club_id = request.to_club_id;
        player.squad_number = squad_number;
        if let Some(wage) = request.wage {
            player.wage = wage;
        }
        if let Some(expires) = request.contract_expires {
            player.contract_expires = expires;
        }

        if from_club_id == Some(self.user_club_id) {
            self.user_lineup.retain(|id| *id != request.player_id);
            if self.user_lineup.len() != 11 {
                self.user_lineup.clear();
            }
        }

        if let Some(injury) = self.injuries.get_mut(&request.player_id) {
            match request.to_club_id {
                Some(club_id) => injury.club_id = club_id,
                None => {
                    self.injuries.remove(&request.player_id);
                }
            }
        }

        self.transfer_list.remove(&request.player_id);
        player.reject_all_offers = false;
        if was_listed {
            self.season_listed_moved.insert(request.player_id);
        }
        self.transfer_offers
            .retain(|offer| offer.player_id != request.player_id);
        self.transfer_negotiations
            .retain(|negotiation| negotiation.player_id != request.player_id);

        if let Some((to_club_id, to_club_name, _)) = &to_club {
            let record = TransferRecord {
                player_id: player.id,
                player_name: player.name.clone(),
                age: player.age,
                position: player.position,
                current_ability: player.hidden.current_ability,
                season_start_year: self.season_start_year,
                date: self.date,
                from_club_id,
                from_club_name: from_club_id
                    .and_then(|id| self.world.club(id))
                    .map_or_else(|| "Free agent".to_string(), |club| club.name.clone()),
                from_tier,
                to_club_id: *to_club_id,
                to_club_name: to_club_name.clone(),
                to_tier,
                fee: request.fee,
                value,
                kind: if from_club_id.is_none() || request.fee == 0 {
                    TransferKind::Free
                } else {
                    TransferKind::Paid
                },
                was_listed,
            };
            self.transfer_history.push(record.clone());
            self.record_transfer_club_records(&record);
        }
        if let Some((to_club_id, _, _)) = &to_club {
            self.record_player_transfer_stint(request.player_id, *to_club_id, request.fee);
        }
        crate::personality::ensure_world_club_captains(&mut self.world);
        self.prune_mentor_assignments();
        Ok(())
    }

    /// Update a club and keep its league-table identity in sync.
    pub fn edit_club(&mut self, edit: ClubEdit) -> Result<(), CareerError> {
        self.require_editor()?;
        let name = edit.name.trim();
        let short_name = edit.short_name.trim();
        let stadium_name = edit.stadium_name.trim();
        if name.is_empty() || short_name.is_empty() {
            return Err(CareerError::InvalidState(
                "club name and short name cannot be empty".to_string(),
            ));
        }
        if !(1..=20).contains(&edit.reputation) {
            return Err(CareerError::InvalidState(
                "club reputation must be 1-20".to_string(),
            ));
        }
        if edit.balance < 0 {
            return Err(CareerError::InvalidState(
                "club balance cannot be negative in the persisted schema".to_string(),
            ));
        }
        if edit.wage_budget == 0 {
            return Err(CareerError::InvalidState(
                "a club must have a wage budget above zero".to_string(),
            ));
        }
        if stadium_name.is_empty() || edit.stadium_capacity == 0 {
            return Err(CareerError::InvalidState(
                "a stadium needs a name and capacity above zero".to_string(),
            ));
        }
        if let Some(year) = edit.badge_established {
            if !(1800..=2100).contains(&year) {
                return Err(CareerError::InvalidState(
                    "badge established year must be between 1800 and 2100".to_string(),
                ));
            }
        }
        let badge_text = edit
            .badge_text
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_string);
        if let Some(text) = &badge_text {
            if text.chars().count() > 20 {
                return Err(CareerError::InvalidState(
                    "badge text must be 20 characters or fewer".to_string(),
                ));
            }
        }

        let club = self
            .world
            .clubs
            .iter_mut()
            .find(|club| club.id == edit.club_id)
            .ok_or(CareerError::UnknownClub {
                club_id: edit.club_id,
            })?;
        club.name = name.to_string();
        club.short_name = short_name.to_string();
        club.reputation = edit.reputation;
        club.balance = edit.balance;
        club.wage_budget = edit.wage_budget;
        club.stadium.name = stadium_name.to_string();
        club.stadium.capacity = edit.stadium_capacity;
        club.colors.primary = edit.primary_color;
        club.colors.secondary = edit.secondary_color;
        club.badge_shape = edit.badge_shape;
        club.badge_pattern = edit.badge_pattern;
        club.badge_motif = edit.badge_motif;
        club.home_kit_pattern = edit.home_kit_pattern;
        club.away_primary_color = edit.away_primary_color;
        club.away_secondary_color = edit.away_secondary_color;
        club.away_kit_pattern = edit.away_kit_pattern;
        club.badge_established = edit.badge_established;
        club.badge_text = badge_text;

        for table in self.tables.values_mut() {
            for row in &mut table.rows {
                if row.club_id == edit.club_id {
                    row.club_name = name.to_string();
                    row.short_name = short_name.to_string();
                }
            }
        }
        Ok(())
    }

    /// Edit every facility baseline for a club: training, youth, scouting
    /// network, and stadium capacity.
    pub fn edit_facilities(&mut self, edit: FacilityEdit) -> Result<(), CareerError> {
        self.require_editor()?;
        let max = crate::operations::MAX_FACILITY_LEVEL;
        if !(1..=max).contains(&edit.training_level) || !(1..=max).contains(&edit.youth_level) {
            return Err(CareerError::InvalidState(format!(
                "facility levels must be 1-{max}"
            )));
        }
        let max_scouting = crate::operations::MAX_SCOUTING_LEVEL;
        if !(1..=max_scouting).contains(&edit.scouting_level) {
            return Err(CareerError::InvalidState(format!(
                "scouting network level must be 1-{max_scouting}"
            )));
        }
        let max_stadium = crate::operations::MAX_STADIUM_CAPACITY;
        if edit.stadium_capacity == 0 || edit.stadium_capacity > max_stadium {
            return Err(CareerError::InvalidState(format!(
                "stadium capacity must be 1-{max_stadium}"
            )));
        }
        if self.world.club(edit.club_id).is_none() {
            return Err(CareerError::UnknownClub {
                club_id: edit.club_id,
            });
        }
        if let Some(club) = self
            .world
            .clubs
            .iter_mut()
            .find(|club| club.id == edit.club_id)
        {
            club.stadium.capacity = edit.stadium_capacity;
        }
        let facilities = self
            .world
            .facilities
            .iter_mut()
            .find(|facilities| facilities.club_id == edit.club_id);
        match facilities {
            Some(facilities) => {
                facilities.training_level = edit.training_level;
                facilities.youth_level = edit.youth_level;
                facilities.scouting_level = edit.scouting_level;
            }
            None => {
                let reputation = self
                    .world
                    .club(edit.club_id)
                    .map_or(10, |club| club.reputation);
                let mut facilities =
                    crate::operations::default_club_facilities(edit.club_id, reputation);
                facilities.training_level = edit.training_level;
                facilities.youth_level = edit.youth_level;
                facilities.scouting_level = edit.scouting_level;
                self.world.facilities.push(facilities);
                self.world.facilities.sort_by_key(|entry| entry.club_id);
            }
        }
        Ok(())
    }

    /// Edit a staff member. Moving a member to a club replaces the current
    /// holder of that role so the one-per-role invariant always holds.
    pub fn edit_staff(&mut self, edit: StaffEdit) -> Result<(), CareerError> {
        self.require_editor()?;
        let name = edit.name.trim();
        if name.is_empty() {
            return Err(CareerError::InvalidState(
                "staff name cannot be empty".to_string(),
            ));
        }
        if !(18..=70).contains(&edit.age) {
            return Err(CareerError::InvalidState(
                "staff age must be 18-70".to_string(),
            ));
        }
        if !(1..=20).contains(&edit.rating) {
            return Err(CareerError::InvalidState(
                "staff rating must be 1-20".to_string(),
            ));
        }
        if edit.wage_weekly == 0 {
            return Err(CareerError::InvalidState(
                "staff wage must be above zero".to_string(),
            ));
        }
        if self.world.nation(edit.nationality_id).is_none() {
            return Err(CareerError::InvalidState(format!(
                "nation {} does not exist",
                edit.nationality_id
            )));
        }
        if let Some(club_id) = edit.club_id {
            if self.world.club(club_id).is_none() {
                return Err(CareerError::UnknownClub { club_id });
            }
            for member in &mut self.world.staff {
                if member.id != edit.staff_id
                    && member.club_id == Some(club_id)
                    && member.role == edit.role
                {
                    member.club_id = None;
                }
            }
        }
        let member = self
            .world
            .staff
            .iter_mut()
            .find(|member| member.id == edit.staff_id)
            .ok_or_else(|| {
                CareerError::InvalidState(format!("staff member {} does not exist", edit.staff_id))
            })?;
        member.name = name.to_string();
        member.age = edit.age;
        member.nationality_id = edit.nationality_id;
        let was_scout = member.role == StaffRole::Scout;
        member.role = edit.role;
        member.rating = edit.rating;
        member.wage_weekly = edit.wage_weekly;
        member.contract_expiry = edit.contract_expiry;
        member.club_id = edit.club_id;
        if edit.role == StaffRole::Scout {
            if !was_scout {
                member.judging_ability = edit.rating;
                member.judging_potential = edit.rating;
            }
            if member.region_specialty.is_none() {
                member.region_specialty = Some(edit.nationality_id);
            }
        } else {
            member.region_specialty = None;
        }
        Ok(())
    }

    /// Update league identity and the current table header.
    pub fn edit_league(&mut self, edit: LeagueEdit) -> Result<(), CareerError> {
        self.require_editor()?;
        let name = edit.name.trim();
        if name.is_empty() {
            return Err(CareerError::InvalidState(
                "a league name cannot be empty".to_string(),
            ));
        }
        if !(1..=20).contains(&edit.reputation) {
            return Err(CareerError::InvalidState(
                "league reputation must be 1-20".to_string(),
            ));
        }
        let league = self
            .world
            .leagues
            .iter_mut()
            .find(|league| league.id == edit.league_id)
            .ok_or(CareerError::UnknownLeague {
                league_id: edit.league_id,
            })?;
        league.name = name.to_string();
        league.reputation = edit.reputation;
        if let Some(table) = self.tables.get_mut(&edit.league_id) {
            table.league_name = name.to_string();
        }
        Ok(())
    }

    fn player_mut(&mut self, player_id: PlayerId) -> Result<&mut crate::Player, CareerError> {
        self.world
            .players
            .iter_mut()
            .find(|player| player.id == player_id)
            .ok_or_else(|| CareerError::InvalidState(format!("player {player_id} does not exist")))
    }
}

/// Validate a squad number against a club's existing register.
pub fn available_squad_numbers(game: &Game, club_id: ClubId) -> HashSet<u8> {
    let used: HashSet<u8> = game
        .world
        .players_of_club(club_id)
        .filter_map(|player| player.squad_number)
        .collect();
    (1..=99u8).filter(|number| !used.contains(number)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{NewGameConfig, WorldGenConfig};

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    #[test]
    fn locked_saves_reject_every_editor_write() {
        let mut game = Game::new(NewGameConfig {
            editor_enabled: false,
            ..NewGameConfig::default()
        })
        .expect("locked game");
        let player = game
            .world
            .players_of_club(game.user_club_id)
            .next()
            .expect("squad player")
            .clone();

        let error = game
            .restore_player_fitness(player.id)
            .expect_err("locked editor must fail");
        assert!(error.to_string().contains("locked"));

        let error = game
            .force_transfer(ForceTransfer {
                player_id: player.id,
                to_club_id: Some(2),
                fee: 0,
                wage: None,
                contract_expires: None,
                squad_number: None,
            })
            .expect_err("locked transfer must fail");
        assert!(error.to_string().contains("locked"));
    }

    #[test]
    fn syncing_club_attributes_respects_the_ironman_lock() {
        let mut game = Game::new(NewGameConfig {
            editor_enabled: false,
            ..NewGameConfig::default()
        })
        .expect("locked game");
        let club_id = game.user_club_id;
        let error = game
            .sync_club_attributes_to_ca(club_id)
            .expect_err("locked sync must fail");
        assert!(error.to_string().contains("locked"));
    }

    #[test]
    fn syncing_club_attributes_rebuilds_drifted_players() {
        let mut game = game();
        let club_id = game.user_club_id;
        let player_id = game
            .world
            .players_of_club(club_id)
            .find(|player| player.position == Position::Striker)
            .expect("a striker")
            .id;
        {
            let player = game
                .world
                .players
                .iter_mut()
                .find(|player| player.id == player_id)
                .expect("player");
            player.attributes = Attributes {
                finishing: 13,
                passing: 13,
                dribbling: 13,
                tackling: 13,
                marking: 13,
                crossing: 13,
                goalkeeping: 4,
                decisions: 13,
                vision: 13,
                composure: 13,
                work_rate: 13,
                leadership: 13,
                pace: 13,
                stamina: 13,
                strength: 13,
            };
            player.hidden.current_ability = 190;
            player.hidden.potential = 190;
        }

        let affected = game
            .sync_club_attributes_to_ca(club_id)
            .expect("sync is allowed");
        assert_eq!(affected, 1);
        let player = game.world.player(player_id).expect("player");
        assert_eq!(crate::implied_ca_from_attributes(player), 190);
        assert_eq!(player.attributes.goalkeeping, 4);
        assert!((17..=20).contains(&player.attributes.finishing));
        // A second sync is a no-op; the club is already consistent.
        assert_eq!(game.sync_club_attributes_to_ca(club_id).expect("sync"), 0);
        game.validate().expect("valid after sync");
    }

    #[test]
    fn editing_a_player_validates_bounds_and_duplicate_numbers() {
        let mut game = game();
        let squad: Vec<_> = game
            .world
            .players_of_club(game.user_club_id)
            .cloned()
            .collect();
        let player = &squad[0];
        let edit = PlayerEdit {
            player_id: player.id,
            name: "Edited Player".to_string(),
            age: 24,
            nation_id: player.nation_id,
            position: Position::Striker,
            squad_number: player.squad_number,
            wage: player.wage,
            contract_expires: player.contract_expires,
            morale: 20,
            form: 20,
            fitness: 100,
            attributes: Attributes {
                finishing: 20,
                passing: 20,
                dribbling: 20,
                tackling: 1,
                marking: 1,
                crossing: 20,
                goalkeeping: 1,
                decisions: 20,
                vision: 20,
                composure: 20,
                work_rate: 20,
                leadership: 20,
                pace: 20,
                stamina: 20,
                strength: 20,
            },
            current_ability: 200,
            potential: 200,
            consistency: 20,
            injury_proneness: 1,
            archetype: PlayerArchetype::Star,
            traits: vec![PlayerTrait::ModelPro, PlayerTrait::BigGamePlayer],
        };
        game.edit_player(edit.clone()).expect("valid edit");
        let edited = game.world.player(player.id).expect("edited player");
        assert_eq!(edited.name, "Edited Player");
        assert_eq!(edited.attributes.finishing, 20);
        assert_eq!(edited.hidden.current_ability, 200);
        assert_eq!(edited.fitness, 100);
        assert_eq!(
            edited.traits,
            vec![PlayerTrait::ModelPro, PlayerTrait::BigGamePlayer]
        );

        let duplicate = PlayerEdit {
            squad_number: squad[1].squad_number,
            ..edit.clone()
        };
        assert!(game.edit_player(duplicate).is_err());
        let contradictory = PlayerEdit {
            traits: vec![PlayerTrait::ModelPro, PlayerTrait::Mercenary],
            ..edit.clone()
        };
        assert!(game.edit_player(contradictory).is_err());
        let too_many = PlayerEdit {
            traits: vec![
                PlayerTrait::BigGamePlayer,
                PlayerTrait::SuperSub,
                PlayerTrait::HotHead,
            ],
            ..edit
        };
        assert!(game.edit_player(too_many).is_err());
        assert_eq!(
            game.world.player(player.id).expect("player").traits,
            vec![PlayerTrait::ModelPro, PlayerTrait::BigGamePlayer]
        );
    }

    #[test]
    fn force_transfer_clears_the_old_xi_and_keeps_squads_fieldable() {
        let mut game = game();
        let starting_xi = game.user_starting_xi();
        let player = game
            .world
            .player(starting_xi[0])
            .expect("squad player")
            .clone();
        game.user_lineup = starting_xi;
        let target_club = game
            .world
            .clubs
            .iter()
            .find(|club| club.id != game.user_club_id && club.league_id == game.user_league_id())
            .expect("target club")
            .id;
        assert!(game.user_starting_xi().contains(&player.id));

        game.force_transfer(ForceTransfer {
            player_id: player.id,
            to_club_id: Some(target_club),
            fee: 0,
            wage: Some(2_000),
            contract_expires: Some(GameDate::new(2029, 6, 30).expect("date")),
            squad_number: None,
        })
        .expect("force transfer");

        let moved = game.world.player(player.id).expect("player still exists");
        assert_eq!(moved.club_id, Some(target_club));
        assert_eq!(moved.wage, 2_000);
        assert!(!game.user_lineup.contains(&player.id));
        assert!(game.user_starting_xi().len() == 11);
        assert!(game
            .world
            .players_of_club(target_club)
            .any(|p| p.id == player.id));
        assert!(game.world.validate().is_ok());

        game.force_transfer(ForceTransfer {
            player_id: player.id,
            to_club_id: None,
            fee: 0,
            wage: None,
            contract_expires: None,
            squad_number: None,
        })
        .expect("release to free agents");
        assert!(game
            .world
            .player(player.id)
            .expect("player")
            .club_id
            .is_none());
    }

    #[test]
    fn club_and_league_edits_update_identity_and_validate_ranges() {
        let mut game = game();
        let club = game.world.club(game.user_club_id).expect("club").clone();
        game.edit_club(ClubEdit {
            club_id: club.id,
            name: "Renamed United".to_string(),
            short_name: "REN".to_string(),
            reputation: 20,
            balance: 42_000_000,
            wage_budget: 500_000,
            stadium_name: "The New Ground".to_string(),
            stadium_capacity: 60_000,
            primary_color: Color::rgb(1, 2, 3),
            secondary_color: Color::from_hex("#FFFFFF").expect("white"),
            badge_shape: BadgeShape::Roundel,
            badge_pattern: BadgePattern::Chevron,
            badge_motif: BadgeMotif::Star,
            home_kit_pattern: KitPattern::Hoops,
            away_primary_color: Color::rgb(250, 204, 21),
            away_secondary_color: Color::rgb(17, 24, 39),
            away_kit_pattern: KitPattern::ContrastSleeves,
            badge_established: Some(1898),
            badge_text: Some("UNITED".to_string()),
        })
        .expect("club edit");
        assert_eq!(game.user_club().name, "Renamed United");
        assert_eq!(game.user_club().badge_shape, BadgeShape::Roundel);
        assert_eq!(
            game.user_club().away_primary_color,
            Color::rgb(250, 204, 21)
        );
        let row = game
            .user_table()
            .rows
            .iter()
            .find(|row| row.club_id == club.id)
            .expect("club table row");
        assert_eq!(row.club_name, "Renamed United");

        let league_id = game.user_league_id();
        game.edit_league(LeagueEdit {
            league_id,
            name: "Premier Elite".to_string(),
            reputation: 20,
        })
        .expect("league edit");
        assert_eq!(
            game.world.league(league_id).expect("league").name,
            "Premier Elite"
        );
        assert_eq!(
            game.league_table(league_id).expect("table").league_name,
            "Premier Elite"
        );

        let invalid = ClubEdit {
            club_id: club.id,
            balance: -1,
            ..ClubEdit {
                club_id: club.id,
                name: club.name.clone(),
                short_name: club.short_name.clone(),
                reputation: 10,
                balance: 0,
                wage_budget: 1,
                stadium_name: club.stadium.name.clone(),
                stadium_capacity: club.stadium.capacity,
                primary_color: club.colors.primary,
                secondary_color: club.colors.secondary,
                badge_shape: club.badge_shape,
                badge_pattern: club.badge_pattern,
                badge_motif: club.badge_motif,
                home_kit_pattern: club.home_kit_pattern,
                away_primary_color: club.away_primary_color,
                away_secondary_color: club.away_secondary_color,
                away_kit_pattern: club.away_kit_pattern,
                badge_established: club.badge_established,
                badge_text: club.badge_text.clone(),
            }
        };
        assert!(game.edit_club(invalid).is_err());
    }

    #[test]
    fn facility_edit_updates_all_four_tracks_and_validates_ranges() {
        let mut game = game();
        let club_id = game.user_club_id;
        game.edit_facilities(FacilityEdit {
            club_id,
            training_level: 8,
            youth_level: 7,
            scouting_level: 4,
            stadium_capacity: 42_500,
        })
        .expect("facility edit");
        let facilities = game.club_facilities(club_id);
        assert_eq!(facilities.training_level, 8);
        assert_eq!(facilities.youth_level, 7);
        assert_eq!(facilities.scouting_level, 4);
        assert_eq!(
            game.world.club(club_id).expect("club").stadium.capacity,
            42_500
        );

        for invalid in [
            FacilityEdit {
                club_id,
                training_level: 0,
                youth_level: 7,
                scouting_level: 4,
                stadium_capacity: 42_500,
            },
            FacilityEdit {
                club_id,
                training_level: 8,
                youth_level: 7,
                scouting_level: 6,
                stadium_capacity: 42_500,
            },
            FacilityEdit {
                club_id,
                training_level: 8,
                youth_level: 7,
                scouting_level: 4,
                stadium_capacity: 0,
            },
        ] {
            assert!(game.edit_facilities(invalid).is_err());
        }
    }

    #[test]
    fn world_seeded_constructor_starts_from_the_pack_club() {
        let world = crate::generate_world(&WorldGenConfig::default());
        let club_id = world.clubs[4].id;
        let game = Game::from_world(world.clone(), "Pack Manager", club_id, true).expect("game");
        assert_eq!(game.user_club_id, club_id);
        assert_eq!(game.world.season_start_year, world.season_start_year);
        assert!(game.editor_enabled);
        assert_eq!(
            game.user_table().rows.len(),
            world.clubs_in_league(world.clubs[4].league_id).count()
        );
    }
}
