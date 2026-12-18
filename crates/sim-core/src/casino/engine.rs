//! Live Casino match state carried inside `MatchSession`.
//!
//! The standard match engine stays untouched when `MatchConfig::casino` is
//! `None`. When it is `Some`, this runtime tracks combo, fever, live chips,
//! callouts, and per-perk proc counts while the engine applies the numeric
//! modifiers.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::modifiers::BoosterKind;
use super::perks::{CasinoMatchModifiers, PerkId};

/// Fever Time lasts ten match minutes.
pub const FEVER_DURATION_MINUTES: u8 = 10;
/// Combo-triggered Fever cannot restart until seven match minutes after expiry.
pub const FEVER_COOLDOWN_MINUTES: u8 = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalloutKind {
    CritGoal,
    DoubleGoal,
    WoodworkMiracle,
    BribedRef,
    FeverTriggered,
    JackpotChips,
    PerkProc,
    ComboMilestone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalloutIntensity {
    Normal,
    Big,
    Jackpot,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CasinoMatchCallout {
    pub id: u32,
    pub minute: u8,
    pub kind: CalloutKind,
    pub title: String,
    pub subtitle: String,
    pub perk_id: Option<PerkId>,
    pub chips_delta: i32,
    pub intensity: CalloutIntensity,
}

/// Public snapshot of the casino systems inside a live match.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CasinoLiveState {
    pub combo_points: u32,
    pub combo_multiplier: u32,
    pub peak_combo_multiplier: u32,
    pub fever_minutes_left: u8,
    pub fever_triggers: u32,
    pub chips_earned: u32,
    pub callouts: Vec<CasinoMatchCallout>,
    pub proc_counts: BTreeMap<PerkId, u32>,
    pub passes_completed: u32,
    pub max_user_deficit: u8,
    pub double_goals: u8,
    pub woodwork_miracles: u8,
    pub bribed_refs: u8,
    pub crit_goals: u8,
    pub jackpots: u32,
}

impl CasinoLiveState {
    fn new() -> Self {
        Self {
            combo_points: 0,
            combo_multiplier: 1,
            peak_combo_multiplier: 1,
            fever_minutes_left: 0,
            fever_triggers: 0,
            chips_earned: 0,
            callouts: Vec::new(),
            proc_counts: BTreeMap::new(),
            passes_completed: 0,
            max_user_deficit: 0,
            double_goals: 0,
            woodwork_miracles: 0,
            bribed_refs: 0,
            crit_goals: 0,
            jackpots: 0,
        }
    }
}

impl CasinoLiveState {
    pub fn update_deficit(&mut self, user_goals: u8, opponent_goals: u8) {
        if opponent_goals > user_goals {
            let deficit = opponent_goals - user_goals;
            if deficit > self.max_user_deficit {
                self.max_user_deficit = deficit;
            }
        }
    }
}

/// Internal casino state owned by `MatchCore`.
#[derive(Debug, Clone)]
pub(crate) struct CasinoRuntime {
    pub modifiers: CasinoMatchModifiers,
    pub live: CasinoLiveState,
    combo_shield_used: [u8; 2],
    pub bribed_ref_used: bool,
    pub sixth_man_crit_pending: bool,
    pub enforcer_stacks: u8,
    pub underdog_proc_done: bool,
    pub last_minute_proc_done: bool,
    pub twelfth_man_proc_done: bool,
    pub booster_overdrive_done: bool,
    pub pace_counter_active: bool,
    pub pass_combo_fraction: f32,
    fever_cooldown_minutes: u8,
    last_callout_minute: BTreeMap<PerkId, u8>,
    last_proc_minute: BTreeMap<PerkId, u8>,
}

/// Combo tier thresholds: x2 at 3, x4 at 6, x8 at 12, x16 at 24, x32 at 48.
pub fn combo_tier_for_points(points: u32) -> u32 {
    if points >= 48 {
        32
    } else if points >= 24 {
        16
    } else if points >= 12 {
        8
    } else if points >= 6 {
        4
    } else if points >= 3 {
        2
    } else {
        1
    }
}

impl CasinoRuntime {
    pub fn new(modifiers: CasinoMatchModifiers) -> Self {
        let mut live = CasinoLiveState::new();
        if modifiers.active_booster == Some(BoosterKind::HotStart) {
            live.combo_points = 6;
            live.combo_multiplier = 4;
            live.peak_combo_multiplier = 4;
        }
        Self {
            modifiers,
            live,
            combo_shield_used: [0, 0],
            bribed_ref_used: false,
            sixth_man_crit_pending: false,
            enforcer_stacks: 0,
            underdog_proc_done: false,
            last_minute_proc_done: false,
            twelfth_man_proc_done: false,
            booster_overdrive_done: false,
            pace_counter_active: false,
            pass_combo_fraction: 0.0,
            fever_cooldown_minutes: 0,
            last_callout_minute: BTreeMap::new(),
            last_proc_minute: BTreeMap::new(),
        }
    }

    pub fn has_perk(&self, id: PerkId) -> bool {
        self.modifiers.has_active(id)
    }

    pub fn fever_active(&self) -> bool {
        self.live.fever_minutes_left > 0
    }

    #[allow(dead_code)]
    pub fn fever_cooldown_minutes(&self) -> u8 {
        self.fever_cooldown_minutes
    }

    pub fn can_trigger_fever(&self) -> bool {
        !self.fever_active() && self.fever_cooldown_minutes == 0
    }

    pub fn tick_fever(&mut self) {
        if self.live.fever_minutes_left > 0 {
            self.live.fever_minutes_left -= 1;
            if self.live.fever_minutes_left == 0 {
                self.fever_cooldown_minutes = FEVER_COOLDOWN_MINUTES;
            }
        } else if self.fever_cooldown_minutes > 0 {
            self.fever_cooldown_minutes -= 1;
        }
    }

    pub fn bump_proc(&mut self, perk: PerkId) {
        *self.live.proc_counts.entry(perk).or_insert(0) += 1;
    }

    /// Add raw chips, applying High Roller's payout multiplier. Returns the
    /// actual chips credited to the live tally.
    pub fn add_chips(&mut self, raw: u32) -> u32 {
        if raw == 0 {
            return 0;
        }
        let multiplier = self.modifiers.stats.chip_multiplier.max(1.0);
        let actual = (raw as f32 * multiplier).round() as u32;
        self.live.chips_earned = self.live.chips_earned.saturating_add(actual);
        if self.has_perk(PerkId::HighRoller) {
            self.bump_proc(PerkId::HighRoller);
        }
        actual
    }

    pub fn push_callout(
        &mut self,
        minute: u8,
        kind: CalloutKind,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        perk_id: Option<PerkId>,
        chips_delta: i32,
        intensity: CalloutIntensity,
        throttle: bool,
    ) {
        if throttle {
            if let Some(perk) = perk_id {
                if self.last_callout_minute.get(&perk).copied() == Some(minute) {
                    return;
                }
                self.last_callout_minute.insert(perk, minute);
            }
        }
        let id = self.live.callouts.len() as u32 + 1;
        if kind == CalloutKind::JackpotChips {
            self.live.jackpots += 1;
        }
        self.live.callouts.push(CasinoMatchCallout {
            id,
            minute,
            kind,
            title: title.into(),
            subtitle: subtitle.into(),
            perk_id,
            chips_delta,
            intensity,
        });
    }

    /// Record a perk proc. Normal callouts are throttled to one per perk per
    /// minute so the live feed stays readable; Big/Jackpot always fire.
    pub fn proc_simple(
        &mut self,
        perk: PerkId,
        minute: u8,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        intensity: CalloutIntensity,
    ) {
        self.bump_proc(perk);
        let throttle = intensity == CalloutIntensity::Normal;
        if throttle {
            if self.last_proc_minute.get(&perk).copied() == Some(minute) {
                return;
            }
            self.last_proc_minute.insert(perk, minute);
        }
        self.push_callout(
            minute,
            CalloutKind::PerkProc,
            title,
            subtitle,
            Some(perk),
            0,
            intensity,
            false,
        );
    }

    /// Record a proc that pays chips and emits a callout showing the boosted
    /// amount. Returns the actual Chips credited.
    pub fn proc_with_chips(
        &mut self,
        perk: PerkId,
        minute: u8,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        raw_chips: u32,
        intensity: CalloutIntensity,
    ) -> u32 {
        self.bump_proc(perk);
        let actual = self.add_chips(raw_chips);
        self.push_callout(
            minute,
            CalloutKind::PerkProc,
            title,
            subtitle,
            Some(perk),
            actual as i32,
            intensity,
            false,
        );
        actual
    }

    /// Non-perk chip jackpot callout (pass jackpot, fever cash rain, combo
    /// goal chips). Returns the actual Chips credited.
    pub fn jackpot_chips(
        &mut self,
        minute: u8,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        raw_chips: u32,
        perk_id: Option<PerkId>,
        intensity: CalloutIntensity,
    ) -> u32 {
        let actual = self.add_chips(raw_chips);
        let throttle = intensity == CalloutIntensity::Normal;
        self.push_callout(
            minute,
            CalloutKind::JackpotChips,
            title,
            subtitle,
            perk_id,
            actual as i32,
            intensity,
            throttle,
        );
        actual
    }

    pub fn gain_combo(&mut self, raw_points: u32, minute: u8) {
        if raw_points == 0 {
            return;
        }
        let bonus_mult = if minute >= 80 && self.modifiers.stats.last_minute_combo_mult > 1 {
            self.modifiers.stats.last_minute_combo_mult
        } else {
            1
        };
        let run_mult = self.modifiers.combo_gain_multiplier();
        let pace_mult = if self.pace_counter_active { 1.25 } else { 1.0 };
        let scaled = ((raw_points as f32) * run_mult.max(1.0) * pace_mult).round() as u32;
        let points = scaled.max(1).saturating_mul(bonus_mult);
        let old_tier = self.live.combo_multiplier;
        self.live.combo_points = self.live.combo_points.saturating_add(points);
        if self.modifiers.stats.combo_floor_x4 && self.live.combo_points < 6 {
            self.live.combo_points = 6;
        }
        let mut new_tier = combo_tier_for_points(self.live.combo_points);
        if self.modifiers.stats.combo_floor_x4 {
            new_tier = new_tier.max(4);
        }
        self.live.combo_multiplier = new_tier;
        if new_tier > self.live.peak_combo_multiplier {
            self.live.peak_combo_multiplier = new_tier;
        }
        if new_tier > old_tier {
            let intensity = if new_tier >= 16 {
                CalloutIntensity::Jackpot
            } else if new_tier >= 8 {
                CalloutIntensity::Big
            } else {
                CalloutIntensity::Normal
            };
            self.push_callout(
                minute,
                CalloutKind::ComboMilestone,
                format!("COMBO x{new_tier}!"),
                format!("Peak multiplier x{}", self.live.peak_combo_multiplier),
                None,
                0,
                intensity,
                false,
            );
            if new_tier >= 4 {
                let _ = self.trigger_fever(
                    minute,
                    format!("Combo x{new_tier} ignites the arena!"),
                    if new_tier >= 16 {
                        CalloutIntensity::Jackpot
                    } else {
                        CalloutIntensity::Big
                    },
                );
            }
        }
    }

    pub fn break_combo(&mut self, minute: u8) {
        let half = usize::from(minute > 45);
        let blocks = self.modifiers.stats.combo_shield_blocks;
        if blocks > 0 && self.combo_shield_used[half] < blocks {
            self.combo_shield_used[half] += 1;
            self.proc_simple(
                PerkId::ComboShield,
                minute,
                "🛡️ COMBO SHIELD!",
                "Combo break blocked",
                CalloutIntensity::Big,
            );
            return;
        }
        let floor = if self.modifiers.stats.combo_floor_x4 {
            6
        } else {
            0
        };
        self.live.combo_points = floor;
        self.live.combo_multiplier = if self.modifiers.stats.combo_floor_x4 {
            4
        } else {
            1
        };
    }

    fn start_fever(&mut self, minute: u8, reason: impl Into<String>, intensity: CalloutIntensity) {
        self.live.fever_minutes_left = FEVER_DURATION_MINUTES;
        self.live.fever_triggers += 1;
        self.fever_cooldown_minutes = 0;
        self.push_callout(
            minute,
            CalloutKind::FeverTriggered,
            format!("🔥 FEVER TIME x{}!", self.live.combo_multiplier.max(4)),
            reason,
            None,
            0,
            intensity,
            false,
        );
    }

    /// Five-minute mini-Fever surge triggered by Sixth-Man Syndicate subs.
    pub fn trigger_mini_fever(&mut self, minute: u8, reason: impl Into<String>) {
        let was_active = self.fever_active();
        self.live.fever_minutes_left = self.live.fever_minutes_left.max(5);
        self.fever_cooldown_minutes = 0;
        if !was_active {
            self.live.fever_triggers += 1;
        }
        self.push_callout(
            minute,
            CalloutKind::FeverTriggered,
            format!("🔥 MINI-FEVER x{}!", self.live.combo_multiplier.max(4)),
            reason,
            None,
            0,
            CalloutIntensity::Big,
            false,
        );
    }

    /// Combo-driven Fever trigger. Blocked while Fever is active or cooling down.
    pub fn trigger_fever(
        &mut self,
        minute: u8,
        reason: impl Into<String>,
        intensity: CalloutIntensity,
    ) -> bool {
        if !self.can_trigger_fever() {
            return false;
        }
        self.start_fever(minute, reason, intensity);
        true
    }

    /// Explicit Golden Touch proc: bypasses cooldown, refreshes an active Fever
    /// without double-counting the burst, and starts Fever outside cooldown.
    pub fn trigger_fever_special(
        &mut self,
        minute: u8,
        reason: impl Into<String>,
        intensity: CalloutIntensity,
    ) {
        if self.fever_active() {
            self.live.fever_minutes_left = FEVER_DURATION_MINUTES;
            self.fever_cooldown_minutes = 0;
            self.push_callout(
                minute,
                CalloutKind::FeverTriggered,
                format!("🔥 FEVER TIME x{}!", self.live.combo_multiplier.max(4)),
                reason,
                None,
                0,
                intensity,
                false,
            );
        } else {
            self.start_fever(minute, reason, intensity);
        }
    }
}
