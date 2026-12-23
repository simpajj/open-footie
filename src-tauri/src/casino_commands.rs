//! Typed Tauri commands for Chaos Mode.

use std::collections::BTreeMap;
use std::sync::Mutex;

use tauri::{AppHandle, Emitter, State};

use sim_core::casino::{
    abandon_run, start_run_with_modifiers, BloodPactKind, CasinoMatchSetup, CasinoMeta, CasinoRun,
    RunModifier, RunPhase, StarterArchetype, SurgeonTreatment, TrinketId,
};
use sim_core::{
    derive_club_visual_identity_with_name, ClubColors, Color, GameDate, LiveMatchSetup,
    MatchSession, TeamSide,
};

use crate::casino_dto::{
    casino_live_overlay, hub_view, run_view, CasinoHubView, CasinoRunView, ChaosMatchCalloutEvent,
    ChaosMatchCalloutView,
};
use crate::live_dto::{
    live_match_view_with_casino, parse_live_tactics, LiveMatchView, LiveSubstitutionRequest,
    LiveTacticsRequest,
};
use crate::state::{AppState, CasinoLiveMatch};

fn lock_state<'a>(
    state: &'a State<'_, Mutex<AppState>>,
) -> Result<std::sync::MutexGuard<'a, AppState>, String> {
    state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())
}

fn persist_casino(state: &mut AppState) -> Result<(), String> {
    match &state.casino_run {
        Some(run) => state
            .database
            .save_casino_run(run)
            .map_err(|error| error.to_string())?,
        None => state
            .database
            .clear_casino_run()
            .map_err(|error| error.to_string())?,
    }
    state
        .database
        .save_casino_meta(&state.casino_meta)
        .map_err(|error| error.to_string())
}

fn casino_run_mutation(
    state: &mut AppState,
    operation: impl FnOnce(&mut CasinoRun, &mut CasinoMeta) -> Result<(), String>,
) -> Result<CasinoRunView, String> {
    let view = {
        let AppState {
            casino_run,
            casino_meta,
            ..
        } = state;
        let run = casino_run
            .as_mut()
            .ok_or_else(|| "no active Chaos run".to_string())?;
        operation(run, casino_meta)?;
        run_view(run, casino_meta)
    };
    persist_casino(state)?;
    Ok(view)
}

fn live_setup_for_casino(setup: &CasinoMatchSetup) -> LiveMatchSetup {
    let home_primary = Color::from_hex(&setup.home_primary).unwrap_or(Color::rgb(16, 185, 129));
    let home_secondary = Color::from_hex(&setup.home_secondary).unwrap_or(Color::rgb(6, 78, 59));
    let away_primary = Color::from_hex(&setup.away_primary).unwrap_or(Color::rgb(239, 68, 68));
    let away_secondary = Color::from_hex(&setup.away_secondary).unwrap_or(Color::rgb(17, 24, 39));
    let home_visual = derive_club_visual_identity_with_name(
        1,
        ClubColors {
            primary: home_primary,
            secondary: home_secondary,
        },
        &setup.home_name,
    );
    let away_visual = derive_club_visual_identity_with_name(
        2,
        ClubColors {
            primary: away_primary,
            secondary: away_secondary,
        },
        &setup.away_name,
    );
    let league_name = if setup.is_endless {
        format!("Chaos Endless · #{}", setup.match_number.saturating_sub(15))
    } else {
        format!("Chaos Gauntlet · Match {} / 15", setup.match_number)
    };
    let venue_name = match &setup.opponent_title {
        Some(title) if setup.is_boss => format!("The Abyss · {title}"),
        _ => "The Abyss · Chaos Mode".to_string(),
    };
    LiveMatchSetup {
        fixture_id: 900_000u32.saturating_add(setup.match_number),
        league_id: 0,
        league_name,
        matchday: setup.match_number.min(u32::from(u16::MAX)) as u16,
        season_start_year: 2025,
        date: GameDate::new(2025, 8, 1).expect("chaos date is valid"),
        venue_name,
        home_club_id: 1,
        away_club_id: 2,
        home_name: setup.home_name.clone(),
        away_name: setup.away_name.clone(),
        home_short: setup.home_short.clone(),
        away_short: setup.away_short.clone(),
        home_primary: setup.home_primary.clone(),
        home_secondary: setup.home_secondary.clone(),
        away_primary: setup.away_primary.clone(),
        away_secondary: setup.away_secondary.clone(),
        home_visual,
        away_visual,
        user_side: TeamSide::Home,
        config: setup.config.clone(),
        rivalry_kind: None,
        user_goal_totals: BTreeMap::new(),
    }
}

