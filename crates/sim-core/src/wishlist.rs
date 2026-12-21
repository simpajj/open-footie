//! Lightweight transfer wishlist briefs.
//!
//! A manager can pin up to three player-search shapes (position, age cap,
//! attribute minimums, value cap, realistic-only). During calendar advancement
//! the career silently checks active briefs for newly available targets:
//! transfer-listed players, free agents, contracts inside six months, or
//! players whose value has dropped inside the brief's budget. Attribute checks
//! only use what the club can actually see, so unscouted players use their
//! visible lower-bound ranges.

use std::collections::{BTreeSet, HashSet};

use serde::{Deserialize, Serialize};

use crate::attributes::{Attributes, Position, PositionGroup};
use crate::career::CareerError;
use crate::interest::TransferInterestModel;
use crate::market::{in_transfer_window, player_value, within_six_months};
use crate::world::{Player, PlayerId};
use crate::Game;

/// The active-wishlist cap promised to the transfer screen.
pub const MAX_WISHLIST_BRIEFS: usize = 3;

/// A saved player-search shape capped at three active briefs per career.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WishlistBrief {
    pub id: u64,
    pub label: String,
    #[serde(default)]
    pub position: Option<Position>,
    /// Optional broad position filter (`GK`, `DEF`, `MID`, `ATT`) when the
    /// manager pinned a grouped search filter.
    #[serde(default)]
    pub position_group: Option<String>,
    #[serde(default)]
    pub max_age: Option<u8>,
    #[serde(default)]
    pub min_pace: Option<u8>,
    #[serde(default)]
    pub min_passing: Option<u8>,
    #[serde(default)]
    pub min_finishing: Option<u8>,
    #[serde(default)]
    pub min_tackling: Option<u8>,
    #[serde(default)]
    pub min_goalkeeping: Option<u8>,
    #[serde(default)]
    pub max_value: Option<i64>,
    #[serde(default)]
    pub realistic_only: bool,
    /// Every player that has matched this brief since it was created. New
    /// matches are the ids not yet acknowledged in `Game::wishlist_ping_seen`.
    #[serde(default)]
    pub matched_player_ids: Vec<PlayerId>,
}

/// Input used to create a wishlist brief; an empty label is auto-generated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WishlistBriefDraft {
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub position: Option<Position>,
    #[serde(default)]
    pub position_group: Option<String>,
    #[serde(default)]
    pub max_age: Option<u8>,
    #[serde(default)]
    pub min_pace: Option<u8>,
    #[serde(default)]
    pub min_passing: Option<u8>,
    #[serde(default)]
    pub min_finishing: Option<u8>,
    #[serde(default)]
    pub min_tackling: Option<u8>,
    #[serde(default)]
    pub min_goalkeeping: Option<u8>,
    #[serde(default)]
    pub max_value: Option<i64>,
    #[serde(default)]
    pub realistic_only: bool,
}

impl Default for WishlistBriefDraft {
    fn default() -> Self {
        Self {
            label: None,
            position: None,
            position_group: None,
            max_age: None,
            min_pace: None,
            min_passing: None,
            min_finishing: None,
            min_tackling: None,
            min_goalkeeping: None,
            max_value: None,
            realistic_only: false,
        }
    }
}

impl WishlistBrief {
    /// Check a player's visible profile against this brief's filters.
    pub fn matches_visible_profile(
        &self,
        position: Position,
        age: u8,
        value: i64,
        attributes: &Attributes,
        realistic: bool,
    ) -> bool {
        if self.max_age.is_some_and(|max_age| age > max_age) {
            return false;
        }
        if self.max_value.is_some_and(|max_value| value > max_value) {
            return false;
        }
        if self.position.is_some_and(|wanted| position != wanted) {
            return false;
        }
        if let Some(group) = self.position_group.as_deref() {
            if !position_group_code(position).eq_ignore_ascii_case(group.trim()) {
                return false;
            }
        }
        if self
            .min_pace
            .is_some_and(|minimum| attributes.pace < minimum)
            || self
                .min_passing
                .is_some_and(|minimum| attributes.passing < minimum)
            || self
                .min_finishing
                .is_some_and(|minimum| attributes.finishing < minimum)
            || self
                .min_tackling
                .is_some_and(|minimum| attributes.tackling < minimum)
            || self
                .min_goalkeeping
                .is_some_and(|minimum| attributes.goalkeeping < minimum)
        {
            return false;
        }
        if self.realistic_only && !realistic {
            return false;
        }
        true
    }
}

