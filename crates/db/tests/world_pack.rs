//! End-to-end tests for the five-file JSON world-pack format.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use db::{
    export_world_pack, import_world_pack, read_world_pack, validate_world_pack, ImportOptions,
    PackClub, PackFile, PackHiddenAttributes, PackLeague, PackManifest, PackNation, PackPlayer,
    WorldPackFiles,
};
use sim_core::{
    generate_world, simulate_match, Game, MatchConfig, MatchTeam, NewGameConfig, Position, Tactics,
    World, WorldGenConfig,
};

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock is after the epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "openfootie-world-pack-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn read_json<T: serde::de::DeserializeOwned>(dir: &Path, file: PackFile) -> T {
    let text = fs::read_to_string(dir.join(file.file_name())).expect("read pack file");
    serde_json::from_str(&text).expect("parse pack file")
}

fn write_json<T: serde::Serialize>(dir: &Path, file: PackFile, value: &T) {
    let text = serde_json::to_string_pretty(value).expect("serialize pack file");
    fs::write(dir.join(file.file_name()), format!("{text}\n")).expect("write pack file");
}

struct ExportedPack {
    _database: TempDir,
    pack: TempDir,
    world: World,
}

fn exported_pack(label: &str) -> ExportedPack {
    let database = TempDir::new(&format!("{label}-db"));
    let pack = TempDir::new(&format!("{label}-pack"));
    let world = generate_world(&WorldGenConfig::default());
    db::write_world_file(database.path().join("world.db"), &world).expect("write world database");
    export_world_pack(database.path().join("world.db"), pack.path()).expect("export pack");
    ExportedPack {
        _database: database,
        pack,
        world,
    }
}

fn issues_for<'a>(
    error: &'a db::PackValidationError,
    file: PackFile,
    needle: &str,
) -> Vec<&'a db::PackValidationIssue> {
    error
        .issues()
        .iter()
        .filter(|issue| {
            issue.file == file
                && (issue.message.contains(needle) || issue.field.as_deref() == Some(needle))
        })
        .collect()
}

#[test]
fn validation_reports_every_broken_rule_with_file_and_entity() {
    let exported = exported_pack("invalid");
    let pack_dir = exported.pack.path();

    let mut manifest: PackManifest = read_json(pack_dir, PackFile::Manifest);
    manifest.schema_version = 2;
    write_json(pack_dir, PackFile::Manifest, &manifest);

    let mut nations: Vec<PackNation> = read_json(pack_dir, PackFile::Nations);
    nations[1].id = nations[0].id.clone();
    write_json(pack_dir, PackFile::Nations, &nations);

    let mut leagues: Vec<PackLeague> = read_json(pack_dir, PackFile::Leagues);
    leagues[0].nation_id = "missing-nation".to_string();
    leagues[1].promotion_league_id = Some(leagues[1].id.clone());
    write_json(pack_dir, PackFile::Leagues, &leagues);

    let mut clubs: Vec<PackClub> = read_json(pack_dir, PackFile::Clubs);
    clubs[0].colors.primary = "#GGGGGG".to_string();
    clubs[1].balance = -1;
    write_json(pack_dir, PackFile::Clubs, &clubs);

    let mut players: Vec<PackPlayer> = read_json(pack_dir, PackFile::Players);
    players[0].attributes.finishing = 99;
    players[1].hidden = Some(PackHiddenAttributes {
        current_ability: Some(20),
        potential: Some(10),
        consistency: Some(10),
        injury_proneness: Some(10),
    });
    players[2].club_id = Some("missing-club".to_string());
    let stripped_club = clubs[2].id.clone();
    players.retain(|player| player.club_id.as_deref() != Some(stripped_club.as_str()));
    write_json(pack_dir, PackFile::Players, &players);

    let pack = read_world_pack(pack_dir).expect("pack still parses");
    let error = validate_world_pack(&pack, &ImportOptions::default())
        .expect_err("broken pack must fail validation");

    assert!(error.len() >= 9, "expected all errors at once, got {error}");
    assert!(!issues_for(&error, PackFile::Manifest, "unsupported schema_version").is_empty());
    assert!(!issues_for(&error, PackFile::Nations, "duplicate id").is_empty());
    assert!(!issues_for(&error, PackFile::Leagues, "references missing nation").is_empty());
    assert!(!issues_for(&error, PackFile::Leagues, "cannot link to itself").is_empty());
    assert!(!issues_for(&error, PackFile::Clubs, "not a valid #RRGGBB color").is_empty());
    assert!(!issues_for(&error, PackFile::Clubs, "must not be negative").is_empty());
    assert!(!issues_for(&error, PackFile::Players, "finishing").is_empty());
    assert!(!issues_for(&error, PackFile::Players, "below current_ability").is_empty());
    assert!(!issues_for(&error, PackFile::Players, "references missing club").is_empty());
    assert!(!issues_for(&error, PackFile::Players, "minimum squad size").is_empty());
    assert!(!issues_for(&error, PackFile::Players, "no goalkeeper").is_empty());

    for issue in error.issues() {
        if issue.file != PackFile::Manifest {
            assert!(
                issue.entity_id.is_some(),
                "entity issue should carry an id: {issue}"
            );
        }
    }
}

