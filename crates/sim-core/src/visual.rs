//! Deterministic club visual identity: badge shapes, badge patterns, motifs,
//! and home/away kit styling.
//!
//! The generator and world-pack importer never consume match RNG for visuals.
//! Every value is derived from the club's numeric id and two home colours, so
//! two identical worlds always render identical badges and kits and a legacy
//! save or v1 world pack backfills to the same identity it would have been
//! generated with.

use serde::{Deserialize, Serialize};

use crate::rng::SplitMix64;
use crate::world::{Club, ClubColors, ClubId, Color, World};

/// Outline of a club badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BadgeShape {
    Heater,
    ModernCrest,
    Roundel,
    Pointed,
    ClassicShield,
}

impl BadgeShape {
    pub const ALL: [Self; 5] = [
        Self::Heater,
        Self::ModernCrest,
        Self::Roundel,
        Self::Pointed,
        Self::ClassicShield,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Heater => "heater",
            Self::ModernCrest => "modern_crest",
            Self::Roundel => "roundel",
            Self::Pointed => "pointed",
            Self::ClassicShield => "classic_shield",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "heater" => Some(Self::Heater),
            "modern_crest" => Some(Self::ModernCrest),
            "roundel" => Some(Self::Roundel),
            "pointed" => Some(Self::Pointed),
            "classic_shield" => Some(Self::ClassicShield),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Heater => "Heater",
            Self::ModernCrest => "Modern Crest",
            Self::Roundel => "Roundel",
            Self::Pointed => "Pointed",
            Self::ClassicShield => "Classic Shield",
        }
    }
}

impl Default for BadgeShape {
    fn default() -> Self {
        Self::Heater
    }
}

/// Fill style inside a club badge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BadgePattern {
    Solid,
    Halves,
    VerticalStripes,
    Sash,
    Quarters,
    Chevron,
}

impl BadgePattern {
    pub const ALL: [Self; 6] = [
        Self::Solid,
        Self::Halves,
        Self::VerticalStripes,
        Self::Sash,
        Self::Quarters,
        Self::Chevron,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Halves => "halves",
            Self::VerticalStripes => "vertical_stripes",
            Self::Sash => "sash",
            Self::Quarters => "quarters",
            Self::Chevron => "chevron",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "solid" => Some(Self::Solid),
            "halves" => Some(Self::Halves),
            "vertical_stripes" => Some(Self::VerticalStripes),
            "sash" => Some(Self::Sash),
            "quarters" => Some(Self::Quarters),
            "chevron" => Some(Self::Chevron),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::Halves => "Halves",
            Self::VerticalStripes => "Vertical Stripes",
            Self::Sash => "Sash",
            Self::Quarters => "Quarters",
            Self::Chevron => "Chevron",
        }
    }
}

impl Default for BadgePattern {
    fn default() -> Self {
        Self::Solid
    }
}

/// Centre emblem drawn over a badge pattern.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BadgeMotif {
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

impl BadgeMotif {
    pub const ALL: [Self; 11] = [
        Self::Monogram,
        Self::Star,
        Self::Crown,
        Self::Ball,
        Self::Laurel,
        Self::Lion,
        Self::Eagle,
        Self::Stag,
        Self::Anchor,
        Self::Oak,
        Self::None,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Monogram => "monogram",
            Self::Star => "star",
            Self::Crown => "crown",
            Self::Ball => "ball",
            Self::Laurel => "laurel",
            Self::Lion => "lion",
            Self::Eagle => "eagle",
            Self::Stag => "stag",
            Self::Anchor => "anchor",
            Self::Oak => "oak",
            Self::None => "none",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "monogram" => Some(Self::Monogram),
            "star" => Some(Self::Star),
            "crown" => Some(Self::Crown),
            "ball" => Some(Self::Ball),
            "laurel" => Some(Self::Laurel),
            "lion" => Some(Self::Lion),
            "eagle" => Some(Self::Eagle),
            "stag" => Some(Self::Stag),
            "anchor" => Some(Self::Anchor),
            "oak" => Some(Self::Oak),
            "none" => Some(Self::None),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Monogram => "Monogram",
            Self::Star => "Star",
            Self::Crown => "Crown",
            Self::Ball => "Ball",
            Self::Laurel => "Laurel",
            Self::Lion => "Lion",
            Self::Eagle => "Eagle",
            Self::Stag => "Stag",
            Self::Anchor => "Anchor",
            Self::Oak => "Oak",
            Self::None => "None",
        }
    }
}

