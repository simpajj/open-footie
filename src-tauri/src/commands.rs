//! Tauri commands for the career loop.
//!
//! Every command is thin: lock one career, call typed `sim-core`/`db` APIs,
//! mirror the result into a Specta DTO, and let the generated TypeScript do the
//! rest. No simulation or SQL lives here.

use std::sync::{Arc, Mutex};

use db::{LiveMatchRecord, LoadedGame};
use sim_core::{
    Game, LiveMatchSetup, MatchResult, MatchSession, MatchTeam, Mentality, NewGameConfig,
    PassingStyle, Pressing, ScoutingAssignment, StaffRole, TeamSide,
};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::advance;
use crate::analytics_dto::{self, ClubAnalyticsView};
use crate::career_dto::{
    self, ClubView, CupsView, FixtureView, LeagueSummaryView, MatchReportView, PlayerProfileView,
    PlayerSearchFilter, PlayerSummaryView, PositionView, SquadView, TacticsRequest, TacticsView,
};
use crate::dynamism_dto::{self, BoardChapterStateView};
use crate::editor::persist_current_game;
use crate::federation_dto::{self, LeagueTacticalLandscapeView};
use crate::game_dto::{
    AdvanceReportView, ClubFinanceSummaryView, DeleteSaveResultView, GameView, InboxItemView,
    LeagueLeadersView, LeagueTableView, NewGameRequest, PendingFixtureView, SaveSummaryView,
    WorldOptionsView, WorldSearchResultView,
};
use crate::hover_dto::{self, ClubPreviewView, PlayerPreviewView};
use crate::identity_dto::{
    self, ClubIdentityHistoryView, ClubIdentityView, UpdateClubIdentityRequest,
};
use crate::live_dto::{
    self, LiveMatchView, LiveSubstitutionRequest, LiveTacticsRequest, StartLiveMatchRequest,
};
use crate::operations_dto::{
    self, AcademySquadView, ClubOperationsView, HireStaffRequest, StaffRoleView, StaffView,
    StartFacilityUpgradeRequest,
};
use crate::preview;
use crate::startup::seed_welcome_inbox;
use crate::state::{AdvanceControl, AppState, LiveMatchState, PreviewCache};
use crate::stats_dto::{self, LeagueClubStatRowView, LeaguePlayerStatRowView};
use crate::status::{build_status, AppStatus};
use crate::storyline_dto::{self, ClubMuseumView, JobOfferView};
use crate::transfer_dto::{
    self, BosmanApproachRequest, CreateWishlistBriefRequest, LoanOfferRequest, LoanOfferResponse,
    LoanOptionRequest, RejectAllOffersRequest, ScoutRequest, ScoutingAssignmentRequest,
    TransferBidRequest, TransferListRequest, TransferMarketView, TransferOfferResponse,
};
use crate::world_pack_dto::{
    ExportWorldPackRequest, ImportWorldPackRequest, WorldPackExportView, WorldPackImportView,
};

/// Extra unattached players generated for the desktop scouting database. The
/// 120 clubs keep their normal 22-man squads, so the search screen has 10,040
/// real, inspectable players while headless soaks stay compact at roughly 3,650.
pub const UI_FREE_AGENTS: usize = 7_400;

fn pending_fixture_view(game: &Game) -> Option<PendingFixtureView> {
    let next = game.next_user_fixture()?;
    (next.date == game.date).then(|| PendingFixtureView::from(next))
}

fn live_view(live: &LiveMatchState) -> LiveMatchView {
    live_dto::live_match_view(&live.setup, &live.session, live.paused, live.committed)
}

fn require_live(live_match: &Option<LiveMatchState>) -> Result<&LiveMatchState, String> {
    live_match
        .as_ref()
        .ok_or_else(|| "no live match is in progress".to_string())
}

/// Return the simulation and database status.
#[tauri::command]
pub fn get_app_status(state: State<'_, Mutex<AppState>>) -> Result<AppStatus, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    build_status(&state.game, &state.database).map_err(|error| error.to_string())
}

/// Generate a fresh world and start a career.
#[tauri::command]
pub fn new_game(
    state: State<'_, Mutex<AppState>>,
    request: NewGameRequest,
) -> Result<GameView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let game = Game::new_with_free_agents(
        NewGameConfig {
            seed: request.seed,
            manager_name: request.manager_name,
            user_club_id: request.club_id,
            season_start_year: request.season_start_year,
            editor_enabled: request.editor_enabled,
        },
        UI_FREE_AGENTS,
    )
    .map_err(|error| error.to_string())?;
    state.game = game;
    state.game.manager_nationality = normalize_nationality(request.manager_nationality);
    seed_welcome_inbox(&mut state.game);
    state.save_id = None;
    state.save_name = None;
    state.live_match = None;
    state.preview_cache.clear();
    state
        .database
        .clear_live_match_reports()
        .map_err(|error| error.to_string())?;
    // A new career gets a real SQLite slot immediately, so editor writes and
    // world-pack export work before the manager presses Save for the first time.
    persist_current_game(&mut state)?;
    Ok(GameView::from(&state.game))
}

/// Load a career by save id.
#[tauri::command]
pub fn load_game(state: State<'_, Mutex<AppState>>, save_id: i64) -> Result<GameView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let LoadedGame { summary, game } = state
        .database
        .load_game(save_id)
        .map_err(|error| error.to_string())?;
    state.game = game;
    state.save_id = Some(summary.id);
    state.save_name = Some(summary.name);
    state.live_match = None;
    state.preview_cache.clear();
    Ok(GameView::from(&state.game))
}

/// Save the live career under a name. Reusing a name updates the same slot.
#[tauri::command]
pub fn save_game(
    state: State<'_, Mutex<AppState>>,
    name: String,
) -> Result<SaveSummaryView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let summary = {
        let AppState { game, database, .. } = &mut *state;
        database
            .save_game(&name, game)
            .map_err(|error| error.to_string())?
    };
    state.save_id = Some(summary.id);
    state.save_name = Some(summary.name.clone());
    Ok(SaveSummaryView::from(summary))
}

struct AdvanceSlot(Arc<AdvanceControl>);

impl Drop for AdvanceSlot {
    fn drop(&mut self) {
        self.0.finish();
    }
}

/// Advance the career on a background worker and stream `sim://progress`.
fn run_advance(app: &AppHandle, defer_user_match: bool) -> Result<AdvanceReportView, String> {
    let control = app.state::<Arc<AdvanceControl>>().inner().clone();
    if !control.try_start() {
        return Err("the calendar is already advancing".to_string());
    }
    let _slot = AdvanceSlot(control.clone());

    let state = app.state::<Mutex<AppState>>();
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;

    let AppState {
        game,
        database,
        auto_save_enabled,
        ..
    } = &mut *state;
    let outcome = advance::advance_career(
        game,
        database,
        *auto_save_enabled,
        defer_user_match,
        &control,
        |progress| {
            if let Err(error) = app.emit("sim://progress", &progress) {
                eprintln!("warning: could not emit sim progress: {error}");
            }
        },
    )?;
    let pending_match = pending_fixture_view(game);
    let report = AdvanceReportView::from_report(
        game,
        outcome.report,
        outcome.auto_saved.map(SaveSummaryView::from),
        pending_match,
    );
    drop(state);
    Ok(report)
}