#[test]
fn omitted_hidden_fields_are_derived_deterministically() {
    let exported = exported_pack("derived");
    let pack_dir = exported.pack.path();

    let mut players: Vec<PackPlayer> = read_json(pack_dir, PackFile::Players);
    for player in &mut players {
        player.hidden = None;
        player.wage = None;
        player.contract_expires = None;
        player.archetype = None;
        player.morale = None;
        player.form = None;
        player.fitness = None;
    }
    write_json(pack_dir, PackFile::Players, &players);

    let pack = read_world_pack(pack_dir).expect("pack parses");
    validate_world_pack(&pack, &ImportOptions::default()).expect("derived pack is valid");

    let first_db = TempDir::new("derived-first");
    let second_db = TempDir::new("derived-second");
    let first = import_world_pack(
        pack_dir,
        first_db.path().join("world.db"),
        ImportOptions::default(),
    )
    .expect("first import");
    let second = import_world_pack(
        pack_dir,
        second_db.path().join("world.db"),
        ImportOptions::default(),
    )
    .expect("second import");
    assert_eq!(first.autofilled_players, 0);
    assert_eq!(second.autofilled_players, 0);

    let first_world = db::Database::open(first_db.path().join("world.db"))
        .expect("open first database")
        .load_world(first.world_id)
        .expect("load first world");
    let second_world = db::Database::open(second_db.path().join("world.db"))
        .expect("open second database")
        .load_world(second.world_id)
        .expect("load second world");

    assert_eq!(first_world.players, second_world.players);
    for player in &first_world.players {
        let expected =
            db::default_hidden_attributes(&player.attributes, player.position, player.age);
        assert_eq!(player.hidden, expected, "player {}", player.name);
        assert!(player.hidden.potential >= player.hidden.current_ability);
        assert_eq!(player.morale, 10);
        assert_eq!(player.form, 10);
        assert_eq!(player.fitness, 100);
        assert!(player.wage >= 500);
        assert!(!player.name.is_empty());
    }
}

#[test]
fn generated_world_round_trips_losslessly_and_re_exports_identically() {
    let exported = exported_pack("roundtrip");
    let import_db = TempDir::new("roundtrip-import");

    let report = import_world_pack(
        exported.pack.path(),
        import_db.path().join("world.db"),
        ImportOptions::default(),
    )
    .expect("import generated world");
    assert_eq!(report.autofilled_players, 0);
    assert_eq!(report.nations, exported.world.nations.len());
    assert_eq!(report.leagues, exported.world.leagues.len());
    assert_eq!(report.clubs, exported.world.clubs.len());
    assert_eq!(report.players, exported.world.players.len());

    let database = db::Database::open(import_db.path().join("world.db")).expect("open import db");
    let imported = database
        .load_world(report.world_id)
        .expect("load imported world");

    assert_eq!(imported.name, exported.world.name);
    assert_eq!(imported.seed, exported.world.seed);
    assert_eq!(imported.season_start_year, exported.world.season_start_year);
    assert_eq!(imported.nations, exported.world.nations);
    assert_eq!(imported.leagues, exported.world.leagues);
    assert_eq!(imported.clubs, exported.world.clubs);
    assert_eq!(imported.players, exported.world.players);
    assert_eq!(imported.fixtures, exported.world.fixtures);
    imported.verify_schedules().expect("complete fixture list");

    let re_exported = TempDir::new("roundtrip-reexport");
    export_world_pack(import_db.path().join("world.db"), re_exported.path())
        .expect("re-export imported world");
    for file in PackFile::ALL {
        let first = fs::read_to_string(exported.pack.path().join(file.file_name()))
            .expect("read first export");
        let second = fs::read_to_string(re_exported.path().join(file.file_name()))
            .expect("read second export");
        assert_eq!(first, second, "{file} changed after import/re-export");
    }
}