fn live_view_for_state(state: &AppState) -> Result<LiveMatchView, String> {
    let run = state
        .casino_run
        .as_ref()
        .ok_or_else(|| "no active Chaos run".to_string())?;
    let live = state
        .casino_live
        .as_ref()
        .ok_or_else(|| "no Chaos live match is in progress".to_string())?;
    let overlay = casino_live_overlay(run, &live.casino_setup, &live.session);
    let updates = live
        .session
        .casino_live()
        .map(|state| state.player_updates.clone())
        .unwrap_or_default();
    let mut view = live_match_view_with_casino(
        &live.live_setup,
        &live.session,
        live.paused,
        false,
        Some(overlay),
    );
    for team in [&mut view.home, &mut view.away] {
        for player in &mut team.players {
            if let Some(squad_player) = run.player(player.id) {
                let update = updates.get(&player.id);
                player.overall = Some(squad_player.overall());
                player.chaos_class = squad_player.meta.class.map(|c| c.name().to_string());
                player.chaos_wound = Some(
                    update
                        .map(|value| value.wound)
                        .unwrap_or(squad_player.meta.wound)
                        .code()
                        .to_string(),
                );
                player.chaos_stress = Some(
                    update
                        .map(|value| value.stress)
                        .unwrap_or(squad_player.meta.stress),
                );
                player.chaos_trinket = squad_player
                    .meta
                    .trinket
                    .map(|trinket| trinket.name().to_string());
            }
        }
    }
    Ok(view)
}

fn callout_events(session: &MatchSession, start_index: usize) -> Vec<ChaosMatchCalloutEvent> {
    session
        .casino_callouts()
        .iter()
        .skip(start_index)
        .map(|callout| ChaosMatchCalloutEvent::from(ChaosMatchCalloutView::from_callout(callout)))
        .collect()
}

fn emit_callouts(app: &AppHandle, events: Vec<ChaosMatchCalloutEvent>) {
    for event in events {
        let _ = app.emit("casino://chaos-callout", &event);
    }
}

/// Hub payload: active run summary, Compendium, Challenges, Hall of Fame.
#[tauri::command]
pub fn casino_get_hub(state: State<'_, Mutex<AppState>>) -> Result<CasinoHubView, String> {
    let state = lock_state(&state)?;
    Ok(hub_view(&state.casino_meta, state.casino_run.as_ref()))
}

