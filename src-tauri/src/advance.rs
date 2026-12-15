//! Background career advancement.
//!
//! The worker lives outside the Tauri command so it can be tested without a
//! running shell. It steps the calendar one day at a time, publishes progress
//! after each day, and stops on the first actionable event or a cooperative
//! cancellation. Days are atomic boundaries: a cancelled run never leaves the
//! game or SQLite halfway through a matchday.

use db::{Database, SaveSummary};
use sim_core::{AdvanceReport, Game, StopReason, MAX_DAYS_PER_CONTINUE};

use crate::progress_dto::SimProgressView;
use crate::state::AdvanceControl;

/// Final result of one background Continue run.
pub struct AdvanceOutcome {
    pub report: AdvanceReport,
    pub auto_saved: Option<SaveSummary>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct TransferMarker {
    history: usize,
    negotiations: usize,
    offers: usize,
    assignments: usize,
}

impl TransferMarker {
    fn from_game(game: &Game) -> Self {
        Self {
            history: game.transfer_history.len(),
            negotiations: game.transfer_negotiations.len(),
            offers: game.transfer_offers.len(),
            assignments: game.scout_assignments.len(),
        }
    }
}

fn stage_for_day(day: &sim_core::DayReport, before: TransferMarker, game: &Game) -> &'static str {
    if day.matches_played > 0 {
        "Simulating matchday"
    } else if TransferMarker::from_game(game) != before {
        "Processing transfers"
    } else {
        "Advancing calendar"
    }
}

/// Run a multi-day Continue against a game and database.
///
/// `defer_user_match` mirrors [`Game::advance_to_matchday`]: background results
/// are committed but the user's own kick-off stays open for the live session.
/// `on_progress` fires once before the first day and once after every processed
/// day. Cancellation is checked between days.
pub fn advance_career(
    game: &mut Game,
    database: &mut Database,
    auto_save_enabled: bool,
    defer_user_match: bool,
    control: &AdvanceControl,
    mut on_progress: impl FnMut(SimProgressView),
) -> Result<AdvanceOutcome, String> {
    let from = game.date;
    let inbox_start = game.next_inbox_id;
    let mut days_advanced = 0u32;
    let mut matches_played = 0u32;
    let mut goals_scored = 0u32;
    let mut month_changed = false;
    let mut season_changed = false;
    let mut stop: Option<StopReason> = None;
    let mut user_match = None;

    on_progress(SimProgressView {
        current_date: from.to_iso(),
        days_elapsed: 0,
        stage: "Advancing calendar".to_string(),
        matches_simulated: 0,
    });

    // A pending kick-off is already actionable. The old `advance_to_matchday`
    // returned immediately here; preserve that so Continue does not silently
    // play the user's match.
    if defer_user_match && game.pending_user_fixture().is_some() {
        stop = Some(StopReason::UserMatch);
    }

    while stop.is_none() && days_advanced < MAX_DAYS_PER_CONTINUE {
        if control.is_cancelled() {
            break;
        }

        let before = TransferMarker::from_game(game);
        let day = if defer_user_match {
            game.step_day_deferring_user_match()
        } else {
            game.step_day()
        }
        .map_err(|error| error.to_string())?;

        days_advanced += 1;
        matches_played = matches_played.saturating_add(day.matches_played);
        goals_scored = goals_scored.saturating_add(day.goals_scored);
        month_changed |= day.month_changed;
        season_changed |= day.season_changed;

        let stage = stage_for_day(&day, before, game).to_string();
        if day.stop.is_some() {
            stop = day.stop;
            user_match = day.user_match;
        }
        on_progress(SimProgressView {
            current_date: day.to.to_iso(),
            days_elapsed: days_advanced,
            stage,
            matches_simulated: matches_played,
        });
    }

    let new_inbox = game
        .inbox
        .iter()
        .filter(|item| item.id >= inbox_start)
        .cloned()
        .collect();
    let report = AdvanceReport {
        from,
        to: game.date,
        days_advanced,
        matches_played,
        goals_scored,
        stop,
        user_match,
        new_inbox,
        month_changed,
        season_changed,
    };

    let auto_saved = if auto_save_enabled && month_changed {
        Some(
            database
                .auto_save_game(game)
                .map_err(|error| error.to_string())?,
        )
    } else {
        None
    };

    Ok(AdvanceOutcome { report, auto_saved })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::NewGameConfig;

    #[test]
    fn cancellation_stops_on_a_day_boundary_and_keeps_sqlite_readable() {
        let mut game = Game::new(NewGameConfig::default()).expect("new game");
        let mut database = Database::open_in_memory().expect("database");
        let before = database.save_game("Cancel test", &game).expect("save");

        let control = AdvanceControl::default();
        assert!(control.try_start());
        let mut last_day = 0;
        let outcome = advance_career(&mut game, &mut database, true, true, &control, |progress| {
            if progress.days_elapsed == 3 {
                assert!(control.request_cancel());
            }
            last_day = progress.days_elapsed;
        })
        .expect("partial advance");
        control.finish();

        assert_eq!(last_day, 3);
        assert_eq!(outcome.report.days_advanced, 3);
        assert_eq!(outcome.report.to, game.date);
        assert_ne!(outcome.report.from, outcome.report.to);

        // The in-memory game is still serialisable, and SQLite accepts the
        // partial calendar as a normal save after the worker releases the day.
        let saved_after = database
            .save_game("Cancel test", &game)
            .expect("save after cancellation");
        let loaded = database
            .load_game(saved_after.id)
            .expect("saved slot loads");
        assert_eq!(loaded.game.date, game.date);
        assert_eq!(loaded.game.days_simulated, game.days_simulated);
        assert_eq!(before.game_date, "2025-07-01");
        game.validate().expect("cancelled game is valid");
        let integrity: String = database
            .connection()
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))
            .expect("integrity check runs");
        assert_eq!(integrity, "ok");
    }

    #[test]
    fn only_one_advance_can_claim_the_worker_slot() {
        let control = AdvanceControl::default();
        assert!(control.try_start());
        assert!(!control.try_start());
        assert!(control.request_cancel());
        assert!(control.is_cancelled());
        control.finish();
        assert!(!control.is_running());
        assert!(!control.is_cancelled());
        assert!(control.try_start());
        control.finish();
    }
}
