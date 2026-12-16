//! Shared transfer-interest model.
//!
//! The model is a pure, deterministic read over the world plus optional career
//! context (the current date, transfer list, and how well the buying club is
//! living up to its identity). The same evaluation powers Player Search and the
//! user's bid/contract negotiation flow, so a player shown as a realistic target
//! does not unexpectedly reject a move on reputation alone.
//!
//! AI-to-AI transfers deliberately do not call this module: their economy stays
//! calibrated by the season soak.

use std::collections::{BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

use crate::identity::{
    evaluate_identity_fit_with_baseline, ClubIdentity, IdentityFitBaseline, IdentityFitTier,
};
use crate::market::{player_value, SquadRole};
use crate::operations::SquadTier;
use crate::personality::PlayerTrait;
use crate::scouting::estimate_wage_and_role;
use crate::world::{Club, ClubId, Player, PlayerId, World};
use crate::{Game, GameDate};

/// Days before expiry that count as a short (six-month) contract.
pub const SIX_MONTHS_DAYS: u32 = 183;
/// Days before expiry that count as a one-year contract.
pub const ONE_YEAR_DAYS: u32 = 365;

/// How interested a player is in a move to a particular buying club.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferInterest {
    Keen,
    Open,
    Doubtful,
    Uninterested,
}

impl TransferInterest {
    pub const ALL: [Self; 4] = [Self::Keen, Self::Open, Self::Doubtful, Self::Uninterested];

    pub fn label(self) -> &'static str {
        match self {
            Self::Keen => "Keen",
            Self::Open => "Open",
            Self::Doubtful => "Doubtful",
            Self::Uninterested => "Uninterested",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Keen => "keen",
            Self::Open => "open",
            Self::Doubtful => "doubtful",
            Self::Uninterested => "uninterested",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "keen" => Some(Self::Keen),
            "open" => Some(Self::Open),
            "doubtful" => Some(Self::Doubtful),
            "uninterested" => Some(Self::Uninterested),
            _ => None,
        }
    }

    /// Realistic targets are the tiers a manager can actually persuade to move.
    pub fn is_realistic(self) -> bool {
        matches!(self, Self::Keen | Self::Open)
    }
}

/// Concise, explainable result of one transfer-interest evaluation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferInterestAssessment {
    pub tier: TransferInterest,
    pub reason: String,
}

impl TransferInterestAssessment {
    pub fn new(tier: TransferInterest, reason: impl Into<String>) -> Self {
        Self {
            tier,
            reason: reason.into(),
        }
    }
}

/// Bucket used by Player Search contract-expiry filters and row badges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContractExpiryStatus {
    FreeAgent,
    #[serde(rename = "within_6_months")]
    Within6Months,
    #[serde(rename = "within_1_year")]
    Within1Year,
    Beyond,
}

impl ContractExpiryStatus {
    pub fn label(self) -> &'static str {
        match self {
            Self::FreeAgent => "Free agent",
            Self::Within6Months => "Within 6 months",
            Self::Within1Year => "Within 1 year",
            Self::Beyond => "Beyond 1 year",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::FreeAgent => "free_agent",
            Self::Within6Months => "within_6_months",
            Self::Within1Year => "within_1_year",
            Self::Beyond => "beyond",
        }
    }
}

/// Player Search contract-expiry filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ContractExpiryFilter {
    #[default]
    Any,
    #[serde(rename = "within_6_months")]
    Within6Months,
    #[serde(rename = "within_1_year")]
    Within1Year,
}

impl ContractExpiryFilter {
    pub const ALL: [Self; 3] = [Self::Any, Self::Within6Months, Self::Within1Year];

    pub fn label(self) -> &'static str {
        match self {
            Self::Any => "Any",
            Self::Within6Months => "Within 6 months",
            Self::Within1Year => "Within 1 year",
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Within6Months => "within_6_months",
            Self::Within1Year => "within_1_year",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "any" => Some(Self::Any),
            "within_6_months" | "within6months" => Some(Self::Within6Months),
            "within_1_year" | "within1year" => Some(Self::Within1Year),
            _ => None,
        }
    }

    pub fn matches(self, status: ContractExpiryStatus) -> bool {
        match self {
            Self::Any => true,
            Self::Within6Months => matches!(
                status,
                ContractExpiryStatus::FreeAgent | ContractExpiryStatus::Within6Months
            ),
            Self::Within1Year => !matches!(status, ContractExpiryStatus::Beyond),
        }
    }
}

