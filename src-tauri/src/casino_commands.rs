//! Typed Tauri commands for the standalone Casino Mode.

use std::collections::BTreeMap;
use std::sync::Mutex;

use tauri::State;

use sim_core::casino::{
    abandon_run, start_run_with_modifiers, BoosterKind, CasinoMatchSetup, CasinoMeta, CasinoRun,
    PackTier, PerkId, RunModifier, RunPhase, StarterArchetype, TonicKind,
};
use sim_core::{
    derive_club_visual_identity_with_name, ClubColors, Color, GameDate, LiveMatchSetup,
    MatchSession, TeamSide,
};

use crate::casino_dto::{casino_live_overlay, hub_view, run_view, CasinoHubView, CasinoRunView};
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
            .ok_or_else(|| "no active Casino run".to_string())?;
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
        format!(
            "Casino Endless · #{}",
            setup.match_number.saturating_sub(15)
        )
    } else {
        format!("Casino Gauntlet · Match {} / 15", setup.match_number)
    };
    let venue_name = match &setup.opponent_title {
        Some(title) if setup.is_boss => format!("RNGezus Arena · {title}"),
        _ => "RNGezus Arena · Casino Mode".to_string(),
    };
    LiveMatchSetup {
        fixture_id: 900_000u32.saturating_add(setup.match_number),
        league_id: 0,
        league_name,
        matchday: setup.match_number.min(u32::from(u16::MAX)) as u16,
        season_start_year: 2025,
        date: GameDate::new(2025, 8, 1).expect("casino date is valid"),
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
        .ok_or_else(|| "no active Casino run".to_string())?;
    let live = state
        .casino_live
        .as_ref()
        .ok_or_else(|| "no Casino live match is in progress".to_string())?;
    let overlay = casino_live_overlay(run, &live.casino_setup, &live.session);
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
                player.overall = Some(squad_player.overall());
                player.mutation_label = squad_player.mutation_label.clone();
            }
        }
    }
    Ok(view)
}

/// Hub payload: active run summary, Codex discovery, Challenges, Hall of Fame.
#[tauri::command]
pub fn casino_get_hub(state: State<'_, Mutex<AppState>>) -> Result<CasinoHubView, String> {
    let state = lock_state(&state)?;
    Ok(hub_view(&state.casino_meta, state.casino_run.as_ref()))
}

/// Start a fresh run with a selected starter archetype and seed.
#[tauri::command]
pub fn casino_start_run(
    state: State<'_, Mutex<AppState>>,
    archetype_id: String,
    seed: u64,
    run_modifiers: Vec<String>,
) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    if state.casino_run.is_some() {
        return Err("an active Casino run is already in progress".to_string());
    }
    let archetype = StarterArchetype::from_code(&archetype_id)
        .ok_or_else(|| format!("unknown archetype: {archetype_id}"))?;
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
        .ok_or_else(|| "no active Casino run".to_string())?;
    Ok(run_view(run, &state.casino_meta))
}

