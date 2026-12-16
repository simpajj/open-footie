//! Whole-pack validation.
//!
//! A pack is rejected with **every** problem the validator can see, not just the
//! first. Each issue names the file, the offending entity slug (when there is
//! one), and the field that failed.

use std::collections::{HashMap, HashSet};
use std::fmt;

use sim_core::{
    Attributes, BadgeMotif, BadgePattern, BadgeShape, GameDate, IdentityPreset, KitPattern,
    Position, SquadEthos,
};

use super::derive::default_hidden_attributes;
use super::model::{
    parse_archetype, parse_color, parse_position, PackClub, PackFile, PackLeague, PackNation,
    PackPlayer, WorldPackFiles, ARCHETYPE_VALUES, POSITION_VALUES,
};
use super::slug::{is_valid_slug, MAX_SLUG_LENGTH};

/// Schema version understood by this build.
pub const PACK_SCHEMA_VERSION: i64 = 1;

/// Options that change how much the importer repairs automatically.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ImportOptions {
    /// Generate deterministic youth players for clubs that fall below the
    /// 16-player / one-goalkeeper minimum. When `false`, those situations are
    /// validation errors.
    pub allow_autofill: bool,
}

/// One validation failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackValidationIssue {
    pub file: PackFile,
    /// Slug of the offending entity, or `None` for file/manifest-level issues.
    pub entity_id: Option<String>,
    /// JSON field name, when the issue is field-specific.
    pub field: Option<String>,
    pub message: String,
}

impl PackValidationIssue {
    pub fn new(
        file: PackFile,
        entity_id: Option<String>,
        field: Option<&str>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            file,
            entity_id,
            field: field.map(str::to_string),
            message: message.into(),
        }
    }
}

impl fmt::Display for PackValidationIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.file)?;
        if let Some(id) = &self.entity_id {
            write!(f, " [{id}]")?;
        }
        if let Some(field) = &self.field {
            write!(f, ".{field}")?;
        }
        write!(f, ": {}", self.message)
    }
}

/// A structured, multi-error report.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackValidationError {
    issues: Vec<PackValidationIssue>,
}

impl PackValidationError {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.issues.is_empty()
    }

    pub fn len(&self) -> usize {
        self.issues.len()
    }

    pub fn issues(&self) -> &[PackValidationIssue] {
        &self.issues
    }

    pub fn into_issues(self) -> Vec<PackValidationIssue> {
        self.issues
    }

    pub fn push(&mut self, issue: PackValidationIssue) {
        self.issues.push(issue);
    }

    fn file_issue(&mut self, file: PackFile, message: impl Into<String>) {
        self.push(PackValidationIssue::new(file, None, None, message));
    }

    fn entity_issue(
        &mut self,
        file: PackFile,
        entity_id: &str,
        field: Option<&str>,
        message: impl Into<String>,
    ) {
        self.push(PackValidationIssue::new(
            file,
            Some(entity_id.to_string()),
            field,
            message,
        ));
    }
}

impl fmt::Display for PackValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(
            f,
            "world pack validation failed with {} error(s):",
            self.issues.len()
        )?;
        for issue in &self.issues {
            writeln!(f, "  - {issue}")?;
        }
        Ok(())
    }
}

impl std::error::Error for PackValidationError {}