/// Advance until the next actionable stop: match, injury, bid, month, or season.
/// The simulation runs on a blocking worker thread. The invoke resolves with the
/// final report while `sim://progress` events keep the Processing overlay alive.
#[tauri::command]
pub async fn advance_day(app: AppHandle) -> Result<AdvanceReportView, String> {
    tauri::async_runtime::spawn_blocking(move || run_advance(&app, false))
        .await
        .map_err(|error| error.to_string())?
}

/// Advance to the user's next kick-off without playing it. Background fixtures
/// on the matchday are committed, but the user's fixture stays open so the live
/// session can own it. This is the header Continue used by the matchday UI;
/// `advance_day` remains the instant-simulation path.
#[tauri::command]
pub async fn advance_to_matchday(app: AppHandle) -> Result<AdvanceReportView, String> {
    tauri::async_runtime::spawn_blocking(move || run_advance(&app, true))
        .await
        .map_err(|error| error.to_string())?
}

/// Ask the background Continue worker to stop after the day it is processing.
#[tauri::command]
pub fn cancel_advance(control: State<'_, Arc<AdvanceControl>>) -> bool {
    control.request_cancel()
}

/// Apply pre-match-only tactics and lineup adjustments to the in-memory match
/// setup without touching the career's saved defaults.
fn prepare_live_setup(
    game: &Game,
    request: &StartLiveMatchRequest,
) -> Result<LiveMatchSetup, String> {
    let mut setup = game
        .live_match_setup(request.fixture_id)
        .map_err(|error| error.to_string())?;
    if request.tactics.is_none() && request.lineup.is_none() {
        return Ok(setup);
    }
    let side = setup.user_side;
    let current = match side {
        TeamSide::Home => &setup.config.home,
        TeamSide::Away => &setup.config.away,
    };
    let tactics = match &request.tactics {
        Some(request) => live_dto::parse_live_tactics(request)?,
        None => current.tactics,
    };
    let starters = match &request.lineup {
        Some(lineup) => {
            if let Some(injured) = lineup.iter().find(|player_id| game.is_injured(**player_id)) {
                return Err(format!("player {injured} is injured and cannot start"));
            }
            lineup.clone()
        }
        None => current.starters.clone(),
    };
    let mut updated = MatchTeam::new(
        current.club_id,
        current.name.clone(),
        tactics,
        current.players.clone(),
        starters,
    )
    .map_err(|error| error.to_string())?;
    updated.captain_id = current.captain_id;
    updated.vice_captain_id = current.vice_captain_id;
    updated.pair_starts = current.pair_starts.clone();
    match side {
        TeamSide::Home => setup.config.home = updated,
        TeamSide::Away => setup.config.away = updated,
    }
    Ok(setup)
}

/// Start, or re-open, the live session for the user's pending fixture.
#[tauri::command]
pub fn start_live_match(
    state: State<'_, Mutex<AppState>>,
    request: StartLiveMatchRequest,
) -> Result<LiveMatchView, String> {
    let fixture_id = request.fixture_id;
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;

    if let Some(live) = &state.live_match {
        if live.setup.fixture_id == fixture_id {
            return Ok(live_view(live));
        }
        if !live.committed {
            return Err(
                "another live match is still in progress; finish it before kick-off".to_string(),
            );
        }
    }

    let persist_tactics = request.tactics.is_none();
    let setup = prepare_live_setup(&state.game, &request)?;
    let session = MatchSession::new(setup.config.clone()).map_err(|error| error.to_string())?;
    state.live_match = Some(LiveMatchState {
        setup,
        session,
        paused: false,
        committed: false,
        persist_tactics,
    });
    Ok(live_view(
        state.live_match.as_ref().expect("live match was just set"),
    ))
}

/// The current live snapshot, if a session exists.
#[tauri::command]
pub fn get_live_match_state(
    state: State<'_, Mutex<AppState>>,
) -> Result<Option<LiveMatchView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(state.live_match.as_ref().map(live_view))
}

/// Pause the match before tactics or substitutions.
#[tauri::command]
pub fn pause_live_match(state: State<'_, Mutex<AppState>>) -> Result<LiveMatchView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let live = require_live(&state.live_match)?;
    if !live.committed {
        state.live_match.as_mut().expect("checked above").paused = true;
    }
    Ok(live_view(state.live_match.as_ref().expect("checked above")))
}

/// Resume from a pause or half-time.
#[tauri::command]
pub fn resume_live_match(state: State<'_, Mutex<AppState>>) -> Result<LiveMatchView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let live = state
        .live_match
        .as_mut()
        .ok_or_else(|| "no live match is in progress".to_string())?;
    if !live.committed && !live.session.is_finished() {
        live.paused = false;
    }
    Ok(live_view(live))
}

/// Advance the live match by a number of minutes without crossing half-time.
/// Crossing minute 45 always stops for the interval, so a fast ticker cannot
/// skip the window where the manager is allowed to intervene.
#[tauri::command]
pub fn advance_live_match(
    state: State<'_, Mutex<AppState>>,
    minutes: u8,
) -> Result<LiveMatchView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let finished = {
        let live = state
            .live_match
            .as_mut()
            .ok_or_else(|| "no live match is in progress".to_string())?;
        if live.committed || live.session.is_finished() {
            return Ok(live_view(live));
        }
        if live.paused {
            return Err("the match is paused; press play to continue".to_string());
        }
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
        live.session.is_finished()
    };

    if finished {
        commit_live(&mut state)
    } else {
        Ok(live_view(
            state.live_match.as_ref().expect("live match checked above"),
        ))
    }
}

/// Change formation, mentality, passing, pressing, or marking. Instructions apply from
/// the next simulated minute, so the match can keep running.
#[tauri::command]
pub fn set_live_tactics(
    state: State<'_, Mutex<AppState>>,
    request: LiveTacticsRequest,
) -> Result<LiveMatchView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let live = state
        .live_match
        .as_mut()
        .ok_or_else(|| "no live match is in progress".to_string())?;
    if live.committed {
        return Err("the match is already finished".to_string());
    }
    let tactics = live_dto::parse_live_tactics(&request)?;
    live.session
        .apply_tactics(live.setup.user_side, tactics)
        .map_err(|error| error.to_string())?;
    Ok(live_view(live))
}

/// Make one of the five allowed substitutions while paused. The UI pauses
/// automatically when the manager opens the substitution picker.
#[tauri::command]
pub fn substitute_live(
    state: State<'_, Mutex<AppState>>,
    request: LiveSubstitutionRequest,
) -> Result<LiveMatchView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let live = state
        .live_match
        .as_mut()
        .ok_or_else(|| "no live match is in progress".to_string())?;
    if live.committed {
        return Err("the match is already finished".to_string());
    }
    if !live.paused {
        return Err("pause the match before making a substitution".to_string());
    }
    live.session
        .substitute(live.setup.user_side, request.player_off, request.player_on)
        .map_err(|error| error.to_string())?;
    Ok(live_view(live))
}

