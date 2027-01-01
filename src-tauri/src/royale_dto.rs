//! Typed IPC DTOs for Draft Royale.
//!
//! `sim-core` owns all rules and state; this module flattens it into compact
//! camelCase shapes tailored to the three-screen UI flow (lobby setup, transfer
//! phase, highlight matchday reel).

use serde::{Deserialize, Serialize};
use sim_core::royale::{
    card_def, hero_def, tribe_rule, BuyPlacement, CardInstance, DiscoverSource, HeroId,
    HighlightKind, Lobby, LobbyStatus, Manager, RoundResult, SlotLocation, Tribe, GAME_TITLE,
    HERO_DEFS, TRIBE_THRESHOLDS,
};
use specta::Type;

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleHeroView {
    pub id: String,
    pub name: String,
    pub epithet: String,
    pub kind: String,
    pub cost: u32,
    pub description: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleThresholdView {
    pub threshold: u32,
    pub label: String,
    pub description: String,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleTribeView {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub thresholds: Vec<RoyaleThresholdView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleSetupView {
    pub game_title: String,
    pub seed: u32,
    pub active_tribes: Vec<RoyaleTribeView>,
    pub banned_tribes: Vec<RoyaleTribeView>,
    pub hero_choices: Vec<RoyaleHeroView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleAttributeView {
    pub label: String,
    pub value: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleCardView {
    /// Instance id for owned cards; 0 for shop offers and Discover choices.
    pub id: u32,
    pub def_id: String,
    pub name: String,
    pub nationality: String,
    pub tribe: Option<String>,
    pub tribe_name: Option<String>,
    pub tier: u8,
    pub position: String,
    pub position_label: String,
    pub secondary_positions: Vec<String>,
    pub age: u8,
    pub in_form: bool,
    pub overall: u8,
    pub key_attributes: Vec<RoyaleAttributeView>,
    pub trait_tag: String,
    pub passive: String,
    pub passive_in_form: String,
    pub sell_value: u32,
    pub is_dreg: bool,
    pub growth_level: u8,
    /// Normal copies of this exact card currently owned (used for 2/3 Triple glow).
    pub owned_copies: u32,
    pub triple_progress: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleSlotView {
    pub index: u32,
    pub slot_position: String,
    pub slot_label: String,
    pub line: String,
    pub lane: u8,
    pub card: Option<RoyaleCardView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleSynergyView {
    pub tribe: String,
    pub name: String,
    pub count: usize,
    pub level: u8,
    pub thresholds: Vec<RoyaleThresholdView>,
    pub next_threshold: Option<u32>,
    pub active_bonus: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleShopOfferView {
    pub offer_index: u32,
    pub card: RoyaleCardView,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleDiscoverView {
    pub id: u32,
    pub source: String,
    pub tier: u8,
    pub choices: Vec<RoyaleCardView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleHumanView {
    pub id: u32,
    pub name: String,
    pub hero: RoyaleHeroView,
    pub hp: i32,
    pub max_hp: i32,
    pub coins: u32,
    pub coin_cap: u32,
    pub scout_tier: u8,
    pub upgrade_cost: u32,
    pub can_upgrade: bool,
    pub hero_power_used: bool,
    pub can_trigger_hero_power: bool,
    pub hoarder_armed: bool,
    pub formation: String,
    pub alive: bool,
    pub placement: Option<u32>,
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    pub sell_reward: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleStandingView {
    pub manager_id: u32,
    pub name: String,
    pub is_human: bool,
    pub hero_name: String,
    pub hp: i32,
    pub max_hp: i32,
    pub scout_tier: u8,
    pub alive: bool,
    pub placement: Option<u32>,
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    pub dominant_tribe: Option<String>,
    pub last_opponent_name: Option<String>,
    pub last_opponent_dominant_tribe: Option<String>,
    pub last_result: Option<String>,
    pub last_opponent_was_ghost: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleLobbyView {
    pub game_title: String,
    pub seed: u32,
    pub status: String,
    pub round: u32,
    pub max_rounds: u32,
    pub active_tribes: Vec<RoyaleTribeView>,
    pub banned_tribes: Vec<RoyaleTribeView>,
    pub human: RoyaleHumanView,
    pub shop: Vec<RoyaleShopOfferView>,
    pub shop_frozen: bool,
    pub shop_size: u32,
    pub refresh_cost: u32,
    pub can_refresh: bool,
    pub can_start_matchday: bool,
    pub formations: Vec<String>,
    pub starters: Vec<RoyaleSlotView>,
    pub bench: Vec<RoyaleSlotView>,
    pub synergies: Vec<RoyaleSynergyView>,
    pub standings: Vec<RoyaleStandingView>,
    pub discover: Option<RoyaleDiscoverView>,
    pub pending_discover_count: u32,
    pub notice: Option<String>,
    pub winner_id: Option<u32>,
    pub human_placement: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleHighlightView {
    pub minute: u8,
    pub kind: String,
    pub side: Option<String>,
    pub player_name: Option<String>,
    pub detail: String,
    pub home_score: u8,
    pub away_score: u8,
    pub duration_ms: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleMatchView {
    pub home_manager_id: Option<u32>,
    pub away_manager_id: Option<u32>,
    pub home_name: String,
    pub away_name: String,
    pub home_is_human: bool,
    pub away_is_human: bool,
    pub home_tier: u8,
    pub away_tier: u8,
    pub home_dominant_tribe: Option<String>,
    pub away_dominant_tribe: Option<String>,
    pub home_goals: u8,
    pub away_goals: u8,
    pub home_damage: i32,
    pub away_damage: i32,
    pub highlights: Vec<RoyaleHighlightView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleEliminatedView {
    pub manager_id: u32,
    pub name: String,
    pub is_human: bool,
    pub placement: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleRoundResultView {
    pub round: u32,
    pub human_hp_before: i32,
    pub human_hp_after: i32,
    pub human_placement: Option<u32>,
    pub human_eliminated: bool,
    pub run_finished: bool,
    pub human_damage_dealt: i32,
    pub human_damage_taken: i32,
    pub human_match_index: Option<u32>,
    pub matches: Vec<RoyaleMatchView>,
    pub eliminated: Vec<RoyaleEliminatedView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleMatchdayView {
    pub game_title: String,
    pub lobby: RoyaleLobbyView,
    pub result: RoyaleRoundResultView,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleBuyRequest {
    pub offer_index: u32,
    /// Optional starter slot to replace directly; otherwise auto-places.
    #[serde(default)]
    pub starter_slot: Option<u32>,
    #[serde(default)]
    pub bench_slot: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RoyaleMoveRequest {
    pub from_bench: bool,
    pub from_index: u32,
    pub to_bench: bool,
    pub to_index: u32,
}

pub fn placement_from_request(request: &RoyaleBuyRequest) -> Result<BuyPlacement, String> {
    if let Some(slot) = request.starter_slot {
        if slot >= 11 {
            return Err("invalid starter slot".to_string());
        }
        return Ok(BuyPlacement::Starter(slot as usize));
    }
    if let Some(slot) = request.bench_slot {
        if slot >= 3 {
            return Err("invalid bench slot".to_string());
        }
        return Ok(BuyPlacement::Bench(slot as usize));
    }
    Ok(BuyPlacement::Auto)
}

pub fn slot_location(bench: bool, index: u32) -> Result<SlotLocation, String> {
    if bench {
        if index >= 3 {
            return Err("invalid bench slot".to_string());
        }
        Ok(SlotLocation::Bench(index as usize))
    } else {
        if index >= 11 {
            return Err("invalid starter slot".to_string());
        }
        Ok(SlotLocation::Starter(index as usize))
    }
}

fn hero_view(id: HeroId) -> RoyaleHeroView {
    let definition = hero_def(id);
    RoyaleHeroView {
        id: definition.id.code().to_string(),
        name: definition.name.to_string(),
        epithet: definition.epithet.to_string(),
        kind: match definition.kind {
            sim_core::royale::HeroPowerKind::Active => "active".to_string(),
            sim_core::royale::HeroPowerKind::Passive => "passive".to_string(),
        },
        cost: definition.cost,
        description: definition.description.to_string(),
    }
}

pub fn hero_choices_view(ids: &[HeroId]) -> Vec<RoyaleHeroView> {
    ids.iter().map(|id| hero_view(*id)).collect()
}

fn threshold_views(tribe: Tribe, level: u8) -> Vec<RoyaleThresholdView> {
    let rule = tribe_rule(tribe);
    rule.thresholds
        .iter()
        .enumerate()
        .map(|(index, threshold)| RoyaleThresholdView {
            threshold: TRIBE_THRESHOLDS[index] as u32,
            label: threshold.label.to_string(),
            description: threshold.description.to_string(),
            active: level > index as u8,
        })
        .collect()
}

pub fn tribe_view(tribe: Tribe) -> RoyaleTribeView {
    let rule = tribe_rule(tribe);
    RoyaleTribeView {
        id: tribe.code().to_string(),
        name: rule.name.to_string(),
        tagline: rule.tagline.to_string(),
        thresholds: threshold_views(tribe, 0),
    }
}

fn tribe_views(tribes: &[Tribe]) -> Vec<RoyaleTribeView> {
    tribes.iter().map(|tribe| tribe_view(*tribe)).collect()
}

pub fn setup_view(lobby: &Lobby) -> RoyaleSetupView {
    RoyaleSetupView {
        game_title: GAME_TITLE.to_string(),
        seed: lobby.seed as u32,
        active_tribes: tribe_views(&lobby.active_tribes),
        banned_tribes: tribe_views(&lobby.banned_tribes),
        hero_choices: hero_choices_view(&lobby.hero_choices),
    }
}

fn line_label(line: sim_core::FormationLine) -> &'static str {
    use sim_core::FormationLine;
    match line {
        FormationLine::Goalkeeper => "goalkeeper",
        FormationLine::Defence => "defence",
        FormationLine::Midfield => "midfield",
        FormationLine::Attack => "attack",
    }
}

fn card_view(card: &CardInstance, owned_normal_copies: u32, sell_value: u32) -> RoyaleCardView {
    let def = card.def();
    let nationality = def
        .map(|definition| definition.nationality.label().to_string())
        .unwrap_or_else(|| "Academy".to_string());
    let tribe = card.tribe();
    let key_attributes = card
        .key_attributes()
        .into_iter()
        .map(|(label, value)| RoyaleAttributeView {
            label: label.to_string(),
            value,
        })
        .collect();
    let secondary_positions = card
        .secondary_positions()
        .iter()
        .map(|position| position.code().to_string())
        .collect();
    let trait_tag = def
        .map(|definition| definition.trait_tag().to_string())
        .unwrap_or_else(|| "Academy Filler".to_string());
    let passive = def
        .map(|definition| definition.passive_kind.description(card.in_form))
        .unwrap_or_else(|| "No tribe. No sell value.".to_string());
    let passive_in_form = def
        .map(|definition| definition.passive_in_form())
        .unwrap_or_else(|| "No In-Form upgrade.".to_string());
    RoyaleCardView {
        id: card.id,
        def_id: card.def_id.clone(),
        name: card.name(),
        nationality,
        tribe: tribe.map(|value| value.code().to_string()),
        tribe_name: tribe.map(|value| value.name().to_string()),
        tier: card.tier(),
        position: card.position.code().to_string(),
        position_label: card.position.label().to_string(),
        secondary_positions,
        age: card.age(),
        in_form: card.in_form,
        overall: card.overall(),
        key_attributes,
        trait_tag,
        passive,
        passive_in_form,
        sell_value,
        is_dreg: card.is_dreg(),
        growth_level: card.growth_level,
        owned_copies: owned_normal_copies,
        triple_progress: owned_normal_copies.min(2) as u8,
    }
}

fn owned_normal_copies(manager: &Manager, def_id: &str) -> u32 {
    manager
        .cards
        .values()
        .filter(|card| card.def_id == def_id && !card.in_form)
        .count() as u32
}

fn offer_card_view(manager: &Manager, def_id: &str, sell_value: u32) -> Option<RoyaleCardView> {
    let definition = card_def(def_id)?;
    let card = CardInstance::new(0, definition);
    let owned = owned_normal_copies(manager, def_id);
    Some(card_view(&card, owned, sell_value))
}

fn human_can_trigger_hero_power(manager: &Manager) -> bool {
    let definition = hero_def(manager.hero);
    if !manager.alive
        || manager.hero_power_used_this_round
        || manager.coins < definition.cost
        || definition.kind == sim_core::royale::HeroPowerKind::Passive
    {
        return false;
    }
    match manager.hero {
        HeroId::YouthGuru => manager.cards.values().any(|card| {
            !card.is_dreg() && (card.age() <= 21 || card.tribe() == Some(Tribe::Wonderkids))
        }),
        HeroId::Tactician => manager
            .cards
            .values()
            .any(|card| !card.is_dreg() && !card.in_form),
        HeroId::ScoutMaster | HeroId::Hoarder => true,
        HeroId::WheelDealer | HeroId::Gaffer | HeroId::TalentSpotter | HeroId::BoardroomFixer => {
            false
        }
    }
}

fn human_view(lobby: &Lobby, manager: &Manager) -> RoyaleHumanView {
    let sell_reward = if manager.hoarder_armed { 2 } else { 1 };
    let can_upgrade = lobby.status == LobbyStatus::Transfer
        && manager.alive
        && manager.scout_tier < 6
        && manager.coins >= manager.effective_upgrade_cost();
    RoyaleHumanView {
        id: manager.id,
        name: manager.name.clone(),
        hero: hero_view(manager.hero),
        hp: manager.hp,
        max_hp: manager.max_hp,
        coins: manager.coins,
        coin_cap: sim_core::royale::config::COIN_CAP,
        scout_tier: manager.scout_tier,
        upgrade_cost: manager.effective_upgrade_cost(),
        can_upgrade,
        hero_power_used: manager.hero_power_used_this_round,
        can_trigger_hero_power: lobby.status == LobbyStatus::Transfer
            && human_can_trigger_hero_power(manager),
        hoarder_armed: manager.hoarder_armed,
        formation: manager.formation.code().to_string(),
        alive: manager.alive,
        placement: manager.placement,
        wins: manager.wins,
        losses: manager.losses,
        draws: manager.draws,
        sell_reward,
    }
}

fn slots_view(manager: &Manager, in_transfer: bool) -> (Vec<RoyaleSlotView>, Vec<RoyaleSlotView>) {
    let sell_reward = if manager.hoarder_armed { 2 } else { 1 };
    let mut starters = Vec::with_capacity(11);
    for (index, slot) in manager.formation.slots().iter().enumerate() {
        let card = manager
            .starters
            .get(index)
            .and_then(|id| manager.cards.get(id))
            .map(|card| {
                let owned = owned_normal_copies(manager, &card.def_id);
                let sell = if card.is_dreg() || !in_transfer || !manager.alive {
                    0
                } else {
                    sell_reward
                };
                card_view(card, owned, sell)
            });
        starters.push(RoyaleSlotView {
            index: index as u32,
            slot_position: slot.position.code().to_string(),
            slot_label: slot.position.label().to_string(),
            line: line_label(slot.line).to_string(),
            lane: slot.lane,
            card,
        });
    }
    let mut bench = Vec::with_capacity(3);
    for index in 0..3usize {
        let card = manager
            .bench
            .get(index)
            .copied()
            .flatten()
            .and_then(|id| manager.cards.get(&id))
            .map(|card| {
                let owned = owned_normal_copies(manager, &card.def_id);
                let sell = if card.is_dreg() || !in_transfer || !manager.alive {
                    0
                } else {
                    sell_reward
                };
                card_view(card, owned, sell)
            });
        bench.push(RoyaleSlotView {
            index: index as u32,
            slot_position: "BENCH".to_string(),
            slot_label: format!("Bench {}", index + 1),
            line: "bench".to_string(),
            lane: index as u8,
            card,
        });
    }
    (starters, bench)
}

fn synergies_view(lobby: &Lobby, manager: &Manager) -> Vec<RoyaleSynergyView> {
    let counts = manager.starter_tribe_counts();
    lobby
        .active_tribes
        .iter()
        .map(|tribe| {
            let count = counts.get(tribe).copied().unwrap_or(0);
            let level = sim_core::royale::tribe_synergy_level(count);
            let rule = tribe_rule(*tribe);
            let thresholds = threshold_views(*tribe, level);
            let next_threshold = if level >= 3 {
                None
            } else {
                Some(TRIBE_THRESHOLDS[level as usize] as u32)
            };
            let active_bonus = if level > 0 {
                Some(
                    rule.thresholds[(level - 1) as usize]
                        .description
                        .to_string(),
                )
            } else {
                None
            };
            RoyaleSynergyView {
                tribe: tribe.code().to_string(),
                name: tribe.name().to_string(),
                count,
                level,
                thresholds,
                next_threshold,
                active_bonus,
            }
        })
        .collect()
}

fn standings_view(lobby: &Lobby) -> Vec<RoyaleStandingView> {
    let mut rows: Vec<RoyaleStandingView> = lobby
        .managers
        .iter()
        .map(|manager| RoyaleStandingView {
            manager_id: manager.id,
            name: manager.name.clone(),
            is_human: manager.is_human,
            hero_name: hero_def(manager.hero).name.to_string(),
            hp: manager.hp,
            max_hp: manager.max_hp,
            scout_tier: manager.scout_tier,
            alive: manager.alive,
            placement: manager.placement,
            wins: manager.wins,
            losses: manager.losses,
            draws: manager.draws,
            dominant_tribe: manager
                .dominant_tribe()
                .map(|tribe| tribe.name().to_string()),
            last_opponent_name: manager
                .last_opponent
                .as_ref()
                .map(|opponent| opponent.name.clone()),
            last_opponent_dominant_tribe: manager
                .last_opponent
                .as_ref()
                .and_then(|opponent| opponent.dominant_tribe)
                .map(|tribe| tribe.name().to_string()),
            last_result: manager
                .last_opponent
                .as_ref()
                .map(|opponent| opponent.result.clone()),
            last_opponent_was_ghost: manager
                .last_opponent
                .as_ref()
                .is_some_and(|opponent| opponent.was_ghost),
        })
        .collect();
    rows.sort_by(|a, b| {
        b.alive
            .cmp(&a.alive)
            .then_with(|| match (a.alive, b.alive) {
                (true, true) => {
                    b.hp.cmp(&a.hp)
                        .then_with(|| a.manager_id.cmp(&b.manager_id))
                }
                _ => a
                    .placement
                    .unwrap_or(u32::MAX)
                    .cmp(&b.placement.unwrap_or(u32::MAX))
                    .then_with(|| a.manager_id.cmp(&b.manager_id)),
            })
    });
    rows
}

fn status_label(status: LobbyStatus) -> &'static str {
    match status {
        LobbyStatus::Setup => "setup",
        LobbyStatus::Transfer => "transfer",
        LobbyStatus::Finished => "finished",
    }
}

pub fn lobby_view(lobby: &Lobby) -> Option<RoyaleLobbyView> {
    let human_idx = lobby.human_index()?;
    let human = lobby.managers.get(human_idx)?;
    let in_transfer = lobby.status == LobbyStatus::Transfer && human.alive;
    let (starters, bench) = slots_view(human, in_transfer);
    let shop = human
        .shop
        .iter()
        .enumerate()
        .filter_map(|(index, def_id)| {
            offer_card_view(human, def_id, 0).map(|card| RoyaleShopOfferView {
                offer_index: index as u32,
                card,
            })
        })
        .collect();
    let discover = human.pending_discovers.front().map(|offer| {
        let choices = offer
            .choices
            .iter()
            .filter_map(|def_id| offer_card_view(human, def_id, 0))
            .collect();
        RoyaleDiscoverView {
            id: offer.id,
            source: match offer.source {
                DiscoverSource::TripleFusion => "triple_fusion".to_string(),
                DiscoverSource::ScoutMaster => "scout_master".to_string(),
            },
            tier: offer.tier,
            choices,
        }
    });
    let refresh_cost = human.refresh_cost();
    Some(RoyaleLobbyView {
        game_title: GAME_TITLE.to_string(),
        seed: lobby.seed as u32,
        status: status_label(lobby.status).to_string(),
        round: lobby.round,
        max_rounds: sim_core::royale::config::MAX_LOBBY_ROUNDS,
        active_tribes: tribe_views(&lobby.active_tribes),
        banned_tribes: tribe_views(&lobby.banned_tribes),
        human: human_view(lobby, human),
        shop,
        shop_frozen: human.shop_frozen,
        shop_size: sim_core::royale::config::TIER_SHOP_SIZES
            [usize::from(human.scout_tier.clamp(1, 6) - 1)] as u32,
        refresh_cost,
        can_refresh: in_transfer && human.coins >= refresh_cost,
        can_start_matchday: in_transfer && human.pending_discovers.is_empty(),
        formations: sim_core::Formation::ALL
            .iter()
            .map(|formation| formation.code().to_string())
            .collect(),
        starters,
        bench,
        synergies: synergies_view(lobby, human),
        standings: standings_view(lobby),
        discover,
        pending_discover_count: human.pending_discovers.len() as u32,
        notice: lobby.notice.clone(),
        winner_id: lobby.winner_id,
        human_placement: human.placement,
    })
}

fn highlight_kind_label(kind: HighlightKind) -> &'static str {
    match kind {
        HighlightKind::Goal => "goal",
        HighlightKind::Woodwork => "woodwork",
        HighlightKind::Save => "save",
        HighlightKind::YellowCard => "yellow_card",
        HighlightKind::RedCard => "red_card",
        HighlightKind::FullTime => "full_time",
    }
}

fn side_label(side: sim_core::TeamSide) -> String {
    match side {
        sim_core::TeamSide::Home => "home".to_string(),
        sim_core::TeamSide::Away => "away".to_string(),
    }
}

pub fn round_result_view(lobby: &Lobby, result: &RoundResult) -> RoyaleRoundResultView {
    let human_id = lobby.human_id;
    let matches: Vec<RoyaleMatchView> = result
        .matches
        .iter()
        .map(|mat| RoyaleMatchView {
            home_manager_id: mat.home_manager_id,
            away_manager_id: mat.away_manager_id,
            home_name: mat.home_name.clone(),
            away_name: mat.away_name.clone(),
            home_is_human: mat.home_manager_id.is_some() && mat.home_manager_id == human_id,
            away_is_human: mat.away_manager_id.is_some() && mat.away_manager_id == human_id,
            home_tier: mat.home_tier,
            away_tier: mat.away_tier,
            home_dominant_tribe: mat
                .home_dominant_tribe
                .map(|tribe| tribe.name().to_string()),
            away_dominant_tribe: mat
                .away_dominant_tribe
                .map(|tribe| tribe.name().to_string()),
            home_goals: mat.home_goals,
            away_goals: mat.away_goals,
            home_damage: mat.home_damage,
            away_damage: mat.away_damage,
            highlights: mat
                .highlights
                .iter()
                .map(|highlight| RoyaleHighlightView {
                    minute: highlight.minute,
                    kind: highlight_kind_label(highlight.kind).to_string(),
                    side: highlight.side.map(side_label),
                    player_name: highlight.player_name.clone(),
                    detail: highlight.detail.clone(),
                    home_score: highlight.home_score,
                    away_score: highlight.away_score,
                    duration_ms: highlight.duration_ms,
                })
                .collect(),
        })
        .collect();

    let (human_damage_dealt, human_damage_taken) = result
        .human_match_index
        .and_then(|index| result.matches.get(index))
        .map(|mat| {
            let human_home = mat.home_manager_id.is_some() && mat.home_manager_id == human_id;
            if human_home {
                (mat.away_damage, mat.home_damage)
            } else {
                (mat.home_damage, mat.away_damage)
            }
        })
        .unwrap_or((0, 0));

    RoyaleRoundResultView {
        round: result.round,
        human_hp_before: result.human_hp_before,
        human_hp_after: result.human_hp_after,
        human_placement: result.human_placement,
        human_eliminated: result.human_eliminated,
        run_finished: result.run_finished,
        human_damage_dealt,
        human_damage_taken,
        human_match_index: result.human_match_index.map(|index| index as u32),
        matches,
        eliminated: result
            .eliminated
            .iter()
            .map(|entry| RoyaleEliminatedView {
                manager_id: entry.manager_id,
                name: entry.name.clone(),
                is_human: entry.is_human,
                placement: entry.placement,
            })
            .collect(),
    }
}

pub fn matchday_view(lobby: &Lobby, result: &RoundResult) -> Option<RoyaleMatchdayView> {
    Some(RoyaleMatchdayView {
        game_title: GAME_TITLE.to_string(),
        lobby: lobby_view(lobby)?,
        result: round_result_view(lobby, result),
    })
}

pub fn all_heroes() -> Vec<RoyaleHeroView> {
    HERO_DEFS
        .iter()
        .map(|definition| hero_view(definition.id))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::royale::{simulate_full_ai_lobby, Lobby};

    #[test]
    fn setup_and_lobby_views_are_well_formed() {
        let mut lobby = Lobby::new(42);
        let setup = setup_view(&lobby);
        assert_eq!(setup.game_title, GAME_TITLE);
        assert_eq!(setup.active_tribes.len(), 5);
        assert_eq!(setup.banned_tribes.len(), 3);
        assert_eq!(setup.hero_choices.len(), 3);

        lobby.select_manager(0).expect("select manager");
        let view = lobby_view(&lobby).expect("lobby view");
        assert_eq!(view.status, "transfer");
        assert_eq!(view.round, 1);
        assert_eq!(view.shop.len(), 3);
        assert_eq!(view.starters.len(), 11);
        assert_eq!(view.bench.len(), 3);
        assert_eq!(view.synergies.len(), 5);
        assert_eq!(view.standings.len(), 8);
        assert!(view.human.coins == 3);
        assert!(view.starters.iter().all(|slot| slot.card.is_some()));

        let result = lobby.start_matchday().expect("matchday");
        let matchday = matchday_view(&lobby, &result).expect("matchday view");
        assert!(matchday.result.human_match_index.is_some());
        let human_match =
            &matchday.result.matches[matchday.result.human_match_index.unwrap() as usize];
        assert!(!human_match.highlights.is_empty());
        assert!(human_match
            .highlights
            .iter()
            .any(|highlight| highlight.kind == "full_time"));
        assert_eq!(matchday.lobby.standings.len(), 8);
    }

    #[test]
    fn finished_lobby_view_handles_eliminated_human() {
        let lobby = simulate_full_ai_lobby(42);
        let view = lobby_view(&lobby).expect("finished lobby view");
        assert_eq!(view.status, "finished");
        assert_eq!(view.standings.len(), 8);
        assert!(view.human_placement.is_some());
        assert!(view.winner_id.is_some());
    }
}