/// Validate every semantic rule in a parsed pack.
pub fn validate_world_pack(
    pack: &WorldPackFiles,
    options: &ImportOptions,
) -> Result<(), PackValidationError> {
    let mut issues = PackValidationError::new();
    let nations = collect_nations(&pack.nations, &mut issues);
    let leagues = collect_leagues(&pack.leagues, &mut issues);
    let clubs = collect_clubs(&pack.clubs, &mut issues);
    check_duplicate_ids(
        PackFile::Players,
        pack.players.iter().map(|player| player.id.as_str()),
        &mut issues,
    );

    validate_manifest(&pack.manifest, &mut issues);
    validate_nations(&pack.nations, &mut issues);
    validate_leagues(&pack.leagues, &nations, &leagues, &mut issues);
    validate_clubs(&pack.clubs, &nations, &leagues, &mut issues);
    validate_players(&pack.players, &nations, &clubs, &mut issues);
    validate_club_captains(
        &pack.clubs,
        &pack.players,
        options.allow_autofill,
        &mut issues,
    );
    validate_league_structure(&pack.leagues, &pack.clubs, &mut issues);
    if !options.allow_autofill {
        validate_squads(&pack.leagues, &pack.clubs, &pack.players, &mut issues);
    }

    if issues.is_empty() {
        Ok(())
    } else {
        Err(issues)
    }
}

fn collect_nations<'a>(
    nations: &'a [PackNation],
    issues: &mut PackValidationError,
) -> HashMap<&'a str, &'a PackNation> {
    check_duplicate_ids(
        PackFile::Nations,
        nations.iter().map(|nation| nation.id.as_str()),
        issues,
    );
    let mut map = HashMap::new();
    for nation in nations {
        map.entry(nation.id.as_str()).or_insert(nation);
    }
    map
}

fn collect_leagues<'a>(
    leagues: &'a [PackLeague],
    issues: &mut PackValidationError,
) -> HashMap<&'a str, &'a PackLeague> {
    check_duplicate_ids(
        PackFile::Leagues,
        leagues.iter().map(|league| league.id.as_str()),
        issues,
    );
    let mut map = HashMap::new();
    for league in leagues {
        map.entry(league.id.as_str()).or_insert(league);
    }
    map
}

fn collect_clubs<'a>(
    clubs: &'a [PackClub],
    issues: &mut PackValidationError,
) -> HashMap<&'a str, &'a PackClub> {
    check_duplicate_ids(
        PackFile::Clubs,
        clubs.iter().map(|club| club.id.as_str()),
        issues,
    );
    let mut map = HashMap::new();
    for club in clubs {
        map.entry(club.id.as_str()).or_insert(club);
    }
    map
}

fn check_duplicate_ids<'a>(
    file: PackFile,
    ids: impl Iterator<Item = &'a str>,
    issues: &mut PackValidationError,
) {
    let mut seen = HashSet::new();
    for id in ids {
        if !seen.insert(id) {
            issues.entity_issue(file, id, Some("id"), format!("duplicate id '{id}'"));
        }
    }
}

fn check_slug(file: PackFile, id: &str, field: &str, issues: &mut PackValidationError) -> bool {
    if is_valid_slug(id) {
        return true;
    }
    issues.entity_issue(
        file,
        id,
        Some(field),
        format!(
            "'{id}' is not a valid slug (lowercase letters, digits, single hyphens, 1-{MAX_SLUG_LENGTH} chars)"
        ),
    );
    false
}

fn check_range(
    file: PackFile,
    entity_id: &str,
    field: &str,
    value: i64,
    min: i64,
    max: i64,
    issues: &mut PackValidationError,
) -> bool {
    if (min..=max).contains(&value) {
        return true;
    }
    issues.entity_issue(
        file,
        entity_id,
        Some(field),
        format!("{value} is outside {min}..={max}"),
    );
    false
}

fn check_non_empty(
    file: PackFile,
    entity_id: &str,
    field: &str,
    value: &str,
    issues: &mut PackValidationError,
) -> bool {
    if !value.trim().is_empty() {
        return true;
    }
    issues.entity_issue(file, entity_id, Some(field), "must not be empty");
    false
}