/// Contract bucket for a player relative to a reference date.
pub fn contract_expiry_status(player: &Player, date: GameDate) -> ContractExpiryStatus {
    if player.club_id.is_none() {
        return ContractExpiryStatus::FreeAgent;
    }
    if player.contract_expires <= date.add_days(SIX_MONTHS_DAYS) {
        ContractExpiryStatus::Within6Months
    } else if player.contract_expires <= date.add_days(ONE_YEAR_DAYS) {
        ContractExpiryStatus::Within1Year
    } else {
        ContractExpiryStatus::Beyond
    }
}

/// Precomputed buyer/context data so batch views can evaluate thousands of
/// players without rescanning the world for every row.
#[derive(Debug, Clone)]
pub struct TransferInterestModel {
    buyer_club: Club,
    buyer_club_id: ClubId,
    date: GameDate,
    buyer_tier: u8,
    buyer_prestige: i32,
    buyer_wage_bill: u32,
    buyer_baseline: IdentityFitBaseline,
    buyer_identity: ClubIdentity,
    buyer_alignment: u8,
    transfer_listed: BTreeSet<PlayerId>,
    club_tiers: HashMap<ClubId, u8>,
    club_prestige: HashMap<ClubId, i32>,
    /// Sorted senior abilities (descending) per club, used for current-role rank.
    squads: HashMap<ClubId, Vec<u8>>,
}

impl TransferInterestModel {
    /// Build a model from raw world data. This corresponds to the pure
    /// `evaluate_transfer_interest(world, buyer, player)` helper: no transfer
    /// list, no live alignment score, and the opening-day reference date.
    pub fn from_world(
        world: &World,
        buyer_club_id: ClubId,
        date: GameDate,
        transfer_listed: &BTreeSet<PlayerId>,
        alignment: u8,
    ) -> Option<Self> {
        let buyer_club = world.club(buyer_club_id)?.clone();
        let league_rep: HashMap<_, _> = world
            .leagues
            .iter()
            .map(|league| (league.id, league.reputation))
            .collect();
        let buyer_tier = world
            .league(buyer_club.league_id)
            .map_or(2, |league| league.tier);
        let buyer_prestige = i32::from(buyer_club.reputation)
            + i32::from(league_rep.get(&buyer_club.league_id).copied().unwrap_or(8));

        let mut club_tiers = HashMap::with_capacity(world.clubs.len());
        let mut club_prestige = HashMap::with_capacity(world.clubs.len());
        for club in &world.clubs {
            let tier = world.league(club.league_id).map_or(2, |league| league.tier);
            let reputation = i32::from(club.reputation)
                + i32::from(league_rep.get(&club.league_id).copied().unwrap_or(8));
            club_tiers.insert(club.id, tier);
            club_prestige.insert(club.id, reputation);
        }

        let mut squads: HashMap<ClubId, Vec<u8>> = HashMap::new();
        let mut buyer_wage_bill = 0u32;
        for player in &world.players {
            if player.squad_tier != SquadTier::Senior {
                continue;
            }
            let Some(club_id) = player.club_id else {
                continue;
            };
            squads
                .entry(club_id)
                .or_default()
                .push(player.hidden.current_ability);
            if club_id == buyer_club_id {
                buyer_wage_bill = buyer_wage_bill.saturating_add(player.wage);
            }
        }
        for abilities in squads.values_mut() {
            abilities.sort_unstable_by(|first, second| second.cmp(first));
        }

        let buyer_identity = buyer_club.identity.clone().unwrap_or_default();
        let buyer_baseline = IdentityFitBaseline::for_league(world, buyer_club.league_id);

        Some(Self {
            buyer_club,
            buyer_club_id,
            date,
            buyer_tier,
            buyer_prestige,
            buyer_wage_bill,
            buyer_baseline,
            buyer_identity,
            buyer_alignment: alignment,
            transfer_listed: transfer_listed.clone(),
            club_tiers,
            club_prestige,
            squads,
        })
    }

