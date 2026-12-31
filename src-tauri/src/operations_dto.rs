//! DTOs for the Club operations screen and academy tab.
//!
//! These are read models assembled from the career graph. All gameplay rules live
//! in `sim-core`; this module only shapes them for React.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};
use sim_core::{
    facility_upgrade_preview, max_scouts_for_level, outfield_development_factor,
    scouting_upkeep_weekly, stadium_upkeep_weekly, youth_development_factor, ClubId, FacilityTrack,
    Game, ScoutingAgeBracket, ScoutingAssignment, ScoutingPositionGroup, SquadTier, StaffRole,
    MAX_FACILITY_LEVEL,
};
use specta::Type;

use crate::career_dto::{self, PlayerSummaryView};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum StaffRoleView {
    AssistantManager,
    FirstTeamCoach,
    GoalkeepingCoach,
    HeadOfYouth,
    Scout,
}

impl From<StaffRole> for StaffRoleView {
    fn from(role: StaffRole) -> Self {
        match role {
            StaffRole::AssistantManager => Self::AssistantManager,
            StaffRole::FirstTeamCoach => Self::FirstTeamCoach,
            StaffRole::GoalkeepingCoach => Self::GoalkeepingCoach,
            StaffRole::HeadOfYouth => Self::HeadOfYouth,
            StaffRole::Scout => Self::Scout,
        }
    }
}