fn validate_manifest(manifest: &super::model::PackManifest, issues: &mut PackValidationError) {
    if manifest.schema_version != PACK_SCHEMA_VERSION {
        issues.file_issue(
            PackFile::Manifest,
            format!(
                "unsupported schema_version {} (this build reads {PACK_SCHEMA_VERSION})",
                manifest.schema_version
            ),
        );
    }
    if manifest.pack_id.trim().is_empty() {
        issues.entity_issue(
            PackFile::Manifest,
            &manifest.pack_id,
            Some("pack_id"),
            "must not be empty",
        );
    } else if !is_valid_slug(&manifest.pack_id) {
        issues.entity_issue(
            PackFile::Manifest,
            &manifest.pack_id,
            Some("pack_id"),
            "must be a lowercase slug",
        );
    }
    if manifest.name.trim().is_empty() {
        issues.file_issue(PackFile::Manifest, "name must not be empty");
    }
    if manifest.author.trim().is_empty() {
        issues.file_issue(PackFile::Manifest, "author must not be empty");
    }
    if manifest.currency.trim().is_empty() || manifest.currency.chars().count() > 16 {
        issues.file_issue(PackFile::Manifest, "currency must be 1-16 characters");
    }

    let start_date = GameDate::parse_iso(&manifest.start_date);
    match start_date {
        Ok(date) => {
            if let Some(season_start_year) = manifest.season_start_year {
                if !(1..=9999).contains(&season_start_year) {
                    issues.file_issue(
                        PackFile::Manifest,
                        format!("season_start_year {season_start_year} is outside 1..=9999"),
                    );
                } else if u16::try_from(season_start_year).ok() != Some(date.year()) {
                    issues.file_issue(
                        PackFile::Manifest,
                        format!(
                            "season_start_year {season_start_year} does not match start_date year {}",
                            date.year()
                        ),
                    );
                }
            }
        }
        Err(error) => {
            issues.file_issue(
                PackFile::Manifest,
                format!(
                    "start_date '{}' is not a valid YYYY-MM-DD date: {error}",
                    manifest.start_date
                ),
            );
        }
    }

    if manifest.description.chars().count() > 4_000 {
        issues.file_issue(
            PackFile::Manifest,
            "description must be at most 4000 characters",
        );
    }
}

fn validate_nations(nations: &[PackNation], issues: &mut PackValidationError) {
    if nations.is_empty() {
        issues.file_issue(PackFile::Nations, "pack must contain at least one nation");
    }

    let mut codes = HashSet::new();
    for nation in nations {
        check_slug(PackFile::Nations, &nation.id, "id", issues);
        check_non_empty(PackFile::Nations, &nation.id, "name", &nation.name, issues);
        if check_non_empty(PackFile::Nations, &nation.id, "code", &nation.code, issues) {
            if nation.code.chars().count() > 8 {
                issues.entity_issue(
                    PackFile::Nations,
                    &nation.id,
                    Some("code"),
                    "must be at most 8 characters",
                );
            }
            if !codes.insert(nation.code.as_str()) {
                issues.entity_issue(
                    PackFile::Nations,
                    &nation.id,
                    Some("code"),
                    format!("duplicate nation code '{}'", nation.code),
                );
            }
        }
        check_range(
            PackFile::Nations,
            &nation.id,
            "reputation",
            nation.reputation,
            1,
            20,
            issues,
        );
    }
}

