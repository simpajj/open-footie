//! Typed IPC views for deterministic club badge and kit identity.

use serde::{Deserialize, Serialize};
use sim_core::{BadgeMotif, BadgePattern, BadgeShape, Club, ClubVisualIdentity, Color, KitPattern};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum BadgeShapeView {
    Heater,
    ModernCrest,
    Roundel,
    Pointed,
    ClassicShield,
}

impl From<BadgeShape> for BadgeShapeView {
    fn from(value: BadgeShape) -> Self {
        match value {
            BadgeShape::Heater => Self::Heater,
            BadgeShape::ModernCrest => Self::ModernCrest,
            BadgeShape::Roundel => Self::Roundel,
            BadgeShape::Pointed => Self::Pointed,
            BadgeShape::ClassicShield => Self::ClassicShield,
        }
    }
}

impl BadgeShapeView {
    pub fn parse(self) -> BadgeShape {
        match self {
            Self::Heater => BadgeShape::Heater,
            Self::ModernCrest => BadgeShape::ModernCrest,
            Self::Roundel => BadgeShape::Roundel,
            Self::Pointed => BadgeShape::Pointed,
            Self::ClassicShield => BadgeShape::ClassicShield,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum BadgePatternView {
    Solid,
    Halves,
    VerticalStripes,
    Sash,
    Quarters,
    Chevron,
}

impl From<BadgePattern> for BadgePatternView {
    fn from(value: BadgePattern) -> Self {
        match value {
            BadgePattern::Solid => Self::Solid,
            BadgePattern::Halves => Self::Halves,
            BadgePattern::VerticalStripes => Self::VerticalStripes,
            BadgePattern::Sash => Self::Sash,
            BadgePattern::Quarters => Self::Quarters,
            BadgePattern::Chevron => Self::Chevron,
        }
    }
}

impl BadgePatternView {
    pub fn parse(self) -> BadgePattern {
        match self {
            Self::Solid => BadgePattern::Solid,
            Self::Halves => BadgePattern::Halves,
            Self::VerticalStripes => BadgePattern::VerticalStripes,
            Self::Sash => BadgePattern::Sash,
            Self::Quarters => BadgePattern::Quarters,
            Self::Chevron => BadgePattern::Chevron,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum BadgeMotifView {
    Monogram,
    Star,
    Crown,
    Ball,
    Laurel,
    Lion,
    Eagle,
    Stag,
    Anchor,
    Oak,
    None,
}

impl From<BadgeMotif> for BadgeMotifView {
    fn from(value: BadgeMotif) -> Self {
        match value {
            BadgeMotif::Monogram => Self::Monogram,
            BadgeMotif::Star => Self::Star,
            BadgeMotif::Crown => Self::Crown,
            BadgeMotif::Ball => Self::Ball,
            BadgeMotif::Laurel => Self::Laurel,
            BadgeMotif::Lion => Self::Lion,
            BadgeMotif::Eagle => Self::Eagle,
            BadgeMotif::Stag => Self::Stag,
            BadgeMotif::Anchor => Self::Anchor,
            BadgeMotif::Oak => Self::Oak,
            BadgeMotif::None => Self::None,
        }
    }
}

impl BadgeMotifView {
    pub fn parse(self) -> BadgeMotif {
        match self {
            Self::Monogram => BadgeMotif::Monogram,
            Self::Star => BadgeMotif::Star,
            Self::Crown => BadgeMotif::Crown,
            Self::Ball => BadgeMotif::Ball,
            Self::Laurel => BadgeMotif::Laurel,
            Self::Lion => BadgeMotif::Lion,
            Self::Eagle => BadgeMotif::Eagle,
            Self::Stag => BadgeMotif::Stag,
            Self::Anchor => BadgeMotif::Anchor,
            Self::Oak => BadgeMotif::Oak,
            Self::None => BadgeMotif::None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum KitPatternView {
    Solid,
    Stripes,
    Hoops,
    Sash,
    Halves,
    ContrastSleeves,
}

impl From<KitPattern> for KitPatternView {
    fn from(value: KitPattern) -> Self {
        match value {
            KitPattern::Solid => Self::Solid,
            KitPattern::Stripes => Self::Stripes,
            KitPattern::Hoops => Self::Hoops,
            KitPattern::Sash => Self::Sash,
            KitPattern::Halves => Self::Halves,
            KitPattern::ContrastSleeves => Self::ContrastSleeves,
        }
    }
}

impl KitPatternView {
    pub fn parse(self) -> KitPattern {
        match self {
            Self::Solid => KitPattern::Solid,
            Self::Stripes => KitPattern::Stripes,
            Self::Hoops => KitPattern::Hoops,
            Self::Sash => KitPattern::Sash,
            Self::Halves => KitPattern::Halves,
            Self::ContrastSleeves => KitPattern::ContrastSleeves,
        }
    }
}

/// Reusable visual identity block for nested inbox entities and lightweight
/// previews. Main club DTOs expose the same values as flat camelCase fields.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ClubVisualView {
    pub primary_color: String,
    pub secondary_color: String,
    pub badge_shape: BadgeShapeView,
    pub badge_pattern: BadgePatternView,
    pub badge_motif: BadgeMotifView,
    pub home_kit_pattern: KitPatternView,
    pub away_primary_color: String,
    pub away_secondary_color: String,
    pub away_kit_pattern: KitPatternView,
    pub badge_established: Option<u16>,
    pub badge_text: Option<String>,
}

impl ClubVisualView {
    pub fn from_parts(primary: Color, secondary: Color, visual: ClubVisualIdentity) -> Self {
        Self {
            primary_color: primary.to_hex(),
            secondary_color: secondary.to_hex(),
            badge_shape: visual.badge_shape.into(),
            badge_pattern: visual.badge_pattern.into(),
            badge_motif: visual.badge_motif.into(),
            home_kit_pattern: visual.home_kit_pattern.into(),
            away_primary_color: visual.away_primary_color.to_hex(),
            away_secondary_color: visual.away_secondary_color.to_hex(),
            away_kit_pattern: visual.away_kit_pattern.into(),
            badge_established: visual.badge_established,
            badge_text: visual.badge_text,
        }
    }
}

impl From<&Club> for ClubVisualView {
    fn from(club: &Club) -> Self {
        Self::from_parts(
            club.colors.primary,
            club.colors.secondary,
            club.visual_identity(),
        )
    }
}
