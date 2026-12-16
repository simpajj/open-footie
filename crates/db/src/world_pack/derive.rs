//! Deterministic defaults for values a hand-written pack may omit.
//!
//! Hidden attributes are intentionally not random. Two imports of the same pack
//! must always produce the same world, even when `current_ability`,
//! `potential`, `consistency`, and `injury_proneness` are missing.

use sim_core::{Attributes, HiddenAttributes, PlayerArchetype, Position};

use super::model::{parse_position, PackAttributes, PackPlayer, WorldPackFiles};

/// Derive every hidden attribute from visible attributes, position, and age.
///
/// - `current_ability` is the position-weighted 1–200 attribute score.
/// - `potential` adds an age-based growth allowance, capped at 200.
/// - `consistency` follows decisions and composure.
/// - `injury_proneness` rises with age and falls with stamina.
pub fn default_hidden_attributes(
    attributes: &Attributes,
    position: Position,
    age: u8,
) -> HiddenAttributes {
    let current_ability = attributes.position_ability(position);
    HiddenAttributes {
        current_ability,
        potential: potential_for_age(current_ability, age),
        consistency: consistency_for(attributes),
        injury_proneness: injury_proneness_for(attributes, age),
    }
}

/// Age-based potential allowance. Older players have less room to grow.
pub fn potential_for_age(current_ability: u8, age: u8) -> u8 {
    let growth = match age {
        0..=17 => 60,
        18..=19 => 50,
        20..=21 => 40,
        22..=23 => 30,
        24..=25 => 20,
        26..=27 => 12,
        28..=29 => 6,
        30..=31 => 2,
        _ => 0,
    };
    u16::from(current_ability).saturating_add(growth).min(200) as u8
}

/// Mental steadiness on the 1–20 scale.
pub fn consistency_for(attributes: &Attributes) -> u8 {
    let average = (u16::from(attributes.decisions) + u16::from(attributes.composure)) / 2;
    average.clamp(1, 20) as u8
}

/// Injury risk on the 1–20 scale.
pub fn injury_proneness_for(attributes: &Attributes, age: u8) -> u8 {
    let age_term = (i16::from(age) - 24) / 4;
    let stamina_term = (i16::from(attributes.stamina) - 10) / 3;
    (10 + age_term - stamina_term).clamp(1, 20) as u8
}

/// Default weekly wage when a pack omits one.
pub fn default_wage(current_ability: u8) -> u32 {
    (u32::from(current_ability) * 100).max(500)
}

/// Add deterministic youth players until every club has at least 16 players
/// and at least one goalkeeper.
///
/// Returns the number of players appended. The input is expected to have passed
/// validation except for squad-size rules (`ImportOptions { allow_autofill:
/// true }`).
pub(crate) fn fill_minimum_squads(pack: &mut WorldPackFiles) -> usize {
    let season_start_year = pack
        .manifest
        .season_start_year
        .and_then(|year| u16::try_from(year).ok())
        .or_else(|| {
            sim_core::GameDate::parse_iso(&pack.manifest.start_date)
                .ok()
                .map(sim_core::GameDate::year)
        })
        .unwrap_or(1);

    let mut used_ids: std::collections::HashSet<String> = pack
        .players
        .iter()
        .map(|player| player.id.clone())
        .collect();
    let player_clubs: std::collections::HashMap<String, Option<String>> = pack
        .players
        .iter()
        .map(|player| (player.id.clone(), player.club_id.clone()))
        .collect();
    for club in &mut pack.clubs {
        if club.captain_id.as_deref().is_some_and(|id| {
            player_clubs.get(id).cloned().flatten().as_deref() != Some(club.id.as_str())
        }) {
            club.captain_id = None;
        }
        if club.vice_captain_id.as_deref().is_some_and(|id| {
            player_clubs.get(id).cloned().flatten().as_deref() != Some(club.id.as_str())
        }) {
            club.vice_captain_id = None;
        }
    }
    let mut appended = 0usize;

    for club_index in 0..pack.clubs.len() {
        let club_id = pack.clubs[club_index].id.clone();
        let nation_id = pack.clubs[club_index].nation_id.clone();

        let mut total = 0usize;
        let mut goalkeepers = 0usize;
        let mut used_numbers = std::collections::HashSet::new();
        for player in &pack.players {
            if player.club_id.as_deref() == Some(club_id.as_str()) {
                total += 1;
                if parse_position(&player.position) == Some(Position::Goalkeeper) {
                    goalkeepers += 1;
                }
                if let Some(number) = player.squad_number {
                    used_numbers.insert(number);
                }
            }
        }

        let mut needed = 16usize.saturating_sub(total);
        if goalkeepers == 0 {
            needed = needed.max(1);
        }

        for slot in 0..needed {
            let position = if goalkeepers == 0 && slot == 0 {
                Position::Goalkeeper
            } else {
                FILLER_POSITIONS[(appended + slot) % FILLER_POSITIONS.len()]
            };
            let id = next_filler_id(&club_id, &mut used_ids);
            let hash = stable_hash(&id);
            let age = 16 + (hash % 3) as u8;
            let attributes = filler_attributes(position, hash);
            let squad_number = (1..=99).find(|number| !used_numbers.contains(number));
            if let Some(number) = squad_number {
                used_numbers.insert(number);
            }

            pack.players.push(PackPlayer {
                id,
                club_id: Some(club_id.clone()),
                nation_id: nation_id.clone(),
                name: filler_name(hash),
                age: i64::from(age),
                position: super::model::position_slug(position).to_string(),
                squad_number,
                attributes: PackAttributes::from_attributes(attributes),
                hidden: None,
                morale: Some(12),
                form: Some(10),
                fitness: Some(100),
                wage: None,
                contract_expires: Some(
                    sim_core::GameDate::new(season_start_year.saturating_add(2), 6, 30)
                        .map(|date| date.to_iso())
                        .unwrap_or_else(|_| "2099-06-30".to_string()),
                ),
                archetype: Some(PlayerArchetype::AcademyGraduate.code().to_string()),
                squad_tier: Some(sim_core::SquadTier::Senior.code().to_string()),
                traits: Vec::new(),
            });
            appended += 1;
        }
    }

    appended
}