fn validate_leagues(
    leagues: &[PackLeague],
    nations: &HashMap<&str, &PackNation>,
    league_map: &HashMap<&str, &PackLeague>,
    issues: &mut PackValidationError,
) {
    if leagues.is_empty() {
        issues.file_issue(PackFile::Leagues, "pack must contain at least one league");
    }

    let mut tiers = HashSet::new();
    for league in leagues {
        check_slug(PackFile::Leagues, &league.id, "id", issues);
        check_non_empty(PackFile::Leagues, &league.id, "name", &league.name, issues);
        check_range(
            PackFile::Leagues,
            &league.id,
            "tier",
            league.tier,
            1,
            255,
            issues,
        );
        check_range(
            PackFile::Leagues,
            &league.id,
            "reputation",
            league.reputation,
            1,
            20,
            issues,
        );
        check_range(
            PackFile::Leagues,
            &league.id,
            "promotion_spots",
            league.promotion_spots,
            0,
            20,
            issues,
        );
        check_range(
            PackFile::Leagues,
            &league.id,
            "relegation_spots",
            league.relegation_spots,
            0,
            20,
            issues,
        );

        if nations.contains_key(league.nation_id.as_str()) {
            if league.tier >= 1 && !tiers.insert((league.nation_id.as_str(), league.tier)) {
                issues.entity_issue(
                    PackFile::Leagues,
                    &league.id,
                    Some("tier"),
                    format!(
                        "nation '{}' already has a tier {} league",
                        league.nation_id, league.tier
                    ),
                );
            }
        } else {
            issues.entity_issue(
                PackFile::Leagues,
                &league.id,
                Some("nation_id"),
                format!("references missing nation '{}'", league.nation_id),
            );
        }

        validate_league_link(
            league,
            "promotion_league_id",
            league.promotion_league_id.as_deref(),
            league_map,
            issues,
        );
        validate_league_link(
            league,
            "relegation_league_id",
            league.relegation_league_id.as_deref(),
            league_map,
            issues,
        );
    }
}

fn validate_league_link(
    league: &PackLeague,
    field: &str,
    target: Option<&str>,
    league_map: &HashMap<&str, &PackLeague>,
    issues: &mut PackValidationError,
) {
    let Some(target) = target else {
        return;
    };
    if target == league.id {
        issues.entity_issue(
            PackFile::Leagues,
            &league.id,
            Some(field),
            "a league cannot link to itself",
        );
    } else if !league_map.contains_key(target) {
        issues.entity_issue(
            PackFile::Leagues,
            &league.id,
            Some(field),
            format!("references missing league '{target}'"),
        );
    }
}