    /// Build the model with live career context: current date, transfer list,
    /// active club identity, and how well the club is executing that identity.
    pub fn for_game(game: &Game, buyer_club_id: ClubId) -> Option<Self> {
        let profile = game.club_style_profile(buyer_club_id);
        let alignment = if profile.matches >= 5 {
            profile.alignment_score
        } else {
            0
        };
        let mut model = Self::from_world(
            &game.world,
            buyer_club_id,
            game.date,
            &game.transfer_list,
            alignment,
        )?;
        model.buyer_identity = game.club_identity(buyer_club_id);
        model.buyer_baseline =
            IdentityFitBaseline::for_league(&game.world, model.buyer_club.league_id);
        Some(model)
    }

    pub fn buyer_club_id(&self) -> ClubId {
        self.buyer_club_id
    }

    pub fn date(&self) -> GameDate {
        self.date
    }

    pub fn evaluate_id(&self, world: &World, player_id: PlayerId) -> TransferInterestAssessment {
        let Some(player) = world.player(player_id) else {
            return TransferInterestAssessment::new(
                TransferInterest::Uninterested,
                "Player not found",
            );
        };
        self.evaluate(world, player)
    }

    /// Evaluate one player using the precomputed buyer context.
    pub fn evaluate(&self, world: &World, player: &Player) -> TransferInterestAssessment {
        let Some(seller) = player.club_id.and_then(|club_id| world.club(club_id)) else {
            return self.evaluate_free_agent(player);
        };

        if seller.id == self.buyer_club_id {
            return TransferInterestAssessment::new(
                TransferInterest::Open,
                "Open — already at the club",
            );
        }

        let mut score = 0.0_f64;
        let mut drivers: Vec<String> = Vec::new();
        let mut tier_block: Option<String> = None;
        let mut financial_block: Option<String> = None;
        let mut role_block: Option<String> = None;
        let mut hard_uninterested = false;
        let mut cap_doubtful = false;

        let listed = self.transfer_listed.contains(&player.id);
        let expiry = contract_expiry_status(player, self.date);
        let current_role = self.current_role(player);

        // 5. Player situation.
        if listed {
            score += 22.0;
            drivers.push("transfer-listed".to_string());
        }
        match expiry {
            ContractExpiryStatus::Within6Months => {
                score += 10.0;
                drivers.push("expiring contract".to_string());
            }
            ContractExpiryStatus::Within1Year => {
                score += 6.0;
                drivers.push("expiring contract".to_string());
            }
            ContractExpiryStatus::FreeAgent | ContractExpiryStatus::Beyond => {}
        }

        // 1. Club & league reputation gap.
        let seller_tier = self
            .club_tiers
            .get(&seller.id)
            .copied()
            .or_else(|| world.league(seller.league_id).map(|league| league.tier))
            .unwrap_or(2);
        let seller_prestige = self
            .club_prestige
            .get(&seller.id)
            .copied()
            .unwrap_or_else(|| {
                i32::from(seller.reputation)
                    + world
                        .league(seller.league_id)
                        .map_or(8, |league| i32::from(league.reputation))
            });
        let reputation_gap = self.buyer_prestige - seller_prestige;
        let mercenary = player.has_trait(PlayerTrait::Mercenary);
        if mercenary && (reputation_gap > 0 || (self.buyer_tier == 1 && seller_tier > 1)) {
            score += 8.0;
            drivers.push("Mercenary ambition".to_string());
        }
        if reputation_gap >= 0 {
            // Sideways and upward moves in reputation are rewarded modestly.
            score += 2.0 + (f64::from(reputation_gap) * 0.35).min(8.0);
        } else {
            score += (f64::from(reputation_gap) * 1.25).max(-30.0);
        }

        // 2. League tier step.
        if self.buyer_tier > seller_tier {
            let step = i32::from(self.buyer_tier - seller_tier);
            let prime = (22..=29).contains(&player.age);
            let fringe = listed
                || matches!(
                    current_role,
                    Some(SquadRole::Rotation | SquadRole::Backup | SquadRole::Prospect)
                );
            let mut penalty = if prime && !fringe {
                52.0 * f64::from(step)
            } else if prime {
                12.0 * f64::from(step)
            } else if player.age >= 31 || player.age <= 21 {
                4.0 * f64::from(step)
            } else {
                20.0 * f64::from(step)
            };
            if mercenary {
                penalty *= 0.75;
            }
            score -= penalty;
            if prime && !fringe && !mercenary && penalty >= 40.0 {
                tier_block = Some(format!("Wants Tier {} football", seller_tier));
            } else if prime && !fringe && mercenary && self.buyer_tier > 1 && penalty >= 40.0 {
                tier_block = Some(format!("Wants Tier {} football", seller_tier));
            }
        } else if self.buyer_tier < seller_tier {
            let step = i32::from(seller_tier - self.buyer_tier).min(2);
            score += 18.0 * f64::from(step);
            drivers.push(format!("Tier {} football", self.buyer_tier));
        }

        let (wage_demand, buyer_role) = estimate_wage_and_role(player, &self.buyer_club);

        // 4. Squad role / playing time.
        let buyer_starter = matches!(buyer_role, SquadRole::KeyPlayer | SquadRole::FirstTeam);
        let current_starter = matches!(
            current_role,
            Some(SquadRole::KeyPlayer | SquadRole::FirstTeam)
        );
        if !current_starter && buyer_starter {
            let bonus = if buyer_role == SquadRole::KeyPlayer {
                18.0
            } else {
                14.0
            };
            score += bonus;
            drivers.push(role_phrase(buyer_role).to_string());
        } else if current_starter && !buyer_starter {
            score -= 10.0;
            role_block = Some("Would not be a regular starter".to_string());
        } else if buyer_role == SquadRole::KeyPlayer && current_role == Some(SquadRole::KeyPlayer) {
            score += 4.0;
        } else if buyer_starter && current_starter {
            score += 3.0;
        }

        // 6. Club identity synergy.
        let fit =
            evaluate_identity_fit_with_baseline(player, &self.buyer_identity, &self.buyer_baseline);
        match fit.tier {
            IdentityFitTier::StrongFit => {
                let bonus = if self.buyer_alignment >= 70 {
                    10.0
                } else {
                    6.0
                };
                score += bonus;
                drivers.push("Strong Identity Fit".to_string());
            }
            IdentityFitTier::GoodFit => score += 2.0,
            IdentityFitTier::Neutral => {}
        }

        // 3. Financial feasibility: fee against cash and wage against room.
        let fee = estimated_fee(player, expiry, listed);
        let balance = self.buyer_club.balance.max(0);
        if fee > balance {
            hard_uninterested = true;
            financial_block = Some("Fee likely exceeds available budget".to_string());
            score -= 70.0;
        } else if balance > 0 && fee > (balance / 4).saturating_mul(3) {
            cap_doubtful = true;
            financial_block = Some("Fee would take most of the transfer budget".to_string());
            score -= 18.0;
        } else if balance > 0 && fee > (balance / 5).saturating_mul(3) {
            score -= 8.0;
        }

        let wage_room = self
            .buyer_club
            .wage_budget
            .saturating_sub(self.buyer_wage_bill);
        if wage_room == 0 || u64::from(wage_demand) * 100 > u64::from(wage_room).saturating_mul(125)
        {
            hard_uninterested = true;
            if financial_block.is_none() {
                financial_block = Some("Wages likely exceed remaining budget".to_string());
            }
            score -= 70.0;
        } else if wage_demand > wage_room {
            cap_doubtful = true;
            if financial_block.is_none() {
                financial_block = Some("Wages likely exceed remaining budget".to_string());
            }
            score -= 24.0;
        } else if u64::from(wage_demand) * 100 > u64::from(wage_room).saturating_mul(85) {
            score -= 5.0;
        }

        let raw_tier = if hard_uninterested {
            TransferInterest::Uninterested
        } else if score >= 30.0 {
            TransferInterest::Keen
        } else if score >= 4.0 {
            TransferInterest::Open
        } else if score >= -28.0 {
            TransferInterest::Doubtful
        } else {
            TransferInterest::Uninterested
        };
        let tier = if cap_doubtful
            && matches!(raw_tier, TransferInterest::Keen | TransferInterest::Open)
        {
            TransferInterest::Doubtful
        } else {
            raw_tier
        };

        let reason = match tier {
            TransferInterest::Keen | TransferInterest::Open => {
                let summary = if drivers.is_empty() {
                    if reputation_gap > 4 {
                        "ambitious move".to_string()
                    } else {
                        "fits the squad".to_string()
                    }
                } else {
                    drivers.join(" & ")
                };
                format!("{} — {summary}", tier.label())
            }
            TransferInterest::Doubtful | TransferInterest::Uninterested => tier_block
                .or(financial_block)
                .or(role_block)
                .or_else(|| {
                    if reputation_gap < -4 {
                        Some("Prefers a bigger club".to_string())
                    } else if tier == TransferInterest::Doubtful {
                        Some("Doubtful — move lacks appeal".to_string())
                    } else {
                        Some("Uninterested — not a realistic target".to_string())
                    }
                })
                .expect("negative tier always has a reason"),
        };

        TransferInterestAssessment::new(tier, reason)
    }