/// Create/resume the live Casino session for the current pre-match fixture.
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
        return Err("finish the current Casino match first".to_string());
    }
    let setup = {
        let run = state
            .casino_run
            .as_ref()
            .ok_or_else(|| "no active Casino run".to_string())?;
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

/// Current live Casino snapshot, if a session exists.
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

/// Pause the Casino match clock.
#[tauri::command]
pub fn casino_pause_live_match(state: State<'_, Mutex<AppState>>) -> Result<LiveMatchView, String> {
    let mut state = lock_state(&state)?;
    {
        let live = state
            .casino_live
            .as_mut()
            .ok_or_else(|| "no Casino live match is in progress".to_string())?;
        live.paused = true;
    }
    live_view_for_state(&state)
}

/// Resume the Casino match clock (unless full time).
#[tauri::command]
pub fn casino_resume_live_match(
    state: State<'_, Mutex<AppState>>,
) -> Result<LiveMatchView, String> {
    let mut state = lock_state(&state)?;
    {
        let live = state
            .casino_live
            .as_mut()
            .ok_or_else(|| "no Casino live match is in progress".to_string())?;
        if !live.session.is_finished() {
            live.paused = false;
        }
    }
    live_view_for_state(&state)
}

/// Step the live Casino match by a number of minutes, pausing at half-time.
#[tauri::command]
pub fn casino_step_live_match(
    state: State<'_, Mutex<AppState>>,
    minutes: u8,
) -> Result<LiveMatchView, String> {
    let mut state = lock_state(&state)?;
    {
        let live = state
            .casino_live
            .as_mut()
            .ok_or_else(|| "no Casino live match is in progress".to_string())?;
        if live.session.is_finished() {
            live.paused = true;
        } else if live.paused {
            return Err("the match is paused; press play to continue".to_string());
        } else {
            let before = live.session.minute();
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
            if live.session.minute() >= 45 && before < 45 {
                live.paused = true;
            }
            if live.session.is_finished() {
                live.paused = true;
            }
        }
    }
    live_view_for_state(&state)
}

/// Change in-match Casino tactics.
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
            .ok_or_else(|| "no Casino live match is in progress".to_string())?;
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
            .ok_or_else(|| "no Casino live match is in progress".to_string())?;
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

/// Simulate the remainder of the live Casino match to full time without committing.
#[tauri::command]
pub fn casino_instant_result_live_match(
    state: State<'_, Mutex<AppState>>,
) -> Result<LiveMatchView, String> {
    let mut state = lock_state(&state)?;
    {
        let live = state
            .casino_live
            .as_mut()
            .ok_or_else(|| "no Casino live match is in progress".to_string())?;
        if !live.session.is_finished() {
            live.paused = false;
            live.session.resume();
            let max_minute = live.session.max_minute();
            live.session
                .advance_to(max_minute)
                .map_err(|error| error.to_string())?;
        }
        live.paused = true;
    }
    live_view_for_state(&state)
}

/// Commit the finished match: payouts, Hearts, draft offers, Challenges, and
/// once a run ends, persistence cleanup. If no live session exists yet (Instant
/// Result from the pre-match screen), the fixture is simulated deterministically
/// first.
#[tauri::command]
pub fn casino_finish_match(state: State<'_, Mutex<AppState>>) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    let live_state = state.casino_live.take();
    let mut run = state
        .casino_run
        .take()
        .ok_or_else(|| "no active Casino run".to_string())?;
    let session = match live_state {
        Some(live) => live.session,
        None => {
            if run.phase != RunPhase::PreMatch {
                return Err("no Casino match is in progress".to_string());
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
        return Err("no active Casino run".to_string());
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

/// Accept the Gauntlet victory and proceed to the Match 15 draft/shop before
/// Endless #1.
#[tauri::command]
pub fn casino_enter_endless(state: State<'_, Mutex<AppState>>) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, meta| run.enter_endless(meta))
}

/// Pick one of the three Level-Up Draft offers, including ready Evolutions.
#[tauri::command]
pub fn casino_pick_draft_perk(
    state: State<'_, Mutex<AppState>>,
    perk_id: String,
) -> Result<CasinoRunView, String> {
    let perk = PerkId::from_code(&perk_id).ok_or_else(|| format!("unknown perk: {perk_id}"))?;
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, meta| {
        run.pick_draft_perk(meta, perk).map(|_| ())
    })
}

/// Buy a Mystery Player Pack in the post-match shop.
#[tauri::command]
pub fn casino_buy_pack(
    state: State<'_, Mutex<AppState>>,
    tier: String,
) -> Result<CasinoRunView, String> {
    let tier = PackTier::from_code(&tier).ok_or_else(|| format!("unknown pack tier: {tier}"))?;
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, meta| run.buy_pack(meta, tier))
}

/// Choose one player from the opened Mystery Pack.
#[tauri::command]
pub fn casino_pick_pack_player(
    state: State<'_, Mutex<AppState>>,
    index: usize,
) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, _meta| {
        run.pick_pack_player(index).map(|_| ())
    })
}

/// Spin the Mutation Wheel for one squad player.
#[tauri::command]
pub fn casino_spin_mutation(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, meta| {
        run.spin_mutation(meta, player_id).map(|_| ())
    })
}