fn validate_clubs(
    clubs: &[PackClub],
    nations: &HashMap<&str, &PackNation>,
    leagues: &HashMap<&str, &PackLeague>,
    issues: &mut PackValidationError,
) {
    if clubs.is_empty() {
        issues.file_issue(PackFile::Clubs, "pack must contain at least one club");
    }

    for club in clubs {
        check_slug(PackFile::Clubs, &club.id, "id", issues);
        check_non_empty(PackFile::Clubs, &club.id, "name", &club.name, issues);
        check_non_empty(
            PackFile::Clubs,
            &club.id,
            "short_name",
            &club.short_name,
            issues,
        );
        check_range(
            PackFile::Clubs,
            &club.id,
            "reputation",
            club.reputation,
            1,
            20,
            issues,
        );
        if club.balance < 0 {
            issues.entity_issue(
                PackFile::Clubs,
                &club.id,
                Some("balance"),
                format!("{} must not be negative", club.balance),
            );
        }
        check_range(
            PackFile::Clubs,
            &club.id,
            "wage_budget",
            club.wage_budget,
            1,
            i64::from(u32::MAX),
            issues,
        );
        check_non_empty(
            PackFile::Clubs,
            &club.id,
            "stadium.name",
            &club.stadium.name,
            issues,
        );
        check_range(
            PackFile::Clubs,
            &club.id,
            "stadium.capacity",
            club.stadium.capacity,
            1,
            i64::from(u32::MAX),
            issues,
        );

        for (field, value) in [
            ("colors.primary", club.colors.primary.as_str()),
            ("colors.secondary", club.colors.secondary.as_str()),
        ] {
            if parse_color(value).is_none() {
                issues.entity_issue(
                    PackFile::Clubs,
                    &club.id,
                    Some(field),
                    format!("'{value}' is not a valid #RRGGBB color"),
                );
            }
        }

        if let Some(value) = &club.badge_shape {
            if BadgeShape::from_code(value).is_none() {
                issues.entity_issue(
                    PackFile::Clubs,
                    &club.id,
                    Some("badge_shape"),
                    format!("unknown badge shape '{value}'"),
                );
            }
        }
        if let Some(value) = &club.badge_pattern {
            if BadgePattern::from_code(value).is_none() {
                issues.entity_issue(
                    PackFile::Clubs,
                    &club.id,
                    Some("badge_pattern"),
                    format!("unknown badge pattern '{value}'"),
                );
            }
        }
        if let Some(value) = &club.badge_motif {
            if BadgeMotif::from_code(value).is_none() {
                issues.entity_issue(
                    PackFile::Clubs,
                    &club.id,
                    Some("badge_motif"),
                    format!("unknown badge motif '{value}'"),
                );
            }
        }
        if let Some(value) = &club.home_kit_pattern {
            if KitPattern::from_code(value).is_none() {
                issues.entity_issue(
                    PackFile::Clubs,
                    &club.id,
                    Some("home_kit_pattern"),
                    format!("unknown home kit pattern '{value}'"),
                );
            }
        }
        if let Some(value) = &club.away_kit_pattern {
            if KitPattern::from_code(value).is_none() {
                issues.entity_issue(
                    PackFile::Clubs,
                    &club.id,
                    Some("away_kit_pattern"),
                    format!("unknown away kit pattern '{value}'"),
                );
            }
        }
        if let Some(year) = club.badge_established {
            check_range(
                PackFile::Clubs,
                &club.id,
                "badge_established",
                year,
                1800,
                2100,
                issues,
            );
        }
        if let Some(text) = &club.badge_text {
            let trimmed = text.trim();
            if trimmed.is_empty() || trimmed.chars().count() > 20 {
                issues.entity_issue(
                    PackFile::Clubs,
                    &club.id,
                    Some("badge_text"),
                    "badge text must be 1-20 characters".to_string(),
                );
            }
        }
        for (field, value) in [
            ("away_primary_color", club.away_primary_color.as_deref()),
            ("away_secondary_color", club.away_secondary_color.as_deref()),
        ] {
            if let Some(value) = value {
                if parse_color(value).is_none() {
                    issues.entity_issue(
                        PackFile::Clubs,
                        &club.id,
                        Some(field),
                        format!("'{value}' is not a valid #RRGGBB color"),
                    );
                }
            }
        }

        if let Some(identity) = &club.identity {
            if IdentityPreset::from_code(&identity.preset).is_none() {
                issues.entity_issue(
                    PackFile::Clubs,
                    &club.id,
                    Some("identity.preset"),
                    format!("unknown identity preset '{}'", identity.preset),
                );
            }
            if SquadEthos::from_code(&identity.squad_ethos).is_none() {
                issues.entity_issue(
                    PackFile::Clubs,
                    &club.id,
                    Some("identity.squad_ethos"),
                    format!("unknown squad ethos '{}'", identity.squad_ethos),
                );
            }
            for (field, value) in [
                ("identity.possession", identity.possession),
                ("identity.pressing", identity.pressing),
                ("identity.tempo", identity.tempo),
                ("identity.attacking_risk", identity.attacking_risk),
            ] {
                check_range(PackFile::Clubs, &club.id, field, value, 0, 100, issues);
            }
        }

        let nation_exists = nations.contains_key(club.nation_id.as_str());
        let league = leagues.get(club.league_id.as_str()).copied();
        if !nation_exists {
            issues.entity_issue(
                PackFile::Clubs,
                &club.id,
                Some("nation_id"),
                format!("references missing nation '{}'", club.nation_id),
            );
        }
        match league {
            Some(league) => {
                if league.nation_id != club.nation_id {
                    issues.entity_issue(
                        PackFile::Clubs,
                        &club.id,
                        Some("nation_id"),
                        format!(
                            "club nation '{}' does not match league nation '{}'",
                            club.nation_id, league.nation_id
                        ),
                    );
                }
            }
            None => issues.entity_issue(
                PackFile::Clubs,
                &club.id,
                Some("league_id"),
                format!("references missing league '{}'", club.league_id),
            ),
        }
    }
}

