//! OpenFootie desktop shell.
//!
//! This crate is deliberately thin: it owns window setup, app data paths, and the
//! typed IPC boundary. Simulation lives in `sim-core`; persistence lives in `db`.

pub mod advance;
pub mod analytics_dto;
pub mod career_dto;
pub mod casino_commands;
pub mod casino_dto;
pub mod commands;
pub mod dynamism_dto;
pub mod editor;
pub mod federation_dto;
pub mod game_dto;
pub mod hover_dto;
pub mod identity_dto;
pub mod live_dto;
pub mod living_dto;
pub mod native;
pub mod operations_dto;
pub mod preview;
pub mod progress_dto;
pub mod startup;
pub mod state;
pub mod stats_dto;
pub mod status;
pub mod storyline_dto;
pub mod transfer_dto;
pub mod visual_dto;
pub mod world_pack_commands;
pub mod world_pack_dto;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use db::Database;
use sim_core::{Game, NewGameConfig};
use specta_typescript::Typescript;
use tauri::Manager;
use tauri_specta::{collect_commands, collect_events, Builder};

use crate::casino_dto::ChaosMatchCalloutEvent;
use crate::progress_dto::SimProgressView;
use crate::state::{AdvanceControl, AppState};

/// Commands exposed to the frontend and their exported types.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        // Money and date ids stay well below Number.MAX_SAFE_INTEGER. Casting
        // them keeps the frontend ergonomic instead of forcing BigInt maths in
        // every table cell.
        .dangerously_cast_bigints_to_number()
        .events(collect_events![SimProgressView, ChaosMatchCalloutEvent])
        .commands(collect_commands![
            commands::get_app_status,
            commands::new_game,
            commands::load_game,
            commands::save_game,
            commands::advance_day,
            commands::advance_to_matchday,
            commands::cancel_advance,
            commands::get_match_preview,
            commands::start_live_match,
            commands::get_live_match_state,
            commands::pause_live_match,
            commands::resume_live_match,
            commands::advance_live_match,
            commands::set_live_tactics,
            commands::substitute_live,
            commands::instant_result_live_match,
            commands::get_live_match_report,
            commands::get_inbox,
            commands::get_league_table,
            commands::get_cups,
            commands::get_board_chapters,
            commands::select_board_chapter,
            commands::get_squad,
            commands::get_player,
            commands::get_all_players,
            commands::search_players,
            commands::get_transfer_market,
            commands::create_wishlist_brief,
            commands::delete_wishlist_brief,
            commands::acknowledge_wishlist_matches,
            commands::get_player_preview,
            commands::get_club_preview,
            commands::submit_transfer_bid,
            commands::accept_transfer_counter,
            commands::advance_deadline_beat,
            commands::skip_transfer_deadline,
            commands::respond_transfer_offer,
            commands::set_transfer_listed,
            commands::set_reject_all_offers,
            commands::reject_all_incoming_offers,
            commands::set_loan_listed,
            commands::submit_loan_offer,
            commands::respond_loan_offer,
            commands::resolve_loan_option,
            commands::recall_loan,
            commands::submit_bosman_approach,
            commands::start_scouting,
            commands::set_scouting_assignment,
            commands::pause_scouting_assignment,
            commands::clear_scouting_assignment,
            commands::set_scouting_report_dismissed,
            commands::get_tactics,
            commands::set_tactics,
            commands::toggle_starter,
            commands::auto_pick_lineup,
            commands::set_club_captains,
            commands::set_player_retraining,
            commands::get_leagues,
            commands::get_fixtures,
            commands::get_club_fixtures,
            commands::get_match_report,
            commands::get_club,
            commands::get_club_identity,
            commands::update_club_identity,
            commands::get_club_identity_history,
            commands::get_season_wrapped_history,
            commands::get_club_analytics,
            commands::get_club_museum,
            commands::assign_iconic_number,
            commands::get_job_offers,
            commands::respond_job_offer,
            commands::mark_inbox_read,
            commands::mark_all_inbox_read,
            commands::get_world_options,
            commands::get_world_options_for_seed,
            commands::search_world,
            commands::get_league_leaders,
            commands::get_league_player_stats,
            commands::get_league_club_stats,
            commands::get_league_tactical_landscape,
            commands::get_club_finance_summary,
            commands::choose_sponsor_deal,
            commands::set_ticket_pricing,
            commands::get_club_operations,
            commands::get_staff,
            commands::get_available_staff,
            commands::hire_staff,
            commands::release_staff,
            commands::start_facility_upgrade,
            commands::get_academy_squad,
            commands::promote_academy_player,
            commands::release_academy_player,
            commands::list_saves,
            commands::delete_save,
            native::pick_directory,
            editor::update_player,
            editor::heal_player_injury,
            editor::restore_player_fitness,
            editor::set_player_morale,
            editor::force_transfer_player,
            editor::update_club,
            editor::update_league,
            editor::update_facility_levels,
            editor::update_staff,
            editor::bulk_edit_squad,
            editor::editor_sync_club_attributes_to_ca,
            editor::preview_scaled_attributes,
            commands::export_world_pack,
            commands::import_world_pack,
            world_pack_commands::inspect_world_pack,
            world_pack_commands::new_game_from_world_pack,
            world_pack_commands::export_current_world_pack,
            casino_commands::casino_get_hub,
            casino_commands::casino_start_run,
            casino_commands::casino_abandon_run,
            casino_commands::casino_prepare_match,
            casino_commands::casino_select_bounty,
            casino_commands::casino_start_live_match,
            casino_commands::casino_get_live_match_state,
            casino_commands::casino_step_live_match,
            casino_commands::casino_pause_live_match,
            casino_commands::casino_resume_live_match,
            casino_commands::casino_set_live_tactics,
            casino_commands::casino_substitute_live,
            casino_commands::casino_instant_result_live_match,
            casino_commands::casino_finish_match,
            casino_commands::casino_bank_and_end,
            casino_commands::casino_enter_endless,
            casino_commands::casino_tavern_hire,
            casino_commands::casino_tavern_dismiss,
            casino_commands::casino_tavern_freeze,
            casino_commands::casino_tavern_refresh,
            casino_commands::casino_tavern_upgrade,
            casino_commands::casino_equip_trinket,
            casino_commands::casino_unequip_trinket,
            casino_commands::casino_buy_trinket,
            casino_commands::casino_pick_boss_trinket,
            casino_commands::casino_surgeon_treat,
            casino_commands::casino_blood_altar_pact,
            casino_commands::casino_advance_next_match,
            casino_commands::casino_update_lineup_tactics,
        ])
}

