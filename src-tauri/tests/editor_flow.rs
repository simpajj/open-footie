//! Integration coverage for the desktop editor: Ironman lock, SQLite
//! persistence, next-match effect, and force transfers that keep lineups valid.

use db::Database;
use openfootie_lib::career_dto::AttributeView;
use openfootie_lib::editor::{
    self, BulkEditorActionView, BulkEditorRequest, BulkEditorScopeView, ClubEditorRequest,
    ForceTransferRequest, PlayerEditorRequest, ScaledAttributesRequest,
};
use openfootie_lib::operations_dto::FacilityEditorRequest;
use openfootie_lib::state::AppState;
use openfootie_lib::visual_dto::{
    BadgeMotifView, BadgePatternView, BadgeShapeView, KitPatternView,
};
use sim_core::{Game, InjurySeverity, InjuryStatus, NewGameConfig, Player, StopReason};

fn fresh_state(editor_enabled: bool) -> AppState {
    let game = Game::new(NewGameConfig {
        editor_enabled,
        ..NewGameConfig::default()
    })
    .expect("new game");
    AppState::new(game, Database::open_in_memory().expect("database"))
}

fn edit_request(player: &Player) -> PlayerEditorRequest {
    PlayerEditorRequest {
        player_id: player.id,
        name: "Edited Star".to_string(),
        age: 24,
        nation_id: player.nation_id,
        position: player.position.code().to_string(),
        squad_number: player.squad_number,
        wage: player.wage,
        contract_expires_iso: player.contract_expires.to_iso(),
        morale: 20,
        form: 20,
        fitness: 100,
        attributes: AttributeView::from(sim_core::Attributes {
            finishing: 20,
            passing: 20,
            dribbling: 20,
            tackling: 1,
            marking: 1,
            crossing: 20,
            goalkeeping: 1,
            decisions: 20,
            vision: 20,
            composure: 20,
            work_rate: 20,
            leadership: 20,
            pace: 20,
            stamina: 20,
            strength: 20,
        }),
        current_ability: 200,
        potential: 200,
        consistency: 20,
        injury_proneness: 1,
        archetype: player.archetype.code().to_string(),
        traits: vec!["model_pro".to_string(), "big_game_player".to_string()],
    }
}

fn next_user_match(state: &mut AppState) -> u32 {
    for _ in 0..40 {
        let _ = state
            .game
            .advance_to_matchday()
            .expect("advance to matchday");
        if let Some(fixture) = state.game.pending_user_fixture() {
            return fixture.id;
        }
    }
    panic!("no user match reached");
}

#[test]
fn ironman_lock_rejects_editor_commands_without_writing() {
    let mut state = fresh_state(false);
    let player = state
        .game
        .world
        .players_of_club(state.game.user_club_id)
        .next()
        .expect("squad player")
        .clone();

    let error = editor::apply_player_update(&mut state, edit_request(&player))
        .expect_err("ironman editor write must fail");
    assert!(error.contains("locked"), "unexpected error: {error}");
    assert!(state.database.list_saves().expect("saves").is_empty());
    assert_eq!(
        state.game.world.player(player.id).expect("player").name,
        player.name
    );

    let error = editor::apply_force_transfer(
        &mut state,
        ForceTransferRequest {
            player_id: player.id,
            to_club_id: Some(2),
            fee: 0,
            wage: None,
            contract_expires_iso: None,
            squad_number: None,
        },
    )
    .expect_err("ironman transfer must fail");
    assert!(error.contains("locked"));

    let error = editor::apply_bulk_editor_action(
        &mut state,
        BulkEditorRequest {
            action: BulkEditorActionView::RestoreStamina,
            scope: BulkEditorScopeView::FirstTeam,
        },
    )
    .expect_err("ironman bulk edit must fail");
    assert!(error.contains("locked"));
    assert!(state.database.list_saves().expect("saves").is_empty());
}