    fn evaluate_free_agent(&self, player: &Player) -> TransferInterestAssessment {
        let mut score = 18.0_f64;
        let mut drivers = vec!["free agent".to_string()];
        let (wage_demand, buyer_role) = estimate_wage_and_role(player, &self.buyer_club);
        let buyer_starter = matches!(buyer_role, SquadRole::KeyPlayer | SquadRole::FirstTeam);
        if buyer_starter {
            score += if buyer_role == SquadRole::KeyPlayer {
                16.0
            } else {
                12.0
            };
            drivers.push(role_phrase(buyer_role).to_string());
        } else {
            score += 4.0;
        }

        let fit =
            evaluate_identity_fit_with_baseline(player, &self.buyer_identity, &self.buyer_baseline);
        match fit.tier {
            IdentityFitTier::StrongFit => {
                score += if self.buyer_alignment >= 70 {
                    10.0
                } else {
                    6.0
                };
                drivers.push("Strong Identity Fit".to_string());
            }
            IdentityFitTier::GoodFit => score += 2.0,
            IdentityFitTier::Neutral => {}
        }

        let mut hard_uninterested = false;
        let mut cap_doubtful = false;
        let mut financial_block = None;
        let wage_room = self
            .buyer_club
            .wage_budget
            .saturating_sub(self.buyer_wage_bill);
        if wage_room == 0 || u64::from(wage_demand) * 100 > u64::from(wage_room).saturating_mul(125)
        {
            hard_uninterested = true;
            financial_block = Some("Wages likely exceed remaining budget".to_string());
            score -= 70.0;
        } else if wage_demand > wage_room {
            cap_doubtful = true;
            financial_block = Some("Wages likely exceed remaining budget".to_string());
            score -= 24.0;
        }

        let raw_tier = if hard_uninterested {
            TransferInterest::Uninterested
        } else if score >= 30.0 {
            TransferInterest::Keen
        } else if score >= 4.0 {
            TransferInterest::Open
        } else if score >= -28.0 {
            TransferInterest::Doubtful
        } else {
            TransferInterest::Uninterested
        };
        let tier = if cap_doubtful
            && matches!(raw_tier, TransferInterest::Keen | TransferInterest::Open)
        {
            TransferInterest::Doubtful
        } else {
            raw_tier
        };
        let reason = match tier {
            TransferInterest::Keen | TransferInterest::Open => {
                format!("{} — {}", tier.label(), drivers.join(" & "))
            }
            TransferInterest::Doubtful | TransferInterest::Uninterested => financial_block
                .unwrap_or_else(|| {
                    if tier == TransferInterest::Doubtful {
                        "Doubtful — move lacks appeal".to_string()
                    } else {
                        "Uninterested — not a realistic target".to_string()
                    }
                }),
        };
        TransferInterestAssessment::new(tier, reason)
    }