/// Simulated-assistant decisions used when the manager leaves the rest of a
/// match to the bench: react to the score and rotate tired or injured starters.
fn assistant_manager_tick(live: &mut LiveMatchState, assistant_rating: u8) {
    if live.session.is_finished() {
        return;
    }
    let side = live.setup.user_side;
    let minute = live.session.minute();
    let (goals_for, goals_against) = match side {
        TeamSide::Home => (live.session.score().0, live.session.score().1),
        TeamSide::Away => (live.session.score().1, live.session.score().0),
    };

    let current = live.session.tactics(side);
    let mut next = current;
    if minute >= 60 {
        if goals_for < goals_against {
            next.mentality = Mentality::Attacking;
            next.pressing = Pressing::High;
            next.passing = PassingStyle::Direct;
        } else if goals_for > goals_against && minute >= 75 {
            next.mentality = Mentality::Defensive;
            next.pressing = Pressing::Low;
            next.passing = PassingStyle::Short;
        } else if goals_for == goals_against && minute >= 80 {
            next.mentality = Mentality::Attacking;
            next.pressing = Pressing::High;
            next.passing = PassingStyle::Direct;
        }
    }
    if next != current {
        let _ = live.session.apply_tactics(side, next);
    }

    if live.session.substitutions_left(side) == 0 {
        return;
    }
    let _ = live.session.smart_auto_substitute(side, assistant_rating);
}

/// Simulate the remainder in one call and commit the final numbers. The
/// assistant manager takes over the touchline at half-time and regular
/// second-half checkpoints, making tactical and substitution decisions.
#[tauri::command]
pub fn instant_result_live_match(
    state: State<'_, Mutex<AppState>>,
) -> Result<LiveMatchView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let assistant_rating = {
        let live = state
            .live_match
            .as_ref()
            .ok_or_else(|| "no live match is in progress".to_string())?;
        if live.committed {
            return Ok(live_view(live));
        }
        let user_club_id = match live.setup.user_side {
            TeamSide::Home => live.setup.home_club_id,
            TeamSide::Away => live.setup.away_club_id,
        };
        state
            .game
            .staff_rating(user_club_id, StaffRole::AssistantManager)
    };
    let finished = {
        let live = state
            .live_match
            .as_mut()
            .ok_or_else(|| "no live match is in progress".to_string())?;
        if live.committed {
            return Ok(live_view(live));
        }
        live.paused = false;
        live.session.resume();
        // In-match assistant decisions must not replace the club's saved
        // default tactics at full time.
        live.persist_tactics = false;
        let max_minute = live.session.max_minute();
        let mut checkpoints = vec![15u8, 30, 45, 50, 55, 60, 65, 70, 75, 80, 85];
        if max_minute > 90 {
            checkpoints.extend([90, 95, 100, 105, 110, 115]);
        }
        checkpoints.push(max_minute);

        assistant_manager_tick(live, assistant_rating);
        for target in checkpoints {
            if live.session.minute() >= target {
                continue;
            }
            live.session
                .advance_to(target)
                .map_err(|error| error.to_string())?;
            assistant_manager_tick(live, assistant_rating);
        }
        live.paused = true;
        live.session.is_finished()
    };
    if finished {
        commit_live(&mut state)
    } else {
        Err("the match did not reach full time".to_string())
    }
}

/// Build the pre-match header, form, and projected XIs without starting the
/// clock or creating a live session.
#[tauri::command]
pub fn get_match_preview(
    state: State<'_, Mutex<AppState>>,
    fixture_id: u32,
) -> Result<preview::MatchPreviewView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    preview::match_preview(&state.game, fixture_id)
}

/// Read a finished live snapshot persisted in SQLite.
#[tauri::command]
pub fn get_live_match_report(
    state: State<'_, Mutex<AppState>>,
    fixture_id: u32,
) -> Result<Option<LiveMatchView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let record = state
        .database
        .load_live_match_report(fixture_id)
        .map_err(|error| error.to_string())?;
    let Some(record) = record else {
        return Ok(None);
    };
    // An archive is only valid for the current timeline. Guards against a save
    // that was rolled back, or another career that reused deterministic ids.
    let current = state.game.world.fixtures.iter().find(|fixture| {
        fixture.id == fixture_id
            && fixture.season_start_year == record.season_start_year
            && fixture.date.to_iso() == record.match_date
            && fixture.home_club_id == record.home_club_id
            && fixture.away_club_id == record.away_club_id
            && fixture.result
                == Some(MatchResult {
                    home_goals: record.home_goals,
                    away_goals: record.away_goals,
                })
    });
    if current.is_none() {
        return Ok(None);
    }
    serde_json::from_str(&record.payload_json)
        .map(Some)
        .map_err(|error| format!("corrupt live report: {error}"))
}

fn commit_live(state: &mut AppState) -> Result<LiveMatchView, String> {
    let AppState {
        game,
        database,
        live_match,
        ..
    } = state;
    let live = live_match
        .as_mut()
        .ok_or_else(|| "no live match is in progress".to_string())?;
    if live.committed {
        return Ok(live_view(live));
    }
    let report = live.session.report();
    if !report.finished {
        return Err("the match has not reached full time".to_string());
    }
    let setup = &live.setup;
    let final_tactics = live
        .persist_tactics
        .then(|| live.session.tactics(setup.user_side));
    game.commit_live_match(
        setup.fixture_id,
        report,
        setup.config.home.clone(),
        setup.config.away.clone(),
        final_tactics,
    )
    .map_err(|error| error.to_string())?;
    live.committed = true;

    let view = live_view(live);
    let record = LiveMatchRecord {
        fixture_id: setup.fixture_id,
        season_start_year: setup.season_start_year,
        match_date: setup.date.to_iso(),
        home_club_id: setup.home_club_id,
        away_club_id: setup.away_club_id,
        home_goals: view.home.score,
        away_goals: view.away.score,
        seed: setup.config.seed,
        payload_json: serde_json::to_string(&view)
            .map_err(|error| format!("could not serialise the live report: {error}"))?,
        created_at: String::new(),
        updated_at: String::new(),
    };
    let snapshot = database.save_live_match_report(&record);
    let saved = database.auto_save_game(game);
    snapshot.map_err(|error| error.to_string())?;
    saved.map_err(|error| error.to_string())?;
    Ok(view)
}

/// The newest inbox items, newest first.
#[tauri::command]
pub fn get_inbox(
    state: State<'_, Mutex<AppState>>,
    limit: Option<u32>,
) -> Result<Vec<InboxItemView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let limit = limit.unwrap_or(50).clamp(1, 250) as usize;
    Ok(state
        .game
        .recent_inbox(limit)
        .into_iter()
        .map(|item| InboxItemView::from_game(&state.game, item))
        .collect())
}

/// The current table for any loaded league.
#[tauri::command]
pub fn get_league_table(
    state: State<'_, Mutex<AppState>>,
    league_id: u32,
) -> Result<LeagueTableView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .league_table(league_id)
        .map(|table| LeagueTableView::from_game(&state.game, table))
        .ok_or_else(|| format!("league {league_id} is not loaded"))
}