#[test]
fn edited_club_and_player_values_survive_import_and_simulate() {
    let exported = exported_pack("edited");
    let pack_dir = exported.pack.path();

    let mut clubs: Vec<PackClub> = read_json(pack_dir, PackFile::Clubs);
    let edited_club_slug = clubs[0].id.clone();
    let edited_club_name = "Renamed Athletic".to_string();
    clubs[0].name = edited_club_name.clone();
    write_json(pack_dir, PackFile::Clubs, &clubs);

    let mut players: Vec<PackPlayer> = read_json(pack_dir, PackFile::Players);
    let edited_player = players
        .iter_mut()
        .find(|player| {
            player.club_id.as_deref() == Some(edited_club_slug.as_str())
                && player.position == "striker"
        })
        .expect("edited club has a striker");
    let original_finishing = edited_player.attributes.finishing;
    edited_player.attributes.finishing = (original_finishing + 5).min(20);
    let edited_player_id = edited_player.id.clone();
    let expected_finishing = edited_player.attributes.finishing;
    write_json(pack_dir, PackFile::Players, &players);

    let import_db = TempDir::new("edited-import");
    let report = import_world_pack(
        pack_dir,
        import_db.path().join("world.db"),
        ImportOptions::default(),
    )
    .expect("import edited pack");
    let database = db::Database::open(import_db.path().join("world.db")).expect("open import db");
    let world = database.load_world(report.world_id).expect("load world");

    let club = world
        .clubs
        .iter()
        .find(|club| club.name == edited_club_name)
        .expect("renamed club persisted");
    let player_index = players
        .iter()
        .position(|player| player.id == edited_player_id)
        .expect("edited player index");
    let player = &world.players[player_index];
    assert_eq!(player.club_id, Some(club.id));
    assert_eq!(i64::from(player.attributes.finishing), expected_finishing);

    let fixture = world
        .fixtures
        .iter()
        .find(|fixture| fixture.league_id == club.league_id)
        .expect("club has a fixture");
    let home = MatchTeam::from_world(&world, fixture.home_club_id, Tactics::default())
        .expect("home team sheet");
    let away = MatchTeam::from_world(&world, fixture.away_club_id, Tactics::default())
        .expect("away team sheet");
    let match_report =
        simulate_match(MatchConfig::new(42, home, away)).expect("edited world simulates");
    assert!(match_report.finished);
    assert_eq!(match_report.minute, 90);
}