fn position_group_code(position: Position) -> &'static str {
    match position.group() {
        PositionGroup::Goalkeeper => "GK",
        PositionGroup::Defence => "DEF",
        PositionGroup::Midfield => "MID",
        PositionGroup::Attack => "ATT",
    }
}

fn format_value_short(amount: i64) -> String {
    if amount >= 1_000_000 {
        let millions = amount as f64 / 1_000_000.0;
        if (millions - millions.round()).abs() < 0.05 {
            format!("£{millions:.0}M")
        } else {
            format!("£{millions:.1}M")
        }
    } else if amount >= 1_000 {
        format!("£{}K", amount / 1_000)
    } else {
        format!("£{amount}")
    }
}

/// Build a compact, football-authentic brief label from its filters.
pub fn auto_wishlist_label(draft: &WishlistBriefDraft) -> String {
    let mut parts: Vec<String> = Vec::new();
    let age = draft.max_age.map(|age| format!("U{age}"));
    let position = draft
        .position
        .map(|position| position.code().to_string())
        .or_else(|| {
            draft
                .position_group
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_ascii_uppercase)
        });
    match (age, position) {
        (Some(age), Some(position)) => parts.push(format!("{age} {position}")),
        (Some(age), None) => parts.push(age),
        (None, Some(position)) => parts.push(position),
        (None, None) => {}
    }
    let attribute = |name: &str, value: Option<u8>| -> Option<String> {
        value.map(|minimum| format!("{name} ≥ {minimum}"))
    };
    parts.extend(attribute("Pace", draft.min_pace));
    parts.extend(attribute("Passing", draft.min_passing));
    parts.extend(attribute("Finishing", draft.min_finishing));
    parts.extend(attribute("Tackling", draft.min_tackling));
    parts.extend(attribute("Goalkeeping", draft.min_goalkeeping));
    if let Some(max_value) = draft.max_value {
        parts.push(format!("≤ {}", format_value_short(max_value)));
    }
    if parts.is_empty() {
        if draft.realistic_only {
            "Realistic targets".to_string()
        } else {
            "Any player".to_string()
        }
    } else {
        parts.join(" · ")
    }
}

fn player_trigger_available(game: &Game, brief: &WishlistBrief, player: &Player) -> bool {
    let listed = game.is_transfer_listed(player.id);
    let free_agent = player.club_id.is_none();
    let expiring = within_six_months(player.contract_expires, game.date);
    let value_trigger = brief
        .max_value
        .is_some_and(|max_value| player_value(player) <= max_value);
    listed || free_agent || expiring || value_trigger
}