/// The user's squad with condition, morale, form, ratings, and values.
#[tauri::command]
pub fn get_squad(state: State<'_, Mutex<AppState>>) -> Result<SquadView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(career_dto::squad_view(&state.game))
}

/// Club facilities, backroom staff, and the available staff market.
#[tauri::command]
pub fn get_club_operations(
    state: State<'_, Mutex<AppState>>,
    club_id: u32,
) -> Result<ClubOperationsView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    operations_dto::club_operations(&state.game, club_id)
}

/// One staff member's profile by id.
#[tauri::command]
pub fn get_staff(state: State<'_, Mutex<AppState>>, staff_id: u32) -> Result<StaffView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    operations_dto::staff_profile(&state.game, staff_id)
}

/// Free agents and poachable staff, optionally filtered by role or name.
#[tauri::command]
pub fn get_available_staff(
    state: State<'_, Mutex<AppState>>,
    role: Option<StaffRoleView>,
    query: Option<String>,
) -> Result<Vec<StaffView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(operations_dto::filter_available_staff(
        &state.game,
        state.game.user_club_id,
        role,
        query,
    ))
}

/// Hire or replace a staff member. Poaching pays a small compensation fee.
#[tauri::command]
pub fn hire_staff(
    state: State<'_, Mutex<AppState>>,
    request: HireStaffRequest,
) -> Result<ClubOperationsView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let club_id = state.game.user_club_id;
    state
        .game
        .hire_staff(request.staff_id, club_id)
        .map_err(|error| error.to_string())?;
    operations_dto::club_operations(&state.game, club_id)
}

/// Release one of the user's staff members to the open market.
#[tauri::command]
pub fn release_staff(
    state: State<'_, Mutex<AppState>>,
    staff_id: u32,
) -> Result<ClubOperationsView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let club_id = state.game.user_club_id;
    let member = state
        .game
        .world
        .staff
        .iter()
        .find(|member| member.id == staff_id)
        .ok_or_else(|| format!("staff member {staff_id} does not exist"))?;
    if member.club_id != Some(club_id) {
        return Err("that staff member does not work for your club".to_string());
    }
    state
        .game
        .release_staff(staff_id)
        .map_err(|error| error.to_string())?;
    operations_dto::club_operations(&state.game, club_id)
}

/// Start one construction project on the user's chosen track.
#[tauri::command]
pub fn start_facility_upgrade(
    state: State<'_, Mutex<AppState>>,
    request: StartFacilityUpgradeRequest,
) -> Result<ClubOperationsView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let club_id = state.game.user_club_id;
    state
        .game
        .start_facility_upgrade(club_id, request.track.parse())
        .map_err(|error| error.to_string())?;
    operations_dto::club_operations(&state.game, club_id)
}

/// The user's academy roster with youth form and a scouting assessment.
#[tauri::command]
pub fn get_academy_squad(state: State<'_, Mutex<AppState>>) -> Result<AcademySquadView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(operations_dto::academy_squad(&state.game))
}

/// Promote one academy player into the senior squad.
#[tauri::command]
pub fn promote_academy_player(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<AcademySquadView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .promote_academy_player(player_id)
        .map_err(|error| error.to_string())?;
    Ok(operations_dto::academy_squad(&state.game))
}

/// Release one academy player to free agency.
#[tauri::command]
pub fn release_academy_player(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<AcademySquadView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .release_academy_player(player_id)
        .map_err(|error| error.to_string())?;
    Ok(operations_dto::academy_squad(&state.game))
}

/// Full profile for one player, including attributes, contract, and injury.
#[tauri::command]
pub fn get_player(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<PlayerProfileView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    career_dto::player_profile(&state.game, player_id)
}

/// Every player in the world, used by the virtualised scouting screen.
#[tauri::command]
pub fn get_all_players(
    state: State<'_, Mutex<AppState>>,
) -> Result<Vec<PlayerSummaryView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(career_dto::all_players(&state.game))
}

/// Filtered Player Search rows with transfer interest and scouting status.
#[tauri::command]
pub fn search_players(
    state: State<'_, Mutex<AppState>>,
    filter: PlayerSearchFilter,
) -> Result<Vec<PlayerSummaryView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(career_dto::search_players(&state.game, &filter))
}