#[test]
fn autofill_adds_deterministic_youth_when_allowed() {
    let exported = exported_pack("autofill");
    let pack_dir = exported.pack.path();

    let clubs: Vec<PackClub> = read_json(pack_dir, PackFile::Clubs);
    let stripped_club = clubs[0].id.clone();
    let mut players: Vec<PackPlayer> = read_json(pack_dir, PackFile::Players);
    players.retain(|player| player.club_id.as_deref() != Some(stripped_club.as_str()));
    write_json(pack_dir, PackFile::Players, &players);

    let pack = read_world_pack(pack_dir).expect("pack parses");
    let strict = validate_world_pack(&pack, &ImportOptions::default())
        .expect_err("empty squad must fail without autofill");
    assert!(!issues_for(&strict, PackFile::Players, "minimum squad size").is_empty());
    assert!(!issues_for(&strict, PackFile::Players, "no goalkeeper").is_empty());

    let first_db = TempDir::new("autofill-first");
    let second_db = TempDir::new("autofill-second");
    let options = ImportOptions {
        allow_autofill: true,
    };
    let first = import_world_pack(pack_dir, first_db.path().join("world.db"), options)
        .expect("autofilled import");
    let second = import_world_pack(pack_dir, second_db.path().join("world.db"), options)
        .expect("second autofilled import");
    assert!(first.autofilled_players >= 16);
    assert_eq!(first.autofilled_players, second.autofilled_players);

    let first_world = db::Database::open(first_db.path().join("world.db"))
        .expect("open first db")
        .load_world(first.world_id)
        .expect("load first world");
    let second_world = db::Database::open(second_db.path().join("world.db"))
        .expect("open second db")
        .load_world(second.world_id)
        .expect("load second world");
    assert_eq!(first_world.players, second_world.players);

    let club_id = first_world
        .clubs
        .iter()
        .find(|club| {
            // The first club keeps its name; find the one whose squad was cleared.
            club.name == clubs[0].name
        })
        .expect("stripped club")
        .id;
    let squad: Vec<&sim_core::Player> = first_world.players_of_club(club_id).collect();
    assert!(squad.len() >= 16);
    assert!(squad
        .iter()
        .any(|player| player.position == Position::Goalkeeper));
    assert!(
        squad
            .iter()
            .filter(|player| player.archetype.code() == "academy_graduate")
            .count()
            >= 16
    );
    assert!(squad.iter().any(|player| player.name.contains(' ')));
}

#[test]
fn export_falls_back_to_the_latest_career_save() {
    let save_db = TempDir::new("career-save");
    let pack = TempDir::new("career-pack");
    let game = Game::new(NewGameConfig::default()).expect("new game");
    let mut database = db::Database::open(save_db.path().join("save.db")).expect("open save db");
    database.save_game("Career", &game).expect("save career");

    let report =
        export_world_pack(save_db.path().join("save.db"), pack.path()).expect("export career save");
    assert_eq!(report.world_name, game.world.name);
    assert_eq!(report.players, game.world.players.len());
    for file in PackFile::ALL {
        assert!(
            pack.path().join(file.file_name()).exists(),
            "{file} missing"
        );
    }

    let import_db = TempDir::new("career-import");
    let imported = import_world_pack(
        pack.path(),
        import_db.path().join("world.db"),
        ImportOptions::default(),
    )
    .expect("import career export");
    let database = db::Database::open(import_db.path().join("world.db")).expect("open import db");
    let world = database.load_world(imported.world_id).expect("load world");
    assert_eq!(world.nations, game.world.nations);
    assert_eq!(world.leagues, game.world.leagues);
    assert_eq!(world.clubs, game.world.clubs);
    assert_eq!(world.players, game.world.players);
}

#[test]
fn unsupported_schema_and_duplicate_player_ids_are_reported_together() {
    let exported = exported_pack("schema");
    let pack_dir = exported.pack.path();

    let mut manifest: PackManifest = read_json(pack_dir, PackFile::Manifest);
    manifest.schema_version = 99;
    write_json(pack_dir, PackFile::Manifest, &manifest);

    let mut players: Vec<PackPlayer> = read_json(pack_dir, PackFile::Players);
    players[1].id = players[0].id.clone();
    write_json(pack_dir, PackFile::Players, &players);

    let pack: WorldPackFiles = read_world_pack(pack_dir).expect("pack parses");
    let error = validate_world_pack(&pack, &ImportOptions::default())
        .expect_err("schema and duplicate ids must fail");
    assert!(!issues_for(&error, PackFile::Manifest, "unsupported schema_version").is_empty());
    assert!(!issues_for(&error, PackFile::Players, "duplicate id").is_empty());
}