impl Default for BadgeMotif {
    fn default() -> Self {
        Self::Monogram
    }
}

/// Pattern printed on a football shirt.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KitPattern {
    Solid,
    Stripes,
    Hoops,
    Sash,
    Halves,
    ContrastSleeves,
}

impl KitPattern {
    pub const ALL: [Self; 6] = [
        Self::Solid,
        Self::Stripes,
        Self::Hoops,
        Self::Sash,
        Self::Halves,
        Self::ContrastSleeves,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::Solid => "solid",
            Self::Stripes => "stripes",
            Self::Hoops => "hoops",
            Self::Sash => "sash",
            Self::Halves => "halves",
            Self::ContrastSleeves => "contrast_sleeves",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "solid" => Some(Self::Solid),
            "stripes" => Some(Self::Stripes),
            "hoops" => Some(Self::Hoops),
            "sash" => Some(Self::Sash),
            "halves" => Some(Self::Halves),
            "contrast_sleeves" => Some(Self::ContrastSleeves),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::Stripes => "Stripes",
            Self::Hoops => "Hoops",
            Self::Sash => "Sash",
            Self::Halves => "Halves",
            Self::ContrastSleeves => "Contrast Sleeves",
        }
    }
}

impl Default for KitPattern {
    fn default() -> Self {
        Self::Solid
    }
}

/// The compact visual identity block copied from or seeded onto a club.
///
/// `Default` is deliberately the legacy sentinel: black/black away colours and
/// the first enum variants. A deserialised legacy save or old v1 pack has this
/// exact shape until `ensure_world_visual_identities` replaces it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClubVisualIdentity {
    pub badge_shape: BadgeShape,
    pub badge_pattern: BadgePattern,
    pub badge_motif: BadgeMotif,
    pub home_kit_pattern: KitPattern,
    pub away_primary_color: Color,
    pub away_secondary_color: Color,
    pub away_kit_pattern: KitPattern,
    /// Established year printed on the badge, e.g. `EST. 1898`.
    #[serde(default)]
    pub badge_established: Option<u16>,
    /// Optional short inscription on the badge, e.g. `UNITED` or `F.C.`.
    #[serde(default)]
    pub badge_text: Option<String>,
}

impl Default for ClubVisualIdentity {
    fn default() -> Self {
        Self {
            badge_shape: BadgeShape::default(),
            badge_pattern: BadgePattern::default(),
            badge_motif: BadgeMotif::default(),
            home_kit_pattern: KitPattern::default(),
            away_primary_color: Color::rgb(0, 0, 0),
            away_secondary_color: Color::rgb(0, 0, 0),
            away_kit_pattern: KitPattern::default(),
            badge_established: None,
            badge_text: None,
        }
    }
}

impl ClubVisualIdentity {
    /// True when the original seven visual fields still carry the legacy
    /// sentinel. Badge extras are checked separately so existing saves from
    /// before the extras existed can backfill without losing their old badge.
    pub fn is_legacy_sentinel(&self) -> bool {
        self.badge_shape == BadgeShape::default()
            && self.badge_pattern == BadgePattern::default()
            && self.badge_motif == BadgeMotif::default()
            && self.home_kit_pattern == KitPattern::default()
            && self.away_primary_color == Color::rgb(0, 0, 0)
            && self.away_secondary_color == Color::rgb(0, 0, 0)
            && self.away_kit_pattern == KitPattern::default()
    }
}