/// Transfer window, budget, live negotiations, bids, and scouting briefs.
#[tauri::command]
pub fn get_transfer_market(
    state: State<'_, Mutex<AppState>>,
) -> Result<TransferMarketView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Submit a bid and contract terms in one request. Free agents use fee 0.
#[tauri::command]
pub fn submit_transfer_bid(
    state: State<'_, Mutex<AppState>>,
    request: TransferBidRequest,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let role = transfer_dto::parse_role(&request.role)?;
    state
        .game
        .submit_transfer_bid_with_options(
            request.player_id,
            request.fee,
            request.wage,
            request.contract_years,
            role,
            request.sell_on_pct,
            request.release_clause,
        )
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Accept the single counter-offer attached to a negotiation.
#[tauri::command]
pub fn accept_transfer_counter(
    state: State<'_, Mutex<AppState>>,
    negotiation_id: u64,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .accept_transfer_counter(negotiation_id)
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Advance transfer deadline day to the next countdown beat.
#[tauri::command]
pub fn advance_deadline_beat(
    state: State<'_, Mutex<AppState>>,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .advance_deadline_beat()
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Skip the remaining deadline-day beats and close the transfer window.
#[tauri::command]
pub fn skip_transfer_deadline(
    state: State<'_, Mutex<AppState>>,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .skip_transfer_deadline()
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Accept or reject an incoming AI bid for one of the user's players.
#[tauri::command]
pub fn respond_transfer_offer(
    state: State<'_, Mutex<AppState>>,
    request: TransferOfferResponse,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .respond_to_transfer_offer(request.offer_id, request.accept)
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Transfer-list or unlist one of the user's players.
#[tauri::command]
pub fn set_transfer_listed(
    state: State<'_, Mutex<AppState>>,
    request: TransferListRequest,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .set_transfer_listed(request.player_id, request.listed)
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Set or clear the per-player auto-reject policy for incoming AI bids.
#[tauri::command]
pub fn set_reject_all_offers(
    state: State<'_, Mutex<AppState>>,
    request: RejectAllOffersRequest,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .set_reject_all_offers(request.player_id, request.reject_all_offers)
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Reject every pending incoming transfer and loan bid in one action.
#[tauri::command]
pub fn reject_all_incoming_offers(
    state: State<'_, Mutex<AppState>>,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state.game.reject_all_incoming_offers();
    Ok(transfer_dto::market_view(&state.game))
}

/// List or unlist one of the user's players for loan.
#[tauri::command]
pub fn set_loan_listed(
    state: State<'_, Mutex<AppState>>,
    request: TransferListRequest,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .set_loan_listed(request.player_id, request.listed)
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Offer to take an AI player on loan.
#[tauri::command]
pub fn submit_loan_offer(
    state: State<'_, Mutex<AppState>>,
    request: LoanOfferRequest,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let role = transfer_dto::parse_role(&request.role)?;
    state
        .game
        .submit_loan_offer(
            request.player_id,
            request.wage_share_pct,
            request.optional_buy_fee,
            request.can_recall,
            role,
        )
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Accept or reject an incoming AI loan offer for a managed player.
#[tauri::command]
pub fn respond_loan_offer(
    state: State<'_, Mutex<AppState>>,
    request: LoanOfferResponse,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .respond_to_loan_offer(request.offer_id, request.accept)
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Trigger or decline an optional buy on a managed incoming loan.
#[tauri::command]
pub fn resolve_loan_option(
    state: State<'_, Mutex<AppState>>,
    request: LoanOptionRequest,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .resolve_loan_option(request.player_id, request.trigger)
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Recall a loaned-out player when the loan includes a recall clause.
#[tauri::command]
pub fn recall_loan(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .recall_loan(player_id)
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Approach a player inside the final six months of his contract with a
/// Bosman pre-contract.
#[tauri::command]
pub fn submit_bosman_approach(
    state: State<'_, Mutex<AppState>>,
    request: BosmanApproachRequest,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let role = transfer_dto::parse_role(&request.role)?;
    state
        .game
        .submit_pre_contract_offer(
            request.player_id,
            request.wage,
            request.contract_years,
            role,
            request.release_clause,
        )
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Send a three-to-seven-day scouting brief. Exact numbers stay hidden until it lands.
#[tauri::command]
pub fn start_scouting(
    state: State<'_, Mutex<AppState>>,
    request: ScoutRequest,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .start_scouting(request.player_id)
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Assign or edit one hired scout's scouting focus.
#[tauri::command]
pub fn set_scouting_assignment(
    state: State<'_, Mutex<AppState>>,
    request: ScoutingAssignmentRequest,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let position_group = transfer_dto::parse_position_group(&request.position_group)?;
    let age_bracket = transfer_dto::parse_age_bracket(&request.age_bracket)?;
    let focus = ScoutingAssignment {
        scout_id: request.scout_id,
        target_nation: request.target_nation,
        target_league: request.target_league,
        position_group,
        age_bracket,
        expiring_contracts_only: request.expiring_contracts_only,
        fits_club_identity_only: request.fits_club_identity_only,
        paused: request.paused,
        days_until_evaluation: 0,
        last_evaluated_on: None,
        reports_filed: 0,
    };
    state
        .game
        .set_scouting_assignment(request.scout_id, focus)
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Pause or resume a hired scout's focus.
#[tauri::command]
pub fn pause_scouting_assignment(
    state: State<'_, Mutex<AppState>>,
    scout_id: u32,
    paused: bool,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .pause_scouting_assignment(scout_id, paused)
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Remove a scout's assignment entirely.
#[tauri::command]
pub fn clear_scouting_assignment(
    state: State<'_, Mutex<AppState>>,
    scout_id: u32,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .clear_scouting_assignment(scout_id)
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Hide or restore one structured scouting report in the feed.
#[tauri::command]
pub fn set_scouting_report_dismissed(
    state: State<'_, Mutex<AppState>>,
    report_id: u64,
    dismissed: bool,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .set_scouting_report_dismissed(report_id, dismissed)
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Pin the current player-search filters as a wishlist brief (max three).
#[tauri::command]
pub fn create_wishlist_brief(
    state: State<'_, Mutex<AppState>>,
    request: CreateWishlistBriefRequest,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let draft = transfer_dto::parse_wishlist_brief_request(request)?;
    state
        .game
        .create_wishlist_brief(draft)
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Remove one active wishlist brief.
#[tauri::command]
pub fn delete_wishlist_brief(
    state: State<'_, Mutex<AppState>>,
    brief_id: u64,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .remove_wishlist_brief(brief_id)
        .map_err(|error| error.to_string())?;
    Ok(transfer_dto::market_view(&state.game))
}

/// Mark current wishlist matches as viewed so the alert ribbon clears.
#[tauri::command]
pub fn acknowledge_wishlist_matches(
    state: State<'_, Mutex<AppState>>,
) -> Result<TransferMarketView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state.game.acknowledge_wishlist_matches();
    Ok(transfer_dto::market_view(&state.game))
}

/// Lightweight cached hover-card preview for a player.
#[tauri::command]
pub fn get_player_preview(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<PlayerPreviewView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let stamp = PreviewCache::game_stamp(&state.game);
    state.preview_cache.ensure_stamp(&stamp);
    if let Some(cached) = state.preview_cache.players.get(&player_id) {
        return Ok(cached.clone());
    }
    let preview = hover_dto::player_preview(&state.game, player_id)?;
    state
        .preview_cache
        .players
        .insert(player_id, preview.clone());
    Ok(preview)
}

/// Lightweight cached hover-card preview for a club.
#[tauri::command]
pub fn get_club_preview(
    state: State<'_, Mutex<AppState>>,
    club_id: u32,
) -> Result<ClubPreviewView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let stamp = PreviewCache::game_stamp(&state.game);
    state.preview_cache.ensure_stamp(&stamp);
    if let Some(cached) = state.preview_cache.clubs.get(&club_id) {
        return Ok(cached.clone());
    }
    let preview = hover_dto::club_preview(&state.game, club_id)?;
    state.preview_cache.clubs.insert(club_id, preview.clone());
    Ok(preview)
}

/// The effective XI and tactical instructions.
#[tauri::command]
pub fn get_tactics(state: State<'_, Mutex<AppState>>) -> Result<TacticsView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(career_dto::tactics_view(&state.game))
}

/// Save formation, instructions, and an optional explicit XI.
#[tauri::command]
pub fn set_tactics(
    state: State<'_, Mutex<AppState>>,
    request: TacticsRequest,
) -> Result<TacticsView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let tactics = career_dto::parse_tactics(&request)?;
    state
        .game
        .set_user_tactics(tactics, request.lineup)
        .map_err(|error| error.to_string())?;
    Ok(career_dto::tactics_view(&state.game))
}

/// Quick-pick a starter or substitute from the squad table.
#[tauri::command]
pub fn toggle_starter(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
) -> Result<TacticsView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .toggle_user_starter(player_id)
        .map_err(|error| error.to_string())?;
    Ok(career_dto::tactics_view(&state.game))
}

/// Restore engine auto-selection for the starting XI.
#[tauri::command]
pub fn auto_pick_lineup(state: State<'_, Mutex<AppState>>) -> Result<TacticsView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state.game.auto_pick_user_lineup();
    Ok(career_dto::tactics_view(&state.game))
}

/// Set the managed club's captain and vice-captain.
#[tauri::command]
pub fn set_club_captains(
    state: State<'_, Mutex<AppState>>,
    captain_id: Option<u32>,
    vice_captain_id: Option<u32>,
) -> Result<SquadView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .set_club_captains(captain_id, vice_captain_id)
        .map_err(|error| error.to_string())?;
    persist_current_game(&mut state)?;
    Ok(career_dto::squad_view(&state.game))
}

/// Set or clear one managed-club player's positional retraining target.
#[tauri::command]
pub fn set_player_retraining(
    state: State<'_, Mutex<AppState>>,
    player_id: u32,
    target_position: Option<PositionView>,
) -> Result<PlayerProfileView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .set_player_retraining(player_id, target_position.map(PositionView::to_position))
        .map_err(|error| error.to_string())?;
    persist_current_game(&mut state)?;
    career_dto::player_profile(&state.game, player_id)
}

/// Every loaded league, for the table and fixture switchers.
#[tauri::command]
pub fn get_leagues(state: State<'_, Mutex<AppState>>) -> Result<Vec<LeagueSummaryView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(career_dto::leagues(&state.game))
}

/// Current-season fixtures for one league.
#[tauri::command]
pub fn get_fixtures(
    state: State<'_, Mutex<AppState>>,
    league_id: u32,
) -> Result<Vec<FixtureView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    career_dto::fixtures(&state.game, league_id)
}

/// Every current-season fixture for the user's club across league and cups.
#[tauri::command]
pub fn get_club_fixtures(state: State<'_, Mutex<AppState>>) -> Result<Vec<FixtureView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(career_dto::club_fixtures(&state.game))
}

/// Score, form, table positions, and recent meetings for one fixture.
#[tauri::command]
pub fn get_match_report(
    state: State<'_, Mutex<AppState>>,
    fixture_id: u32,
) -> Result<MatchReportView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    career_dto::match_report(&state.game, fixture_id)
}

/// Domestic cup brackets, continental groups, and knockout tree.
#[tauri::command]
pub fn get_cups(state: State<'_, Mutex<AppState>>) -> Result<CupsView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(career_dto::cups_view(&state.game))
}

/// Active/completed board chapter state and pending decision-card offers.
#[tauri::command]
pub fn get_board_chapters(
    state: State<'_, Mutex<AppState>>,
) -> Result<BoardChapterStateView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(dynamism_dto::board_chapter_state(&state.game))
}

/// One-click selection of a pending three-year board chapter.
#[tauri::command]
pub fn select_board_chapter(
    state: State<'_, Mutex<AppState>>,
    kind: String,
) -> Result<BoardChapterStateView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let kind = dynamism_dto::parse_chapter_kind(&kind)?;
    state
        .game
        .select_board_chapter(kind)
        .map_err(|error| error.to_string())?;
    persist_current_game(&mut state)?;
    Ok(dynamism_dto::board_chapter_state(&state.game))
}

/// Club overview, squad, finances, and stadium in one payload.
#[tauri::command]
pub fn get_club(state: State<'_, Mutex<AppState>>, club_id: u32) -> Result<ClubView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    career_dto::club_view(&state.game, club_id)
}

/// Target identity, rolling actual style, perk state, options, and history.
#[tauri::command]
pub fn get_club_identity(
    state: State<'_, Mutex<AppState>>,
    club_id: u32,
) -> Result<ClubIdentityView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    identity_dto::club_identity_view(&state.game, club_id)
}

/// Change the managed club's preset, custom axes, or squad ethos.
#[tauri::command]
pub fn update_club_identity(
    state: State<'_, Mutex<AppState>>,
    request: UpdateClubIdentityRequest,
) -> Result<ClubIdentityView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let view = identity_dto::update_club_identity(&mut state.game, request)?;
    persist_current_game(&mut state)?;
    Ok(view)
}

/// Archived season-by-season identity snapshots for the managed club.
#[tauri::command]
pub fn get_club_identity_history(
    state: State<'_, Mutex<AppState>>,
) -> Result<Vec<ClubIdentityHistoryView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(identity_dto::identity_history_view(&state.game))
}

/// Completed Season Wrapped recaps for the managed club, oldest first.
#[tauri::command]
pub fn get_season_wrapped_history(
    state: State<'_, Mutex<AppState>>,
) -> Result<Vec<crate::living_dto::SeasonWrappedView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(crate::living_dto::season_wrapped_history(&state.game))
}

/// Identity match log and squad audit for the Club → Analytics tab.
#[tauri::command]
pub fn get_club_analytics(
    state: State<'_, Mutex<AppState>>,
    club_id: u32,
) -> Result<ClubAnalyticsView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    analytics_dto::club_analytics_view(&state.game, club_id)
}

/// Club eras, all-time best XI, iconic numbers, and former players.
#[tauri::command]
pub fn get_club_museum(
    state: State<'_, Mutex<AppState>>,
    club_id: u32,
) -> Result<ClubMuseumView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    storyline_dto::club_museum_view(&state.game, club_id)
}

/// Pass an iconic shirt number down to a young successor at the user's club.
#[tauri::command]
pub fn assign_iconic_number(
    state: State<'_, Mutex<AppState>>,
    number: u8,
    player_id: u32,
) -> Result<ClubMuseumView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .assign_iconic_number(number, player_id)
        .map_err(|error| error.to_string())?;
    persist_current_game(&mut state)?;
    let club_id = state.game.user_club_id;
    storyline_dto::club_museum_view(&state.game, club_id)
}

/// Active storyline job offers from other clubs.
#[tauri::command]
pub fn get_job_offers(state: State<'_, Mutex<AppState>>) -> Result<Vec<JobOfferView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(storyline_dto::job_offers(&state.game))
}

/// Accept or decline one storyline job offer.
#[tauri::command]
pub fn respond_job_offer(
    state: State<'_, Mutex<AppState>>,
    offer_id: u64,
    accept: bool,
) -> Result<Vec<JobOfferView>, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .game
        .respond_to_job_offer(offer_id, accept)
        .map_err(|error| error.to_string())?;
    persist_current_game(&mut state)?;
    Ok(storyline_dto::job_offers(&state.game))
}

/// Mark one inbox story as read.
#[tauri::command]
pub fn mark_inbox_read(state: State<'_, Mutex<AppState>>, item_id: u32) -> Result<bool, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(state.game.mark_inbox_read(u64::from(item_id)))
}

/// Mark every inbox story as read and return the number that changed.
#[tauri::command]
pub fn mark_all_inbox_read(state: State<'_, Mutex<AppState>>) -> Result<u32, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let mut changed = 0u32;
    for item in &mut state.game.inbox {
        if !item.read {
            item.mark_read();
            changed += 1;
        }
    }
    Ok(changed)
}

/// Selector data for New Game and the force-transfer drawer.
#[tauri::command]
pub fn get_world_options(state: State<'_, Mutex<AppState>>) -> Result<WorldOptionsView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(preview::world_options(&state.game))
}

/// Club previews for a procedural world that has not started yet. The preview
/// world is generated from the chosen seed so club colours, stadiums, and
/// budgets match the career exactly when it begins.
#[tauri::command]
pub fn get_world_options_for_seed(
    seed: u64,
    season_start_year: u16,
) -> Result<WorldOptionsView, String> {
    let game = Game::new_with_free_agents(
        NewGameConfig {
            seed,
            manager_name: "Preview".to_string(),
            user_club_id: 1,
            season_start_year: season_start_year.max(1),
            editor_enabled: true,
        },
        0,
    )
    .map_err(|error| error.to_string())?;
    Ok(preview::world_options(&game))
}

/// Player, club, and league name search for the global command palette.
#[tauri::command]
pub fn search_world(
    state: State<'_, Mutex<AppState>>,
    query: String,
    limit: Option<u32>,
) -> Result<Vec<WorldSearchResultView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    Ok(preview::search_world(
        &state.game,
        &query,
        limit.unwrap_or(18),
    ))
}