/// Buy +1 level on an owned non-maxed base perk in the shop.
#[tauri::command]
pub fn casino_buy_perk_level(
    state: State<'_, Mutex<AppState>>,
    perk_id: String,
) -> Result<CasinoRunView, String> {
    let perk = PerkId::from_code(&perk_id).ok_or_else(|| format!("unknown perk: {perk_id}"))?;
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, meta| run.buy_perk_level(meta, perk))
}

/// Redeem a Fortress clean-sheet token for a free Perk Level-Up.
#[tauri::command]
pub fn casino_redeem_perk_level_token(
    state: State<'_, Mutex<AppState>>,
    perk_id: String,
) -> Result<CasinoRunView, String> {
    let perk = PerkId::from_code(&perk_id).ok_or_else(|| format!("unknown perk: {perk_id}"))?;
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, meta| {
        run.redeem_perk_level_token(meta, perk)
    })
}

/// Buy a guaranteed +2 to a squad player's 3 key attributes.
#[tauri::command]
pub fn casino_buy_stat_clinic(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, meta| {
        run.buy_stat_clinic(meta, player_id).map(|_| ())
    })
}

/// Cleanse a negative Cursed Knees mutation off a squad player.
#[tauri::command]
pub fn casino_cleanse_curse(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, meta| {
        run.cleanse_curse(meta, player_id).map(|_| ())
    })
}

/// Spin the Mutation Wheel with Insured Spin safety (+150 Chips).
#[tauri::command]
pub fn casino_spin_mutation_insured(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, meta| {
        run.spin_mutation_insured(meta, player_id).map(|_| ())
    })
}

/// Buy a rotating one-match booster for the next fixture.
#[tauri::command]
pub fn casino_buy_booster(
    state: State<'_, Mutex<AppState>>,
    kind: String,
) -> Result<CasinoRunView, String> {
    let kind = BoosterKind::from_code(&kind).ok_or_else(|| format!("unknown booster: {kind}"))?;
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, meta| run.buy_booster(meta, kind))
}

/// Reroll the pending Level-Up Draft offers for escalating Chips.
#[tauri::command]
pub fn casino_shop_reroll(state: State<'_, Mutex<AppState>>) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, meta| run.reroll_draft(meta))
}

/// Buy a Stamina Tonic ("stamina") or Medical Heart ("heart").
#[tauri::command]
pub fn casino_buy_tonic(
    state: State<'_, Mutex<AppState>>,
    tonic: String,
) -> Result<CasinoRunView, String> {
    let tonic = TonicKind::from_code(&tonic).ok_or_else(|| format!("unknown tonic: {tonic}"))?;
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, meta| run.buy_tonic(meta, tonic))
}

/// Leave the post-match shop and advance to the next fixture (or Endless).
#[tauri::command]
pub fn casino_advance_next_match(
    state: State<'_, Mutex<AppState>>,
) -> Result<CasinoRunView, String> {
    let mut state = lock_state(&state)?;
    casino_run_mutation(&mut state, |run, meta| run.advance_next_match(meta))
}

/// Pre-match lineup and tactics tweak for the active Casino run.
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
    fn casino_dto_and_live_setup_build_from_a_real_run() {
        let mut meta = CasinoMeta::default();
        let run = start_run(&mut meta, StarterArchetype::PaceMerchants, 42).expect("run");
        let hub = hub_view(&meta, Some(&run));
        assert_eq!(hub.codex_total, 32);
        assert_eq!(hub.challenge_total, 24);
        assert_eq!(hub.modifiers.len(), 5);
        assert!(hub.active_run.is_some());
        let view = run_view(&run, &meta);
        assert_eq!(view.squad.len(), 18);
        assert_eq!(view.starters.len(), 11);
        assert_eq!(view.phase, "pre_match");
        assert!(view.opponent.is_some());
        assert!(view.perks.iter().any(|perk| perk.id == "rocket_boots"));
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