/// Start a fresh run with a selected Guild Origin and seed.
#[tauri::command]
pub fn casino_start_run(
    state: State<'_, Mutex<AppState>>,
    archetype_id: String,
    seed: u64,
    run_modifiers: Vec<String>,
) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    if state.casino_run.is_some() {
        return Err("an active Chaos run is already in progress".to_string());
    }
    let archetype = StarterArchetype::from_code(&archetype_id)
        .ok_or_else(|| format!("unknown guild: {archetype_id}"))?;
    let parsed_modifiers: Vec<RunModifier> = run_modifiers
        .iter()
        .map(|code| {
            RunModifier::from_code(code).ok_or_else(|| format!("unknown run modifier: {code}"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    let run = {
        let AppState { casino_meta, .. } = &mut *state;
        start_run_with_modifiers(casino_meta, archetype, seed, &parsed_modifiers)?
    };
    state.casino_run = Some(run);
    state.casino_live = None;
    let view = {
        let AppState {
            casino_run,
            casino_meta,
            ..
        } = &mut *state;
        run_view(casino_run.as_ref().expect("run set"), casino_meta)
    };
    persist_casino(&mut state)?;
    Ok(view)
}

/// Abandon the active run, record it to the Hall of Fame, and return to the hub.
#[tauri::command]
pub fn casino_abandon_run(state: State<'_, Mutex<AppState>>) -> Result<CasinoHubView, String> {
    let mut state = lock_state(&state)?;
    if let Some(run) = state.casino_run.take() {
        abandon_run(&mut state.casino_meta, &run);
    }
    state.casino_live = None;
    persist_casino(&mut state)?;
    Ok(hub_view(&state.casino_meta, state.casino_run.as_ref()))
}

/// Return the active run view and next opponent info without starting the clock.
#[tauri::command]
pub fn casino_prepare_match(state: State<'_, Mutex<AppState>>) -> Result<CasinoRunView, String> {
    let state = lock_state(&state)?;
    let run = state
        .casino_run
        .as_ref()
        .ok_or_else(|| "no active Chaos run".to_string())?;
    Ok(run_view(run, &state.casino_meta))
}

/// Pick or clear the optional pre-match bounty contract.
#[tauri::command]
pub fn casino_select_bounty(
    state: State<'_, Mutex<AppState>>,
    index: Option<usize>,
) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, _meta| run.select_bounty(index))
}

/// Create/resume the live Chaos session for the current pre-match fixture.
#[tauri::command]
pub fn casino_start_live_match(state: State<'_, Mutex<AppState>>) -> Result<LiveMatchView, String> {
    let mut state = lock_state(&state)?;
    if state.casino_live.is_some() {
        if state
            .casino_live
            .as_ref()
            .is_some_and(|live| !live.session.is_finished())
        {
            return live_view_for_state(&state);
        }
        return Err("finish the current Chaos match first".to_string());
    }
    let setup = {
        let run = state
            .casino_run
            .as_ref()
            .ok_or_else(|| "no active Chaos run".to_string())?;
        if run.phase != RunPhase::PreMatch {
            return Err("the current run is not waiting for kick-off".to_string());
        }
        run.match_setup()?
    };
    let live_setup = live_setup_for_casino(&setup);
    let session = MatchSession::new(setup.config.clone()).map_err(|error| error.to_string())?;
    state.casino_live = Some(CasinoLiveMatch {
        casino_setup: setup,
        live_setup,
        session,
        paused: false,
    });
    live_view_for_state(&state)
}

/// Current live Chaos snapshot, if a session exists.
#[tauri::command]
pub fn casino_get_live_match_state(
    state: State<'_, Mutex<AppState>>,
) -> Result<Option<LiveMatchView>, String> {
    let state = lock_state(&state)?;
    if state.casino_live.is_none() {
        return Ok(None);
    }
    live_view_for_state(&state).map(Some)
}

/// Pause the Chaos match clock.
#[tauri::command]
pub fn casino_pause_live_match(state: State<'_, Mutex<AppState>>) -> Result<LiveMatchView, String> {
    let mut state = lock_state(&state)?;
    {
        let live = state
            .casino_live
            .as_mut()
            .ok_or_else(|| "no Chaos live match is in progress".to_string())?;
        live.paused = true;
    }
    live_view_for_state(&state)
}

/// Resume the Chaos match clock (unless full time).
#[tauri::command]
pub fn casino_resume_live_match(
    state: State<'_, Mutex<AppState>>,
) -> Result<LiveMatchView, String> {
    let mut state = lock_state(&state)?;
    {
        let live = state
            .casino_live
            .as_mut()
            .ok_or_else(|| "no Chaos live match is in progress".to_string())?;
        if !live.session.is_finished() {
            live.paused = false;
        }
    }
    live_view_for_state(&state)
}

/// Step the live Chaos match by minutes, pausing at half-time and emitting
/// typed callouts for classes, Resolve, wounds, and claims.
#[tauri::command]
pub fn casino_step_live_match(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
    minutes: u8,
) -> Result<LiveMatchView, String> {
    let mut state = lock_state(&state)?;
    let mut emitted = Vec::new();
    {
        let live = state
            .casino_live
            .as_mut()
            .ok_or_else(|| "no Chaos live match is in progress".to_string())?;
        if live.session.is_finished() {
            live.paused = true;
        } else if live.paused {
            return Err("the match is paused; press play to continue".to_string());
        } else {
            let before = live.session.minute();
            let callouts_before = live.session.casino_callouts().len();
            let max_minute = live.session.max_minute();
            let requested = before
                .saturating_add(minutes.clamp(1, max_minute))
                .min(max_minute);
            let target = if before < 45 && requested > 45 {
                45
            } else {
                requested
            };
            live.session
                .advance_to(target)
                .map_err(|error| error.to_string())?;
            emitted = callout_events(&live.session, callouts_before);
            if live.session.minute() >= 45 && before < 45 {
                live.paused = true;
            }
            if live.session.is_finished() {
                live.paused = true;
            }
        }
    }
    let view = live_view_for_state(&state)?;
    emit_callouts(&app, emitted);
    Ok(view)
}

/// Change in-match Chaos tactics.
#[tauri::command]
pub fn casino_set_live_tactics(
    state: State<'_, Mutex<AppState>>,
    request: LiveTacticsRequest,
) -> Result<LiveMatchView, String> {
    let tactics = parse_live_tactics(&request)?;
    let mut state = lock_state(&state)?;
    {
        let live = state
            .casino_live
            .as_mut()
            .ok_or_else(|| "no Chaos live match is in progress".to_string())?;
        if live.session.is_finished() {
            return Err("the match is already finished".to_string());
        }
        live.session
            .apply_tactics(TeamSide::Home, tactics)
            .map_err(|error| error.to_string())?;
    }
    live_view_for_state(&state)
}

/// Make a substitution while paused.
#[tauri::command]
pub fn casino_substitute_live(
    state: State<'_, Mutex<AppState>>,
    request: LiveSubstitutionRequest,
) -> Result<LiveMatchView, String> {
    let mut state = lock_state(&state)?;
    {
        let live = state
            .casino_live
            .as_mut()
            .ok_or_else(|| "no Chaos live match is in progress".to_string())?;
        if live.session.is_finished() {
            return Err("the match is already finished".to_string());
        }
        if !live.paused {
            return Err("pause the match before making a substitution".to_string());
        }
        live.session
            .substitute(TeamSide::Home, request.player_off, request.player_on)
            .map_err(|error| error.to_string())?;
    }
    live_view_for_state(&state)
}

/// Simulate the remainder of the live Chaos match to full time without committing.
#[tauri::command]
pub fn casino_instant_result_live_match(
    app: AppHandle,
    state: State<'_, Mutex<AppState>>,
) -> Result<LiveMatchView, String> {
    let mut state = lock_state(&state)?;
    let mut emitted = Vec::new();
    {
        let live = state
            .casino_live
            .as_mut()
            .ok_or_else(|| "no Chaos live match is in progress".to_string())?;
        if !live.session.is_finished() {
            let callouts_before = live.session.casino_callouts().len();
            live.paused = false;
            live.session.resume();
            let max_minute = live.session.max_minute();
            live.session
                .advance_to(max_minute)
                .map_err(|error| error.to_string())?;
            emitted = callout_events(&live.session, callouts_before);
        }
        live.paused = true;
    }
    let view = live_view_for_state(&state)?;
    emit_callouts(&app, emitted);
    Ok(view)
}

/// Commit the finished match: payouts, Torches, Tavern, Challenges, and
/// permanent consequences. If no live session exists yet (Instant Result from
/// pre-match), the fixture is simulated deterministically first.
#[tauri::command]
pub fn casino_finish_match(state: State<'_, Mutex<AppState>>) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    let live_state = state.casino_live.take();
    let mut run = state
        .casino_run
        .take()
        .ok_or_else(|| "no active Chaos run".to_string())?;
    let session = match live_state {
        Some(live) => live.session,
        None => {
            if run.phase != RunPhase::PreMatch {
                return Err("no Chaos match is in progress".to_string());
            }
            let setup = run.match_setup()?;
            MatchSession::new(setup.config).map_err(|error| error.to_string())?
        }
    };
    let mut session = session;
    if !session.is_finished() {
        session.resume();
        let max_minute = session.max_minute();
        session
            .advance_to(max_minute)
            .map_err(|error| error.to_string())?;
    }
    let report = session.report();
    let live_overlay = session.casino_live().cloned();
    let states = session.player_states(TeamSide::Home);
    let mut meta = std::mem::take(&mut state.casino_meta);
    run.finish_match(&mut meta, &report, live_overlay.as_ref(), Some(&states));
    let view = run_view(&run, &meta);
    let run_over = run.phase == RunPhase::RunOver;
    state.casino_meta = meta;
    state.casino_run = if run_over { None } else { Some(run) };
    state.casino_live = None;
    persist_casino(&mut state)?;
    Ok(view)
}

/// Bank the Match 15 Gauntlet victory, record it to the Hall of Fame, and clear
/// the active run.
#[tauri::command]
pub fn casino_bank_and_end(state: State<'_, Mutex<AppState>>) -> Result<CasinoHubView, String> {
    let mut state = lock_state(&state)?;
    let Some(mut run) = state.casino_run.take() else {
        return Err("no active Chaos run".to_string());
    };
    {
        let AppState { casino_meta, .. } = &mut *state;
        if let Err(error) = run.bank_and_end(casino_meta) {
            state.casino_run = Some(run);
            return Err(error);
        }
    }
    state.casino_live = None;
    persist_casino(&mut state)?;
    Ok(hub_view(&state.casino_meta, state.casino_run.as_ref()))
}

/// Accept the Gauntlet victory and proceed to the post-match camp before
/// Endless #1.
#[tauri::command]
pub fn casino_enter_endless(state: State<'_, Mutex<AppState>>) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, meta| run.enter_endless(meta))
}

/// Hire a face-up Tavern recruit (optionally dismissing a squad player when full).
#[tauri::command]
pub fn casino_tavern_hire(
    state: State<'_, Mutex<AppState>>,
    index: usize,
    dismiss_player_id: Option<u32>,
) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, _meta| {
        run.tavern_hire(index, dismiss_player_id)
    })
}