/// Top scorers, assisters, and rated players for one division.
#[tauri::command]
pub fn get_league_leaders(
    state: State<'_, Mutex<AppState>>,
    league_id: u32,
) -> Result<LeagueLeadersView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    preview::league_leaders(&state.game, league_id, 5)
        .ok_or_else(|| format!("league {league_id} is not loaded"))
}

/// Complete player stat table for one division.
#[tauri::command]
pub fn get_league_player_stats(
    state: State<'_, Mutex<AppState>>,
    league_id: u32,
) -> Result<Vec<LeaguePlayerStatRowView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    stats_dto::league_player_stats_view(&state.game, league_id)
}

/// Accumulated club match stats for one division.
#[tauri::command]
pub fn get_league_club_stats(
    state: State<'_, Mutex<AppState>>,
    league_id: u32,
) -> Result<Vec<LeagueClubStatRowView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    stats_dto::league_club_stats_view(&state.game, league_id)
}

/// Current tactical style landscape and summer shifts for one division.
#[tauri::command]
pub fn get_league_tactical_landscape(
    state: State<'_, Mutex<AppState>>,
    league_id: u32,
) -> Result<LeagueTacticalLandscapeView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    federation_dto::league_tactical_landscape_view(&state.game, league_id)
}

/// Season-to-date cash-flow estimate for the club finances screen.
#[tauri::command]
pub fn get_club_finance_summary(
    state: State<'_, Mutex<AppState>>,
    club_id: u32,
) -> Result<ClubFinanceSummaryView, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let club = state
        .game
        .world
        .club(club_id)
        .ok_or_else(|| format!("club {club_id} does not exist"))?;
    Ok(preview::finance_summary(&state.game, club))
}