impl StaffRoleView {
    pub fn parse(self) -> StaffRole {
        match self {
            Self::AssistantManager => StaffRole::AssistantManager,
            Self::FirstTeamCoach => StaffRole::FirstTeamCoach,
            Self::GoalkeepingCoach => StaffRole::GoalkeepingCoach,
            Self::HeadOfYouth => StaffRole::HeadOfYouth,
            Self::Scout => StaffRole::Scout,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum FacilityTrackView {
    TrainingGround,
    YouthAcademy,
    ScoutingNetwork,
    Stadium,
}

impl From<FacilityTrack> for FacilityTrackView {
    fn from(track: FacilityTrack) -> Self {
        match track {
            FacilityTrack::TrainingGround => Self::TrainingGround,
            FacilityTrack::YouthAcademy => Self::YouthAcademy,
            FacilityTrack::ScoutingNetwork => Self::ScoutingNetwork,
            FacilityTrack::Stadium => Self::Stadium,
        }
    }
}

impl FacilityTrackView {
    pub fn parse(self) -> FacilityTrack {
        match self {
            Self::TrainingGround => FacilityTrack::TrainingGround,
            Self::YouthAcademy => FacilityTrack::YouthAcademy,
            Self::ScoutingNetwork => FacilityTrack::ScoutingNetwork,
            Self::Stadium => FacilityTrack::Stadium,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StaffView {
    pub id: u32,
    pub name: String,
    pub nationality: String,
    pub nationality_id: u32,
    pub age: u8,
    pub role: StaffRoleView,
    pub role_label: String,
    pub rating: u8,
    pub judging_ability: u8,
    pub judging_potential: u8,
    pub region_specialty: Option<u32>,
    pub region_specialty_name: Option<String>,
    pub wage_weekly: u32,
    pub contract_expiry: String,
    pub contract_expiry_iso: String,
    pub club_id: Option<u32>,
    pub club_name: String,
    /// Compensation owed to the current club when poaching.
    pub compensation: i64,
    pub effect_hint: String,
    /// Compact focus summary for hired scouts.
    pub assignment_summary: Option<String>,
    pub former_player_of_user: bool,
    pub career_apps_for_user: u16,
    pub former_player_id: Option<u32>,
    pub mentor_club_id: Option<u32>,
    pub mentor_club_name: Option<String>,
    pub lineage_label: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FacilityProjectView {
    pub track: FacilityTrackView,
    pub track_label: String,
    pub target_level: u8,
    pub added_seats: u32,
    pub cost: i64,
    pub completion_date: String,
    pub completion_date_iso: String,
    pub days_remaining: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FacilityCardView {
    pub track: FacilityTrackView,
    pub label: String,
    pub level: u8,
    pub max_level: u8,
    pub effect: String,
    pub next_level: u8,
    pub added_seats: u32,
    pub cost: i64,
    pub duration_days: u32,
    pub can_afford: bool,
    pub at_max: bool,
    pub in_progress: bool,
    pub project: Option<FacilityProjectView>,
    pub upkeep_weekly: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubOperationsView {
    pub club_id: u32,
    pub club_name: String,
    pub league_name: String,
    pub balance: i64,
    pub reputation: u8,
    pub stadium_name: String,
    pub stadium_capacity: u32,
    pub stadium_level: u8,
    pub training_level: u8,
    pub youth_level: u8,
    pub scouting_level: u8,
    pub scout_count: u32,
    pub scout_cap: u32,
    pub facility_upkeep_weekly: u32,
    pub staff_wage_weekly: u32,
    pub player_wage_weekly: u32,
    pub total_wage_weekly: u32,
    pub facilities: Vec<FacilityCardView>,
    pub staff: Vec<StaffView>,
    pub available_staff: Vec<StaffView>,
    pub academy_size: u32,
    pub academy_average_age: f64,
    pub max_facility_level: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AcademySquadView {
    pub club_id: u32,
    pub club_name: String,
    pub players: Vec<PlayerSummaryView>,
    pub matches: u32,
    pub goals: u32,
    pub average_age: f64,
    pub training_level: u8,
    pub youth_level: u8,
    pub head_of_youth_rating: u8,
    pub development_factor: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct HireStaffRequest {
    pub staff_id: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StartFacilityUpgradeRequest {
    pub track: FacilityTrackView,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StaffEditorRequest {
    pub staff_id: u32,
    pub name: String,
    pub age: u8,
    pub nationality_id: u32,
    pub role: StaffRoleView,
    pub rating: u8,
    pub wage_weekly: u32,
    pub contract_expires_iso: String,
    pub club_id: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FacilityEditorRequest {
    pub club_id: u32,
    pub training_level: u8,
    pub youth_level: u8,
    pub scouting_level: u8,
    pub stadium_capacity: u32,
}

fn with_thousands(value: u32) -> String {
    let digits = value.to_string();
    let mut formatted = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, character) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            formatted.push(',');
        }
        formatted.push(character);
    }
    formatted
}

fn nation_name(game: &Game, nation_id: u32) -> String {
    game.world
        .nation(nation_id)
        .map_or_else(|| "Unknown".to_string(), |nation| nation.name.clone())
}

fn club_name(game: &Game, club_id: Option<ClubId>) -> String {
    club_id
        .and_then(|id| game.world.club(id))
        .map_or_else(|| "Free agent".to_string(), |club| club.name.clone())
}

fn assignment_region_label(game: &Game, assignment: &ScoutingAssignment) -> String {
    if let Some(league_id) = assignment.target_league {
        if let Some(league) = game.world.league(league_id) {
            return league.name.clone();
        }
    }
    if let Some(nation_id) = assignment.target_nation {
        if let Some(nation) = game.world.nation(nation_id) {
            return nation.name.clone();
        }
    }
    "Worldwide".to_string()
}

fn assignment_summary(game: &Game, assignment: &ScoutingAssignment) -> String {
    let mut parts = vec![assignment_region_label(game, assignment)];
    if assignment.position_group != ScoutingPositionGroup::Any {
        parts.push(assignment.position_group.label().to_string());
    }
    if assignment.age_bracket != ScoutingAgeBracket::Any {
        parts.push(assignment.age_bracket.label().to_string());
    }
    if assignment.expiring_contracts_only {
        parts.push("Expiring".to_string());
    }
    if assignment.fits_club_identity_only {
        parts.push("Fits identity".to_string());
    }
    let focus = parts.join(" · ");
    if assignment.paused {
        format!("Paused · {focus}")
    } else {
        format!(
            "{focus} · next in {}d",
            assignment.days_until_evaluation.max(1)
        )
    }
}

fn staff_view(game: &Game, member: &sim_core::Staff) -> StaffView {
    StaffView {
        id: member.id,
        name: member.name.clone(),
        nationality: nation_name(game, member.nationality_id),
        nationality_id: member.nationality_id,
        age: member.age,
        role: StaffRoleView::from(member.role),
        role_label: member.role.label().to_string(),
        rating: member.rating,
        judging_ability: member.judging_ability,
        judging_potential: member.judging_potential,
        region_specialty: member.region_specialty,
        region_specialty_name: member
            .region_specialty
            .map(|nation_id| nation_name(game, nation_id)),
        wage_weekly: member.wage_weekly,
        contract_expiry: member.contract_expiry.to_string(),
        contract_expiry_iso: member.contract_expiry.to_iso(),
        club_id: member.club_id,
        club_name: club_name(game, member.club_id),
        compensation: member.compensation(),
        effect_hint: member.role.effect_hint().to_string(),
        assignment_summary: if member.role == StaffRole::Scout {
            game.scouting_assignments
                .get(&member.id)
                .map(|assignment| assignment_summary(game, assignment))
        } else {
            None
        },
        former_player_of_user: member.former_player_of_user,
        career_apps_for_user: member.career_apps_for_user,
        former_player_id: member.former_player_id,
        mentor_club_id: member.mentor_club_id,
        mentor_club_name: member
            .mentor_club_id
            .map(|club_id| club_name(game, Some(club_id))),
        lineage_label: if member.former_player_of_user {
            Some(if member.career_apps_for_user > 0 {
                format!(
                    "Former player under you · {} apps",
                    member.career_apps_for_user
                )
            } else {
                "Former player under you".to_string()
            })
        } else {
            None
        },
    }
}

/// Look up one staff member by id for the staff profile screen.
pub fn staff_profile(game: &Game, staff_id: u32) -> Result<StaffView, String> {
    game.world
        .staff
        .iter()
        .find(|member| member.id == staff_id)
        .map(|member| staff_view(game, member))
        .ok_or_else(|| format!("staff member {staff_id} does not exist"))
}

fn available_staff(game: &Game, club_id: ClubId) -> Vec<StaffView> {
    let mut staff: Vec<StaffView> = game
        .world
        .staff
        .iter()
        .filter(|member| member.club_id != Some(club_id))
        .map(|member| staff_view(game, member))
        .collect();
    staff.sort_by(|first, second| {
        second
            .rating
            .cmp(&first.rating)
            .then_with(|| first.compensation.cmp(&second.compensation))
            .then_with(|| first.name.cmp(&second.name))
            .then_with(|| first.id.cmp(&second.id))
    });
    staff
}

pub fn club_operations(game: &Game, club_id: ClubId) -> Result<ClubOperationsView, String> {
    let club = game
        .world
        .club(club_id)
        .ok_or_else(|| format!("club {club_id} does not exist"))?;
    let league = game
        .world
        .league(club.league_id)
        .ok_or_else(|| format!("league {} does not exist", club.league_id))?;
    let facilities = game.club_facilities(club_id);
    let first_team_coach = game.staff_rating(club_id, StaffRole::FirstTeamCoach);
    let youth_chief = game.staff_rating(club_id, StaffRole::HeadOfYouth);

    let mut cards = Vec::with_capacity(3);
    for track in FacilityTrack::ALL {
        let (next_level, added_seats, cost, duration_days) = game
            .facility_upgrade_preview_for(club_id, track)
            .unwrap_or_else(|| {
                facility_upgrade_preview(&facilities, club.reputation, club.stadium.capacity, track)
            });
        let level = match track {
            FacilityTrack::TrainingGround => facilities.training_level,
            FacilityTrack::YouthAcademy => facilities.youth_level,
            FacilityTrack::ScoutingNetwork => facilities.scouting_level,
            FacilityTrack::Stadium => sim_core::stadium_level(club.stadium.capacity),
        };
        let effect = match track {
            FacilityTrack::TrainingGround => format!(
                "Development x{:.2} · recovery +{}",
                outfield_development_factor(facilities.training_level, first_team_coach),
                facilities.training_level / 3
            ),
            FacilityTrack::YouthAcademy => format!(
                "Intake quality x{:.2} · wonderkid odds boosted",
                youth_development_factor(facilities.youth_level, youth_chief)
            ),
            FacilityTrack::ScoutingNetwork => format!(
                "{}/6 scout slots · faster, sharper reports",
                max_scouts_for_level(facilities.scouting_level)
            ),
            FacilityTrack::Stadium => format!(
                "{} seats · +1 reputation on completion",
                with_thousands(club.stadium.capacity)
            ),
        };
        let project = facilities
            .project(track)
            .map(|project| FacilityProjectView {
                track: FacilityTrackView::from(project.track),
                track_label: project.track.label().to_string(),
                target_level: project.target_level,
                added_seats: project.added_seats,
                cost: project.cost,
                completion_date: project.completion_date.to_string(),
                completion_date_iso: project.completion_date.to_iso(),
                days_remaining: game.date.days_until(project.completion_date),
            });
        cards.push(FacilityCardView {
            track: FacilityTrackView::from(track),
            label: track.label().to_string(),
            level,
            max_level: track.max_level(),
            effect,
            next_level,
            added_seats,
            cost,
            duration_days,
            can_afford: club.balance >= cost && cost > 0,
            at_max: cost <= 0,
            in_progress: project.is_some(),
            project,
            upkeep_weekly: match track {
                FacilityTrack::TrainingGround => u32::from(facilities.training_level) * 1_000,
                FacilityTrack::YouthAcademy => u32::from(facilities.youth_level) * 1_000,
                FacilityTrack::ScoutingNetwork => scouting_upkeep_weekly(facilities.scouting_level),
                FacilityTrack::Stadium => stadium_upkeep_weekly(club.stadium.capacity),
            },
        });
    }

    let mut staff: Vec<StaffView> = game
        .world
        .staff_of_club(club_id)
        .map(|member| staff_view(game, member))
        .collect();
    staff.sort_by_key(|member| (member.role as u8, std::cmp::Reverse(member.rating)));

    let academy_players: Vec<&sim_core::Player> =
        game.world.academy_players_of_club(club_id).collect();
    let academy_average_age = if academy_players.is_empty() {
        0.0
    } else {
        academy_players
            .iter()
            .map(|player| f64::from(player.age))
            .sum::<f64>()
            / academy_players.len() as f64
    };
    let player_wage_weekly: u32 = game
        .world
        .senior_players_of_club(club_id)
        .map(|player| player.wage)
        .sum();
    let staff_wage_weekly = game.staff_wage_bill(club_id);

    Ok(ClubOperationsView {
        club_id: club.id,
        club_name: club.name.clone(),
        league_name: league.name.clone(),
        balance: club.balance,
        reputation: club.reputation,
        stadium_name: club.stadium.name.clone(),
        stadium_capacity: club.stadium.capacity,
        stadium_level: sim_core::stadium_level(club.stadium.capacity),
        training_level: facilities.training_level,
        youth_level: facilities.youth_level,
        scouting_level: facilities.scouting_level,
        scout_count: game.scout_count(club_id) as u32,
        scout_cap: game.scout_cap(club_id) as u32,
        facility_upkeep_weekly: game.facility_upkeep_weekly(club_id),
        staff_wage_weekly,
        player_wage_weekly,
        total_wage_weekly: staff_wage_weekly.saturating_add(player_wage_weekly),
        facilities: cards,
        staff,
        available_staff: available_staff(game, club_id),
        academy_size: academy_players.len() as u32,
        academy_average_age,
        max_facility_level: MAX_FACILITY_LEVEL,
    })
}

pub fn filter_available_staff(
    game: &Game,
    club_id: ClubId,
    role: Option<StaffRoleView>,
    query: Option<String>,
) -> Vec<StaffView> {
    let needle = query
        .as_deref()
        .map(|value| value.trim().to_ascii_lowercase())
        .filter(|value| !value.is_empty());
    available_staff(game, club_id)
        .into_iter()
        .filter(|member| role.is_none_or(|role| member.role == role))
        .filter(|member| {
            needle.as_ref().is_none_or(|needle| {
                member.name.to_ascii_lowercase().contains(needle)
                    || member.club_name.to_ascii_lowercase().contains(needle)
                    || member.nationality.to_ascii_lowercase().contains(needle)
            })
        })
        .collect()
}

pub fn academy_squad(game: &Game) -> AcademySquadView {
    let club = game.user_club();
    let facilities = game.club_facilities(club.id);
    let head = game.staff_rating(club.id, StaffRole::HeadOfYouth);
    let starters: HashSet<u32> = game.user_starting_xi().into_iter().collect();
    let fit_baseline = game.identity_fit_baseline();
    let mut players: Vec<PlayerSummaryView> = game
        .world
        .academy_players_of_club(club.id)
        .filter(|player| player.squad_tier == SquadTier::Academy)
        .map(|player| career_dto::summary(game, player, &starters, &fit_baseline))
        .collect();
    players.sort_by(|first, second| {
        second
            .potential
            .cmp(&first.potential)
            .then_with(|| first.age.cmp(&second.age))
            .then_with(|| first.name.cmp(&second.name))
            .then_with(|| first.id.cmp(&second.id))
    });
    let average_age = if players.is_empty() {
        0.0
    } else {
        players
            .iter()
            .map(|player| f64::from(player.age))
            .sum::<f64>()
            / players.len() as f64
    };
    AcademySquadView {
        club_id: club.id,
        club_name: club.name.clone(),
        players,
        matches: game.academy_matches_for(club.id),
        goals: game.academy_goals_for(club.id),
        average_age,
        training_level: facilities.training_level,
        youth_level: facilities.youth_level,
        head_of_youth_rating: head,
        development_factor: youth_development_factor(facilities.youth_level, head),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::NewGameConfig;

    #[test]
    fn club_operations_has_five_roles_and_four_cards() {
        let game = Game::new(NewGameConfig::default()).expect("new game");
        let operations = club_operations(&game, game.user_club_id).expect("operations");
        assert_eq!(operations.facilities.len(), 4);
        let backroom = operations
            .staff
            .iter()
            .filter(|member| member.role != StaffRoleView::Scout)
            .count();
        let scouts = operations
            .staff
            .iter()
            .filter(|member| member.role == StaffRoleView::Scout)
            .count();
        assert_eq!(backroom, 4);
        assert!((1..=2).contains(&scouts));
        assert_eq!(operations.scout_count as usize, scouts);
        assert!(operations.scout_cap >= 2);
        assert!(!operations.available_staff.is_empty());
        assert!(operations
            .available_staff
            .iter()
            .any(|member| member.role == StaffRoleView::Scout));
        assert!(operations.staff_wage_weekly > 0);
        assert!(operations.academy_size >= 6);
    }

    #[test]
    fn stadium_capacity_is_grouped_for_the_ui() {
        assert_eq!(with_thousands(49_427), "49,427");
        assert_eq!(with_thousands(9_500), "9,500");
        assert_eq!(with_thousands(999), "999");
    }

    #[test]
    fn academy_view_only_lists_the_user_academy() {
        let game = Game::new(NewGameConfig::default()).expect("new game");
        let academy = academy_squad(&game);
        assert!(!academy.players.is_empty());
        assert!(academy
            .players
            .iter()
            .all(|player| player.squad_tier == "academy"));
        let ids: Vec<u32> = academy.players.iter().map(|player| player.id).collect();
        let again: Vec<u32> = academy_squad(&game)
            .players
            .iter()
            .map(|player| player.id)
            .collect();
        assert_eq!(ids, again);
    }

    #[test]
    fn academy_summary_is_scoped_to_the_viewed_club() {
        let mut game = Game::new(NewGameConfig::default()).expect("new game");
        game.advance_days(9).expect("academy weeks run");
        let user_club = game.user_club_id;
        let academy = academy_squad(&game);
        assert!(academy.matches > 0, "user academy should have played");
        assert_eq!(academy.matches, game.academy_matches_for(user_club));
        assert_eq!(academy.goals, game.academy_goals_for(user_club));

        let world_matches: u32 = game.academy_matches_by_club.values().sum();
        let world_goals: u32 = game.academy_goals_by_club.values().sum();
        assert!(
            world_matches > academy.matches,
            "header must not show all {} world youth matches",
            world_matches
        );
        assert!(
            world_goals >= academy.goals,
            "club goals {} cannot exceed world total {}",
            academy.goals,
            world_goals
        );
        assert!(
            game.academy_goals_by_club
                .iter()
                .any(|(club_id, goals)| *club_id != user_club && *goals != academy.goals),
            "other academies should have their own totals"
        );
    }
}