impl Club {
    pub fn visual_identity(&self) -> ClubVisualIdentity {
        ClubVisualIdentity {
            badge_shape: self.badge_shape,
            badge_pattern: self.badge_pattern,
            badge_motif: self.badge_motif,
            home_kit_pattern: self.home_kit_pattern,
            away_primary_color: self.away_primary_color,
            away_secondary_color: self.away_secondary_color,
            away_kit_pattern: self.away_kit_pattern,
            badge_established: self.badge_established,
            badge_text: self.badge_text.clone(),
        }
    }

    pub fn set_visual_identity(&mut self, visual: ClubVisualIdentity) {
        self.badge_shape = visual.badge_shape;
        self.badge_pattern = visual.badge_pattern;
        self.badge_motif = visual.badge_motif;
        self.home_kit_pattern = visual.home_kit_pattern;
        self.away_primary_color = visual.away_primary_color;
        self.away_secondary_color = visual.away_secondary_color;
        self.away_kit_pattern = visual.away_kit_pattern;
        self.badge_established = visual.badge_established;
        self.badge_text = visual.badge_text;
    }

    /// Seed the full identity if this club still carries the legacy sentinel,
    /// or backfill badge year/text for saves created before those fields existed.
    pub fn seed_visual_identity_if_needed(&mut self) {
        let derived = derive_club_visual_identity_with_name(self.id, self.colors, &self.name);
        if self.visual_identity().is_legacy_sentinel() {
            self.set_visual_identity(derived);
        } else {
            if self.badge_established.is_none() {
                self.badge_established = derived.badge_established;
            }
            let needs_text = match self.badge_text.as_deref() {
                None => true,
                Some(text) => {
                    is_legacy_auto_badge_text(text)
                        && !badge_text_references_club_name(&self.name, text)
                }
            };
            if needs_text {
                self.badge_text = derived.badge_text;
            }
        }
    }
}

/// Fill every club in a world that still carries the legacy visual sentinel.
pub fn ensure_world_visual_identities(world: &mut World) {
    for club in &mut world.clubs {
        club.seed_visual_identity_if_needed();
    }
}