/// Dismiss a squad player for modest salvage Crowns.
#[tauri::command]
pub fn casino_tavern_dismiss(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, _meta| {
        run.tavern_dismiss(player_id).map(|_| ())
    })
}

/// Freeze or unfreeze a visible recruit so they carry over next week.
#[tauri::command]
pub fn casino_tavern_freeze(
    state: State<'_, Mutex<AppState>>,
    index: usize,
) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, _meta| run.tavern_freeze(index))
}

/// Refresh the face-up Tavern wagon for escalating Crowns.
#[tauri::command]
pub fn casino_tavern_refresh(state: State<'_, Mutex<AppState>>) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, _meta| run.tavern_refresh())
}

/// Upgrade the Tavern Tier (cost decays by 70 Crowns per match).
#[tauri::command]
pub fn casino_tavern_upgrade(state: State<'_, Mutex<AppState>>) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, _meta| run.tavern_upgrade())
}

/// Equip a trinket from the stash onto a squad player.
#[tauri::command]
pub fn casino_equip_trinket(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
    trinket_id: String,
) -> Result<CasinoRunView, String> {
    let trinket = TrinketId::from_code(&trinket_id)
        .ok_or_else(|| format!("unknown trinket: {trinket_id}"))?;
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, _meta| {
        run.equip_trinket(player_id, trinket)
    })
}