/// Choose one of the pending main sponsor offers.
#[tauri::command]
pub fn choose_sponsor_deal(
    state: State<'_, Mutex<AppState>>,
    kind: String,
) -> Result<ClubFinanceSummaryView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let deal = sim_core::SponsorDealKind::from_code(&kind)
        .ok_or_else(|| format!("unknown sponsor deal {kind}"))?;
    state
        .game
        .choose_sponsor_deal(deal)
        .map_err(|error| error.to_string())?;
    persist_current_game(&mut state)?;
    let club = state.game.user_club().clone();
    Ok(preview::finance_summary(&state.game, &club))
}

/// Change the managed club's ticket pricing policy.
#[tauri::command]
pub fn set_ticket_pricing(
    state: State<'_, Mutex<AppState>>,
    policy: String,
) -> Result<ClubFinanceSummaryView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    let next = sim_core::TicketPricingPolicy::from_code(&policy)
        .ok_or_else(|| format!("unknown ticket policy {policy}"))?;
    state
        .game
        .set_ticket_pricing(next)
        .map_err(|error| error.to_string())?;
    persist_current_game(&mut state)?;
    let club = state.game.user_club().clone();
    Ok(preview::finance_summary(&state.game, &club))
}

pub(crate) fn normalize_nationality(value: String) -> String {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        "Unspecified".to_string()
    } else {
        trimmed.chars().take(40).collect()
    }
}

/// All SQLite career slots, newest first, for the save menu.
#[tauri::command]
pub fn list_saves(state: State<'_, Mutex<AppState>>) -> Result<Vec<SaveSummaryView>, String> {
    let state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    state
        .database
        .list_saves()
        .map(|saves| saves.into_iter().map(SaveSummaryView::from).collect())
        .map_err(|error| error.to_string())
}

fn delete_save_from_state(
    state: &mut AppState,
    save_id: i64,
) -> Result<DeleteSaveResultView, String> {
    let deleted = state
        .database
        .delete_save(save_id)
        .map_err(|error| error.to_string())?;
    if !deleted {
        return Err(format!("save {save_id} was not found"));
    }
    let active_save_cleared = state.save_id == Some(save_id);
    if active_save_cleared {
        state.save_id = None;
        state.save_name = None;
    }
    Ok(DeleteSaveResultView {
        save_id,
        deleted,
        active_save_cleared,
    })
}

/// Delete one career save slot. Save slots are SQLite rows keyed strictly by
/// id, so a deletion can only touch that slot's owned rows. Deleting the active
/// slot keeps the live in-memory session and only clears the active-slot
/// reference so the manager can save again into a fresh row.
#[tauri::command]
pub fn delete_save(
    state: State<'_, Mutex<AppState>>,
    save_id: i64,
) -> Result<DeleteSaveResultView, String> {
    let mut state = state
        .lock()
        .map_err(|_| "application state is unavailable".to_string())?;
    delete_save_from_state(&mut state, save_id)
}

/// Export a world (or the latest career save) from `db_path` to a five-file
/// JSON pack directory.
#[tauri::command]
pub fn export_world_pack(request: ExportWorldPackRequest) -> Result<WorldPackExportView, String> {
    db::export_world_pack(&request.db_path, &request.out_dir)
        .map(WorldPackExportView::from)
        .map_err(|error| error.to_string())
}