fn validate_club_captains(
    clubs: &[PackClub],
    players: &[PackPlayer],
    allow_autofill: bool,
    issues: &mut PackValidationError,
) {
    let by_slug: HashMap<&str, &PackPlayer> = players
        .iter()
        .map(|player| (player.id.as_str(), player))
        .collect();
    for club in clubs {
        if let Some(captain) = club.captain_id.as_deref() {
            match by_slug.get(captain) {
                None if !allow_autofill => issues.entity_issue(
                    PackFile::Clubs,
                    &club.id,
                    Some("captain_id"),
                    format!("references missing player '{captain}'"),
                ),
                Some(player) if player.club_id.as_deref() != Some(club.id.as_str()) => issues
                    .entity_issue(
                        PackFile::Clubs,
                        &club.id,
                        Some("captain_id"),
                        format!("player '{captain}' does not belong to this club"),
                    ),
                _ => {}
            }
        }
        if let Some(vice) = club.vice_captain_id.as_deref() {
            match by_slug.get(vice) {
                None if !allow_autofill => issues.entity_issue(
                    PackFile::Clubs,
                    &club.id,
                    Some("vice_captain_id"),
                    format!("references missing player '{vice}'"),
                ),
                Some(player) if player.club_id.as_deref() != Some(club.id.as_str()) => issues
                    .entity_issue(
                        PackFile::Clubs,
                        &club.id,
                        Some("vice_captain_id"),
                        format!("player '{vice}' does not belong to this club"),
                    ),
                _ => {}
            }
        }
        if club.captain_id.is_some() && club.captain_id == club.vice_captain_id {
            issues.entity_issue(
                PackFile::Clubs,
                &club.id,
                Some("vice_captain_id"),
                "captain and vice-captain must be different players",
            );
        }
    }
}