    fn current_role(&self, player: &Player) -> Option<SquadRole> {
        let club_id = player.club_id?;
        let abilities = self.squads.get(&club_id)?;
        let ability = player.hidden.current_ability;
        let better = abilities
            .iter()
            .filter(|candidate| **candidate > ability)
            .count();
        if better <= 2 {
            Some(SquadRole::KeyPlayer)
        } else if better <= 10 {
            Some(SquadRole::FirstTeam)
        } else if better <= 15 {
            Some(SquadRole::Rotation)
        } else {
            Some(SquadRole::Backup)
        }
    }
}

fn role_phrase(role: SquadRole) -> &'static str {
    match role {
        SquadRole::KeyPlayer => "Key Player role",
        SquadRole::FirstTeam => "First Team role",
        SquadRole::Rotation => "Rotation role",
        SquadRole::Backup => "Backup role",
        SquadRole::Prospect => "Prospect role",
    }
}

fn estimated_fee(player: &Player, expiry: ContractExpiryStatus, listed: bool) -> i64 {
    if player.club_id.is_none() {
        return 0;
    }
    let value = player_value(player).max(1) as f64;
    let mut factor = match expiry {
        ContractExpiryStatus::FreeAgent => 0.0,
        ContractExpiryStatus::Within6Months => 0.65,
        ContractExpiryStatus::Within1Year => 0.85,
        ContractExpiryStatus::Beyond => 1.05,
    };
    if listed {
        factor *= 0.82;
    }
    let rounded = ((value * factor / 5_000.0).round() as i64) * 5_000;
    rounded.max(5_000)
}