/// Location of the generated frontend bindings inside the monorepo.
pub fn bindings_path() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/src/bindings.ts")
}

/// Export `ui/src/bindings.ts` from the Rust command/type definitions.
pub fn export_bindings() -> Result<(), Box<dyn std::error::Error>> {
    specta_builder().export(Typescript::default(), bindings_path())?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    if let Err(error) = builder.export(Typescript::default(), bindings_path()) {
        eprintln!("warning: could not export TypeScript bindings: {error}");
    }

    tauri::Builder::default()
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app)?;

            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;

            let game =
                Game::new_with_free_agents(NewGameConfig::default(), commands::UI_FREE_AGENTS)?;
            let database = Database::open(data_dir.join("openfootie.sqlite3"))?;
            app.manage(Mutex::new(AppState::new(game, database)));
            app.manage(Arc::new(AdvanceControl::default()));

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running OpenFootie");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::{build_status, SeasonPhase};
    use db::{latest_schema_version, Database};

    fn fresh_game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    #[test]
    fn status_bridges_career_and_database() {
        let game = fresh_game();
        let database = Database::open_in_memory().expect("in-memory database");
        let status = build_status(&game, &database).expect("status should build");

        assert_eq!(status.app_version, env!("CARGO_PKG_VERSION"));
        assert_eq!(status.engine.date, "01 Jul 2025");
        assert_eq!(status.engine.date_iso, "2025-07-01");
        assert_eq!(status.engine.season, "2025/26");
        assert_eq!(status.engine.phase, SeasonPhase::PreSeason);
        assert_eq!(status.engine.clubs, 120);
        assert!(status.engine.players > 3_000);
        assert_eq!(status.engine.goals_per_match, 0.0);
        assert_eq!(status.engine.club_id, game.user_club_id);
        assert_eq!(status.engine.league_position, Some(1));
        assert_eq!(status.database.schema_version, latest_schema_version());
        assert!(status.database.up_to_date);
        assert_eq!(status.database.location, ":memory:");
        assert!(status.message.contains(status.engine.club_name.as_str()));
    }

    #[test]
    fn export_bindings_is_current() {
        super::export_bindings().expect("bindings should export");

        let bindings =
            std::fs::read_to_string(bindings_path()).expect("bindings file should exist");
        for command in [
            "getAppStatus",
            "newGame",
            "loadGame",
            "saveGame",
            "advanceDay",
            "advanceToMatchday",
            "cancelAdvance",
            "getMatchPreview",
            "startLiveMatch",
            "getLiveMatchState",
            "pauseLiveMatch",
            "resumeLiveMatch",
            "advanceLiveMatch",
            "setLiveTactics",
            "substituteLive",
            "instantResultLiveMatch",
            "getLiveMatchReport",
            "getInbox",
            "getLeagueTable",
            "getCups",
            "getBoardChapters",
            "selectBoardChapter",
            "chooseSponsorDeal",
            "setTicketPricing",
            "getSquad",
            "getPlayer",
            "getAllPlayers",
            "searchPlayers",
            "getTransferMarket",
            "createWishlistBrief",
            "deleteWishlistBrief",
            "acknowledgeWishlistMatches",
            "getPlayerPreview",
            "getClubPreview",
            "submitTransferBid",
            "acceptTransferCounter",
            "advanceDeadlineBeat",
            "skipTransferDeadline",
            "respondTransferOffer",
            "setTransferListed",
            "setRejectAllOffers",
            "rejectAllIncomingOffers",
            "setLoanListed",
            "submitLoanOffer",
            "respondLoanOffer",
            "resolveLoanOption",
            "recallLoan",
            "submitBosmanApproach",
            "startScouting",
            "getTactics",
            "setTactics",
            "toggleStarter",
            "autoPickLineup",
            "setClubCaptains",
            "setPlayerRetraining",
            "getLeagues",
            "getFixtures",
            "getClubFixtures",
            "getMatchReport",
            "getClub",
            "getClubIdentity",
            "updateClubIdentity",
            "getClubIdentityHistory",
            "getClubMuseum",
            "assignIconicNumber",
            "getJobOffers",
            "respondJobOffer",
            "getClubAnalytics",
            "markInboxRead",
            "markAllInboxRead",
            "getWorldOptions",
            "getWorldOptionsForSeed",
            "searchWorld",
            "getLeagueLeaders",
            "getLeaguePlayerStats",
            "getLeagueClubStats",
            "getLeagueTacticalLandscape",
            "getClubFinanceSummary",
            "getClubOperations",
            "getStaff",
            "getAvailableStaff",
            "hireStaff",
            "releaseStaff",
            "startFacilityUpgrade",
            "getAcademySquad",
            "promoteAcademyPlayer",
            "releaseAcademyPlayer",
            "listSaves",
            "deleteSave",
            "pickDirectory",
            "updatePlayer",
            "healPlayerInjury",
            "restorePlayerFitness",
            "setPlayerMorale",
            "forceTransferPlayer",
            "updateClub",
            "updateLeague",
            "updateFacilityLevels",
            "updateStaff",
            "bulkEditSquad",
            "exportWorldPack",
            "importWorldPack",
            "inspectWorldPack",
            "newGameFromWorldPack",
            "exportCurrentWorldPack",
            "casinoGetHub",
            "casinoStartRun",
            "casinoAbandonRun",
            "casinoPrepareMatch",
            "casinoSelectBounty",
            "casinoStartLiveMatch",
            "casinoGetLiveMatchState",
            "casinoStepLiveMatch",
            "casinoPauseLiveMatch",
            "casinoResumeLiveMatch",
            "casinoSetLiveTactics",
            "casinoSubstituteLive",
            "casinoInstantResultLiveMatch",
            "casinoFinishMatch",
            "casinoBankAndEnd",
            "casinoEnterEndless",
            "casinoTavernHire",
            "casinoTavernDismiss",
            "casinoTavernFreeze",
            "casinoTavernRefresh",
            "casinoTavernUpgrade",
            "casinoEquipTrinket",
            "casinoUnequipTrinket",
            "casinoBuyTrinket",
            "casinoPickBossTrinket",
            "casinoSurgeonTreat",
            "casinoBloodAltarPact",
            "casinoAdvanceNextMatch",
            "casinoUpdateLineupTactics",
        ] {
            assert!(
                bindings.contains(command),
                "generated bindings must expose {command}"
            );
        }
        assert!(
            bindings.contains("appVersion"),
            "generated bindings must use camelCase fields"
        );
        assert!(
            bindings.contains("pre_season"),
            "generated bindings must include the season phase union"
        );
        assert!(
            bindings.contains("InboxItemView"),
            "generated bindings must expose inbox types"
        );
        assert!(
            bindings.contains("simProgress"),
            "generated bindings must expose the typed progress event"
        );
        assert!(
            bindings.contains("SimProgressView"),
            "generated bindings must expose the progress payload"
        );
        assert!(
            bindings.contains("ChaosMatchCalloutEvent"),
            "generated bindings must expose the Chaos callout event"
        );
    }
}