fn validate_players(
    players: &[PackPlayer],
    nations: &HashMap<&str, &PackNation>,
    clubs: &HashMap<&str, &PackClub>,
    issues: &mut PackValidationError,
) {
    if players.is_empty() {
        issues.file_issue(PackFile::Players, "pack must contain at least one player");
    }

    for player in players {
        check_slug(PackFile::Players, &player.id, "id", issues);
        check_non_empty(PackFile::Players, &player.id, "name", &player.name, issues);
        check_range(
            PackFile::Players,
            &player.id,
            "age",
            player.age,
            14,
            50,
            issues,
        );

        if !nations.contains_key(player.nation_id.as_str()) {
            issues.entity_issue(
                PackFile::Players,
                &player.id,
                Some("nation_id"),
                format!("references missing nation '{}'", player.nation_id),
            );
        }
        if let Some(club_id) = player.club_id.as_deref() {
            if !clubs.contains_key(club_id) {
                issues.entity_issue(
                    PackFile::Players,
                    &player.id,
                    Some("club_id"),
                    format!("references missing club '{club_id}'"),
                );
            }
        }

        let position = parse_position(&player.position);
        if position.is_none() {
            issues.entity_issue(
                PackFile::Players,
                &player.id,
                Some("position"),
                format!(
                    "unknown position '{}'; expected one of {}",
                    player.position,
                    POSITION_VALUES.join(", ")
                ),
            );
        }

        if let Some(number) = player.squad_number {
            check_range(
                PackFile::Players,
                &player.id,
                "squad_number",
                number,
                1,
                99,
                issues,
            );
        }

        if player.traits.len() > 2 {
            issues.entity_issue(
                PackFile::Players,
                &player.id,
                Some("traits"),
                format!("carries {} traits; the cap is 2", player.traits.len()),
            );
        }
        let mut parsed_traits = Vec::new();
        for code in &player.traits {
            match sim_core::PlayerTrait::from_code(code) {
                Some(trait_kind) => parsed_traits.push(trait_kind),
                None => issues.entity_issue(
                    PackFile::Players,
                    &player.id,
                    Some("traits"),
                    format!("unknown trait '{code}'"),
                ),
            }
        }
        if parsed_traits.len() == player.traits.len() {
            if let Err(message) = sim_core::validate_player_traits(&parsed_traits) {
                issues.entity_issue(PackFile::Players, &player.id, Some("traits"), message);
            }
        }

        let mut attributes_valid = true;
        for (field, value) in player.attributes.entries() {
            attributes_valid &=
                check_range(PackFile::Players, &player.id, field, value, 1, 20, issues);
        }

        if let Some(hidden) = &player.hidden {
            if let Some(value) = hidden.current_ability {
                check_range(
                    PackFile::Players,
                    &player.id,
                    "hidden.current_ability",
                    value,
                    1,
                    200,
                    issues,
                );
            }
            if let Some(value) = hidden.potential {
                check_range(
                    PackFile::Players,
                    &player.id,
                    "hidden.potential",
                    value,
                    1,
                    200,
                    issues,
                );
            }
            if let Some(value) = hidden.consistency {
                check_range(
                    PackFile::Players,
                    &player.id,
                    "hidden.consistency",
                    value,
                    1,
                    20,
                    issues,
                );
            }
            if let Some(value) = hidden.injury_proneness {
                check_range(
                    PackFile::Players,
                    &player.id,
                    "hidden.injury_proneness",
                    value,
                    1,
                    20,
                    issues,
                );
            }
        }

        if attributes_valid {
            if let Some(position) = position {
                if (14..=50).contains(&player.age) {
                    validate_hidden_relationships(player, position, issues);
                }
            }
        }

        if let Some(value) = player.morale {
            check_range(
                PackFile::Players,
                &player.id,
                "morale",
                value,
                1,
                20,
                issues,
            );
        }
        if let Some(value) = player.form {
            check_range(PackFile::Players, &player.id, "form", value, 1, 20, issues);
        }
        if let Some(value) = player.fitness {
            check_range(
                PackFile::Players,
                &player.id,
                "fitness",
                value,
                0,
                100,
                issues,
            );
        }
        if let Some(value) = player.wage {
            check_range(
                PackFile::Players,
                &player.id,
                "wage",
                value,
                1,
                i64::from(u32::MAX),
                issues,
            );
        }

        if let Some(contract) = &player.contract_expires {
            if let Err(error) = GameDate::parse_iso(contract) {
                issues.entity_issue(
                    PackFile::Players,
                    &player.id,
                    Some("contract_expires"),
                    format!("'{contract}' is not a valid YYYY-MM-DD date: {error}"),
                );
            }
        }

        if let Some(archetype) = &player.archetype {
            if parse_archetype(archetype).is_none() {
                issues.entity_issue(
                    PackFile::Players,
                    &player.id,
                    Some("archetype"),
                    format!(
                        "unknown archetype '{archetype}'; expected one of {}",
                        ARCHETYPE_VALUES.join(", ")
                    ),
                );
            }
        }
    }

    validate_squad_numbers(players, clubs, issues);
}

fn validate_hidden_relationships(
    player: &PackPlayer,
    position: Position,
    issues: &mut PackValidationError,
) {
    let attributes = attributes_from_pack(&player.attributes);
    let derived = default_hidden_attributes(
        &attributes,
        position,
        u8::try_from(player.age).unwrap_or(14),
    );
    let hidden = player.hidden.clone().unwrap_or_default();

    let current_ability = hidden
        .current_ability
        .and_then(|value| u8::try_from(value).ok())
        .unwrap_or(derived.current_ability);

    if let Some(potential) = hidden.potential.and_then(|value| u8::try_from(value).ok()) {
        if potential < current_ability {
            issues.entity_issue(
                PackFile::Players,
                &player.id,
                Some("hidden.potential"),
                format!("potential {potential} is below current_ability {current_ability}"),
            );
        }
    }
}