/// WCAG relative luminance of an sRGB colour.
pub fn relative_luminance(color: Color) -> f64 {
    fn channel(value: u8) -> f64 {
        let s = f64::from(value) / 255.0;
        if s <= 0.04045 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * channel(color.r) + 0.7152 * channel(color.g) + 0.0722 * channel(color.b)
}

/// WCAG contrast ratio, always in `1.0..=21.0`.
pub fn contrast_ratio(first: Color, second: Color) -> f64 {
    let first_luminance = relative_luminance(first);
    let second_luminance = relative_luminance(second);
    let lighter = first_luminance.max(second_luminance);
    let darker = first_luminance.min(second_luminance);
    (lighter + 0.05) / (darker + 0.05)
}

/// Deterministically derive a complete visual identity from a club's numeric
/// id and home colours.
pub fn derive_club_visual_identity(club_id: ClubId, colors: ClubColors) -> ClubVisualIdentity {
    let seed = visual_seed(club_id, colors);
    let mut rng = SplitMix64::new(seed);

    let badge_shape = BadgeShape::ALL[rng.range_usize(0, BadgeShape::ALL.len() - 1)];
    let badge_pattern = BadgePattern::ALL[rng.range_usize(0, BadgePattern::ALL.len() - 1)];
    let badge_motif = BadgeMotif::ALL[rng.range_usize(0, BadgeMotif::ALL.len() - 1)];
    let home_kit_pattern = KitPattern::ALL[rng.range_usize(0, KitPattern::ALL.len() - 1)];
    let away_primary_color = pick_contrasting_color(
        colors.primary,
        Some(colors.secondary),
        &[colors.primary, colors.secondary],
        &mut rng,
    );
    let away_secondary_color =
        pick_contrasting_color(away_primary_color, None, &[away_primary_color], &mut rng);
    let away_kit_pattern = KitPattern::ALL[rng.range_usize(0, KitPattern::ALL.len() - 1)];
    let badge_established = Some(1875 + rng.range_u16(0, 104));
    // The no-name helper has no club name to reference; keep its text None.
    let badge_text = None;

    ClubVisualIdentity {
        badge_shape,
        badge_pattern,
        badge_motif,
        home_kit_pattern,
        away_primary_color,
        away_secondary_color,
        away_kit_pattern,
        badge_established,
        badge_text,
    }
}

/// Deterministically derive a club's visual identity, including badge text
/// that references the actual club name.
pub fn derive_club_visual_identity_with_name(
    club_id: ClubId,
    colors: ClubColors,
    name: &str,
) -> ClubVisualIdentity {
    let mut visual = derive_club_visual_identity(club_id, colors);
    visual.badge_text = badge_text_for_name(name);
    visual
}

fn cleaned_name_words(name: &str) -> Vec<String> {
    name.split_whitespace()
        .map(|word| {
            word.chars()
                .filter(|character| character.is_alphanumeric())
                .collect::<String>()
                .to_uppercase()
        })
        .filter(|word| !word.is_empty())
        .collect()
}

fn is_generic_club_word(word: &str) -> bool {
    matches!(
        word,
        "FC" | "CF"
            | "IF"
            | "BK"
            | "FF"
            | "SK"
            | "IK"
            | "BOIS"
            | "AFC"
            | "CD"
            | "UD"
            | "RC"
            | "IFK"
            | "GIF"
            | "UNITED"
            | "CITY"
            | "TOWN"
            | "ROVERS"
            | "WANDERERS"
            | "COUNTY"
            | "ATHLETIC"
            | "ALBION"
            | "REAL"
            | "ATLETICO"
            | "ATLÉTICO"
            | "SPORTING"
            | "DEPORTIVO"
            | "CLUB"
    )
}

fn truncate_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect::<String>()
}

/// Pick a short inscription that always comes from the club's actual name.
fn badge_text_for_name(name: &str) -> Option<String> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let full = trimmed.to_uppercase();
    if full.chars().count() <= 12 {
        return Some(full);
    }
    let words = cleaned_name_words(trimmed);
    let mut best: Option<&String> = None;
    for word in &words {
        if is_generic_club_word(word) {
            continue;
        }
        if best.map_or(true, |current| {
            word.chars().count() > current.chars().count()
        }) {
            best = Some(word);
        }
    }
    if let Some(word) = best {
        return Some(truncate_chars(word, 14));
    }
    words
        .first()
        .map(|word| truncate_chars(word, 14))
        .or_else(|| Some(truncate_chars(&full, 14)))
}

