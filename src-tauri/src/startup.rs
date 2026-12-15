//! First-day presentation state for a new career.
//!
//! The simulation engine does not create welcome mail. These three stories are
//! seeded at the IPC boundary so a new manager lands in a readable inbox without
//! changing any match or economy rules.

use sim_core::{Game, InboxEntity, InboxItem, InboxKind, MAX_INBOX_ITEMS};

use crate::preview::board_expectation;

fn money(value: i64) -> String {
    let absolute = value.abs();
    let sign = if value < 0 { "-" } else { "" };
    if absolute >= 1_000_000 {
        format!("{sign}£{:.1}M", absolute as f64 / 1_000_000.0)
    } else if absolute >= 1_000 {
        format!("{sign}£{}K", absolute / 1_000)
    } else {
        format!("{sign}£{absolute}")
    }
}

fn league_average_reputation(game: &Game, league_id: u32) -> f32 {
    let mut total = 0u32;
    let mut count = 0u32;
    for club in &game.world.clubs {
        if club.league_id == league_id {
            total += u32::from(club.reputation);
            count += 1;
        }
    }
    if count == 0 {
        10.0
    } else {
        total as f32 / count as f32
    }
}

fn push(
    game: &mut Game,
    kind: InboxKind,
    headline: String,
    body: Vec<String>,
    entities: Vec<InboxEntity>,
) -> u64 {
    let id = game.next_inbox_id;
    game.next_inbox_id = game.next_inbox_id.saturating_add(1);
    let item = InboxItem::new(id, game.date, kind, headline, body, entities);
    game.inbox.push(item);
    if game.inbox.len() > MAX_INBOX_ITEMS {
        let overflow = game.inbox.len() - MAX_INBOX_ITEMS;
        game.inbox.drain(0..overflow);
    }
    id
}

/// Seed the board brief, assistant squad note, and transfer-window status.
pub fn seed_welcome_inbox(game: &mut Game) {
    let club = game.user_club().clone();
    let league = game.user_league().clone();
    let average = league_average_reputation(game, league.id);
    let expectation = board_expectation(club.reputation, average);
    let weekly_wages: u32 = game
        .world
        .senior_players_of_club(club.id)
        .map(|player| player.wage)
        .sum();
    let headroom = club.wage_budget.saturating_sub(weekly_wages);
    let free_agents = game.world.free_agents().count();

    push(
        game,
        InboxKind::BoardUpdate,
        format!("Welcome to {}. Here is the board brief.", club.name),
        vec![
            format!(
                "Target: {expectation}. The board has set a weekly wage budget of {}.",
                money(i64::from(club.wage_budget))
            ),
            format!(
                "The club holds {} in cash. Spend it carefully; the board reviews the balance at month end.",
                money(club.balance)
            ),
        ],
        vec![InboxEntity::club(club.id, club.name.clone())],
    );

    let mut players: Vec<_> = game.world.senior_players_of_club(club.id).collect();
    players.sort_by(|first, second| {
        second
            .hidden
            .current_ability
            .cmp(&first.hidden.current_ability)
            .then_with(|| first.name.cmp(&second.name))
    });
    let total_age: u32 = players.iter().map(|player| u32::from(player.age)).sum();
    let average_age = if players.is_empty() {
        0.0
    } else {
        total_age as f64 / players.len() as f64
    };
    let squad_value: i64 = players
        .iter()
        .map(|player| sim_core::player_value(player))
        .sum();
    let leaders: Vec<String> = players
        .iter()
        .take(3)
        .map(|player| format!("{} ({})", player.name, player.position.code()))
        .collect();
    let leader_entities: Vec<InboxEntity> = players
        .iter()
        .take(3)
        .map(|player| InboxEntity::player(player.id, player.name.clone()))
        .collect();
    let mut body = vec![format!(
        "{} players, average age {average_age:.1}, squad value {}.",
        players.len(),
        money(squad_value)
    )];
    if !leaders.is_empty() {
        body.push(format!("The senior voices are {}.", leaders.join(", ")));
    }
    body.push(format!(
        "Wages use {} of the {} weekly budget.",
        money(i64::from(weekly_wages)),
        money(i64::from(club.wage_budget))
    ));
    push(
        game,
        InboxKind::ScoutingReport,
        "Assistant's report: the squad at a glance".to_string(),
        body,
        leader_entities,
    );

    let window_open = game.transfer_window_open();
    let mut body = vec![if window_open {
        "The window is open. Shortlist a target, send a bid, or scout outside the division."
            .to_string()
    } else {
        "The window is closed. Scout and shortlist now, then move when it reopens.".to_string()
    }];
    body.push(format!(
        "Balance {}. Weekly wage headroom is {}.",
        money(club.balance),
        money(i64::from(headroom))
    ));
    body.push(format!(
        "{free_agents} free agents are available. The Transfer Centre tracks every bid."
    ));
    push(
        game,
        InboxKind::TransferNews,
        if window_open {
            "Transfer window open".to_string()
        } else {
            "Transfer window closed".to_string()
        },
        body,
        Vec::new(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim_core::{Game, NewGameConfig};

    #[test]
    fn a_new_career_starts_with_three_readable_stories() {
        let mut game = Game::new(NewGameConfig::default()).expect("new game");
        assert_eq!(game.inbox.len(), 1);
        assert_eq!(game.inbox[0].kind, InboxKind::SponsorOffer);
        seed_welcome_inbox(&mut game);
        assert_eq!(game.inbox.len(), 4);
        assert_eq!(game.unread_inbox_count(), 4);
        assert!(game.inbox.iter().all(|item| item.validate().is_ok()));
        assert!(game
            .inbox
            .iter()
            .any(|item| item.kind == InboxKind::BoardUpdate));
        assert!(game
            .inbox
            .iter()
            .any(|item| item.kind == InboxKind::TransferNews));
        let assistant = game
            .inbox
            .iter()
            .find(|item| item.kind == InboxKind::ScoutingReport)
            .expect("assistant note");
        assert!(!assistant.entities.is_empty());
        assert_eq!(game.next_inbox_id, 5);
    }
}