#[test]
fn a_minimal_hand_written_pack_imports_with_defaults_and_simulates() {
    let pack_dir = TempDir::new("minimal");
    let import_db = TempDir::new("minimal-import");

    let manifest = PackManifest {
        schema_version: 1,
        pack_id: "tiny-league".to_string(),
        name: "Tiny League".to_string(),
        author: "Test Author".to_string(),
        start_date: "2030-08-10".to_string(),
        currency: "EUR".to_string(),
        description: "Two clubs, no optional player fields.".to_string(),
        seed: 7,
        season_start_year: None,
    };
    write_json(pack_dir.path(), PackFile::Manifest, &manifest);

    let nations = vec![PackNation {
        id: "tiny".to_string(),
        name: "Tinyland".to_string(),
        code: "TNY".to_string(),
        reputation: 8,
        regen_quality: None,
    }];
    write_json(pack_dir.path(), PackFile::Nations, &nations);

    let leagues = vec![PackLeague {
        id: "tiny-league".to_string(),
        nation_id: "tiny".to_string(),
        name: "Tiny League".to_string(),
        tier: 1,
        reputation: 8,
        promotion_spots: 0,
        relegation_spots: 0,
        promotion_league_id: None,
        relegation_league_id: None,
    }];
    write_json(pack_dir.path(), PackFile::Leagues, &leagues);

    let clubs = vec![
        minimal_club("tiny-athletic", "Tiny Athletic", "TIN", 10),
        minimal_club("tiny-rangers", "Tiny Rangers", "RAN", 9),
    ];
    write_json(pack_dir.path(), PackFile::Clubs, &clubs);

    let mut players = Vec::new();
    for club in &clubs {
        for index in 0..16 {
            let position = match index {
                0 => "goalkeeper",
                1..=5 => "centre_back",
                6..=10 => "centre_midfielder",
                _ => "striker",
            };
            let mut attributes = minimal_attributes(10);
            if position == "goalkeeper" {
                attributes.goalkeeping = 17;
            }
            if position == "striker" {
                attributes.finishing = 16;
            }
            players.push(PackPlayer {
                id: format!("{}-player-{}", club.id, index + 1),
                club_id: Some(club.id.clone()),
                nation_id: "tiny".to_string(),
                name: format!("{} Player {}", club.name, index + 1),
                age: 22 + (index % 5) as i64,
                position: position.to_string(),
                squad_number: Some((index + 1) as i64),
                attributes,
                hidden: None,
                morale: None,
                form: None,
                fitness: None,
                wage: None,
                contract_expires: None,
                archetype: None,
                squad_tier: None,
                traits: Vec::new(),
            });
        }
        assert!(
            players
                .iter()
                .filter(|player| player.club_id.as_ref() == Some(&club.id))
                .count()
                == 16
        );
    }
    write_json(pack_dir.path(), PackFile::Players, &players);

    let report = import_world_pack(
        pack_dir.path(),
        import_db.path().join("world.db"),
        ImportOptions::default(),
    )
    .expect("minimal pack imports");
    assert_eq!(report.season_start_year, 2030);
    assert_eq!(report.start_date, "2030-08-10");
    assert!(report.players >= 32, "pack plus seeded academy");
    assert_eq!(report.fixtures, 2);
    assert_eq!(report.free_agents, 0);

    let database = db::Database::open(import_db.path().join("world.db")).expect("open db");
    let world = database.load_world(report.world_id).expect("load world");
    assert!(world.clubs.iter().all(|club| club.identity.is_some()));
    world.verify_schedules().expect("complete tiny schedule");
    assert!(world
        .fixtures
        .iter()
        .all(|fixture| fixture.date.to_iso().starts_with("2030-08-")));
    for player in &world.players {
        if player.squad_tier != sim_core::SquadTier::Senior {
            continue;
        }
        let expected =
            db::default_hidden_attributes(&player.attributes, player.position, player.age);
        assert_eq!(player.hidden, expected);
        assert_eq!(player.morale, 10);
        assert_eq!(player.form, 10);
        assert_eq!(player.fitness, 100);
        assert_eq!(player.archetype.code(), "squad_player");
        assert!(player.wage > 0);
    }
    assert!(world
        .players
        .iter()
        .any(|player| player.squad_tier == sim_core::SquadTier::Academy));

    // Starting a career from a v1 pack leaves the new tactical-meta and
    // federation fields at their neutral defaults.
    let career =
        Game::from_world(world.clone(), "Pack Manager", 1, true).expect("v1 pack starts a career");
    assert!(career.league_meta_history.is_empty());
    assert!(career.league_tactical_shifts.is_empty());
    assert!(career.active_directive.is_none());
    assert!(career.directive_history.is_empty());
    assert_eq!(career.current_directive_kind(), None);
    career.validate().expect("career from v1 pack valid");

    let fixture = &world.fixtures[0];
    let home =
        MatchTeam::from_world(&world, fixture.home_club_id, Tactics::default()).expect("home team");
    let away =
        MatchTeam::from_world(&world, fixture.away_club_id, Tactics::default()).expect("away team");
    let report = simulate_match(MatchConfig::new(1, home, away)).expect("tiny match");
    assert!(report.finished);
}

