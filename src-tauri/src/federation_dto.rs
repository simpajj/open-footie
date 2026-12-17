//! Typed IPC views for federation directives and league tactical landscapes.

use serde::{Deserialize, Serialize};
use sim_core::{
    FederationDirective, FederationDirectiveKind, Game, IdentityPreset, TacticalShiftKind,
};
use specta::Type;

use crate::identity_dto::IdentityPresetView;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum FederationDirectiveKindView {
    StrictTacklingDirective,
    PhysicalityAllowed,
    HighTempoOfficiating,
}

impl From<FederationDirectiveKind> for FederationDirectiveKindView {
    fn from(kind: FederationDirectiveKind) -> Self {
        match kind {
            FederationDirectiveKind::StrictTacklingDirective => Self::StrictTacklingDirective,
            FederationDirectiveKind::PhysicalityAllowed => Self::PhysicalityAllowed,
            FederationDirectiveKind::HighTempoOfficiating => Self::HighTempoOfficiating,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FederationDirectiveView {
    pub kind: FederationDirectiveKindView,
    pub kind_label: String,
    pub start_season: u16,
    pub end_season: u16,
    pub season_range: String,
    pub headline: String,
    pub effect_summary: String,
}

impl From<&FederationDirective> for FederationDirectiveView {
    fn from(directive: &FederationDirective) -> Self {
        Self {
            kind: directive.kind.into(),
            kind_label: directive.kind.label().to_string(),
            start_season: directive.start_season,
            end_season: directive.end_season,
            season_range: directive.season_label_range(),
            headline: directive.headline.clone(),
            effect_summary: directive.effect_summary.clone(),
        }
    }
}

pub fn active_directive_view(game: &Game) -> Option<FederationDirectiveView> {
    game.active_directive().map(FederationDirectiveView::from)
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LeaguePresetCountView {
    pub preset: IdentityPresetView,
    pub label: String,
    pub count: u32,
    pub percent: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum TacticalShiftKindView {
    Copycat,
    CounterAdapter,
}

impl From<TacticalShiftKind> for TacticalShiftKindView {
    fn from(kind: TacticalShiftKind) -> Self {
        match kind {
            TacticalShiftKind::Copycat => Self::Copycat,
            TacticalShiftKind::CounterAdapter => Self::CounterAdapter,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LeagueTacticalShiftView {
    pub season: u16,
    pub club_id: u32,
    pub club_name: String,
    pub from_preset: IdentityPresetView,
    pub from_label: String,
    pub to_preset: IdentityPresetView,
    pub to_label: String,
    pub dominant_label: String,
    pub kind: TacticalShiftKindView,
    pub kind_label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LeagueTacticalLandscapeView {
    pub league_id: u32,
    pub league_name: String,
    pub season_label: String,
    pub total_clubs: u32,
    pub presets: Vec<LeaguePresetCountView>,
    pub recent_shifts: Vec<LeagueTacticalShiftView>,
}

pub fn league_tactical_landscape_view(
    game: &Game,
    league_id: u32,
) -> Result<LeagueTacticalLandscapeView, String> {
    let league = game
        .world
        .league(league_id)
        .ok_or_else(|| format!("league {league_id} is not loaded"))?;
    let counts = game.current_preset_counts(league_id);
    let total_clubs: u32 = counts.values().sum();
    let mut presets: Vec<LeaguePresetCountView> = counts
        .into_iter()
        .map(|(preset, count)| LeaguePresetCountView {
            preset: preset.into(),
            label: preset.label().to_string(),
            count,
            percent: if total_clubs == 0 {
                0.0
            } else {
                100.0 * f64::from(count) / f64::from(total_clubs)
            },
        })
        .collect();
    presets.sort_by(|first, second| {
        second
            .count
            .cmp(&first.count)
            .then_with(|| first.label.cmp(&second.label))
    });

    let mut recent_shifts: Vec<LeagueTacticalShiftView> = game
        .league_tactical_shifts
        .iter()
        .filter(|shift| shift.league_id == league_id && shift.season == game.season_start_year)
        .map(|shift| LeagueTacticalShiftView {
            season: shift.season,
            club_id: shift.club_id,
            club_name: game.world.club(shift.club_id).map_or_else(
                || format!("Club {}", shift.club_id),
                |club| club.name.clone(),
            ),
            from_preset: shift.from_preset.into(),
            from_label: shift.from_preset.label().to_string(),
            to_preset: shift.to_preset.into(),
            to_label: shift.to_preset.label().to_string(),
            dominant_label: shift.dominant_preset.label().to_string(),
            kind: shift.kind.into(),
            kind_label: shift.kind.label().to_string(),
        })
        .collect();
    recent_shifts.sort_by(|first, second| {
        first
            .club_name
            .cmp(&second.club_name)
            .then_with(|| first.club_id.cmp(&second.club_id))
    });

    Ok(LeagueTacticalLandscapeView {
        league_id,
        league_name: league.name.clone(),
        season_label: game.season_label(),
        total_clubs,
        presets,
        recent_shifts,
    })
}

/// Keep the preset helper used by tests and other DTOs in one place.
pub fn preset_label(preset: IdentityPreset) -> String {
    preset.label().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{FederationDirectiveKind, NewGameConfig};

    #[test]
    fn landscape_view_lists_every_preset_and_current_shifts() {
        let game = Game::new(NewGameConfig::default()).expect("game");
        let league_id = game.user_league_id();
        let view = league_tactical_landscape_view(&game, league_id).expect("landscape");
        assert_eq!(view.total_clubs, 20);
        assert_eq!(view.presets.len(), 7);
        let total: u32 = view.presets.iter().map(|row| row.count).sum();
        assert_eq!(total, 20);
        assert!(view.recent_shifts.is_empty());
    }

    #[test]
    fn directive_view_exposes_active_era_summary() {
        let mut game = Game::new(NewGameConfig::default()).expect("game");
        let directive = FederationDirective::new(
            FederationDirectiveKind::StrictTacklingDirective,
            game.season_start_year,
        );
        game.active_directive = Some(directive.clone());
        let view = active_directive_view(&game).expect("active directive");
        assert_eq!(view.kind_label, directive.kind.label());
        assert_eq!(view.effect_summary, directive.effect_summary);
        assert!(view.season_range.contains("2025/26"));
    }
}