impl Game {
    /// Create a wishlist brief, seeding existing matches so only future
    /// changes produce pings. Fails once the three-brief cap is reached.
    pub fn create_wishlist_brief(
        &mut self,
        draft: WishlistBriefDraft,
    ) -> Result<WishlistBrief, CareerError> {
        if self.wishlist_briefs.len() >= MAX_WISHLIST_BRIEFS {
            return Err(CareerError::InvalidState(format!(
                "at most {MAX_WISHLIST_BRIEFS} wishlist briefs can be active"
            )));
        }
        if let Some(group) = draft.position_group.as_deref() {
            let normalized = group.trim().to_ascii_uppercase();
            if !normalized.is_empty()
                && !matches!(normalized.as_str(), "GK" | "DEF" | "MID" | "ATT")
            {
                return Err(CareerError::InvalidState(format!(
                    "unsupported wishlist position group {group}"
                )));
            }
        }
        let id = self
            .wishlist_briefs
            .iter()
            .map(|brief| brief.id)
            .max()
            .unwrap_or(0)
            .saturating_add(1)
            .max(1);
        let label = draft
            .label
            .as_deref()
            .map(str::trim)
            .filter(|label| !label.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| auto_wishlist_label(&draft));
        let mut brief = WishlistBrief {
            id,
            label,
            position: draft.position,
            position_group: draft
                .position_group
                .map(|group| group.trim().to_ascii_uppercase())
                .filter(|group| !group.is_empty()),
            max_age: draft.max_age,
            min_pace: draft.min_pace,
            min_passing: draft.min_passing,
            min_finishing: draft.min_finishing,
            min_tackling: draft.min_tackling,
            min_goalkeeping: draft.min_goalkeeping,
            max_value: draft.max_value,
            realistic_only: draft.realistic_only,
            matched_player_ids: Vec::new(),
        };
        let model = TransferInterestModel::for_game(self, self.user_club_id);
        let matches = self.wishlist_matching_player_ids(&brief, model.as_ref());
        brief.matched_player_ids = matches.clone();
        let mut seen: BTreeSet<PlayerId> = BTreeSet::new();
        seen.extend(matches);
        self.wishlist_ping_seen.insert(id, seen);
        self.wishlist_briefs.push(brief.clone());
        Ok(brief)
    }

    /// Remove an active wishlist brief.
    pub fn remove_wishlist_brief(&mut self, brief_id: u64) -> Result<(), CareerError> {
        let before = self.wishlist_briefs.len();
        self.wishlist_briefs.retain(|brief| brief.id != brief_id);
        if self.wishlist_briefs.len() == before {
            return Err(CareerError::InvalidState(format!(
                "wishlist brief {brief_id} does not exist"
            )));
        }
        self.wishlist_ping_seen.remove(&brief_id);
        Ok(())
    }

    /// New matches for one brief (matched ids not yet viewed/acknowledged).
    pub fn wishlist_brief_new_matches(&self, brief: &WishlistBrief) -> Vec<PlayerId> {
        let seen = self.wishlist_ping_seen.get(&brief.id);
        brief
            .matched_player_ids
            .iter()
            .copied()
            .filter(|player_id| !seen.is_some_and(|seen| seen.contains(player_id)))
            .collect()
    }

    /// Total unacknowledged wishlist matches across all active briefs.
    pub fn wishlist_unseen_count(&self) -> usize {
        self.wishlist_briefs
            .iter()
            .map(|brief| self.wishlist_brief_new_matches(brief).len())
            .sum()
    }

    /// Mark all current wishlist matches as viewed. New matches found on a
    /// later calendar advance will surface again.
    pub fn acknowledge_wishlist_matches(&mut self) {
        let snapshots: Vec<(u64, Vec<PlayerId>)> = self
            .wishlist_briefs
            .iter()
            .map(|brief| (brief.id, brief.matched_player_ids.clone()))
            .collect();
        for (brief_id, matched) in snapshots {
            let seen = self.wishlist_ping_seen.entry(brief_id).or_default();
            seen.extend(matched);
        }
    }

    /// Silently evaluate every active brief and record newly matching players.
    /// Returns how many new matches were added.
    pub fn evaluate_wishlist_briefs(&mut self) -> usize {
        if self.wishlist_briefs.is_empty() {
            return 0;
        }
        let model = TransferInterestModel::for_game(self, self.user_club_id);
        let briefs = self.wishlist_briefs.clone();
        let mut added = 0usize;
        for brief in briefs {
            let matches = self.wishlist_matching_player_ids(&brief, model.as_ref());
            let Some(stored) = self
                .wishlist_briefs
                .iter_mut()
                .find(|stored| stored.id == brief.id)
            else {
                continue;
            };
            for player_id in matches {
                if !stored.matched_player_ids.contains(&player_id) {
                    stored.matched_player_ids.push(player_id);
                    added += 1;
                }
            }
            stored.matched_player_ids.sort_unstable();
            stored.matched_player_ids.dedup();
        }
        added
    }

