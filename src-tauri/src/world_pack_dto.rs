//! Typed IPC wrapper for world-pack import and export.
//!
//! `db` owns the file format. These mirrors only make the results pleasant for
//! the React side and keep Specta out of the persistence crate.

use db::{ExportReport, ImportReport};
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExportWorldPackRequest {
    /// SQLite save database to read. A world or the latest career save is used.
    pub db_path: String,
    /// Directory that receives the five JSON files.
    pub out_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ImportWorldPackRequest {
    /// Directory containing manifest.json plus the four entity files.
    pub pack_dir: String,
    /// Fresh SQLite file to create. Any existing database is replaced.
    pub db_path: String,
    /// Generate deterministic youth players for short squads instead of failing.
    #[serde(default)]
    pub allow_autofill: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WorldPackExportView {
    pub out_dir: String,
    pub pack_id: String,
    pub world_name: String,
    pub nations: u32,
    pub leagues: u32,
    pub clubs: u32,
    pub players: u32,
}

impl From<ExportReport> for WorldPackExportView {
    fn from(report: ExportReport) -> Self {
        Self {
            out_dir: report.out_dir.display().to_string(),
            pack_id: report.pack_id,
            world_name: report.world_name,
            nations: count(report.nations),
            leagues: count(report.leagues),
            clubs: count(report.clubs),
            players: count(report.players),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WorldPackImportView {
    pub db_path: String,
    pub schema_version: i32,
    pub pack_id: String,
    pub world_name: String,
    pub seed: u64,
    pub season_start_year: u16,
    pub start_date: String,
    pub nations: u32,
    pub leagues: u32,
    pub clubs: u32,
    pub players: u32,
    pub free_agents: u32,
    pub autofilled_players: u32,
    pub fixtures: u32,
    pub world_id: i64,
}

impl From<ImportReport> for WorldPackImportView {
    fn from(report: ImportReport) -> Self {
        Self {
            db_path: report.db_path.display().to_string(),
            schema_version: i32::try_from(report.schema_version).unwrap_or(1),
            pack_id: report.pack_id,
            world_name: report.world_name,
            seed: report.seed,
            season_start_year: report.season_start_year,
            start_date: report.start_date,
            nations: count(report.nations),
            leagues: count(report.leagues),
            clubs: count(report.clubs),
            players: count(report.players),
            free_agents: count(report.free_agents),
            autofilled_players: count(report.autofilled_players),
            fixtures: count(report.fixtures),
            world_id: report.world_id,
        }
    }
}

fn count(value: usize) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// Directory containing a five-file pack plus the autofill switch. The command
/// always returns a preview, even when validation fails, so every structured
/// issue can be shown at once.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct InspectWorldPackRequest {
    pub pack_dir: String,
    #[serde(default)]
    pub allow_autofill: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WorldPackIssueView {
    /// `manifest.json`, `nations.json`, and so on.
    pub file: String,
    pub entity_id: Option<String>,
    pub field: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WorldPackPreviewView {
    pub valid: bool,
    pub pack_id: Option<String>,
    pub world_name: Option<String>,
    pub season_start_year: Option<u16>,
    pub nations: u32,
    pub leagues: u32,
    pub clubs: u32,
    pub players: u32,
    pub club_options: Vec<crate::game_dto::ClubOptionView>,
    pub issues: Vec<WorldPackIssueView>,
}

/// Start a career directly from a validated pack. The pack is imported into an
/// isolated scratch database first, then its world becomes the live career.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NewGameFromWorldPackRequest {
    pub pack_dir: String,
    pub manager_name: String,
    #[serde(default)]
    pub manager_nationality: String,
    /// Club id from the preview list, which is the pack file-array position.
    pub club_id: u32,
    #[serde(default)]
    pub allow_autofill: bool,
    #[serde(default = "default_editor_enabled")]
    pub editor_enabled: bool,
}

fn default_editor_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ExportCurrentWorldPackRequest {
    /// Directory that receives the five JSON files.
    pub out_dir: String,
}
