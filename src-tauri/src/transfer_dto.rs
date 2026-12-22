//! IPC views for the transfer market and lightweight scouting.
//!
//! `sim-core` owns the rules. These mirrors are deliberately flat and
//! camelCase so the React transfer screen can render a bid, a counter-offer,
//! and an incoming offer without extra fetches.

use serde::{Deserialize, Serialize};
use sim_core::{
    deadline_time_label, Game, LoanAgreement, LoanOffer, PendingTransfer, Position,
    ScoutingAgeBracket, ScoutingPositionGroup, SquadRole, StaffRole, TransferNegotiation,
    TransferNegotiationStatus, WishlistBrief, WishlistBriefDraft, MAX_INCOMING_LOANS_PER_CLUB,
};
use specta::Type;

use crate::career_dto::AttributeView;

/// Request to pin the current player-search filters as a wishlist brief.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CreateWishlistBriefRequest {
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub position: Option<String>,
    #[serde(default)]
    pub position_group: Option<String>,
    #[serde(default)]
    pub max_age: Option<u8>,
    #[serde(default)]
    pub min_pace: Option<u8>,
    #[serde(default)]
    pub min_passing: Option<u8>,
    #[serde(default)]
    pub min_finishing: Option<u8>,
    #[serde(default)]
    pub min_tackling: Option<u8>,
    #[serde(default)]
    pub min_goalkeeping: Option<u8>,
    #[serde(default)]
    pub max_value: Option<i64>,
    #[serde(default)]
    pub realistic_only: bool,
}

/// One active wishlist brief with its unviewed new matches.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WishlistBriefView {
    pub id: u64,
    pub label: String,
    pub position: Option<String>,
    pub position_group: Option<String>,
    pub max_age: Option<u8>,
    pub min_pace: Option<u8>,
    pub min_passing: Option<u8>,
    pub min_finishing: Option<u8>,
    pub min_tackling: Option<u8>,
    pub min_goalkeeping: Option<u8>,
    pub max_value: Option<i64>,
    pub realistic_only: bool,
    pub matched_player_ids: Vec<u32>,
    pub new_match_ids: Vec<u32>,
}

pub fn parse_wishlist_brief_request(
    request: CreateWishlistBriefRequest,
) -> Result<WishlistBriefDraft, String> {
    let position = match request.position.as_deref().map(str::trim) {
        None | Some("") => None,
        Some(code) => {
            let normalized = code.to_ascii_uppercase();
            if matches!(normalized.as_str(), "GK" | "DEF" | "MID" | "ATT") {
                return Ok(WishlistBriefDraft {
                    position: None,
                    position_group: Some(normalized),
                    ..wishlist_draft_from_request(request, None)
                });
            }
            Some(
                Position::from_code(&normalized)
                    .ok_or_else(|| format!("unsupported wishlist position {code}"))?,
            )
        }
    };
    Ok(wishlist_draft_from_request(request, position))
}