/// Unequip a player's trinket back into the stash.
#[tauri::command]
pub fn casino_unequip_trinket(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, _meta| run.unequip_trinket(player_id))
}

/// Buy one of the peddler's rotating trinkets.
#[tauri::command]
pub fn casino_buy_trinket(
    state: State<'_, Mutex<AppState>>,
    trinket_id: String,
) -> Result<CasinoRunView, String> {
    let trinket = TrinketId::from_code(&trinket_id)
        .ok_or_else(|| format!("unknown trinket: {trinket_id}"))?;
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, _meta| run.buy_trinket(trinket))
}

/// Pick one of three Boss relics after a Boss victory.
#[tauri::command]
pub fn casino_pick_boss_trinket(
    state: State<'_, Mutex<AppState>>,
    trinket_id: String,
) -> Result<CasinoRunView, String> {
    let trinket = TrinketId::from_code(&trinket_id)
        .ok_or_else(|| format!("unknown trinket: {trinket_id}"))?;
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, _meta| run.pick_boss_trinket(trinket))
}

/// Apply a Surgeon's Tent treatment to a player (or relight a Torch).
#[tauri::command]
pub fn casino_surgeon_treat(
    state: State<'_, Mutex<AppState>>,
    player_id: Option<u32>,
    treatment: String,
) -> Result<CasinoRunView, String> {
    let treatment = SurgeonTreatment::from_code(&treatment)
        .ok_or_else(|| format!("unknown treatment: {treatment}"))?;
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, _meta| {
        run.surgeon_treat(player_id, treatment).map(|_| ())
    })
}