#[test]
fn legacy_v1_pack_without_visual_fields_imports_with_deterministic_visuals() {
    let exported = exported_pack("legacy-visuals");
    let pack_dir = exported.pack.path();

    let mut clubs: Vec<PackClub> = read_json(pack_dir, PackFile::Clubs);
    for club in &mut clubs {
        club.badge_shape = None;
        club.badge_pattern = None;
        club.badge_motif = None;
        club.home_kit_pattern = None;
        club.away_primary_color = None;
        club.away_secondary_color = None;
        club.away_kit_pattern = None;
        club.badge_established = None;
        club.badge_text = None;
    }
    write_json(pack_dir, PackFile::Clubs, &clubs);

    let import_db = TempDir::new("legacy-visuals-import");
    let report = import_world_pack(
        pack_dir,
        import_db.path().join("world.db"),
        ImportOptions::default(),
    )
    .expect("legacy v1 pack imports");
    let database = db::Database::open(import_db.path().join("world.db")).expect("open import db");
    let world = database.load_world(report.world_id).expect("load world");

    assert_eq!(world.clubs, exported.world.clubs);
    for club in &world.clubs {
        assert_ne!(
            club.visual_identity(),
            sim_core::ClubVisualIdentity::default(),
            "legacy pack must be backfilled, not left as the sentinel"
        );
        assert!(sim_core::contrast_ratio(club.away_primary_color, club.colors.primary) >= 4.5);
    }
}

fn minimal_club(id: &str, name: &str, short: &str, reputation: i64) -> PackClub {
    PackClub {
        id: id.to_string(),
        league_id: "tiny-league".to_string(),
        nation_id: "tiny".to_string(),
        name: name.to_string(),
        short_name: short.to_string(),
        reputation,
        balance: 1_000_000,
        wage_budget: 50_000,
        stadium: db::PackStadium {
            name: format!("{name} Ground"),
            capacity: 12_000,
        },
        colors: db::PackClubColors {
            primary: "#112233".to_string(),
            secondary: "#AABBCC".to_string(),
        },
        badge_shape: None,
        badge_pattern: None,
        badge_motif: None,
        home_kit_pattern: None,
        away_primary_color: None,
        away_secondary_color: None,
        away_kit_pattern: None,
        badge_established: None,
        badge_text: None,
        identity: None,
        captain_id: None,
        vice_captain_id: None,
        charter: None,
    }
}

fn minimal_attributes(value: i64) -> db::PackAttributes {
    db::PackAttributes {
        finishing: value,
        passing: value,
        dribbling: value,
        tackling: value,
        marking: value,
        crossing: value,
        goalkeeping: value,
        decisions: value,
        vision: value,
        composure: value,
        work_rate: value,
        leadership: value,
        pace: value,
        stamina: value,
        strength: value,
    }
}