#[test]
fn sync_attributes_to_ca_is_gated_and_repairs_edited_rosters() {
    let mut locked = fresh_state(false);
    let club_id = locked.game.user_club_id;
    let error = editor::apply_sync_club_attributes(&mut locked, club_id)
        .expect_err("ironman sync must fail");
    assert!(error.contains("locked"), "unexpected error: {error}");
    assert!(locked.database.list_saves().expect("saves").is_empty());

    let mut state = fresh_state(true);
    let club_id = state.game.user_club_id;
    let player_id = state
        .game
        .world
        .senior_players_of_club(club_id)
        .find(|player| player.position == sim_core::Position::Striker)
        .expect("a striker")
        .id;
    {
        let player = state
            .game
            .world
            .players
            .iter_mut()
            .find(|player| player.id == player_id)
            .expect("player");
        player.attributes = sim_core::Attributes::from_values([13; 15]);
        player.attributes.goalkeeping = 4;
        player.hidden.current_ability = 190;
        player.hidden.potential = 190;
    }

    let result = editor::apply_sync_club_attributes(&mut state, club_id).expect("sync");
    assert_eq!(result.club_id, club_id);
    assert_eq!(result.affected, 1);
    let player = state.game.world.player(player_id).expect("player");
    assert_eq!(sim_core::implied_ca_from_attributes(player), 190);
    assert_eq!(player.attributes.goalkeeping, 4);
    assert!((17..=20).contains(&player.attributes.finishing));
    assert_eq!(
        editor::apply_sync_club_attributes(&mut state, club_id)
            .expect("sync")
            .affected,
        0
    );
    assert_eq!(state.database.list_saves().expect("saves").len(), 1);
}

#[test]
fn preview_scaled_attributes_uses_the_same_positional_rule() {
    let mut attributes = AttributeView::from(sim_core::Attributes::from_values([13; 15]));
    attributes.goalkeeping = 4;
    let scaled = editor::preview_scaled_attributes(ScaledAttributesRequest {
        position: "ST".to_string(),
        attributes,
        target_ability: 190,
    })
    .expect("preview");
    let scaled = sim_core::Attributes::from(scaled);
    assert_eq!(scaled.position_ability(sim_core::Position::Striker), 190);
    assert_eq!(scaled.goalkeeping, 4);
    assert!((17..=20).contains(&scaled.finishing));

    let error = editor::preview_scaled_attributes(ScaledAttributesRequest {
        position: "XX".to_string(),
        attributes,
        target_ability: 120,
    })
    .expect_err("unknown position");
    assert!(error.contains("unknown position"));
}

#[test]
fn bulk_editor_actions_change_the_target_squad_and_persist_once() {
    let mut state = fresh_state(true);
    let user_club = state.game.user_club_id;
    for player in state
        .game
        .world
        .players
        .iter_mut()
        .filter(|player| player.club_id == Some(user_club))
    {
        player.fitness = 35;
        player.morale = 4;
    }
    let senior_ids: Vec<u32> = state
        .game
        .world
        .senior_players_of_club(user_club)
        .map(|player| player.id)
        .collect();
    let academy_ids: Vec<u32> = state
        .game
        .world
        .academy_players_of_club(user_club)
        .map(|player| player.id)
        .collect();
    let injured = senior_ids[0];
    state.game.injuries.insert(
        injured,
        InjuryStatus {
            player_id: injured,
            club_id: user_club,
            severity: InjurySeverity::Minor,
            days_remaining: 9,
            occurred_on: state.game.date,
        },
    );

    let result = editor::apply_bulk_editor_action(
        &mut state,
        BulkEditorRequest {
            action: BulkEditorActionView::RestoreStamina,
            scope: BulkEditorScopeView::FirstTeam,
        },
    )
    .expect("restore stamina");
    assert_eq!(result.affected, senior_ids.len() as u32);
    assert!(senior_ids
        .iter()
        .all(|id| state.game.world.player(*id).expect("player").fitness == 100));
    assert!(academy_ids
        .iter()
        .all(|id| state.game.world.player(*id).expect("player").fitness == 35));

    editor::apply_bulk_editor_action(
        &mut state,
        BulkEditorRequest {
            action: BulkEditorActionView::MaxMorale,
            scope: BulkEditorScopeView::FirstTeam,
        },
    )
    .expect("max morale");
    assert!(senior_ids
        .iter()
        .all(|id| state.game.world.player(*id).expect("player").morale == 20));

    let healed = editor::apply_bulk_editor_action(
        &mut state,
        BulkEditorRequest {
            action: BulkEditorActionView::HealInjuries,
            scope: BulkEditorScopeView::FirstTeam,
        },
    )
    .expect("heal injuries");
    assert_eq!(healed.affected, 1);
    assert!(!state.game.injuries.contains_key(&injured));

    let save_id = state.save_id.expect("bulk action created a save slot");
    let loaded = state.database.load_game(save_id).expect("load saved game");
    assert!(senior_ids
        .iter()
        .all(|id| loaded.game.world.player(*id).expect("player").fitness == 100));
    assert!(!loaded.game.injuries.contains_key(&injured));

    // The academy action must not touch the senior squad.
    for id in &academy_ids {
        let player = state
            .game
            .world
            .players
            .iter_mut()
            .find(|p| p.id == *id)
            .unwrap();
        player.morale = 3;
    }
    editor::apply_bulk_editor_action(
        &mut state,
        BulkEditorRequest {
            action: BulkEditorActionView::MaxMorale,
            scope: BulkEditorScopeView::Academy,
        },
    )
    .expect("academy max morale");
    assert!(academy_ids
        .iter()
        .all(|id| state.game.world.player(*id).expect("player").morale == 20));
}