/// Pure world-only transfer-interest helper.
///
/// Uses opening day of the world's season as the contract reference date and
/// no live transfer-list or club-alignment context. Career-aware callers use
/// [`TransferInterestModel::for_game`] through `Game::transfer_interest`.
pub fn evaluate_transfer_interest(
    world: &World,
    buyer_club_id: ClubId,
    player_id: PlayerId,
) -> TransferInterestAssessment {
    let date = GameDate::new(world.season_start_year.max(1), 7, 1)
        .or_else(|_| GameDate::new(1, 7, 1))
        .expect("July 1 is always a valid reference date");
    let empty_list = BTreeSet::new();
    let Some(model) = TransferInterestModel::from_world(world, buyer_club_id, date, &empty_list, 0)
    else {
        return TransferInterestAssessment::new(
            TransferInterest::Uninterested,
            "Unknown buying club",
        );
    };
    model.evaluate_id(world, player_id)
}

impl Game {
    /// Career-aware transfer interest for one player and buyer.
    pub fn transfer_interest(
        &self,
        buyer_club_id: ClubId,
        player_id: PlayerId,
    ) -> TransferInterestAssessment {
        let Some(model) = TransferInterestModel::for_game(self, buyer_club_id) else {
            return TransferInterestAssessment::new(
                TransferInterest::Uninterested,
                "Unknown buying club",
            );
        };
        model.evaluate_id(&self.world, player_id)
    }

    /// Career-aware transfer interest for the user's club.
    pub fn player_transfer_interest(&self, player_id: PlayerId) -> TransferInterestAssessment {
        self.transfer_interest(self.user_club_id, player_id)
    }