    /// Run brief evaluation on weekly ticks and during transfer-window updates.
    pub(crate) fn maybe_evaluate_wishlist_briefs(&mut self) {
        if self.wishlist_briefs.is_empty() {
            return;
        }
        if self.days_simulated.is_multiple_of(7) || in_transfer_window(self.date) {
            self.evaluate_wishlist_briefs();
        }
    }

    /// Backfill/normalise wishlist fields when loading a legacy save.
    pub(crate) fn ensure_wishlist_state(&mut self) {
        self.wishlist_briefs.truncate(MAX_WISHLIST_BRIEFS);
        let valid_players: HashSet<PlayerId> =
            self.world.players.iter().map(|player| player.id).collect();
        for brief in &mut self.wishlist_briefs {
            brief
                .matched_player_ids
                .retain(|id| valid_players.contains(id));
            brief.matched_player_ids.sort_unstable();
            brief.matched_player_ids.dedup();
        }
        let valid_ids: HashSet<u64> = self.wishlist_briefs.iter().map(|brief| brief.id).collect();
        self.wishlist_ping_seen
            .retain(|brief_id, _| valid_ids.contains(brief_id));
        for brief_id in valid_ids {
            self.wishlist_ping_seen.entry(brief_id).or_default();
        }
    }

    fn wishlist_matching_player_ids(
        &self,
        brief: &WishlistBrief,
        model: Option<&TransferInterestModel>,
    ) -> Vec<PlayerId> {
        let mut matches = Vec::new();
        for player in &self.world.players {
            if player.club_id == Some(self.user_club_id) {
                continue;
            }
            if !player_trigger_available(self, brief, player) {
                continue;
            }
            let value = player_value(player);
            let knowledge = self.player_knowledge_for(player);
            let realistic = if brief.realistic_only {
                model
                    .map(|model| model.evaluate(&self.world, player).tier.is_realistic())
                    .unwrap_or(false)
            } else {
                true
            };
            if brief.matches_visible_profile(
                player.position,
                player.age,
                value,
                &knowledge.attributes_low,
                realistic,
            ) {
                matches.push(player.id);
            }
        }
        matches.sort_unstable();
        matches.dedup();
        matches
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attributes::Position;
    use crate::{Game, NewGameConfig};

    fn game() -> Game {
        Game::new(NewGameConfig::default()).expect("new game")
    }

    fn foreign_player_id(game: &Game) -> PlayerId {
        game.world
            .players
            .iter()
            .find(|player| {
                player
                    .club_id
                    .and_then(|club_id| game.world.club(club_id))
                    .is_some_and(|club| club.league_id != game.user_league_id())
            })
            .map(|player| player.id)
            .expect("foreign player")
    }

    #[test]
    fn caps_active_briefs_at_three_and_deletes_cleanly() {
        let mut game = game();
        let draft = WishlistBriefDraft {
            max_age: Some(22),
            position: Some(Position::LeftBack),
            min_pace: Some(15),
            max_value: Some(10_000_000),
            ..Default::default()
        };
        let first = game.create_wishlist_brief(draft.clone()).expect("first");
        assert_eq!(first.label, "U22 DL · Pace ≥ 15 · ≤ £10M");
        game.create_wishlist_brief(draft.clone()).expect("second");
        game.create_wishlist_brief(draft.clone()).expect("third");
        assert_eq!(game.wishlist_briefs.len(), MAX_WISHLIST_BRIEFS);
        let error = game
            .create_wishlist_brief(draft)
            .expect_err("fourth brief is rejected");
        assert!(error.to_string().contains("at most 3"));
        game.remove_wishlist_brief(first.id).expect("remove");
        assert_eq!(game.wishlist_briefs.len(), 2);
        assert!(!game.wishlist_ping_seen.contains_key(&first.id));
        game.create_wishlist_brief(WishlistBriefDraft::default())
            .expect("slot is free again");
    }

    #[test]
    fn legacy_save_without_wishlist_fields_loads_with_defaults() {
        let game = game();
        let mut value = serde_json::to_value(&game).expect("serialize game");
        let object = value.as_object_mut().expect("object payload");
        object.remove("wishlist_briefs");
        object.remove("wishlist_ping_seen");
        let restored: Game = serde_json::from_value(value).expect("legacy save loads");
        assert!(restored.wishlist_briefs.is_empty());
        assert_eq!(restored.wishlist_unseen_count(), 0);
    }

    #[test]
    fn matching_respects_triggers_visibility_and_value_cap() {
        let mut game = game();
        let target_id = foreign_player_id(&game);
        let target_club = game.world.player(target_id).unwrap().club_id.unwrap();
        // Put the target outside the user's division so he starts unscouted.
        let target_league = game.world.club(target_club).unwrap().league_id;
        assert_ne!(target_league, game.user_league_id());
        {
            let target = game
                .world
                .players
                .iter_mut()
                .find(|player| player.id == target_id)
                .unwrap();
            target.position = Position::Striker;
            target.age = 20;
            target.attributes.pace = 16;
            target.attributes.finishing = 16;
            target.contract_expires = game.date.add_days(300);
        }
        let brief = game
            .create_wishlist_brief(WishlistBriefDraft {
                position: Some(Position::Striker),
                min_pace: Some(16),
                min_finishing: Some(16),
                max_age: Some(21),
                ..Default::default()
            })
            .expect("brief created");
        // No availability trigger yet, and the unscouted range cannot clear the
        // minimums anyway.
        assert!(game.wishlist_brief_new_matches(&brief).is_empty());

        // Expiring contract starts the trigger, but scouting visibility still
        // forces the lower-bound band to clear the attribute minimums.
        game.world
            .players
            .iter_mut()
            .find(|player| player.id == target_id)
            .unwrap()
            .contract_expires = game.date.add_days(90);
        game.evaluate_wishlist_briefs();
        let visible_brief = game.wishlist_briefs[0].clone();
        assert!(
            !visible_brief.matched_player_ids.contains(&target_id),
            "unscouted lower bound must not satisfy Pace/Finishing 16"
        );

        // Completing a scouting report reveals exact attributes, then the same
        // expiring target matches on the next evaluation.
        game.scouted_players.insert(target_id);
        game.evaluate_wishlist_briefs();
        let visible_brief = game.wishlist_briefs[0].clone();
        assert!(visible_brief.matched_player_ids.contains(&target_id));
        assert!(game
            .wishlist_brief_new_matches(&visible_brief)
            .contains(&target_id));

        // Acknowledging clears the alert; a later new match brings it back.
        game.acknowledge_wishlist_matches();
        assert_eq!(game.wishlist_unseen_count(), 0);
    }

    #[test]
    fn value_drop_and_free_agency_trigger_new_matches() {
        let mut game = game();
        let target_id = foreign_player_id(&game);
        {
            let target = game
                .world
                .players
                .iter_mut()
                .find(|player| player.id == target_id)
                .unwrap();
            target.position = Position::Goalkeeper;
            target.age = 29;
            target.attributes.goalkeeping = 14;
            target.hidden.current_ability = 110;
            target.hidden.potential = 110;
            target.contract_expires = game.date.add_days(500);
        }
        game.scouted_players.insert(target_id);
        // Pick a value cap below the target's current value so the brief starts
        // without matching him.
        let before_value = player_value(game.world.player(target_id).unwrap());
        let cap = (before_value / 2).max(1);
        let brief = game
            .create_wishlist_brief(WishlistBriefDraft {
                position: Some(Position::Goalkeeper),
                min_goalkeeping: Some(14),
                max_value: Some(cap),
                ..Default::default()
            })
            .expect("brief");
        assert!(!brief.matched_player_ids.contains(&target_id));

        // A free agent under the cap now satisfies the brief.
        {
            let target = game
                .world
                .players
                .iter_mut()
                .find(|player| player.id == target_id)
                .unwrap();
            target.club_id = None;
            target.hidden.current_ability = 60;
            target.hidden.potential = 60;
        }
        let added = game.evaluate_wishlist_briefs();
        assert!(added >= 1);
        let brief = game.wishlist_briefs[0].clone();
        assert!(brief.matched_player_ids.contains(&target_id));
        assert!(game.wishlist_brief_new_matches(&brief).contains(&target_id));
    }
}
