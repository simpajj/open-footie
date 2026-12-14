//! IPC views for the transfer market and lightweight scouting.
//!
//! `sim-core` owns the rules. These mirrors are deliberately flat and
//! camelCase so the React transfer screen can render a bid, a counter-offer,
//! and an incoming offer without extra fetches.

use serde::{Deserialize, Serialize};
use sim_core::{Game, SquadRole, TransferNegotiation, TransferNegotiationStatus};
use specta::Type;

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransferBidRequest {
    pub player_id: u32,
    pub fee: i64,
    pub wage: u32,
    pub contract_years: u8,
    /// `key_player`, `first_team`, `rotation`, `backup`, or `prospect`.
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransferListRequest {
    pub player_id: u32,
    pub listed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransferOfferResponse {
    pub offer_id: u64,
    pub accept: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScoutRequest {
    pub player_id: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransferNegotiationView {
    pub id: u64,
    pub player_id: u32,
    pub player_name: String,
    pub from_club_id: Option<u32>,
    pub from_club_name: String,
    pub submitted_on: String,
    pub decision_on: String,
    pub status: String,
    pub status_label: String,
    pub fee: i64,
    pub wage: u32,
    pub contract_years: u8,
    pub role: String,
    pub role_label: String,
    pub counter_fee: Option<i64>,
    pub counter_wage: Option<u32>,
    pub counter_years: Option<u8>,
    pub counter_role: Option<String>,
    pub counter_role_label: Option<String>,
    pub message: String,
}

impl From<&TransferNegotiation> for TransferNegotiationView {
    fn from(negotiation: &TransferNegotiation) -> Self {
        let counter = negotiation.counter_terms;
        Self {
            id: negotiation.id,
            player_id: negotiation.player_id,
            player_name: negotiation.player_name.clone(),
            from_club_id: negotiation.from_club_id,
            from_club_name: negotiation.from_club_name.clone(),
            submitted_on: negotiation.submitted_on.to_iso(),
            decision_on: negotiation.decision_on.to_iso(),
            status: status_code(negotiation.status).to_string(),
            status_label: negotiation.status.label().to_string(),
            fee: negotiation.terms.fee,
            wage: negotiation.terms.wage,
            contract_years: negotiation.terms.contract_years,
            role: negotiation.terms.role.code().to_string(),
            role_label: negotiation.terms.role.label().to_string(),
            counter_fee: counter.map(|terms| terms.fee),
            counter_wage: counter.map(|terms| terms.wage),
            counter_years: counter.map(|terms| terms.contract_years),
            counter_role: counter.map(|terms| terms.role.code().to_string()),
            counter_role_label: counter.map(|terms| terms.role.label().to_string()),
            message: negotiation.message.clone(),
        }
    }
}

fn status_code(status: TransferNegotiationStatus) -> &'static str {
    match status {
        TransferNegotiationStatus::Pending => "pending",
        TransferNegotiationStatus::Accepted => "accepted",
        TransferNegotiationStatus::Rejected => "rejected",
        TransferNegotiationStatus::Countered => "countered",
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransferOfferView {
    pub id: u64,
    pub player_id: u32,
    pub player_name: String,
    pub from_club_id: u32,
    pub from_club_name: String,
    pub fee: i64,
    pub received_on: String,
    pub expires_on: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScoutAssignmentView {
    pub player_id: u32,
    pub player_name: String,
    pub days_remaining: u16,
    pub cost: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransferMarketView {
    pub window_open: bool,
    pub balance: i64,
    pub wage_budget: u32,
    pub weekly_wage_spend: u32,
    pub listed_count: u32,
    pub free_agent_count: u32,
    pub user_listed: Vec<u32>,
    pub negotiations: Vec<TransferNegotiationView>,
    pub offers: Vec<TransferOfferView>,
    pub scouting: Vec<ScoutAssignmentView>,
}

pub fn market_view(game: &Game) -> TransferMarketView {
    let user_club = game.user_club();
    let weekly_wage_spend = game
        .world
        .senior_players_of_club(game.user_club_id)
        .map(|player| player.wage)
        .sum();
    let user_listed = game
        .world
        .senior_players_of_club(game.user_club_id)
        .filter(|player| game.transfer_list.contains(&player.id))
        .map(|player| player.id)
        .collect();
    let offers = game
        .active_transfer_offers()
        .into_iter()
        .map(|offer| TransferOfferView {
            id: offer.id,
            player_id: offer.player_id,
            player_name: player_name(game, offer.player_id),
            from_club_id: offer.from_club_id,
            from_club_name: club_name(game, offer.from_club_id),
            fee: offer.fee,
            received_on: offer.received_on.to_iso(),
            expires_on: offer.expires_on.to_iso(),
        })
        .collect();
    let negotiations = game
        .transfer_negotiations
        .iter()
        .filter(|negotiation| negotiation.to_club_id == game.user_club_id)
        .rev()
        .take(20)
        .map(TransferNegotiationView::from)
        .collect();
    let scouting = game
        .scout_assignments
        .values()
        .map(|assignment| ScoutAssignmentView {
            player_id: assignment.player_id,
            player_name: player_name(game, assignment.player_id),
            days_remaining: assignment.days_remaining,
            cost: assignment.cost,
        })
        .collect();
    TransferMarketView {
        window_open: game.transfer_window_open(),
        balance: user_club.balance,
        wage_budget: user_club.wage_budget,
        weekly_wage_spend,
        listed_count: game.transfer_list.len() as u32,
        free_agent_count: game.world.free_agents().count() as u32,
        user_listed,
        negotiations,
        offers,
        scouting,
    }
}

fn player_name(game: &Game, player_id: u32) -> String {
    game.world.player(player_id).map_or_else(
        || "Unknown player".to_string(),
        |player| player.name.clone(),
    )
}

fn club_name(game: &Game, club_id: u32) -> String {
    game.world
        .club(club_id)
        .map_or_else(|| "Club".to_string(), |club| club.name.clone())
}

pub fn parse_role(role: &str) -> Result<SquadRole, String> {
    SquadRole::from_code(role).ok_or_else(|| format!("unsupported squad role {role}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{Game, NewGameConfig};

    #[test]
    fn market_view_exposes_budget_offers_and_scouting() {
        let game = Game::new(NewGameConfig::default()).expect("new game");
        let view = market_view(&game);
        assert!(view.balance > 0);
        assert!(view.wage_budget > 0);
        assert!(view.free_agent_count > 0);
        assert!(view.negotiations.is_empty());
        assert!(view.offers.is_empty());
        assert!(view.scouting.is_empty());
        assert_eq!(view.user_listed.len(), 0);
    }

    #[test]
    fn role_parser_rejects_unknown_roles() {
        assert_eq!(parse_role("rotation"), Ok(SquadRole::Rotation));
        assert!(parse_role("sweeper").is_err());
    }
}