fn normalized_text(text: &str) -> String {
    text.chars()
        .filter(|character| character.is_alphanumeric() || character.is_whitespace())
        .collect::<String>()
        .to_uppercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn is_legacy_auto_badge_text(text: &str) -> bool {
    matches!(
        text.trim().to_uppercase().as_str(),
        "F.C."
            | "UNITED"
            | "CITY"
            | "TOWN"
            | "ROVERS"
            | "WANDERERS"
            | "COUNTY"
            | "ATHLETIC"
            | "ALBION"
            | "SPORTING"
            | "A.F.C."
            | "REAL"
    )
}

fn badge_text_references_club_name(name: &str, text: &str) -> bool {
    let name_norm = normalized_text(name);
    let text_norm = normalized_text(text);
    if name_norm.is_empty() || text_norm.is_empty() {
        return false;
    }
    name_norm.contains(&text_norm)
        || text_norm
            .split_whitespace()
            .any(|word| word.chars().count() >= 3 && name_norm.contains(word))
}

fn visual_seed(club_id: ClubId, colors: ClubColors) -> u64 {
    // FNV-1a keeps this independent from the world seed and from player RNG.
    let mut hash = 0xCBF2_9CE4_8422_2325u64;
    for byte in club_id.to_le_bytes().into_iter().chain([
        colors.primary.r,
        colors.primary.g,
        colors.primary.b,
        colors.secondary.r,
        colors.secondary.g,
        colors.secondary.b,
    ]) {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
    hash
}

const AWAY_PALETTE: [Color; 20] = [
    Color::rgb(255, 255, 255),
    Color::rgb(248, 250, 252),
    Color::rgb(0, 0, 0),
    Color::rgb(15, 23, 42),
    Color::rgb(71, 85, 105),
    Color::rgb(148, 163, 184),
    Color::rgb(220, 38, 38),
    Color::rgb(239, 68, 68),
    Color::rgb(234, 88, 12),
    Color::rgb(245, 158, 11),
    Color::rgb(253, 224, 71),
    Color::rgb(22, 163, 74),
    Color::rgb(34, 197, 94),
    Color::rgb(13, 148, 136),
    Color::rgb(6, 182, 212),
    Color::rgb(37, 99, 235),
    Color::rgb(79, 70, 229),
    Color::rgb(124, 58, 237),
    Color::rgb(162, 28, 175),
    Color::rgb(219, 39, 119),
];

fn pick_contrasting_color(
    required: Color,
    additional: Option<Color>,
    avoid: &[Color],
    rng: &mut SplitMix64,
) -> Color {
    let score = |candidate: Color| {
        let primary = contrast_ratio(candidate, required);
        match additional {
            Some(second) => primary.min(contrast_ratio(candidate, second)),
            None => primary,
        }
    };

    let mut candidates: Vec<Color> = AWAY_PALETTE
        .iter()
        .copied()
        .filter(|candidate| {
            !avoid.contains(candidate) && contrast_ratio(*candidate, required) >= 4.5
        })
        .collect();
    if candidates.is_empty() {
        // Black and white guarantee at least 4.58:1 against any colour.
        candidates = [Color::rgb(0, 0, 0), Color::rgb(255, 255, 255)]
            .into_iter()
            .filter(|candidate| !avoid.contains(candidate))
            .collect();
    }
    if candidates.is_empty() {
        candidates.push(if relative_luminance(required) > 0.4 {
            Color::rgb(0, 0, 0)
        } else {
            Color::rgb(255, 255, 255)
        });
    }

    candidates.sort_by(|first, second| {
        score(*second)
            .total_cmp(&score(*first))
            .then_with(|| color_key(*first).cmp(&color_key(*second)))
    });
    let pool_len = candidates.len().min(4);
    candidates[rng.range_usize(0, pool_len - 1)]
}

fn color_key(color: Color) -> (u8, u8, u8) {
    (color.r, color.g, color.b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn colors() -> ClubColors {
        ClubColors {
            primary: Color::rgb(30, 64, 175),
            secondary: Color::rgb(255, 220, 0),
        }
    }

    #[test]
    fn badge_motif_codes_round_trip() {
        for motif in BadgeMotif::ALL {
            assert_eq!(BadgeMotif::from_code(motif.code()), Some(motif));
        }
        assert!(BadgeMotif::ALL.len() > 6);
    }

    #[test]
    fn derivation_is_deterministic_from_id_and_colors() {
        let first = derive_club_visual_identity(17, colors());
        let second = derive_club_visual_identity(17, colors());
        assert_eq!(first, second);
        // Different durable inputs still exercise the hash instead of returning a constant.
        let different = derive_club_visual_identity(18, colors());
        let different_colors = derive_club_visual_identity(
            17,
            ClubColors {
                primary: Color::rgb(178, 34, 34),
                secondary: Color::rgb(255, 255, 255),
            },
        );
        assert!(first != different || first != different_colors);
    }

    #[test]
    fn away_primary_has_strong_contrast_against_the_home_kit() {
        for home in [
            colors(),
            ClubColors {
                primary: Color::rgb(255, 255, 255),
                secondary: Color::rgb(0, 0, 0),
            },
            ClubColors {
                primary: Color::rgb(245, 245, 245),
                secondary: Color::rgb(20, 20, 20),
            },
            ClubColors {
                primary: Color::rgb(255, 170, 0),
                secondary: Color::rgb(16, 16, 16),
            },
        ] {
            let visual = derive_club_visual_identity(42, home);
            assert!(
                contrast_ratio(visual.away_primary_color, home.primary) >= 4.5,
                "away primary must be clearly distinct from home primary"
            );
            assert!(
                contrast_ratio(visual.away_secondary_color, visual.away_primary_color) >= 4.5,
                "away trim must contrast with the away shirt"
            );
            assert_ne!(visual.away_primary_color, visual.away_secondary_color);
        }
    }

    #[test]
    fn generated_world_clubs_all_have_valid_seeded_identities() {
        let world = crate::generate_world(&crate::WorldGenConfig::default());
        for club in &world.clubs {
            assert!(!club.visual_identity().is_legacy_sentinel());
            assert!(contrast_ratio(club.away_primary_color, club.colors.primary) >= 4.5);
        }
    }

    #[test]
    fn legacy_world_json_backfills_the_same_visual_identity() {
        let world = crate::generate_world(&crate::WorldGenConfig::default());
        let mut value = serde_json::to_value(world.to_pack()).expect("world json value");
        for club in value["world"]["clubs"].as_array_mut().expect("clubs array") {
            let object = club.as_object_mut().expect("club object");
            for key in [
                "badge_shape",
                "badge_pattern",
                "badge_motif",
                "home_kit_pattern",
                "away_primary_color",
                "away_secondary_color",
                "away_kit_pattern",
                "badge_established",
                "badge_text",
            ] {
                object.remove(key);
            }
        }
        let json = serde_json::to_string(&value).expect("legacy json");
        let restored = crate::World::from_json(&json).expect("legacy world loads");
        assert_eq!(restored, world);
        assert!(restored
            .clubs
            .iter()
            .all(|club| !club.visual_identity().is_legacy_sentinel()));
    }

    #[test]
    fn badge_extras_are_seeded_deterministically() {
        let first = derive_club_visual_identity_with_name(17, colors(), "Ashford United");
        let second = derive_club_visual_identity_with_name(17, colors(), "Ashford United");
        assert_eq!(first, second);
        assert_eq!(first.badge_text.as_deref(), Some("ASHFORD"));
        assert!((1875..=1979).contains(&first.badge_established.expect("established year")));
        assert_eq!(
            derive_club_visual_identity_with_name(3, colors(), "Real Almar")
                .badge_text
                .as_deref(),
            Some("REAL ALMAR")
        );
        assert_eq!(
            derive_club_visual_identity_with_name(4, colors(), "Yarrow Wanderers")
                .badge_text
                .as_deref(),
            Some("YARROW")
        );
    }

    #[test]
    fn existing_visuals_backfill_badge_year_and_text_without_overwriting() {
        let mut club = crate::generate_world(&crate::WorldGenConfig::default())
            .clubs
            .into_iter()
            .next()
            .expect("club");
        club.badge_text = None;
        club.badge_established = None;
        let kept_shape = club.badge_shape;
        club.badge_text = Some("REAL".to_string());
        club.seed_visual_identity_if_needed();
        assert_eq!(club.badge_shape, kept_shape);
        assert!(club.badge_established.is_some());
        assert!(badge_text_references_club_name(
            &club.name,
            club.badge_text.as_deref().expect("badge text")
        ));
        assert_ne!(club.badge_text.as_deref(), Some("REAL"));
    }
}
