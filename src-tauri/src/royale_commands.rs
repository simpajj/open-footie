//! Tauri command layer for Draft Royale.
//!
//! Thin wrappers: lock the app state, call the `sim-core` lobby API, and map
//! the result into Specta-typed DTOs. No game rules live here.

use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use sim_core::royale::Lobby;
use sim_core::Formation;
use tauri::State;

use crate::royale_dto::{
    lobby_view, matchday_view, placement_from_request, setup_view, slot_location, RoyaleBuyRequest,
    RoyaleLobbyView, RoyaleMatchdayView, RoyaleMoveRequest, RoyaleSetupView,
};
use crate::state::AppState;

fn lock_state<'a>(
    state: &'a State<'_, Mutex<AppState>>,
) -> Result<std::sync::MutexGuard<'a, AppState>, String> {
    state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())
}

fn require_lobby_mut(state: &mut AppState) -> Result<&mut Lobby, String> {
    state
        .royale
        .as_mut()
        .ok_or_else(|| "no Draft Royale lobby is active".to_string())
}

/// Create a fresh Draft Royale lobby in the setup phase: 5 active tribes, 3
/// banned tribes, and 3 manager hero choices.
#[tauri::command]
pub fn start_royale_lobby(
    state: State<'_, Mutex<AppState>>,
    seed: Option<u32>,
) -> Result<RoyaleSetupView, String> {
    let mut guard = lock_state(&state)?;
    let seed_u64 = match seed {
        Some(value) => u64::from(value),
        None => SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos() as u64)
            .unwrap_or(42),
    };
    let lobby = Lobby::new(seed_u64);
    let view = setup_view(&lobby);
    guard.royale = Some(lobby);
    Ok(view)
}

/// Pick one of the three offered managers and start Round 1.
#[tauri::command]
pub fn select_royale_manager(
    state: State<'_, Mutex<AppState>>,
    choice_index: u32,
) -> Result<RoyaleLobbyView, String> {
    let mut guard = lock_state(&state)?;
    let lobby = require_lobby_mut(&mut guard)?;
    lobby.select_manager(choice_index as usize)?;
    lobby_view(lobby).ok_or_else(|| "lobby did not initialise".to_string())
}

/// Current Draft Royale state, if a run has been started.
#[tauri::command]
pub fn get_royale_lobby(
    state: State<'_, Mutex<AppState>>,
) -> Result<Option<RoyaleLobbyView>, String> {
    let guard = lock_state(&state)?;
    Ok(guard.royale.as_ref().and_then(lobby_view))
}

/// Buy one shop offer. Omit target slots to auto-place into the bench or the
/// best weak slot; providing a starter slot directly replaces that player.
#[tauri::command]
pub fn buy_royale_card(
    state: State<'_, Mutex<AppState>>,
    request: RoyaleBuyRequest,
) -> Result<RoyaleLobbyView, String> {
    let mut guard = lock_state(&state)?;
    let lobby = require_lobby_mut(&mut guard)?;
    let placement = placement_from_request(&request)?;
    lobby.buy_card(request.offer_index as usize, placement)?;
    lobby_view(lobby).ok_or_else(|| "lobby is unavailable".to_string())
}

/// Sell/release an owned non-Dreg card back to the shared pool.
#[tauri::command]
pub fn sell_royale_card(
    state: State<'_, Mutex<AppState>>,
    card_id: u32,
) -> Result<RoyaleLobbyView, String> {
    let mut guard = lock_state(&state)?;
    let lobby = require_lobby_mut(&mut guard)?;
    lobby.sell_card(card_id)?;
    lobby_view(lobby).ok_or_else(|| "lobby is unavailable".to_string())
}

/// Refresh the transfer window (1 Coin; free first refresh for Wheel-Dealer).
#[tauri::command]
pub fn refresh_royale_shop(state: State<'_, Mutex<AppState>>) -> Result<RoyaleLobbyView, String> {
    let mut guard = lock_state(&state)?;
    let lobby = require_lobby_mut(&mut guard)?;
    lobby.refresh_shop()?;
    lobby_view(lobby).ok_or_else(|| "lobby is unavailable".to_string())
}