#[test]
fn player_edit_and_heal_persist_and_change_the_next_match_sheet() {
    let mut state = fresh_state(true);
    let starting_xi = state.game.user_starting_xi();
    let player = state
        .game
        .world
        .player(starting_xi[0])
        .expect("starting player")
        .clone();
    state.game.injuries.insert(
        player.id,
        InjuryStatus {
            player_id: player.id,
            club_id: state.game.user_club_id,
            severity: InjurySeverity::Minor,
            days_remaining: 9,
            occurred_on: state.game.date,
        },
    );

    let profile =
        editor::apply_player_update(&mut state, edit_request(&player)).expect("player edit");
    assert_eq!(profile.player.name, "Edited Star");
    assert_eq!(profile.player.current_ability, 200);
    assert_eq!(profile.player.potential, 200);
    assert_eq!(profile.player.attributes.finishing, 20);
    assert_eq!(
        profile
            .player
            .traits
            .iter()
            .map(|trait_view| trait_view.code.as_str())
            .collect::<Vec<_>>(),
        vec!["model_pro", "big_game_player"]
    );

    let healed = editor::apply_heal_player(&mut state, player.id).expect("heal");
    assert!(healed.injury.is_none());

    let save_id = state.save_id.expect("editor action created a save slot");
    let loaded = state.database.load_game(save_id).expect("load saved game");
    assert!(loaded.summary.editor_enabled);
    let persisted = loaded
        .game
        .world
        .player(player.id)
        .expect("persisted player");
    assert_eq!(persisted.name, "Edited Star");
    assert_eq!(persisted.attributes.finishing, 20);
    assert_eq!(persisted.hidden.current_ability, 200);
    assert_eq!(persisted.fitness, 100);
    assert_eq!(
        persisted.traits,
        vec![
            sim_core::PlayerTrait::ModelPro,
            sim_core::PlayerTrait::BigGamePlayer
        ]
    );
    assert!(!loaded.game.injuries.contains_key(&player.id));

    let user_club_id = state.game.user_club_id;
    let club_profile = editor::apply_club_update(
        &mut state,
        ClubEditorRequest {
            club_id: user_club_id,
            name: "Renamed FC".to_string(),
            short_name: "RFC".to_string(),
            reputation: 20,
            balance: 77_000_000,
            wage_budget: 900_000,
            stadium_name: "Editor Park".to_string(),
            stadium_capacity: 55_000,
            primary_color: "#112233".to_string(),
            secondary_color: "#FFEEDD".to_string(),
            badge_shape: BadgeShapeView::Roundel,
            badge_pattern: BadgePatternView::VerticalStripes,
            badge_motif: BadgeMotifView::Star,
            home_kit_pattern: KitPatternView::Stripes,
            away_primary_color: "#FACC15".to_string(),
            away_secondary_color: "#111827".to_string(),
            away_kit_pattern: KitPatternView::ContrastSleeves,
            badge_established: Some(1898),
            badge_text: Some("RENAMED FC".to_string()),
        },
    )
    .expect("club edit");
    assert_eq!(club_profile.name, "Renamed FC");
    assert_eq!(club_profile.balance, 77_000_000);
    let loaded = state.database.load_game(save_id).expect("reload");
    let club = loaded
        .game
        .world
        .club(loaded.game.user_club_id)
        .expect("club");
    assert_eq!(club.name, "Renamed FC");
    assert_eq!(club.balance, 77_000_000);
    assert_eq!(club.colors.primary.to_hex(), "#112233");
    assert_eq!(club.badge_shape, sim_core::BadgeShape::Roundel);
    assert_eq!(club.away_primary_color.to_hex(), "#FACC15");
    assert_eq!(club.badge_established, Some(1898));
    assert_eq!(club.badge_text.as_deref(), Some("RENAMED FC"));

    let fixture_id = next_user_match(&mut state);
    let setup = state
        .game
        .live_match_setup(fixture_id)
        .expect("live setup for the next match");
    let user_team = if setup.home_club_id == state.game.user_club_id {
        &setup.config.home
    } else {
        &setup.config.away
    };
    let match_player = user_team.player(player.id).expect("edited player selected");
    assert_eq!(match_player.attributes.finishing, 20);
    assert_eq!(match_player.fitness, 100);
    assert_eq!(
        match_player.traits,
        vec![
            sim_core::PlayerTrait::ModelPro,
            sim_core::PlayerTrait::BigGamePlayer
        ]
    );

    let mut played = false;
    for _ in 0..40 {
        let report = state.game.advance_day().expect("play edited matchday");
        if report.user_match.is_some() {
            played = true;
            break;
        }
    }
    assert!(played, "edited player's matchday was never played");
    assert_ne!(
        state.game.pending_user_fixture().map(|fixture| fixture.id),
        Some(fixture_id)
    );
}

