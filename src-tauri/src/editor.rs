//! In-game editor commands.
//!
//! Every write clones the live career, validates the edited graph, persists the
//! validated snapshot through `db`, and only then swaps it into `AppState`. A
//! failed validation or a failed SQLite write therefore leaves both the running
//! game and the save exactly as they were.

use std::sync::Mutex;

use db::Database;
use serde::{Deserialize, Serialize};
use sim_core::{
    BulkSquadAction, BulkSquadScope, CareerError, ClubEdit, Color, FacilityEdit, ForceTransfer,
    Game, GameDate, LeagueEdit, PlayerArchetype, PlayerEdit, PlayerTrait, Position, StaffEdit,
};
use specta::Type;
use tauri::State;

use crate::career_dto::{self, AttributeView, ClubView, LeagueSummaryView, PlayerProfileView};
use crate::operations_dto::{self, ClubOperationsView, FacilityEditorRequest, StaffEditorRequest};
use crate::state::AppState;
use crate::visual_dto::{BadgeMotifView, BadgePatternView, BadgeShapeView, KitPatternView};

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PlayerEditorRequest {
    pub player_id: u32,
    pub name: String,
    pub age: u8,
    pub nation_id: u32,
    /// Stable position code, e.g. `ST`, `DC`, `AML`.
    pub position: String,
    pub squad_number: Option<u8>,
    pub wage: u32,
    /// ISO `YYYY-MM-DD`.
    pub contract_expires_iso: String,
    pub morale: u8,
    pub form: u8,
    pub fitness: u8,
    pub attributes: AttributeView,
    pub current_ability: u8,
    pub potential: u8,
    pub consistency: u8,
    pub injury_proneness: u8,
    /// Stable archetype slug.
    pub archetype: String,
    /// Stable personality trait codes. Capped at two; contradictory pairs are rejected.
    #[serde(default)]
    pub traits: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SetMoraleRequest {
    pub player_id: u32,
    pub morale: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ForceTransferRequest {
    pub player_id: u32,
    /// `null` releases the player to free agency.
    pub to_club_id: Option<u32>,
    #[serde(default)]
    pub fee: i64,
    pub wage: Option<u32>,
    pub contract_expires_iso: Option<String>,
    pub squad_number: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubEditorRequest {
    pub club_id: u32,
    pub name: String,
    pub short_name: String,
    pub reputation: u8,
    pub balance: i64,
    pub wage_budget: u32,
    pub stadium_name: String,
    pub stadium_capacity: u32,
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
pub struct LeagueEditorRequest {
    pub league_id: u32,
    pub name: String,
    pub reputation: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum BulkEditorActionView {
    RestoreStamina,
    MaxMorale,
    HealInjuries,
}

impl BulkEditorActionView {
    fn parse(self) -> BulkSquadAction {
        match self {
            Self::RestoreStamina => BulkSquadAction::RestoreStamina,
            Self::MaxMorale => BulkSquadAction::MaxMorale,
            Self::HealInjuries => BulkSquadAction::HealInjuries,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum BulkEditorScopeView {
    FirstTeam,
    Academy,
}

impl BulkEditorScopeView {
    fn parse(self) -> BulkSquadScope {
        match self {
            Self::FirstTeam => BulkSquadScope::FirstTeam,
            Self::Academy => BulkSquadScope::Academy,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BulkEditorRequest {
    pub action: BulkEditorActionView,
    pub scope: BulkEditorScopeView,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BulkEditorResultView {
    pub action: BulkEditorActionView,
    pub scope: BulkEditorScopeView,
    pub affected: u32,
}

/// Result of the explicit "Sync Attributes to CA" bulk action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubAttributeSyncView {
    pub club_id: u32,
    pub affected: u32,
}

/// Pure preview request for the player editor's auto-scale toggle.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScaledAttributesRequest {
    /// Stable position code, e.g. `ST`, `DC`, `AML`.
    pub position: String,
    pub attributes: AttributeView,
    /// Target current ability on the 1–200 editor scale.
    pub target_ability: u8,
}

fn locked_error() -> String {
    "the in-game editor is locked for this save".to_string()
}

fn parse_position(code: &str) -> Result<Position, String> {
    Position::from_code(code).ok_or_else(|| format!("unknown position code '{code}'"))
}

fn parse_archetype(code: &str) -> Result<PlayerArchetype, String> {
    PlayerArchetype::from_code(code).ok_or_else(|| format!("unknown player archetype '{code}'"))
}

fn parse_date(text: &str) -> Result<GameDate, String> {
    GameDate::parse_iso(text).map_err(|error| format!("invalid contract date '{text}': {error}"))
}

fn parse_color(text: &str) -> Result<Color, String> {
    Color::from_hex(text).ok_or_else(|| format!("'{text}' is not a valid #RRGGBB color"))
}

fn apply_editor_change<F>(state: &mut AppState, change: F) -> Result<(), String>
where
    F: FnOnce(&mut Game) -> Result<(), CareerError>,
{
    if !state.game.editor_enabled {
        return Err(locked_error());
    }
    let mut next = state.game.clone();
    change(&mut next).map_err(|error| error.to_string())?;
    next.validate()
        .map_err(|error| format!("editor change rejected: {error}"))?;
    persist_game_snapshot(state, &next)?;
    state.game = next;
    state.preview_cache.clear();
    Ok(())
}

/// Persist the current in-memory career, creating a save slot the first time an
/// editor action (or New Game) needs one.
pub fn persist_current_game(state: &mut AppState) -> Result<(), String> {
    let game = state.game.clone();
    persist_game_snapshot(state, &game)
}

fn persist_game_snapshot(state: &mut AppState, game: &Game) -> Result<(), String> {
    let name = match state.save_name.clone() {
        Some(name) => name,
        None => unique_save_name(&state.database, game)?,
    };
    let summary = state
        .database
        .save_game(&name, game)
        .map_err(|error| error.to_string())?;
    state.save_id = Some(summary.id);
    state.save_name = Some(summary.name);
    Ok(())
}

fn unique_save_name(database: &Database, game: &Game) -> Result<String, String> {
    let club_name = game
        .world
        .club(game.user_club_id)
        .map_or_else(|| "Career".to_string(), |club| club.name.clone());
    let base = format!("{} · {}", game.manager_name, club_name);
    let existing: Vec<String> = database
        .list_saves()
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|save| save.name)
        .collect();

    for attempt in 1..=10_000u32 {
        let suffix = if attempt == 1 {
            String::new()
        } else {
            format!(" ({attempt})")
        };
        let candidate = truncate_save_name(&base, &suffix);
        if !existing.iter().any(|name| name == &candidate) {
            return Ok(candidate);
        }
    }
    Err("could not allocate a unique save name".to_string())
}

fn truncate_save_name(base: &str, suffix: &str) -> String {
    let available = 80usize.saturating_sub(suffix.chars().count());
    let mut stem: String = base.chars().take(available).collect();
    stem = stem.trim_end().to_string();
    format!("{stem}{suffix}")
}

fn player_request(edit: &PlayerEditorRequest) -> Result<PlayerEdit, String> {
    Ok(PlayerEdit {
        player_id: edit.player_id,
        name: edit.name.clone(),
        age: edit.age,
        nation_id: edit.nation_id,
        position: parse_position(&edit.position)?,
        squad_number: edit.squad_number,
        wage: edit.wage,
        contract_expires: parse_date(&edit.contract_expires_iso)?,
        morale: edit.morale,
        form: edit.form,
        fitness: edit.fitness,
        attributes: edit.attributes.into(),
        current_ability: edit.current_ability,
        potential: edit.potential,
        consistency: edit.consistency,
        injury_proneness: edit.injury_proneness,
        archetype: parse_archetype(&edit.archetype)?,
        traits: edit
            .traits
            .iter()
            .map(|code| {
                PlayerTrait::from_code(code).ok_or_else(|| format!("unknown player trait '{code}'"))
            })
            .collect::<Result<Vec<_>, _>>()?,
    })
}

pub fn apply_player_update(
    state: &mut AppState,
    request: PlayerEditorRequest,
) -> Result<PlayerProfileView, String> {
    if !state.game.editor_enabled {
        return Err(locked_error());
    }
    let edit = player_request(&request)?;
    apply_editor_change(state, |game| game.edit_player(edit))?;
    career_dto::player_profile(&state.game, request.player_id)
}

pub fn apply_heal_player(
    state: &mut AppState,
    player_id: u32,
) -> Result<PlayerProfileView, String> {
    apply_editor_change(state, |game| game.heal_player_injury(player_id).map(|_| ()))?;
    career_dto::player_profile(&state.game, player_id)
}

pub fn apply_restore_fitness(
    state: &mut AppState,
    player_id: u32,
) -> Result<PlayerProfileView, String> {
    apply_editor_change(state, |game| game.restore_player_fitness(player_id))?;
    career_dto::player_profile(&state.game, player_id)
}

pub fn apply_set_morale(
    state: &mut AppState,
    request: SetMoraleRequest,
) -> Result<PlayerProfileView, String> {
    apply_editor_change(state, |game| {
        game.set_player_morale(request.player_id, request.morale)
    })?;
    career_dto::player_profile(&state.game, request.player_id)
}

pub fn apply_force_transfer(
    state: &mut AppState,
    request: ForceTransferRequest,
) -> Result<PlayerProfileView, String> {
    if !state.game.editor_enabled {
        return Err(locked_error());
    }
    let contract_expires = request
        .contract_expires_iso
        .as_deref()
        .map(parse_date)
        .transpose()?;
    let transfer = ForceTransfer {
        player_id: request.player_id,
        to_club_id: request.to_club_id,
        fee: request.fee,
        wage: request.wage,
        contract_expires,
        squad_number: request.squad_number,
    };
    apply_editor_change(state, |game| game.force_transfer(transfer))?;
    career_dto::player_profile(&state.game, request.player_id)
}

pub fn apply_club_update(
    state: &mut AppState,
    request: ClubEditorRequest,
) -> Result<ClubView, String> {
    if !state.game.editor_enabled {
        return Err(locked_error());
    }
    let edit = ClubEdit {
        club_id: request.club_id,
        name: request.name,
        short_name: request.short_name,
        reputation: request.reputation,
        balance: request.balance,
        wage_budget: request.wage_budget,
        stadium_name: request.stadium_name,
        stadium_capacity: request.stadium_capacity,
        primary_color: parse_color(&request.primary_color)?,
        secondary_color: parse_color(&request.secondary_color)?,
        badge_shape: request.badge_shape.parse(),
        badge_pattern: request.badge_pattern.parse(),
        badge_motif: request.badge_motif.parse(),
        home_kit_pattern: request.home_kit_pattern.parse(),
        away_primary_color: parse_color(&request.away_primary_color)?,
        away_secondary_color: parse_color(&request.away_secondary_color)?,
        away_kit_pattern: request.away_kit_pattern.parse(),
        badge_established: request.badge_established,
        badge_text: request.badge_text,
    };
    apply_editor_change(state, |game| game.edit_club(edit))?;
    career_dto::club_view(&state.game, request.club_id)
}

pub fn apply_league_update(
    state: &mut AppState,
    request: LeagueEditorRequest,
) -> Result<LeagueSummaryView, String> {
    if !state.game.editor_enabled {
        return Err(locked_error());
    }
    let edit = LeagueEdit {
        league_id: request.league_id,
        name: request.name,
        reputation: request.reputation,
    };
    apply_editor_change(state, |game| game.edit_league(edit))?;
    career_dto::leagues(&state.game)
        .into_iter()
        .find(|league| league.id == request.league_id)
        .ok_or_else(|| format!("league {} does not exist", request.league_id))
}

pub fn apply_facility_update(
    state: &mut AppState,
    request: FacilityEditorRequest,
) -> Result<ClubOperationsView, String> {
    if !state.game.editor_enabled {
        return Err(locked_error());
    }
    apply_editor_change(state, |game| {
        game.edit_facilities(FacilityEdit {
            club_id: request.club_id,
            training_level: request.training_level,
            youth_level: request.youth_level,
            scouting_level: request.scouting_level,
            stadium_capacity: request.stadium_capacity,
        })
    })?;
    operations_dto::club_operations(&state.game, request.club_id)
}

pub fn apply_staff_update(
    state: &mut AppState,
    request: StaffEditorRequest,
) -> Result<ClubOperationsView, String> {
    if !state.game.editor_enabled {
        return Err(locked_error());
    }
    let contract_expiry = parse_date(&request.contract_expires_iso)?;
    let club_id = request.club_id.unwrap_or(state.game.user_club_id);
    apply_editor_change(state, |game| {
        game.edit_staff(StaffEdit {
            staff_id: request.staff_id,
            name: request.name.clone(),
            age: request.age,
            nationality_id: request.nationality_id,
            role: request.role.parse(),
            rating: request.rating,
            wage_weekly: request.wage_weekly,
            contract_expiry,
            club_id: request.club_id,
        })
    })?;
    operations_dto::club_operations(&state.game, club_id)
}

/// Apply one bulk action to the user's senior squad or academy. The edit is
/// validated, persisted to SQLite in one save write, and only then swapped into
/// the live career.
pub fn apply_bulk_editor_action(
    state: &mut AppState,
    request: BulkEditorRequest,
) -> Result<BulkEditorResultView, String> {
    if !state.game.editor_enabled {
        return Err(locked_error());
    }
    let mut affected = 0u32;
    apply_editor_change(state, |game| {
        affected = game.bulk_edit_squad(request.action.parse(), request.scope.parse())?;
        Ok(())
    })?;
    Ok(BulkEditorResultView {
        action: request.action,
        scope: request.scope,
        affected,
    })
}

#[tauri::command]
pub fn bulk_edit_squad(
    state: State<'_, Mutex<AppState>>,
    request: BulkEditorRequest,
) -> Result<BulkEditorResultView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    apply_bulk_editor_action(&mut state, request)
}

/// Rescale a club's roster so visible attributes match stored current ability.
/// The write is gated by the same Ironman lock as every other editor command.
pub fn apply_sync_club_attributes(
    state: &mut AppState,
    club_id: u32,
) -> Result<ClubAttributeSyncView, String> {
    let mut affected = 0u32;
    apply_editor_change(state, |game| {
        affected = game.sync_club_attributes_to_ca(club_id)?;
        Ok(())
    })?;
    Ok(ClubAttributeSyncView { club_id, affected })
}

#[tauri::command]
pub fn editor_sync_club_attributes_to_ca(
    state: State<'_, Mutex<AppState>>,
    club_id: u32,
) -> Result<ClubAttributeSyncView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    apply_sync_club_attributes(&mut state, club_id)
}

/// Preview the 1–20 attributes the editor would produce for a target ability.
/// Pure: no save is touched, so the player editor can call it as the manager
/// types without persisting anything.
#[tauri::command]
pub fn preview_scaled_attributes(
    request: ScaledAttributesRequest,
) -> Result<AttributeView, String> {
    let position = parse_position(&request.position)?;
    let mut attributes: sim_core::Attributes = request.attributes.into();
    sim_core::scale_attributes(position, &mut attributes, request.target_ability);
    Ok(attributes.into())
}

#[tauri::command]
pub fn update_facility_levels(
    state: State<'_, Mutex<AppState>>,
    request: FacilityEditorRequest,
) -> Result<ClubOperationsView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    apply_facility_update(&mut state, request)
}

#[tauri::command]
pub fn update_staff(
    state: State<'_, Mutex<AppState>>,
    request: StaffEditorRequest,
) -> Result<ClubOperationsView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    apply_staff_update(&mut state, request)
}

#[tauri::command]
pub fn update_player(
    state: State<'_, Mutex<AppState>>,
    request: PlayerEditorRequest,
) -> Result<PlayerProfileView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    apply_player_update(&mut state, request)
}

#[tauri::command]
pub fn heal_player_injury(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<PlayerProfileView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    apply_heal_player(&mut state, player_id)
}

#[tauri::command]
pub fn restore_player_fitness(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<PlayerProfileView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    apply_restore_fitness(&mut state, player_id)
}

#[tauri::command]
pub fn set_player_morale(
    state: State<'_, Mutex<AppState>>,
    request: SetMoraleRequest,
) -> Result<PlayerProfileView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    apply_set_morale(&mut state, request)
}

#[tauri::command]
pub fn force_transfer_player(
    state: State<'_, Mutex<AppState>>,
    request: ForceTransferRequest,
) -> Result<PlayerProfileView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    apply_force_transfer(&mut state, request)
}

#[tauri::command]
pub fn update_club(
    state: State<'_, Mutex<AppState>>,
    request: ClubEditorRequest,
) -> Result<ClubView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    apply_club_update(&mut state, request)
}

#[tauri::command]
pub fn update_league(
    state: State<'_, Mutex<AppState>>,
    request: LeagueEditorRequest,
) -> Result<LeagueSummaryView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    apply_league_update(&mut state, request)
}