/// Freeze or unfreeze the transfer window (0 Coins).
#[tauri::command]
pub fn toggle_royale_freeze(state: State<'_, Mutex<AppState>>) -> Result<RoyaleLobbyView, String> {
    let mut guard = lock_state(&state)?;
    let lobby = require_lobby_mut(&mut guard)?;
    lobby.toggle_freeze()?;
    lobby_view(lobby).ok_or_else(|| "lobby is unavailable".to_string())
}

/// Upgrade the Scouting Network by one tier using the decayed cost.
#[tauri::command]
pub fn upgrade_royale_scout(state: State<'_, Mutex<AppState>>) -> Result<RoyaleLobbyView, String> {
    let mut guard = lock_state(&state)?;
    let lobby = require_lobby_mut(&mut guard)?;
    lobby.upgrade_scout_tier()?;
    lobby_view(lobby).ok_or_else(|| "lobby is unavailable".to_string())
}

/// Claim one choice from the pending Discover picker.
#[tauri::command]
pub fn claim_royale_discover(
    state: State<'_, Mutex<AppState>>,
    choice_index: u32,
) -> Result<RoyaleLobbyView, String> {
    let mut guard = lock_state(&state)?;
    let lobby = require_lobby_mut(&mut guard)?;
    lobby.claim_discover(choice_index as usize)?;
    lobby_view(lobby).ok_or_else(|| "lobby is unavailable".to_string())
}

/// Move or swap a player between Starting-XI slots and bench slots.
#[tauri::command]
pub fn move_royale_card(
    state: State<'_, Mutex<AppState>>,
    request: RoyaleMoveRequest,
) -> Result<RoyaleLobbyView, String> {
    let mut guard = lock_state(&state)?;
    let lobby = require_lobby_mut(&mut guard)?;
    let from = slot_location(request.from_bench, request.from_index)?;
    let to = slot_location(request.to_bench, request.to_index)?;
    lobby.move_card(from, to)?;
    lobby_view(lobby).ok_or_else(|| "lobby is unavailable".to_string())
}

/// Change formation (`4-4-2`, `4-3-3`, `3-5-2`, `4-2-3-1`) and auto-fit the XI.
#[tauri::command]
pub fn set_royale_formation(
    state: State<'_, Mutex<AppState>>,
    formation: String,
) -> Result<RoyaleLobbyView, String> {
    let parsed = match formation.trim() {
        "4-4-2" => Formation::FourFourTwo,
        "4-3-3" => Formation::FourThreeThree,
        "3-5-2" => Formation::ThreeFiveTwo,
        "4-2-3-1" => Formation::FourTwoThreeOne,
        other => return Err(format!("unsupported formation: {other}")),
    };
    let mut guard = lock_state(&state)?;
    let lobby = require_lobby_mut(&mut guard)?;
    lobby.change_formation(parsed)?;
    lobby_view(lobby).ok_or_else(|| "lobby is unavailable".to_string())
}

/// Trigger the active manager hero power (optional target card).
#[tauri::command]
pub fn trigger_royale_hero_power(
    state: State<'_, Mutex<AppState>>,
    card_id: Option<u32>,
) -> Result<RoyaleLobbyView, String> {
    let mut guard = lock_state(&state)?;
    let lobby = require_lobby_mut(&mut guard)?;
    lobby.trigger_hero_power(card_id)?;
    lobby_view(lobby).ok_or_else(|| "lobby is unavailable".to_string())
}

/// Lock in the transfer phase, simulate every matchday pairing, apply damage
/// and eliminations, and return the highlight reel plus the next-round state.
#[tauri::command]
pub fn start_royale_matchday(
    state: State<'_, Mutex<AppState>>,
) -> Result<RoyaleMatchdayView, String> {
    let mut guard = lock_state(&state)?;
    let lobby = require_lobby_mut(&mut guard)?;
    let result = lobby.start_matchday()?;
    matchday_view(lobby, &result).ok_or_else(|| "lobby is unavailable".to_string())
}

/// Abandon the current Draft Royale run.
#[tauri::command]
pub fn abandon_royale_lobby(state: State<'_, Mutex<AppState>>) -> Result<(), String> {
    let mut guard = lock_state(&state)?;
    guard.royale = None;
    Ok(())
}
