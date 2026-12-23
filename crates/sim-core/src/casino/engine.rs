//! Live Chaos Mode match state carried inside `MatchSession`.
//!
//! Standard Career Mode matches keep `MatchConfig::casino = None` and never
//! touch anything in this module. Chaos matches use per-player class, quirk,
//! trinket, wound, and stress state alongside the localized Blood Bonds.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::attributes::Position;
use crate::PlayerId;

use super::archetypes::{archetype_def, StarterArchetype};
use super::modifiers::{BountyKind, RunModifier};
use super::opponent::BossKind;
use super::rpg::{
    trinket_effects, AfflictionKind, BloodBondKind, PlayerClass, QuirkId, ResolveState, TrinketId,
    VirtueKind, WoundState,
};
use crate::match_engine::TeamSide;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalloutKind {
    ClassProc,
    ResolveVirtue,
    ResolveAffliction,
    Wound,
    Claimed,
    BloodBond,
    MatchNote,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CalloutIntensity {
    Normal,
    Big,
    Grim,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CasinoMatchCallout {
    pub id: u32,
    pub minute: u8,
    pub kind: CalloutKind,
    pub title: String,
    pub subtitle: String,
    pub player_id: Option<PlayerId>,
    pub player_name: Option<String>,
    pub class: Option<PlayerClass>,
    pub bond: Option<BloodBondKind>,
    pub stress_delta: i32,
    pub intensity: CalloutIntensity,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChaosPlayerMatchUpdate {
    pub stress: u8,
    pub resolve_state: Option<ResolveState>,
    pub wound: WoundState,
    pub claimed: bool,
    pub appeared: bool,
    pub knocks: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CasinoLiveState {
    pub callouts: Vec<CasinoMatchCallout>,
    pub class_procs: BTreeMap<PlayerClass, u32>,
    pub bond_procs: BTreeMap<BloodBondKind, u32>,
    pub resolve_tests: u32,
    pub virtues: u32,
    pub afflictions: u32,
    pub claims: u32,
    pub wounds_inflicted: u32,
    pub player_updates: BTreeMap<PlayerId, ChaosPlayerMatchUpdate>,
}

impl CasinoLiveState {
    fn new() -> Self {
        Self {
            callouts: Vec::new(),
            class_procs: BTreeMap::new(),
            bond_procs: BTreeMap::new(),
            resolve_tests: 0,
            virtues: 0,
            afflictions: 0,
            claims: 0,
            wounds_inflicted: 0,
            player_updates: BTreeMap::new(),
        }
    }
}

/// Per-player setup handed to the match engine for one Chaos fixture.
#[derive(Debug, Clone, PartialEq)]
pub struct ChaosMatchPlayer {
    pub id: PlayerId,
    pub name: String,
    pub position: Position,
    pub class: Option<PlayerClass>,
    pub quirks: Vec<QuirkId>,
    pub trinket: Option<TrinketId>,
    pub stress: u8,
    pub resolve_state: Option<ResolveState>,
    pub wound: WoundState,
    pub veteran_stars: u8,
    pub is_dreg: bool,
    pub nation: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveBloodBond {
    pub kind: BloodBondKind,
    pub player_ids: Vec<PlayerId>,
    pub slot_indices: Vec<usize>,
}

/// Chaos-mode match configuration. Standard Career Mode keeps `None`.
#[derive(Debug, Clone, PartialEq)]
pub struct CasinoMatchModifiers {
    pub user_side: TeamSide,
    pub match_number: u32,
    pub boss_kind: Option<BossKind>,
    pub boss_gimmick: Option<String>,
    pub boss_start_goal_advantage: u8,
    pub boss_keeper_boost: f32,
    pub boss_counter_bonus: f32,
    pub archetype: Option<StarterArchetype>,
    pub run_modifiers: BTreeSet<RunModifier>,
    pub chosen_bounty: Option<BountyKind>,
    pub captain_id: Option<PlayerId>,
    pub players: BTreeMap<PlayerId, ChaosMatchPlayer>,
    pub bonds: Vec<ActiveBloodBond>,
    pub adjacency: BTreeMap<PlayerId, Vec<PlayerId>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChaosPlayerRuntime {
    pub id: PlayerId,
    pub name: String,
    pub position: Position,
    pub class: Option<PlayerClass>,
    pub quirks: Vec<QuirkId>,
    pub trinket: Option<TrinketId>,
    pub stress: u8,
    pub resolve_state: Option<ResolveState>,
    pub wound: WoundState,
    pub veteran_stars: u8,
    pub is_dreg: bool,
    pub claimed: bool,
    pub resolve_tested: bool,
    pub appeared: bool,
    pub knocks: u8,
    pub virtued_this_match: bool,
}

impl ChaosPlayerRuntime {
    pub fn has_quirk(&self, quirk: QuirkId) -> bool {
        self.quirks.contains(&quirk)
    }

    pub fn is_virtuous(&self) -> bool {
        matches!(self.resolve_state, Some(ResolveState::Virtuous(_)))
    }

    pub fn affliction(&self) -> Option<AfflictionKind> {
        match self.resolve_state {
            Some(ResolveState::Afflicted(kind)) => Some(kind),
            _ => None,
        }
    }
}

/// Internal Chaos state owned by `MatchCore`.
#[derive(Debug, Clone)]
pub(crate) struct CasinoRuntime {
    pub modifiers: CasinoMatchModifiers,
    pub live: CasinoLiveState,
    pub players: BTreeMap<PlayerId, ChaosPlayerRuntime>,
    pub ironclad_until_minute: u8,
    pub selfish_active: bool,
    pub reckless_active: bool,
    last_class_callout: BTreeMap<(PlayerId, PlayerClass), u8>,
    last_bond_callout: BTreeMap<BloodBondKind, u8>,
}

impl CasinoRuntime {
    pub fn new(modifiers: CasinoMatchModifiers) -> Self {
        let mut players = BTreeMap::new();
        let mut live = CasinoLiveState::new();
        for (id, setup) in &modifiers.players {
            let runtime = ChaosPlayerRuntime {
                id: *id,
                name: setup.name.clone(),
                position: setup.position,
                class: setup.class,
                quirks: setup.quirks.clone(),
                trinket: setup.trinket,
                stress: setup.stress.min(100),
                resolve_state: setup.resolve_state,
                wound: setup.wound,
                veteran_stars: setup.veteran_stars,
                is_dreg: setup.is_dreg,
                claimed: false,
                resolve_tested: false,
                appeared: false,
                knocks: 0,
                virtued_this_match: false,
            };
            live.player_updates.insert(
                *id,
                ChaosPlayerMatchUpdate {
                    stress: runtime.stress,
                    resolve_state: runtime.resolve_state,
                    wound: runtime.wound,
                    claimed: false,
                    appeared: false,
                    knocks: 0,
                },
            );
            players.insert(*id, runtime);
        }
        Self {
            modifiers,
            live,
            players,
            ironclad_until_minute: 0,
            selfish_active: false,
            reckless_active: false,
            last_class_callout: BTreeMap::new(),
            last_bond_callout: BTreeMap::new(),
        }
    }

    #[allow(dead_code)]
    pub fn user_side(&self) -> TeamSide {
        self.modifiers.user_side
    }

    pub fn player(&self, id: PlayerId) -> Option<&ChaosPlayerRuntime> {
        self.players.get(&id)
    }

    pub fn player_mut(&mut self, id: PlayerId) -> Option<&mut ChaosPlayerRuntime> {
        self.players.get_mut(&id)
    }

    pub fn sync_update(&mut self, id: PlayerId) {
        let Some(player) = self.players.get(&id) else {
            return;
        };
        let update = ChaosPlayerMatchUpdate {
            stress: player.stress,
            resolve_state: player.resolve_state,
            wound: player.wound,
            claimed: player.claimed,
            appeared: player.appeared,
            knocks: player.knocks,
        };
        self.live.player_updates.insert(id, update);
    }

    pub fn push_callout(
        &mut self,
        minute: u8,
        kind: CalloutKind,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        player_id: Option<PlayerId>,
        class: Option<PlayerClass>,
        bond: Option<BloodBondKind>,
        stress_delta: i32,
        intensity: CalloutIntensity,
    ) {
        let id = self.live.callouts.len() as u32 + 1;
        let player_name = player_id.and_then(|id| self.players.get(&id).map(|p| p.name.clone()));
        self.live.callouts.push(CasinoMatchCallout {
            id,
            minute,
            kind,
            title: title.into(),
            subtitle: subtitle.into(),
            player_id,
            player_name,
            class,
            bond,
            stress_delta,
            intensity,
        });
    }

    pub fn note_class_proc(
        &mut self,
        minutes: u8,
        class: PlayerClass,
        player_id: PlayerId,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        intensity: CalloutIntensity,
    ) {
        *self.live.class_procs.entry(class).or_insert(0) += 1;
        if self.last_class_callout.get(&(player_id, class)).copied() == Some(minutes) {
            return;
        }
        self.last_class_callout.insert((player_id, class), minutes);
        self.push_callout(
            minutes,
            CalloutKind::ClassProc,
            title,
            subtitle,
            Some(player_id),
            Some(class),
            None,
            0,
            intensity,
        );
    }

    pub fn note_bond_proc(&mut self, kind: BloodBondKind, minute: u8) {
        *self.live.bond_procs.entry(kind).or_insert(0) += 1;
        if self.last_bond_callout.get(&kind).copied() == Some(minute) {
            return;
        }
        self.last_bond_callout.insert(kind, minute);
    }

    pub fn note_bond_callout(
        &mut self,
        kind: BloodBondKind,
        minute: u8,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        player_ids: Option<Vec<PlayerId>>,
    ) {
        *self.live.bond_procs.entry(kind).or_insert(0) += 1;
        if self.last_bond_callout.get(&kind).copied() == Some(minute) {
            return;
        }
        self.last_bond_callout.insert(kind, minute);
        let player_id = player_ids.as_ref().and_then(|ids| ids.first().copied());
        self.push_callout(
            minute,
            CalloutKind::BloodBond,
            title,
            subtitle,
            player_id,
            None,
            Some(kind),
            0,
            CalloutIntensity::Big,
        );
    }

    pub fn stress_gain_multiplier(&self, player_id: PlayerId) -> f32 {
        let Some(player) = self.players.get(&player_id) else {
            return 1.0;
        };
        let mut mult = 1.0f32;
        if let Some(trinket) = player.trinket {
            mult *= trinket_effects(trinket).stress_gain_mult;
        }
        if player.has_quirk(QuirkId::Stoic) {
            mult *= 0.75;
        }
        if let Some(archetype) = self.modifiers.archetype {
            mult *= archetype_def(archetype).stress_gain_mult;
        }
        for modifier in &self.modifiers.run_modifiers {
            mult *= modifier.stress_gain_multiplier();
        }
        for bond in &self.modifiers.bonds {
            if bond.kind == BloodBondKind::SwornBrethren && bond.player_ids.contains(&player_id) {
                mult *= 0.90;
            }
        }
        mult.clamp(0.35, 2.5)
    }

    /// Adjust a player's Stress, respecting gain modifiers and clamping at 0..=100.
    pub fn adjust_stress(&mut self, player_id: PlayerId, raw_delta: i32) -> i32 {
        let Some(player) = self.players.get(&player_id) else {
            return 0;
        };
        if player.claimed {
            return 0;
        }
        let delta = if raw_delta > 0 {
            let mult = self.stress_gain_multiplier(player_id);
            ((raw_delta as f32) * mult).round() as i32
        } else {
            raw_delta
        };
        if delta == 0 {
            return 0;
        }
        let player = self.players.get_mut(&player_id).expect("checked above");
        let before = i32::from(player.stress);
        let after = (before + delta).clamp(0, 100);
        player.stress = after as u8;
        let actual = after - before;
        self.sync_update(player_id);
        actual
    }

    #[allow(dead_code)]
    pub fn bump_stress_with_callout(
        &mut self,
        player_id: PlayerId,
        raw_delta: i32,
        minute: u8,
    ) -> i32 {
        let actual = self.adjust_stress(player_id, raw_delta);
        if actual >= 5 {
            let name = self
                .players
                .get(&player_id)
                .map(|p| p.name.clone())
                .unwrap_or_else(|| "Player".to_string());
            self.push_callout(
                minute,
                CalloutKind::MatchNote,
                format!("Stress +{actual}"),
                format!("{name} strains under the abyss"),
                Some(player_id),
                None,
                None,
                actual,
                CalloutIntensity::Normal,
            );
        }
        actual
    }

    pub fn set_wound(&mut self, player_id: PlayerId, wound: WoundState) -> bool {
        let Some(player) = self.players.get_mut(&player_id) else {
            return false;
        };
        if player.claimed {
            return false;
        }
        if wound.rank() <= player.wound.rank() {
            return false;
        }
        player.wound = wound;
        self.sync_update(player_id);
        true
    }

    pub fn knock_this_match(&mut self, player_id: PlayerId) {
        if let Some(player) = self.players.get_mut(&player_id) {
            player.knocks = player.knocks.saturating_add(1);
            self.sync_update(player_id);
        }
    }

    pub fn claim_player(&mut self, player_id: PlayerId) -> bool {
        let Some(player) = self.players.get_mut(&player_id) else {
            return false;
        };
        if player.claimed {
            return false;
        }
        player.claimed = true;
        player.wound = WoundState::Wounded;
        self.live.claims += 1;
        self.sync_update(player_id);
        true
    }

    pub fn move_wound_up(&mut self, player_id: PlayerId) -> Option<WoundState> {
        let current = self.players.get(&player_id)?.wound;
        let next = match current {
            WoundState::Healthy => WoundState::Battered,
            WoundState::Battered => WoundState::Wounded,
            WoundState::Wounded => WoundState::Wounded,
        };
        if next != current {
            self.live.wounds_inflicted += 1;
            self.set_wound(player_id, next);
            Some(next)
        } else {
            None
        }
    }

    #[allow(dead_code)]
    pub fn set_resolve(&mut self, player_id: PlayerId, state: ResolveState) {
        if let Some(player) = self.players.get_mut(&player_id) {
            player.resolve_state = Some(state);
            if state.is_virtuous() {
                player.virtued_this_match = true;
            }
        }
        self.sync_update(player_id);
    }

    pub fn note_vessel(&mut self, player_id: PlayerId, minute: u8) {
        self.note_class_proc(
            minute,
            PlayerClass::Vessel,
            player_id,
            "🩸 VESSEL TAKES THE PITCH",
            "Fragile prodigy hungers to grow",
            CalloutIntensity::Normal,
        );
    }

    pub fn note_virtue(&mut self, player_id: PlayerId, kind: VirtueKind, minute: u8) {
        self.live.resolve_tests += 1;
        self.live.virtues += 1;
        let name = self
            .players
            .get(&player_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Player".to_string());
        self.push_callout(
            minute,
            CalloutKind::ResolveVirtue,
            format!("✦ VIRTUE · {}", kind.name().to_uppercase()),
            format!("{name} refuses to break: {}", kind.description()),
            Some(player_id),
            None,
            None,
            0,
            CalloutIntensity::Big,
        );
    }

    pub fn note_affliction(&mut self, player_id: PlayerId, kind: AfflictionKind, minute: u8) {
        self.live.resolve_tests += 1;
        self.live.afflictions += 1;
        let name = self
            .players
            .get(&player_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Player".to_string());
        self.push_callout(
            minute,
            CalloutKind::ResolveAffliction,
            format!("✖ AFFLICTION · {}", kind.name().to_uppercase()),
            format!("{name} cracks: {}", kind.description()),
            Some(player_id),
            None,
            None,
            0,
            CalloutIntensity::Grim,
        );
    }

    pub fn note_claimed(&mut self, player_id: PlayerId, minute: u8) {
        let name = self
            .players
            .get(&player_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Player".to_string());
        self.push_callout(
            minute,
            CalloutKind::Claimed,
            "☠ CLAIMED BY THE PITCH",
            format!("{name} will not walk off this field"),
            Some(player_id),
            None,
            None,
            0,
            CalloutIntensity::Grim,
        );
    }

    pub fn note_wound(&mut self, player_id: PlayerId, wound: WoundState, minute: u8) {
        let name = self
            .players
            .get(&player_id)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "Player".to_string());
        let (title, subtitle, intensity) = match wound {
            WoundState::Battered => (
                format!("🩹 BATTERED · {name}"),
                "A rough knock leaves its mark".to_string(),
                CalloutIntensity::Normal,
            ),
            WoundState::Wounded => (
                format!("💀 DEATH'S DOOR · {name}"),
                "Wounded — one more severe hit will claim them".to_string(),
                CalloutIntensity::Grim,
            ),
            WoundState::Healthy => return,
        };
        self.push_callout(
            minute,
            CalloutKind::Wound,
            title,
            subtitle,
            Some(player_id),
            None,
            None,
            0,
            intensity,
        );
    }
}