const FILLER_POSITIONS: [Position; 9] = [
    Position::CentreBack,
    Position::CentreMidfielder,
    Position::Striker,
    Position::LeftBack,
    Position::RightBack,
    Position::AttackingMidfielder,
    Position::DefensiveMidfielder,
    Position::LeftWing,
    Position::RightWing,
];

fn next_filler_id(club_id: &str, used: &mut std::collections::HashSet<String>) -> String {
    let mut index = 1u32;
    loop {
        let candidate = format!("{club_id}-youth-{index}");
        if used.insert(candidate.clone()) {
            return candidate;
        }
        index += 1;
    }
}

fn filler_name(hash: u64) -> String {
    const FIRST: [&str; 16] = [
        "Alex", "Ben", "Callum", "Dylan", "Ethan", "Finn", "George", "Harry", "Isaac", "Jack",
        "Kai", "Liam", "Mason", "Noah", "Oliver", "Ryan",
    ];
    const LAST: [&str; 16] = [
        "Adams", "Baker", "Clark", "Davis", "Evans", "Foster", "Gray", "Hughes", "Irwin", "Jones",
        "King", "Lewis", "Miller", "Nelson", "Owens", "Parker",
    ];
    let first = FIRST[(hash as usize) % FIRST.len()];
    let last = LAST[((hash >> 16) as usize) % LAST.len()];
    format!("{first} {last}")
}

fn filler_attributes(position: Position, hash: u64) -> Attributes {
    let base = 6 + (hash % 3) as i16;
    let mut values = [base; 15];
    let mut bump = |index: usize, amount: i16| {
        values[index] = (values[index] + amount).clamp(1, 20);
    };

    match position {
        Position::Goalkeeper => {
            bump(6, 7); // goalkeeping
            bump(7, 2); // decisions
            bump(9, 2); // composure
            bump(0, -3); // finishing
            bump(2, -4); // dribbling
            bump(3, -4); // tackling
            bump(4, -4); // marking
            bump(5, -3); // crossing
        }
        Position::CentreBack | Position::LeftBack | Position::RightBack => {
            bump(3, 4); // tackling
            bump(4, 4); // marking
            bump(14, 2); // strength
            bump(12, 1); // pace
            bump(0, -3); // finishing
        }
        Position::DefensiveMidfielder
        | Position::CentreMidfielder
        | Position::AttackingMidfielder => {
            bump(1, 4); // passing
            bump(8, 3); // vision
            bump(2, 2); // dribbling
            bump(13, 2); // stamina
            bump(6, -6); // goalkeeping
        }
        Position::LeftWing | Position::RightWing | Position::Striker => {
            bump(0, 4); // finishing
            bump(2, 3); // dribbling
            bump(12, 2); // pace
            bump(9, 2); // composure
            bump(6, -6); // goalkeeping
            bump(3, -2); // tackling
        }
    }

    // Small deterministic variation stops an academy from looking cloned.
    for (index, value) in values.iter_mut().enumerate() {
        *value = (*value + attribute_noise(hash, index as u32)).clamp(1, 20);
    }

    Attributes {
        finishing: values[0] as u8,
        passing: values[1] as u8,
        dribbling: values[2] as u8,
        tackling: values[3] as u8,
        marking: values[4] as u8,
        crossing: values[5] as u8,
        goalkeeping: values[6] as u8,
        decisions: values[7] as u8,
        vision: values[8] as u8,
        composure: values[9] as u8,
        work_rate: values[10] as u8,
        leadership: values[11] as u8,
        pace: values[12] as u8,
        stamina: values[13] as u8,
        strength: values[14] as u8,
    }
}

fn attribute_noise(hash: u64, index: u32) -> i16 {
    let rotated = hash.rotate_left(index.wrapping_mul(7) % 64);
    (rotated & 0x3) as i16 - 1
}

/// FNV-1a, used only for deterministic defaults. It is not a security hash.
pub(crate) fn stable_hash(text: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

#[cfg(test)]
mod tests {
    use super::*;

    fn attributes(value: u8) -> Attributes {
        Attributes {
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
    fn derived_hidden_values_are_stable_and_legal() {
        let attributes = attributes(12);
        let first = default_hidden_attributes(&attributes, Position::Striker, 19);
        let second = default_hidden_attributes(&attributes, Position::Striker, 19);
        assert_eq!(first, second);
        assert!(first.current_ability >= 1 && first.current_ability <= 200);
        assert!(first.potential >= first.current_ability);
        assert!(first.potential <= 200);
        assert!((1..=20).contains(&first.consistency));
        assert!((1..=20).contains(&first.injury_proneness));

        let older = default_hidden_attributes(&attributes, Position::Striker, 33);
        assert!(older.potential <= first.potential);
        assert!(older.injury_proneness >= first.injury_proneness);
    }

    #[test]
    fn filler_attributes_are_position_sensible() {
        let keeper = filler_attributes(Position::Goalkeeper, 7);
        assert!(keeper.goalkeeping > keeper.finishing);
        let striker = filler_attributes(Position::Striker, 7);
        assert!(striker.finishing > striker.goalkeeping);
        assert_eq!(filler_attributes(Position::Striker, 7), striker);
    }
}