fn wishlist_draft_from_request(
    request: CreateWishlistBriefRequest,
    position: Option<Position>,
) -> WishlistBriefDraft {
    WishlistBriefDraft {
        label: request.label,
        position,
        position_group: request.position_group,
        max_age: request.max_age,
        min_pace: request.min_pace,
        min_passing: request.min_passing,
        min_finishing: request.min_finishing,
        min_tackling: request.min_tackling,
        min_goalkeeping: request.min_goalkeeping,
        max_value: request.max_value,
        realistic_only: request.realistic_only,
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransferBidRequest {
    pub player_id: u32,
    pub fee: i64,
    pub wage: u32,
    pub contract_years: u8,
    /// `key_player`, `first_team`, `rotation`, `backup`, or `prospect`.
    pub role: String,
    #[serde(default)]
    pub sell_on_pct: u8,
    #[serde(default)]
    pub release_clause: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LoanOfferRequest {
    pub player_id: u32,
    pub wage_share_pct: u8,
    pub optional_buy_fee: Option<i64>,
    pub can_recall: bool,
    /// `key_player`, `first_team`, `rotation`, `backup`, or `prospect`.
    pub role: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LoanOfferResponse {
    pub offer_id: u64,
    pub accept: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LoanOptionRequest {
    pub player_id: u32,
    pub trigger: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BosmanApproachRequest {
    pub player_id: u32,
    pub wage: u32,
    pub contract_years: u8,
    pub role: String,
    pub release_clause: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TransferListRequest {
    pub player_id: u32,
    pub listed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RejectAllOffersRequest {
    pub player_id: u32,
    pub reject_all_offers: bool,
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
    pub sell_on_pct: u8,
    pub release_clause: Option<i64>,
    pub counter_sell_on_pct: Option<u8>,
    pub counter_release_clause: Option<i64>,
    pub pre_contract: bool,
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
            sell_on_pct: negotiation.terms.sell_on_pct,
            release_clause: negotiation.terms.release_clause,
            counter_sell_on_pct: counter.map(|terms| terms.sell_on_pct),
            counter_release_clause: counter.and_then(|terms| terms.release_clause),
            pre_contract: negotiation.pre_contract,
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
pub struct ScoutingAssignmentRequest {
    pub scout_id: u32,
    pub target_nation: Option<u32>,
    pub target_league: Option<u32>,
    /// `any`, `gk`, `def`, `mid`, or `att`.
    pub position_group: String,
    /// `any`, `wonderkids`, `prime`, or `experienced`.
    pub age_bracket: String,
    pub expiring_contracts_only: bool,
    pub fits_club_identity_only: bool,
    pub paused: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScoutingNationView {
    pub id: u32,
    pub name: String,
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScoutingLeagueView {
    pub id: u32,
    pub name: String,
    pub nation_id: u32,
    pub nation_name: String,
    pub tier: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScoutingAssignmentView {
    pub scout_id: u32,
    pub scout_name: String,
    pub target_nation: Option<u32>,
    pub target_nation_name: Option<String>,
    pub target_league: Option<u32>,
    pub target_league_name: Option<String>,
    pub position_group: String,
    pub position_group_label: String,
    pub age_bracket: String,
    pub age_bracket_label: String,
    pub expiring_contracts_only: bool,
    pub fits_club_identity_only: bool,
    pub paused: bool,
    pub days_until_evaluation: u16,
    pub reports_filed: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScoutFocusView {
    pub scout_id: u32,
    pub scout_name: String,
    pub judging_ability: u8,
    pub judging_potential: u8,
    pub region_specialty: u32,
    pub region_specialty_name: String,
    pub assignment: Option<ScoutingAssignmentView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScoutingReportView {
    pub id: u64,
    pub player_id: u32,
    pub player_name: String,
    pub club_id: Option<u32>,
    pub club_name: String,
    pub nation: String,
    pub position: String,
    pub position_label: String,
    pub position_group: String,
    pub age: u8,
    pub scout_id: u32,
    pub scout_name: String,
    pub created_on: String,
    pub created_on_iso: String,
    pub judging_ability: u8,
    pub judging_potential: u8,
    pub ability_low: u8,
    pub ability_high: u8,
    pub attributes_low: AttributeView,
    pub attributes_high: AttributeView,
    pub potential_band: String,
    pub potential_band_label: String,
    pub grade: String,
    pub pros: Vec<String>,
    pub cons: Vec<String>,
    pub estimated_fee: i64,
    pub estimated_wage: u32,
    pub suggested_role: String,
    pub suggested_role_label: String,
    pub dismissed: bool,
    pub transfer_listed: bool,
    pub free_agent: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeadlineFeedEntryView {
    pub beat: u8,
    pub time_label: String,
    pub kind: String,
    pub headline: String,
    pub detail: String,
    pub player_id: Option<u32>,
    pub player_name: Option<String>,
    pub from_club_id: Option<u32>,
    pub from_club_name: Option<String>,
    pub to_club_id: Option<u32>,
    pub to_club_name: Option<String>,
    pub fee: i64,
    pub value: Option<i64>,
    pub discount_percent: Option<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeadlineDayView {
    pub date_iso: String,
    pub beat: u8,
    pub time_label: String,
    pub status_label: String,
    pub active: bool,
    pub closed: bool,
    pub incoming_offers: u32,
    pub feed: Vec<DeadlineFeedEntryView>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LoanView {
    pub player_id: u32,
    pub player_name: String,
    pub parent_club_id: u32,
    pub parent_club_name: String,
    pub borrowing_club_id: u32,
    pub borrowing_club_name: String,
    pub wage_share_pct: u8,
    pub optional_buy_fee: Option<i64>,
    pub end_date: String,
    pub can_recall: bool,
    /// `in` when the user's club is borrowing, `out` when it is the parent.
    pub direction: String,
    pub option_pending: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LoanOfferView {
    pub id: u64,
    pub player_id: u32,
    pub player_name: String,
    pub from_club_id: u32,
    pub from_club_name: String,
    pub to_club_id: u32,
    pub to_club_name: String,
    pub wage_share_pct: u8,
    pub optional_buy_fee: Option<i64>,
    pub can_recall: bool,
    pub playing_time: String,
    pub playing_time_label: String,
    pub received_on: String,
    pub expires_on: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PendingTransferView {
    pub player_id: u32,
    pub player_name: String,
    pub from_club_id: u32,
    pub from_club_name: String,
    pub to_club_id: u32,
    pub to_club_name: String,
    pub wage: u32,
    pub contract_years: u8,
    pub squad_role: String,
    pub squad_role_label: String,
    pub release_clause: Option<i64>,
    pub effective_date: String,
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
    pub user_loan_listed: Vec<u32>,
    pub incoming_loan_count: u32,
    pub loan_cap: u32,
    pub loans: Vec<LoanView>,
    pub loan_offers: Vec<LoanOfferView>,
    pub pending_transfers: Vec<PendingTransferView>,
    pub negotiations: Vec<TransferNegotiationView>,
    pub offers: Vec<TransferOfferView>,
    pub scouting: Vec<ScoutAssignmentView>,
    pub scout_cap: u32,
    pub scout_count: u32,
    pub scout_focus: Vec<ScoutFocusView>,
    pub scouting_reports: Vec<ScoutingReportView>,
    pub scouting_nations: Vec<ScoutingNationView>,
    pub scouting_leagues: Vec<ScoutingLeagueView>,
    pub deadline: Option<DeadlineDayView>,
    /// Active wishlist briefs (max three) with unviewed match counts.
    #[serde(default)]
    pub wishlist_briefs: Vec<WishlistBriefView>,
    #[serde(default)]
    pub wishlist_new_match_count: u32,
}

pub fn market_view(game: &Game) -> TransferMarketView {
    let user_club = game.user_club();
    let weekly_wage_spend = game.senior_player_wage_bill(game.user_club_id);
    let user_listed = game
        .world
        .senior_players_of_club(game.user_club_id)
        .filter(|player| game.transfer_list.contains(&player.id))
        .map(|player| player.id)
        .collect();
    let user_loan_listed = game
        .loan_list
        .iter()
        .copied()
        .filter(|player_id| {
            game.world
                .player(*player_id)
                .is_some_and(|player| player.club_id == Some(game.user_club_id))
        })
        .collect();
    let loans: Vec<LoanView> = game
        .loans
        .iter()
        .filter(|loan| {
            loan.parent_club_id == game.user_club_id || loan.borrowing_club_id == game.user_club_id
        })
        .map(|loan| loan_view(game, loan))
        .collect();
    let loan_offers: Vec<LoanOfferView> = game
        .loan_offers
        .iter()
        .filter(|offer| offer.is_active_on(game.date))
        .map(|offer| loan_offer_view(game, offer))
        .collect();
    let pending_transfers: Vec<PendingTransferView> = game
        .pending_transfers
        .iter()
        .filter(|transfer| {
            transfer.from_club_id == game.user_club_id || transfer.to_club_id == game.user_club_id
        })
        .map(|transfer| pending_transfer_view(game, transfer))
        .collect();
    let offers: Vec<TransferOfferView> = game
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
    let scout_focus = scout_focus_views(game);
    let scouting_reports = scouting_report_views(game);
    let scouting_nations = game
        .world
        .nations
        .iter()
        .map(|nation| ScoutingNationView {
            id: nation.id,
            name: nation.name.clone(),
            code: nation.code.clone(),
        })
        .collect();
    let scouting_leagues = game
        .world
        .leagues
        .iter()
        .map(|league| ScoutingLeagueView {
            id: league.id,
            name: league.name.clone(),
            nation_id: league.nation_id,
            nation_name: game
                .world
                .nation(league.nation_id)
                .map_or_else(|| "Unknown".to_string(), |nation| nation.name.clone()),
            tier: league.tier,
        })
        .collect();
    let incoming_offers = offers.len() as u32;
    let deadline = game
        .deadline_day
        .as_ref()
        .filter(|state| state.date == game.date)
        .map(|state| DeadlineDayView {
            date_iso: state.date.to_iso(),
            beat: state.beat,
            time_label: state.time_label().to_string(),
            status_label: state.status_label().to_string(),
            active: !state.is_closed(),
            closed: state.is_closed(),
            incoming_offers,
            feed: state
                .feed
                .iter()
                .map(|entry| DeadlineFeedEntryView {
                    beat: entry.beat,
                    time_label: deadline_time_label(entry.beat).to_string(),
                    kind: entry.kind.code().to_string(),
                    headline: entry.headline.clone(),
                    detail: entry.detail.clone(),
                    player_id: entry.player_id,
                    player_name: entry.player_name.clone(),
                    from_club_id: entry.from_club_id,
                    from_club_name: entry.from_club_name.clone(),
                    to_club_id: entry.to_club_id,
                    to_club_name: entry.to_club_name.clone(),
                    fee: entry.fee,
                    value: entry.value,
                    discount_percent: entry.discount_percent,
                })
                .collect(),
        });
    let wishlist_briefs: Vec<WishlistBriefView> = game
        .wishlist_briefs
        .iter()
        .map(|brief| wishlist_brief_view(game, brief))
        .collect();
    let wishlist_new_match_count = wishlist_briefs
        .iter()
        .map(|brief| brief.new_match_ids.len() as u32)
        .sum();
    TransferMarketView {
        window_open: game.transfer_window_open(),
        balance: user_club.balance,
        wage_budget: user_club.wage_budget,
        weekly_wage_spend,
        listed_count: game.transfer_list.len() as u32,
        free_agent_count: game.world.free_agents().count() as u32,
        user_listed,
        user_loan_listed,
        incoming_loan_count: game.incoming_loan_count(game.user_club_id),
        loan_cap: MAX_INCOMING_LOANS_PER_CLUB,
        loans,
        loan_offers,
        pending_transfers,
        negotiations,
        offers,
        scouting,
        scout_cap: game.scout_cap(game.user_club_id) as u32,
        scout_count: game.scout_count(game.user_club_id) as u32,
        scout_focus,
        scouting_reports,
        scouting_nations,
        scouting_leagues,
        deadline,
        wishlist_briefs,
        wishlist_new_match_count,
    }
}

fn wishlist_brief_view(game: &Game, brief: &WishlistBrief) -> WishlistBriefView {
    WishlistBriefView {
        id: brief.id,
        label: brief.label.clone(),
        position: brief.position.map(|position| position.code().to_string()),
        position_group: brief.position_group.clone(),
        max_age: brief.max_age,
        min_pace: brief.min_pace,
        min_passing: brief.min_passing,
        min_finishing: brief.min_finishing,
        min_tackling: brief.min_tackling,
        min_goalkeeping: brief.min_goalkeeping,
        max_value: brief.max_value,
        realistic_only: brief.realistic_only,
        matched_player_ids: brief.matched_player_ids.clone(),
        new_match_ids: game.wishlist_brief_new_matches(brief),
    }
}

fn scout_focus_views(game: &Game) -> Vec<ScoutFocusView> {
    let mut scouts: Vec<_> = game
        .world
        .staff_of_club(game.user_club_id)
        .filter(|member| member.role == StaffRole::Scout)
        .collect();
    scouts.sort_by(|first, second| {
        second
            .judging_ability
            .cmp(&first.judging_ability)
            .then_with(|| second.judging_potential.cmp(&first.judging_potential))
            .then_with(|| first.name.cmp(&second.name))
            .then_with(|| first.id.cmp(&second.id))
    });
    scouts
        .into_iter()
        .map(|scout| {
            let assignment =
                game.scouting_assignments
                    .get(&scout.id)
                    .map(|assignment| ScoutingAssignmentView {
                        scout_id: scout.id,
                        scout_name: scout.name.clone(),
                        target_nation: assignment.target_nation,
                        target_nation_name: assignment
                            .target_nation
                            .and_then(|nation_id| game.world.nation(nation_id))
                            .map(|nation| nation.name.clone()),
                        target_league: assignment.target_league,
                        target_league_name: assignment
                            .target_league
                            .and_then(|league_id| game.world.league(league_id))
                            .map(|league| league.name.clone()),
                        position_group: assignment.position_group.code().to_string(),
                        position_group_label: assignment.position_group.label().to_string(),
                        age_bracket: assignment.age_bracket.code().to_string(),
                        age_bracket_label: assignment.age_bracket.label().to_string(),
                        expiring_contracts_only: assignment.expiring_contracts_only,
                        fits_club_identity_only: assignment.fits_club_identity_only,
                        paused: assignment.paused,
                        days_until_evaluation: assignment.days_until_evaluation,
                        reports_filed: assignment.reports_filed,
                    });
            ScoutFocusView {
                scout_id: scout.id,
                scout_name: scout.name.clone(),
                judging_ability: scout.judging_ability,
                judging_potential: scout.judging_potential,
                region_specialty: scout.region_specialty.unwrap_or(0),
                region_specialty_name: scout
                    .region_specialty
                    .and_then(|nation_id| game.world.nation(nation_id))
                    .map_or_else(|| "Unknown".to_string(), |nation| nation.name.clone()),
                assignment,
            }
        })
        .collect()
}

fn scouting_report_views(game: &Game) -> Vec<ScoutingReportView> {
    let mut reports: Vec<_> = game.scouting_reports.iter().collect();
    reports.sort_by(|first, second| second.id.cmp(&first.id));
    reports
        .into_iter()
        .filter_map(|report| {
            let player = game.world.player(report.player_id)?;
            Some(ScoutingReportView {
                id: report.id,
                player_id: player.id,
                player_name: player.name.clone(),
                club_id: player.club_id,
                club_name: player
                    .club_id
                    .and_then(|club_id| game.world.club(club_id))
                    .map_or_else(|| "Free agent".to_string(), |club| club.name.clone()),
                nation: game
                    .world
                    .nation(player.nation_id)
                    .map_or_else(|| "Unknown".to_string(), |nation| nation.name.clone()),
                position: player.position.code().to_string(),
                position_label: player.position.label().to_string(),
                position_group: match player.position.group() {
                    sim_core::PositionGroup::Goalkeeper => "GK",
                    sim_core::PositionGroup::Defence => "DEF",
                    sim_core::PositionGroup::Midfield => "MID",
                    sim_core::PositionGroup::Attack => "ATT",
                }
                .to_string(),
                age: player.age,
                scout_id: report.scout_id,
                scout_name: report.scout_name.clone(),
                created_on: report.created_on.to_string(),
                created_on_iso: report.created_on.to_iso(),
                judging_ability: report.judging_ability,
                judging_potential: report.judging_potential,
                ability_low: report.ability_low,
                ability_high: report.ability_high,
                attributes_low: AttributeView::from(report.attributes_low),
                attributes_high: AttributeView::from(report.attributes_high),
                potential_band: report.potential_band.code().to_string(),
                potential_band_label: report.potential_band.label().to_string(),
                grade: report.grade.code().to_string(),
                pros: report.pros.clone(),
                cons: report.cons.clone(),
                estimated_fee: report.estimated_fee,
                estimated_wage: report.estimated_wage,
                suggested_role: report.suggested_role.code().to_string(),
                suggested_role_label: report.suggested_role.label().to_string(),
                dismissed: report.dismissed,
                transfer_listed: game.transfer_list.contains(&player.id),
                free_agent: player.club_id.is_none(),
            })
        })
        .collect()
}

pub fn parse_position_group(code: &str) -> Result<ScoutingPositionGroup, String> {
    ScoutingPositionGroup::from_code(code)
        .ok_or_else(|| format!("unsupported scouting position group {code}"))
}

pub fn parse_age_bracket(code: &str) -> Result<ScoutingAgeBracket, String> {
    ScoutingAgeBracket::from_code(code)
        .ok_or_else(|| format!("unsupported scouting age bracket {code}"))
}

fn loan_view(game: &Game, loan: &LoanAgreement) -> LoanView {
    let direction = if loan.borrowing_club_id == game.user_club_id {
        "in"
    } else {
        "out"
    };
    LoanView {
        player_id: loan.player_id,
        player_name: player_name(game, loan.player_id),
        parent_club_id: loan.parent_club_id,
        parent_club_name: club_name(game, loan.parent_club_id),
        borrowing_club_id: loan.borrowing_club_id,
        borrowing_club_name: club_name(game, loan.borrowing_club_id),
        wage_share_pct: loan.wage_share_pct,
        optional_buy_fee: loan.optional_buy_fee,
        end_date: loan.end_date.to_iso(),
        can_recall: loan.can_recall,
        direction: direction.to_string(),
        option_pending: game.loan_option_pending(loan),
    }
}

fn loan_offer_view(game: &Game, offer: &LoanOffer) -> LoanOfferView {
    LoanOfferView {
        id: offer.id,
        player_id: offer.player_id,
        player_name: player_name(game, offer.player_id),
        from_club_id: offer.from_club_id,
        from_club_name: club_name(game, offer.from_club_id),
        to_club_id: offer.to_club_id,
        to_club_name: club_name(game, offer.to_club_id),
        wage_share_pct: offer.wage_share_pct,
        optional_buy_fee: offer.optional_buy_fee,
        can_recall: offer.can_recall,
        playing_time: offer.playing_time.code().to_string(),
        playing_time_label: offer.playing_time.label().to_string(),
        received_on: offer.received_on.to_iso(),
        expires_on: offer.expires_on.to_iso(),
    }
}

fn pending_transfer_view(game: &Game, transfer: &PendingTransfer) -> PendingTransferView {
    PendingTransferView {
        player_id: transfer.player_id,
        player_name: player_name(game, transfer.player_id),
        from_club_id: transfer.from_club_id,
        from_club_name: club_name(game, transfer.from_club_id),
        to_club_id: transfer.to_club_id,
        to_club_name: club_name(game, transfer.to_club_id),
        wage: transfer.wage,
        contract_years: transfer.contract_years,
        squad_role: transfer.squad_role.code().to_string(),
        squad_role_label: transfer.squad_role.label().to_string(),
        release_clause: transfer.release_clause,
        effective_date: transfer.effective_date.to_iso(),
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
        assert!(view.scout_cap >= 2);
        assert!(view.scout_count >= 1);
        assert_eq!(view.scout_focus.len(), view.scout_count as usize);
        assert!(view
            .scout_focus
            .iter()
            .all(|scout| scout.assignment.is_none()));
        assert!(!view.scouting_nations.is_empty());
        assert!(!view.scouting_leagues.is_empty());
        assert_eq!(view.user_listed.len(), 0);
    }

    #[test]
    fn market_view_exposes_scout_focus_and_reports_after_assignment() {
        let mut game = Game::new(NewGameConfig::default()).expect("new game");
        let scout = game
            .best_scout(game.user_club_id)
            .cloned()
            .expect("user club scout");
        let target_nation = game
            .world
            .nations
            .iter()
            .map(|nation| nation.id)
            .find(|nation_id| *nation_id != game.user_club().nation_id)
            .expect("foreign nation");
        let mut focus = sim_core::ScoutingAssignment::new(scout.id);
        focus.target_nation = Some(target_nation);
        game.set_scouting_assignment(scout.id, focus)
            .expect("assignment");
        game.advance_days(7).expect("scouting week");
        let view = market_view(&game);
        let focus = view
            .scout_focus
            .iter()
            .find(|entry| entry.scout_id == scout.id)
            .expect("scout focus row");
        let assignment = focus.assignment.as_ref().expect("assignment view");
        assert_eq!(assignment.target_nation, Some(target_nation));
        assert!(!assignment.paused);
        assert!(!view.scouting_reports.is_empty());
        let report = &view.scouting_reports[0];
        assert!(!report.player_name.is_empty());
        let bullets = report.pros.len() + report.cons.len();
        assert!((2..=3).contains(&bullets));
        assert!(!report.potential_band_label.is_empty());
        assert!(["A", "B", "C"].contains(&report.grade.as_str()));
    }

    #[test]
    fn role_parser_rejects_unknown_roles() {
        assert_eq!(parse_role("rotation"), Ok(SquadRole::Rotation));
        assert!(parse_role("sweeper").is_err());
    }
}