/// Validate a world pack and import it into a fresh SQLite database.
///
/// The command never touches the running career. It writes the requested file
/// so the caller can open it as a new world or carry on with the current game.
#[tauri::command]
pub fn import_world_pack(request: ImportWorldPackRequest) -> Result<WorldPackImportView, String> {
    db::import_world_pack(
        &request.pack_dir,
        &request.db_path,
        db::ImportOptions {
            allow_autofill: request.allow_autofill,
        },
    )
    .map(WorldPackImportView::from)
    .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use db::Database;

    #[test]
    fn instant_result_assistant_substitutes_fatigued_high_press_starters() {
        let mut game = Game::new(NewGameConfig::default()).expect("new game");
        for _ in 0..20 {
            game.advance_to_matchday().expect("continue");
            if game.pending_user_fixture().is_some() {
                break;
            }
        }
        let fixture_id = game
            .pending_user_fixture()
            .expect("pending user fixture")
            .id;
        let mut setup = game.live_match_setup(fixture_id).expect("setup");
        let side = setup.user_side;
        let tactics = sim_core::Tactics::new(
            sim_core::Formation::ThreeFiveTwo,
            sim_core::Mentality::Attacking,
            sim_core::PassingStyle::Short,
            sim_core::Pressing::High,
        )
        .marking(sim_core::Marking::Mixed);
        match side {
            TeamSide::Home => setup.config.home.tactics = tactics,
            TeamSide::Away => setup.config.away.tactics = tactics,
        }
        let assistant_rating =
            game.staff_rating(game.user_club_id, sim_core::StaffRole::AssistantManager);
        let session = MatchSession::new(setup.config.clone()).expect("session");
        let mut live = LiveMatchState {
            setup,
            session,
            paused: false,
            committed: false,
            persist_tactics: false,
        };
        let checkpoints = [15u8, 30, 45, 50, 55, 60, 65, 70, 75, 80, 85, 90];
        assistant_manager_tick(&mut live, assistant_rating);
        for target in checkpoints {
            if live.session.minute() >= target {
                continue;
            }
            live.session.advance_to(target).expect("advance");
            assistant_manager_tick(&mut live, assistant_rating);
        }
        let report = live.session.report();
        let user_subs = report
            .events
            .iter()
            .filter(|event| {
                matches!(
                    event,
                    sim_core::match_engine::MatchEvent::Substitution { ctx, .. }
                        if ctx.side == Some(side)
                )
            })
            .count();
        assert!(
            user_subs >= 2,
            "instant result assistant should rotate fatigued high-press starters, made {user_subs} subs"
        );
    }

    #[test]
    fn new_game_request_has_a_playable_default() {
        let request = NewGameRequest::default();
        assert_eq!(request.club_id, 1);
        assert_eq!(request.seed, 42);
        assert!(!request.manager_name.is_empty());
    }

    #[test]
    fn game_view_exposes_the_managers_context() {
        let game = Game::new(NewGameConfig::default()).expect("new game");
        let view = GameView::from(&game);
        assert_eq!(view.club_id, game.user_club_id);
        assert_eq!(view.date_iso, "2025-07-01");
        assert_eq!(view.season, "2025/26");
        assert_eq!(view.league_id, game.user_league_id());
        assert_eq!(view.user_position, Some(1));
        assert_eq!(view.unread_inbox, 1);
    }

    #[test]
    fn pre_match_adjustments_are_match_only() {
        let mut game = Game::new(NewGameConfig::default()).expect("new game");
        for _ in 0..20 {
            game.advance_to_matchday().expect("continue");
            if game.pending_user_fixture().is_some() {
                break;
            }
        }
        let fixture_id = game
            .pending_user_fixture()
            .expect("pending user fixture")
            .id;
        let saved_tactics = game.user_tactics;
        let saved_lineup = game.user_lineup.clone();
        let saved_starter_sheet = game.user_starting_xi();
        let baseline = game.live_match_setup(fixture_id).expect("baseline setup");
        let side = baseline.user_side;
        let baseline_team = match side {
            TeamSide::Home => &baseline.config.home,
            TeamSide::Away => &baseline.config.away,
        };
        let bench_player = baseline_team
            .players
            .iter()
            .find(|player| {
                !baseline_team.starters.contains(&player.id) && !game.is_injured(player.id)
            })
            .expect("bench player");
        let mut lineup = baseline_team.starters.clone();
        lineup[0] = bench_player.id;
        let request = StartLiveMatchRequest {
            fixture_id,
            tactics: Some(LiveTacticsRequest {
                formation: "3-5-2".to_string(),
                mentality: "attacking".to_string(),
                passing: "direct".to_string(),
                pressing: "high".to_string(),
                marking: "zonal".to_string(),
            }),
            lineup: Some(lineup.clone()),
        };
        let adjusted = prepare_live_setup(&game, &request).expect("adjusted setup");
        let adjusted_team = match side {
            TeamSide::Home => &adjusted.config.home,
            TeamSide::Away => &adjusted.config.away,
        };
        assert_eq!(adjusted_team.tactics.formation.code(), "3-5-2");
        assert_eq!(adjusted_team.tactics.marking, sim_core::Marking::Zonal);
        assert_eq!(adjusted_team.starters, lineup);
        assert_eq!(game.user_tactics, saved_tactics);
        assert_eq!(game.user_lineup, saved_lineup);
        assert_eq!(game.user_starting_xi(), saved_starter_sheet);

        let mut session = MatchSession::new(adjusted.config.clone()).expect("session");
        session.advance_to(90).expect("full match");
        let mut state = AppState::new(game, Database::open_in_memory().expect("database"));
        state.live_match = Some(LiveMatchState {
            setup: adjusted,
            session,
            paused: false,
            committed: false,
            persist_tactics: false,
        });
        commit_live(&mut state).expect("commit live match");
        assert_eq!(state.game.user_tactics, saved_tactics);
        assert_eq!(state.game.user_lineup, saved_lineup);
    }

    #[test]
    fn delete_save_clears_active_slot_and_keeps_live_session() {
        let game = Game::new(NewGameConfig::default()).expect("new game");
        let mut state = AppState::new(game.clone(), Database::open_in_memory().expect("database"));
        let active = state
            .database
            .save_game("Active", &game)
            .expect("active save");
        let other = state
            .database
            .save_game("Other", &game)
            .expect("other save");
        state.save_id = Some(active.id);
        state.save_name = Some(active.name.clone());
        let live_before = state.game.clone();

        let result = delete_save_from_state(&mut state, active.id).expect("delete active");
        assert!(result.deleted);
        assert!(result.active_save_cleared);
        assert_eq!(state.save_id, None);
        assert_eq!(state.save_name, None);
        assert_eq!(state.game, live_before);
        let saves = state.database.list_saves().expect("saves");
        assert_eq!(saves.len(), 1);
        assert_eq!(saves[0].id, other.id);

        let result = delete_save_from_state(&mut state, other.id).expect("delete other");
        assert!(result.deleted);
        assert!(!result.active_save_cleared);
        assert!(delete_save_from_state(&mut state, 9_999).is_err());
        assert!(delete_save_from_state(&mut state, 0).is_err());
    }

    #[test]
    fn a_finished_live_match_archives_stats_and_auto_saves() {
        let mut game = Game::new(NewGameConfig::default()).expect("new game");
        for _ in 0..20 {
            game.advance_to_matchday().expect("continue");
            if game.pending_user_fixture().is_some() {
                break;
            }
        }
        let fixture_id = game
            .pending_user_fixture()
            .expect("pending user fixture")
            .id;
        let setup = game.live_match_setup(fixture_id).expect("live match setup");
        let mut session = MatchSession::new(setup.config.clone()).expect("session");
        session.advance_to(90).expect("full match");

        let mut state = AppState::new(game, Database::open_in_memory().expect("database"));
        state.live_match = Some(LiveMatchState {
            setup,
            session,
            paused: false,
            committed: false,
            persist_tactics: true,
        });
        let view = commit_live(&mut state).expect("commit live match");

        assert!(view.finished && view.committed);
        assert_eq!(view.minute, 90);
        assert_eq!(
            view.events.last().map(|event| event.kind.as_str()),
            Some("full_time")
        );
        let on_pitch = view
            .home
            .players
            .iter()
            .filter(|player| player.on_pitch)
            .count();
        assert!((10..=11).contains(&on_pitch), "on pitch: {on_pitch}");

        let record = state
            .database
            .load_live_match_report(fixture_id)
            .expect("load live record")
            .expect("live record exists");
        assert_eq!(record.home_goals, view.home.score);
        assert_eq!(record.away_goals, view.away.score);
        let stored: LiveMatchView =
            serde_json::from_str(&record.payload_json).expect("stored payload parses");
        assert_eq!(stored.fixture_id, fixture_id);
        assert!((stored.stats.possession_home + stored.stats.possession_away - 100.0).abs() < 0.1);

        let saves = state.database.list_saves().expect("saves list");
        assert!(saves.iter().any(|save| save.auto_save));
        assert!(state.game.pending_user_fixture().is_none());
        assert!(state.live_match.as_ref().is_some_and(|live| live.committed));
    }
}
