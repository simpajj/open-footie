use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::hover_dto::{ClubPreviewView, PlayerPreviewView};
use db::Database;
use sim_core::casino::{CasinoMatchSetup, CasinoMeta, CasinoRun};
use sim_core::{Game, LiveMatchSetup, MatchSession};

/// Cooperative control shared by the Continue worker and the Stop button.
///
/// Cancellation is checked between days, never mid-day. That keeps the calendar,
/// tables, and SQLite snapshot on a day boundary when the manager stops.
#[derive(Debug, Default)]
pub struct AdvanceControl {
    running: AtomicBool,
    cancel: AtomicBool,
}

impl AdvanceControl {
    /// Claim the single Continue worker slot. Returns `false` when one is already
    /// running so two clicks cannot interleave two calendars.
    pub fn try_start(&self) -> bool {
        if self
            .running
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return false;
        }
        self.cancel.store(false, Ordering::SeqCst);
        true
    }

    /// Release the slot after a run, successful or not.
    pub fn finish(&self) {
        self.cancel.store(false, Ordering::SeqCst);
        self.running.store(false, Ordering::SeqCst);
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    /// Ask the worker to stop after the current day. Returns `false` when no
    /// worker is active so the UI can ignore stale Stop clicks.
    pub fn request_cancel(&self) -> bool {
        if !self.is_running() {
            return false;
        }
        self.cancel.store(true, Ordering::SeqCst);
        true
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

/// The live match currently being played, if any.
///
/// The career stays untouched until full time. Pausing is server-side so a
/// tactics or substitution command cannot race the advance timer.
pub struct LiveMatchState {
    pub setup: LiveMatchSetup,
    pub session: MatchSession,
    pub paused: bool,
    pub committed: bool,
    /// When pre-match tactics were edited just in time, full-time must not
    /// overwrite the club's saved default instructions.
    pub persist_tactics: bool,
}

/// The active Casino live match, kept separate from Career Mode's live state.
pub struct CasinoLiveMatch {
    pub casino_setup: CasinoMatchSetup,
    pub live_setup: LiveMatchSetup,
    pub session: MatchSession,
    pub paused: bool,
}

/// Bounded hover-card cache keyed by a cheap game-state stamp.
///
/// The stamp changes whenever the calendar, injuries, transfers, or loans move,
/// so a preview can never outlive the day it was built for.
#[derive(Default)]
pub struct PreviewCache {
    stamp: String,
    pub players: HashMap<u32, PlayerPreviewView>,
    pub clubs: HashMap<u32, ClubPreviewView>,
}

impl PreviewCache {
    pub fn game_stamp(game: &Game) -> String {
        format!(
            "{}:{}:{}:{}:{}:{}:{}:{}:{}",
            game.date.to_iso(),
            game.days_simulated,
            game.matches_played,
            game.transfer_history.len(),
            game.injuries.len(),
            game.loans.len(),
            game.pending_transfers.len(),
            game.scouting_reports.len(),
            game.world.clubs.len()
        )
    }

    pub fn ensure_stamp(&mut self, stamp: &str) {
        if self.stamp != stamp {
            self.stamp = stamp.to_string();
            self.players.clear();
            self.clubs.clear();
        }
    }

    pub fn clear(&mut self) {
        self.stamp.clear();
        self.players.clear();
        self.clubs.clear();
    }
}

/// Shared application state managed by Tauri.
///
/// One career is live at a time. The save slot is tracked separately from the
/// game payload so "Save" can update the same row instead of creating a new one.
pub struct AppState {
    pub game: Game,
    pub database: Database,
    pub save_id: Option<i64>,
    pub save_name: Option<String>,
    pub auto_save_enabled: bool,
    pub live_match: Option<LiveMatchState>,
    pub casino_meta: CasinoMeta,
    pub casino_run: Option<CasinoRun>,
    pub casino_live: Option<CasinoLiveMatch>,
    pub preview_cache: PreviewCache,
}

impl AppState {
    pub fn new(game: Game, database: Database) -> Self {
        let casino_meta = database.load_casino_meta().unwrap_or_default();
        let casino_run = database.load_casino_run().unwrap_or(None);
        Self {
            game,
            database,
            save_id: None,
            save_name: None,
            auto_save_enabled: true,
            live_match: None,
            casino_meta,
            casino_run,
            casino_live: None,
            preview_cache: PreviewCache::default(),
        }
    }
}
