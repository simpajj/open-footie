//! Desktop world-pack lifecycle: inspect, start a career, then export it again.

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use db::Database;
use openfootie_lib::state::AppState;
use openfootie_lib::world_pack_commands::{
    export_current_world_pack_impl, inspect_pack, start_pack_game,
};
use openfootie_lib::world_pack_dto::{
    ExportCurrentWorldPackRequest, InspectWorldPackRequest, NewGameFromWorldPackRequest,
};
use sim_core::{generate_world, Game, NewGameConfig, WorldGenConfig};

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "openfootie-pack-ui-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &PathBuf {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn inspect_start_and_export_a_world_pack_through_the_desktop_layer() {
    let pack_dir = TempDir::new("source");
    let export_dir = TempDir::new("roundtrip");
    let world = generate_world(&WorldGenConfig::default());
    db::export_world_pack_from_world(&world, pack_dir.path()).expect("export source pack");

    let preview = inspect_pack(InspectWorldPackRequest {
        pack_dir: pack_dir.path().display().to_string(),
        allow_autofill: false,
    })
    .expect("inspect pack");
    assert!(preview.valid);
    assert!(preview.issues.is_empty());
    assert_eq!(preview.club_options.len(), world.clubs.len());
    assert_eq!(preview.players, world.players.len() as u32);

    let game = Game::new(NewGameConfig::default()).expect("placeholder");
    let mut state = AppState::new(game, Database::open_in_memory().expect("database"));
    let club_id = preview.club_options[4].id;
    let view = start_pack_game(
        &mut state,
        NewGameFromWorldPackRequest {
            pack_dir: pack_dir.path().display().to_string(),
            manager_name: "Pack Manager".to_string(),
            manager_nationality: "England".to_string(),
            club_id,
            allow_autofill: false,
            editor_enabled: true,
        },
    )
    .expect("start pack game");
    assert_eq!(view.club_id, club_id);
    assert_eq!(view.manager_name, "Pack Manager");
    assert_eq!(state.game.world.players.len(), world.players.len());
    let summary = state
        .database
        .latest_save()
        .expect("latest")
        .expect("saved");
    assert!(summary.editor_enabled);
    assert_eq!(summary.club_id, club_id);

    let export = export_current_world_pack_impl(
        &state,
        ExportCurrentWorldPackRequest {
            out_dir: export_dir.path().display().to_string(),
        },
    )
    .expect("export current world");
    assert_eq!(export.clubs, world.clubs.len() as u32);
    for file in [
        "manifest.json",
        "nations.json",
        "leagues.json",
        "clubs.json",
        "players.json",
    ] {
        assert!(
            export_dir.path().join(file).exists(),
            "{file} was not exported"
        );
    }
}