/// Feed a player to the Blood Altar for a dark pact (max once per visit).
#[tauri::command]
pub fn casino_blood_altar_pact(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
    pact: String,
) -> Result<CasinoRunView, String> {
    let pact =
        BloodPactKind::from_code(&pact).ok_or_else(|| format!("unknown blood pact: {pact}"))?;
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, _meta| {
        run.blood_altar_pact(player_id, pact).map(|_| ())
    })
}

/// Leave the camp and advance to the next fixture (or Endless).
#[tauri::command]
pub fn casino_advance_next_match(
    state: State<'_, Mutex<AppState>>,
) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, meta| run.advance_next_match(meta))
}

/// Pre-match lineup and tactics tweak for the active Chaos run.
#[tauri::command]
pub fn casino_update_lineup_tactics(
    state: State<'_, Mutex<AppState>>,
    tactics: LiveTacticsRequest,
    lineup: Option<Vec<u32>>,
) -> Result<CasinoRunView, String> {
    let parsed = parse_live_tactics(&tactics)?;
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, _meta| {
        run.update_lineup_tactics(Some(parsed), lineup)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::casino_dto::{hub_view, run_view};
    use sim_core::casino::start_run;

    #[test]
    fn chaos_dto_and_live_setup_build_from_a_real_run() {
        let mut meta = CasinoMeta::default();
        let run = start_run(&mut meta, StarterArchetype::PenalLegion, 42).expect("run");
        let hub = hub_view(&meta, Some(&run));
        assert_eq!(hub.compendium.classes_total, 12);
        assert_eq!(hub.compendium.trinkets_total, 24);
        assert_eq!(hub.compendium.quirks_total, 12);
        assert_eq!(hub.challenge_total, 24);
        assert!(hub.active_run.is_some());
        let view = run_view(&run, &meta);
        assert_eq!(view.squad.len(), 15);
        assert_eq!(view.starters.len(), 11);
        assert_eq!(view.phase, "pre_match");
        assert!(view.opponent.is_some());
        assert_eq!(view.tavern_tier, 1);
        assert!(view
            .blood_bonds
            .iter()
            .any(|bond| bond.kind == "sworn_brethren"));
        let run_json = serde_json::to_string(&view).expect("run view serializes");
        assert!(run_json.contains("\"phase\":\"pre_match\""));
        assert!(run_json.contains("\"archetypeIcon\""));

        let setup = run.match_setup().expect("match setup");
        let live_setup = live_setup_for_casino(&setup);
        let mut session = MatchSession::new(setup.config.clone()).expect("session");
        session.advance_to(10).expect("step");
        let overlay = casino_live_overlay(&run, &setup, &session);
        assert_eq!(overlay.match_number, 1);
        assert_eq!(overlay.hearts, 3);
        let live_view =
            live_match_view_with_casino(&live_setup, &session, false, false, Some(overlay));
        assert!(live_view.casino.is_some());
        assert_eq!(live_view.max_substitutions, 5);
        assert!(live_view.fixture_id >= 900_000);
        let live_json = serde_json::to_string(&live_view).expect("live view serializes");
        assert!(live_json.contains("\"casino\":{"));
    }
}