    /// Reuse an already-built model to evaluate a player by reference.
    pub fn transfer_interest_with_model(
        &self,
        model: &TransferInterestModel,
        player: &Player,
    ) -> TransferInterestAssessment {
        model.evaluate(&self.world, player)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NewGameConfig;

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    fn club_in_tier(game: &Game, tier: u8, prefer_high_rep: bool) -> ClubId {
        let mut clubs: Vec<_> = game
            .world
            .clubs
            .iter()
            .filter(|club| {
                game.world
                    .league(club.league_id)
                    .is_some_and(|league| league.tier == tier)
            })
            .collect();
        clubs.sort_by_key(|club| club.reputation);
        if prefer_high_rep {
            clubs.reverse();
        }
        clubs.first().expect("tier club").id
    }

    #[test]
    fn tier_two_club_rates_elite_prime_starters_unrealistic() {
        let game = game();
        // Pick a mid-table Tier 2 buyer with real cash but not a giant.
        let buyer_id = club_in_tier(&game, 2, true);
        let buyer = game.world.club(buyer_id).expect("buyer");
        let buyer_league = game.world.league(buyer.league_id).expect("league");

        // Find a high-ability prime-age starter at a top Tier 1 club.
        let elite = game
            .world
            .players
            .iter()
            .filter(|player| (22..=29).contains(&player.age))
            .filter(|player| player.hidden.current_ability >= 145)
            .filter(|player| {
                player
                    .club_id
                    .and_then(|id| game.world.club(id))
                    .is_some_and(|club| {
                        game.world
                            .league(club.league_id)
                            .is_some_and(|league| league.tier == 1)
                    })
            })
            .max_by_key(|player| player.hidden.current_ability)
            .expect("elite tier 1 starter");
        let assessment = game.transfer_interest(buyer_id, elite.id);
        assert!(
            matches!(
                assessment.tier,
                TransferInterest::Uninterested | TransferInterest::Doubtful
            ),
            "elite target rated {:?}: {}",
            assessment.tier,
            assessment.reason
        );
        assert!(!assessment.reason.is_empty());
        assert!(
            assessment.reason.contains("Tier 1") || assessment.reason.contains("budget"),
            "{}",
            assessment.reason
        );

        // A realistic same-tier target: affordable, lower-ability squad player.
        let realistic = game
            .world
            .players
            .iter()
            .filter(|player| {
                player
                    .club_id
                    .and_then(|id| game.world.club(id))
                    .is_some_and(|club| club.league_id == buyer_league.id && club.id != buyer_id)
            })
            .filter(|player| player.hidden.current_ability <= buyer.reputation * 6 + 70)
            .filter(|player| player.age >= 20 && player.age <= 30)
            .filter(|player| !game.transfer_list.contains(&player.id))
            .find(|player| {
                matches!(
                    evaluate_transfer_interest(&game.world, buyer_id, player.id).tier,
                    TransferInterest::Keen | TransferInterest::Open
                )
            });
        assert!(
            realistic.is_some(),
            "expected at least one realistic Tier 2 target"
        );

        // Affordable free agent.
        let free_agent = game
            .world
            .free_agents()
            .find(|player| {
                matches!(
                    evaluate_transfer_interest(&game.world, buyer_id, player.id).tier,
                    TransferInterest::Keen | TransferInterest::Open
                )
            })
            .expect("affordable free agent");
        let free_assessment = evaluate_transfer_interest(&game.world, buyer_id, free_agent.id);
        assert!(
            matches!(
                free_assessment.tier,
                TransferInterest::Keen | TransferInterest::Open
            ),
            "{}",
            free_assessment.reason
        );
        assert!(free_assessment.reason.contains("free agent"));
    }

    #[test]
    fn transfer_listed_fringe_player_is_an_open_target_for_lower_tier() {
        let mut game = game();
        let buyer_id = club_in_tier(&game, 2, true);
        let buyer_league_id = game.world.club(buyer_id).expect("buyer").league_id;
        let player_id = {
            let player = game
                .world
                .players
                .iter()
                .filter(|player| (22..=29).contains(&player.age))
                .filter(|player| {
                    player
                        .club_id
                        .and_then(|id| game.world.club(id))
                        .is_some_and(|club| {
                            club.league_id != buyer_league_id
                                && game
                                    .world
                                    .league(club.league_id)
                                    .is_some_and(|l| l.tier == 1)
                        })
                })
                .min_by_key(|player| player.hidden.current_ability)
                .map(|player| player.id)
                .expect("tier 1 fringe player");
            player
        };
        let before = game.transfer_interest(buyer_id, player_id);
        assert!(
            matches!(
                before.tier,
                TransferInterest::Doubtful | TransferInterest::Uninterested
            ),
            "unlisted tier 1 fringe player was {:?}: {}",
            before.tier,
            before.reason
        );
        game.transfer_list.insert(player_id);
        let after = game.transfer_interest(buyer_id, player_id);
        assert!(
            matches!(after.tier, TransferInterest::Keen | TransferInterest::Open),
            "listed fringe player was {:?}: {}",
            after.tier,
            after.reason
        );
        assert!(after.reason.contains("transfer-listed"));
    }

    #[test]
    fn unaffordable_wages_and_fees_downgrade_interest() {
        let mut game = game();
        let buyer_id = club_in_tier(&game, 2, true);
        let league_id = game.world.club(buyer_id).expect("buyer").league_id;
        let target_id = game
            .world
            .players
            .iter()
            .filter(|player| {
                player
                    .club_id
                    .and_then(|id| game.world.club(id))
                    .is_some_and(|club| club.league_id == league_id && club.id != buyer_id)
            })
            .filter(|player| player.age >= 22 && player.age <= 29)
            .max_by_key(|player| player.hidden.current_ability)
            .map(|player| player.id)
            .expect("target");
        // Ensure the baseline is affordable before squeezing the buyer.
        game.transfer_list.insert(target_id);
        let baseline = game.transfer_interest(buyer_id, target_id);
        assert!(
            matches!(
                baseline.tier,
                TransferInterest::Keen | TransferInterest::Open
            ),
            "baseline {:?}: {}",
            baseline.tier,
            baseline.reason
        );

        let mut poor_wages = game.clone();
        let club = poor_wages
            .world
            .clubs
            .iter_mut()
            .find(|club| club.id == buyer_id)
            .unwrap();
        club.wage_budget = 0;
        let wages = poor_wages.transfer_interest(buyer_id, target_id);
        assert!(!wages.tier.is_realistic(), "{}", wages.reason);
        assert!(
            wages.reason.contains("Wages") || wages.reason.contains("budget"),
            "{}",
            wages.reason
        );

        let mut poor_fee = game.clone();
        let club = poor_fee
            .world
            .clubs
            .iter_mut()
            .find(|club| club.id == buyer_id)
            .unwrap();
        club.balance = 0;
        let fee = poor_fee.transfer_interest(buyer_id, target_id);
        assert!(!fee.tier.is_realistic(), "{}", fee.reason);
        assert!(
            fee.reason.contains("Fee") || fee.reason.contains("budget"),
            "{}",
            fee.reason
        );
    }

    #[test]
    fn free_agent_keeps_role_in_reason() {
        let game = game();
        let mut found = None;
        for club in game.world.clubs.iter().filter(|club| {
            game.world
                .league(club.league_id)
                .is_some_and(|league| league.tier == 2)
        }) {
            for player in game.world.free_agents() {
                let result = evaluate_transfer_interest(&game.world, club.id, player.id);
                if result.tier == TransferInterest::Keen
                    && result.reason.contains("Key Player role")
                {
                    found = Some(result);
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        let result = found.expect("an affordable free agent should project as a Keen Key Player");
        assert!(
            result.reason.starts_with("Keen — free agent"),
            "{}",
            result.reason
        );
        assert!(
            result.reason.contains("Key Player role"),
            "{}",
            result.reason
        );
    }

    #[test]
    fn evaluate_is_deterministic_and_handles_missing_ids() {
        let world = crate::generate_world(&crate::WorldGenConfig::default());
        let buyer = club_in_tier(&Game::new(NewGameConfig::default()).unwrap(), 2, true);
        let player = world.players[0].id;
        let first = evaluate_transfer_interest(&world, buyer, player);
        let second = evaluate_transfer_interest(&world, buyer, player);
        assert_eq!(first, second);
        let missing = evaluate_transfer_interest(&world, buyer, u32::MAX);
        assert_eq!(missing.tier, TransferInterest::Uninterested);
    }

    #[test]
    fn contract_expiry_buckets_match_dates() {
        let date = GameDate::new(2025, 7, 1).unwrap();
        let mut player =
            crate::generate_world(&crate::WorldGenConfig::default()).players[0].clone();
        player.club_id = Some(1);
        player.contract_expires = date.add_days(100);
        assert_eq!(
            contract_expiry_status(&player, date),
            ContractExpiryStatus::Within6Months
        );
        player.contract_expires = date.add_days(300);
        assert_eq!(
            contract_expiry_status(&player, date),
            ContractExpiryStatus::Within1Year
        );
        player.contract_expires = date.add_days(500);
        assert_eq!(
            contract_expiry_status(&player, date),
            ContractExpiryStatus::Beyond
        );
        player.club_id = None;
        assert_eq!(
            contract_expiry_status(&player, date),
            ContractExpiryStatus::FreeAgent
        );
    }
}