fn attributes_from_pack(attributes: &super::model::PackAttributes) -> Attributes {
    Attributes {
        finishing: attributes.finishing.clamp(1, 20) as u8,
        passing: attributes.passing.clamp(1, 20) as u8,
        dribbling: attributes.dribbling.clamp(1, 20) as u8,
        tackling: attributes.tackling.clamp(1, 20) as u8,
        marking: attributes.marking.clamp(1, 20) as u8,
        crossing: attributes.crossing.clamp(1, 20) as u8,
        goalkeeping: attributes.goalkeeping.clamp(1, 20) as u8,
        decisions: attributes.decisions.clamp(1, 20) as u8,
        vision: attributes.vision.clamp(1, 20) as u8,
        composure: attributes.composure.clamp(1, 20) as u8,
        work_rate: attributes.work_rate.clamp(1, 20) as u8,
        leadership: attributes.leadership.clamp(1, 20) as u8,
        pace: attributes.pace.clamp(1, 20) as u8,
        stamina: attributes.stamina.clamp(1, 20) as u8,
        strength: attributes.strength.clamp(1, 20) as u8,
    }
}

fn validate_squad_numbers(
    players: &[PackPlayer],
    clubs: &HashMap<&str, &PackClub>,
    issues: &mut PackValidationError,
) {
    let mut numbers: HashMap<&str, HashSet<i64>> = HashMap::new();
    for player in players {
        let Some(club_id) = player.club_id.as_deref() else {
            continue;
        };
        if !clubs.contains_key(club_id) {
            continue;
        }
        let Some(number) = player.squad_number else {
            continue;
        };
        if !(1..=99).contains(&number) {
            continue;
        }
        if !numbers.entry(club_id).or_default().insert(number) {
            issues.entity_issue(
                PackFile::Players,
                &player.id,
                Some("squad_number"),
                format!("club '{club_id}' already uses squad number {number}"),
            );
        }
    }
}

fn validate_league_structure(
    leagues: &[PackLeague],
    clubs: &[PackClub],
    issues: &mut PackValidationError,
) {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for club in clubs {
        *counts.entry(club.league_id.as_str()).or_default() += 1;
    }

    for league in leagues {
        let count = counts.get(league.id.as_str()).copied().unwrap_or(0);
        if count < 2 {
            issues.entity_issue(
                PackFile::Leagues,
                &league.id,
                Some("clubs"),
                format!("league has {count} clubs; a schedule needs at least 2"),
            );
        } else if !count.is_multiple_of(2) {
            issues.entity_issue(
                PackFile::Leagues,
                &league.id,
                Some("clubs"),
                format!("league has an odd number of clubs ({count}); a double round robin needs an even count"),
            );
        }
    }
}

fn validate_squads(
    leagues: &[PackLeague],
    clubs: &[PackClub],
    players: &[PackPlayer],
    issues: &mut PackValidationError,
) {
    let mut league_ids = HashSet::new();
    for league in leagues {
        league_ids.insert(league.id.as_str());
    }

    for club in clubs {
        if !league_ids.contains(club.league_id.as_str()) {
            continue;
        }

        let mut total = 0usize;
        let mut goalkeepers = 0usize;
        for player in players {
            if player.club_id.as_deref() != Some(club.id.as_str()) {
                continue;
            }
            total += 1;
            if parse_position(&player.position) == Some(Position::Goalkeeper) {
                goalkeepers += 1;
            }
        }

        if total < 16 {
            issues.entity_issue(
                PackFile::Players,
                &club.id,
                Some("club_id"),
                format!(
                    "club '{}' has {total} players; minimum squad size is 16",
                    club.name
                ),
            );
        }
        if goalkeepers == 0 {
            issues.entity_issue(
                PackFile::Players,
                &club.id,
                Some("position"),
                format!(
                    "club '{}' has no goalkeeper; at least 1 is required",
                    club.name
                ),
            );
        }
    }
}