#[test]
fn legacy_v1_pack_without_traits_and_captains_gets_deterministic_personality() {
    let exported = exported_pack("legacy-personality");
    let pack_dir = exported.pack.path();

    let mut clubs: Vec<PackClub> = read_json(pack_dir, PackFile::Clubs);
    for club in &mut clubs {
        club.captain_id = None;
        club.vice_captain_id = None;
    }
    write_json(pack_dir, PackFile::Clubs, &clubs);

    let mut players: Vec<PackPlayer> = read_json(pack_dir, PackFile::Players);
    for player in &mut players {
        player.traits.clear();
    }
    write_json(pack_dir, PackFile::Players, &players);

    let first_db = TempDir::new("legacy-personality-first");
    let second_db = TempDir::new("legacy-personality-second");
    let first = import_world_pack(
        pack_dir,
        first_db.path().join("world.db"),
        ImportOptions::default(),
    )
    .expect("first legacy pack import");
    let second = import_world_pack(
        pack_dir,
        second_db.path().join("world.db"),
        ImportOptions::default(),
    )
    .expect("second legacy pack import");

    let first_world = db::Database::open(first_db.path().join("world.db"))
        .expect("open first db")
        .load_world(first.world_id)
        .expect("load first world");
    let second_world = db::Database::open(second_db.path().join("world.db"))
        .expect("open second db")
        .load_world(second.world_id)
        .expect("load second world");

    assert_eq!(first_world.players, second_world.players);
    assert_eq!(first_world.clubs, second_world.clubs);
    assert!(
        first_world
            .players
            .iter()
            .any(|player| !player.traits.is_empty()),
        "legacy pack players should receive deterministic traits"
    );
    assert!(first_world.clubs.iter().all(|club| {
        club.captain_id.is_some()
            && club.vice_captain_id.is_some()
            && club.captain_id != club.vice_captain_id
    }));
    first_world.validate().expect("seeded legacy pack is valid");
}

#[test]
fn legacy_v1_pack_world_starts_career_with_default_tactical_and_directive_state() {
    let exported = exported_pack("legacy-tactical");
    let pack_dir = exported.pack.path();

    let mut clubs: Vec<PackClub> = read_json(pack_dir, PackFile::Clubs);
    for club in &mut clubs {
        club.identity = None;
    }
    write_json(pack_dir, PackFile::Clubs, &clubs);

    let pack = read_world_pack(pack_dir).expect("legacy v1 pack parses");
    validate_world_pack(&pack, &ImportOptions::default()).expect("legacy v1 pack validates");

    let import_db = TempDir::new("legacy-tactical-import");
    let report = import_world_pack(
        pack_dir,
        import_db.path().join("world.db"),
        ImportOptions::default(),
    )
    .expect("legacy v1 pack imports");
    let database = db::Database::open(import_db.path().join("world.db")).expect("open import db");
    let world = database.load_world(report.world_id).expect("load world");
    assert!(world.clubs.iter().all(|club| club.identity.is_some()));

    let career = Game::from_world(world, "Pack Manager", 1, true)
        .expect("career starts from legacy v1 pack");
    assert!(career.league_meta_history.is_empty());
    assert!(career.league_tactical_shifts.is_empty());
    assert!(career.active_directive.is_none());
    assert!(career.directive_history.is_empty());
    assert_eq!(career.current_directive_kind(), None);
    for league in &career.world.leagues {
        let counts = career.current_preset_counts(league.id);
        let ceiling = (counts.values().sum::<u32>() * 2 / 5).max(1);
        assert!(counts.values().all(|count| *count <= ceiling));
    }
    career.validate().expect("career from legacy v1 pack valid");
}

#[test]
fn v1_world_pack_without_transfer_mechanics_fields_gets_default_clauses() {
    let exported = exported_pack("legacy-transfer-mechanics");
    let import_db = TempDir::new("legacy-transfer-mechanics-import");
    let report = import_world_pack(
        exported.pack.path(),
        import_db.path().join("world.db"),
        ImportOptions::default(),
    )
    .expect("v1 pack imports");
    let world = db::Database::open(import_db.path().join("world.db"))
        .expect("open imported db")
        .load_world(report.world_id)
        .expect("load imported world");
    assert!(world
        .players
        .iter()
        .all(|player| { player.release_clause.is_none() && player.sell_on_clause.is_none() }));
    world.validate().expect("imported v1 world valid");
}