#[test]
fn facility_edit_updates_all_facilities_and_persists() {
    let mut state = fresh_state(true);
    let club_id = state.game.user_club_id;
    let next = editor::apply_facility_update(
        &mut state,
        FacilityEditorRequest {
            club_id,
            training_level: 9,
            youth_level: 8,
            scouting_level: 5,
            stadium_capacity: 51_000,
        },
    )
    .expect("facility update");
    assert_eq!(next.training_level, 9);
    assert_eq!(next.youth_level, 8);
    assert_eq!(next.scouting_level, 5);
    assert_eq!(next.stadium_capacity, 51_000);

    let save_id = state.save_id.expect("facility edit created a save slot");
    let loaded = state.database.load_game(save_id).expect("reload");
    let facilities = loaded.game.club_facilities(club_id);
    assert_eq!(facilities.training_level, 9);
    assert_eq!(facilities.youth_level, 8);
    assert_eq!(facilities.scouting_level, 5);
    assert_eq!(
        loaded
            .game
            .world
            .club(club_id)
            .expect("club")
            .stadium
            .capacity,
        51_000
    );
}

#[test]
fn force_transfer_removes_the_old_starter_and_survives_the_next_matchday() {
    let mut state = fresh_state(true);
    let starting_xi = state.game.user_starting_xi();
    let player = state
        .game
        .world
        .player(starting_xi[0])
        .expect("starting player")
        .clone();
    state.game.user_lineup = starting_xi.clone();
    let target_club_id = state
        .game
        .world
        .clubs
        .iter()
        .find(|club| club.id != state.game.user_club_id)
        .expect("target club")
        .id;

    editor::apply_force_transfer(
        &mut state,
        ForceTransferRequest {
            player_id: player.id,
            to_club_id: Some(target_club_id),
            fee: 0,
            wage: Some(4_000),
            contract_expires_iso: Some("2030-06-30".to_string()),
            squad_number: None,
        },
    )
    .expect("force transfer");

    assert!(!state.game.user_lineup.contains(&player.id));
    assert!(!state.game.user_starting_xi().contains(&player.id));
    assert_eq!(
        state.game.world.player(player.id).expect("player").club_id,
        Some(target_club_id)
    );
    assert!(state
        .game
        .world
        .players_of_club(target_club_id)
        .any(|candidate| candidate.id == player.id));

    let save_id = state.save_id.expect("transfer persisted");
    let loaded = state.database.load_game(save_id).expect("reload");
    assert_eq!(
        loaded.game.world.player(player.id).expect("player").club_id,
        Some(target_club_id)
    );
    assert!(!loaded.game.user_lineup.contains(&player.id));

    let fixture_id = next_user_match(&mut state);
    let setup = state
        .game
        .live_match_setup(fixture_id)
        .expect("lineup still builds");
    let user_team = if setup.home_club_id == state.game.user_club_id {
        &setup.config.home
    } else {
        &setup.config.away
    };
    assert!(user_team.player(player.id).is_none());
    assert_eq!(user_team.starters.len(), 11);

    let mut reached_match = false;
    for _ in 0..8 {
        let report = state.game.advance_day().expect("next matchday simulates");
        if report.stop == Some(StopReason::TransferOffer) {
            let offers: Vec<u64> = state
                .game
                .active_transfer_offers()
                .into_iter()
                .map(|offer| offer.id)
                .collect();
            for offer_id in offers {
                let _ = state.game.respond_to_transfer_offer(offer_id, false);
            }
            continue;
        }
        if report.stop == Some(StopReason::UserMatch) {
            reached_match = true;
            break;
        }
    }
    assert!(reached_match, "the next user matchday should be reached");
}
