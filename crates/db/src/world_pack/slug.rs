//! Deterministic, human-readable slug ids for pack entities.
//!
//! Exports assign slugs in numeric-id order per file, so the same database
//! always produces the same ids. Duplicate names get a stable `-2`, `-3`, …
//! suffix rather than a random or hash-based id.

use std::collections::HashSet;

/// Longest slug the importer accepts.
pub const MAX_SLUG_LENGTH: usize = 120;

/// Lowercase ASCII slug: letters, digits, and single hyphens.
pub fn slugify(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    let mut pending_dash = false;

    for character in input.chars() {
        let character = transliterate(character);
        if character.is_ascii_alphanumeric() {
            if pending_dash && !output.is_empty() {
                output.push('-');
            }
            pending_dash = false;
            output.push(character.to_ascii_lowercase());
        } else {
            pending_dash = true;
        }
    }

    output
}

/// Map common accented Latin characters to an ASCII equivalent.
///
/// This is intentionally small: it covers the names community packs are likely
/// to use without pulling in a Unicode transliteration dependency.
fn transliterate(character: char) -> char {
    match character {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'č' => 'c',
        'ď' | 'đ' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' => 'e',
        'ğ' => 'g',
        'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' => 'i',
        'ł' => 'l',
        'ñ' | 'ń' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ř' => 'r',
        'ś' | 'š' | 'ß' => 's',
        'ť' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
        'ý' | 'ÿ' => 'y',
        'ž' | 'ź' | 'ż' => 'z',
        'æ' => 'e',
        'œ' => 'o',
        _ => character,
    }
}

/// Whether a string is a valid pack id.
pub fn is_valid_slug(value: &str) -> bool {
    if value.is_empty() || value.len() > MAX_SLUG_LENGTH {
        return false;
    }
    if value.starts_with('-') || value.ends_with('-') || value.contains("--") {
        return false;
    }
    value.chars().all(|character| {
        character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
    })
}

/// Assign unique slugs inside one pack file.
pub(crate) struct SlugFactory {
    used: HashSet<String>,
}

impl SlugFactory {
    pub(crate) fn new() -> Self {
        Self {
            used: HashSet::new(),
        }
    }

    /// Reserve a slug derived from `base`, falling back to `fallback` when the
    /// base contains no usable ASCII characters.
    pub(crate) fn make(&mut self, base: &str, fallback: &str) -> String {
        let mut candidate = slugify(base);
        if candidate.is_empty() {
            candidate = slugify(fallback);
        }
        if candidate.is_empty() {
            candidate = "entity".to_string();
        }
        candidate.truncate(MAX_SLUG_LENGTH);
        while candidate.ends_with('-') {
            candidate.pop();
        }
        if candidate.is_empty() {
            candidate = "entity".to_string();
        }

        if self.used.insert(candidate.clone()) {
            return candidate;
        }

        // Leave room for a numeric suffix without exceeding the slug limit.
        let mut stem = candidate;
        let max_stem = MAX_SLUG_LENGTH.saturating_sub(6).max(1);
        if stem.len() > max_stem {
            stem.truncate(max_stem);
            while stem.ends_with('-') {
                stem.pop();
            }
        }
        if stem.is_empty() {
            stem = "entity".to_string();
        }

        let mut suffix = 2u32;
        loop {
            let candidate = format!("{stem}-{suffix}");
            if self.used.insert(candidate.clone()) {
                return candidate;
            }
            suffix += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs_are_readable_lowercase_and_stable() {
        assert_eq!(
            slugify("Albion Premier Division"),
            "albion-premier-division"
        );
        assert_eq!(slugify("  José  O'Neill  "), "jose-o-neill");
        assert_eq!(slugify("AFC"), "afc");
        assert_eq!(slugify("!!!"), "");
        assert!(is_valid_slug("albion-premier-division"));
        assert!(!is_valid_slug("Albion"));
        assert!(!is_valid_slug("-albion"));
        assert!(!is_valid_slug("albion--premier"));
        assert!(!is_valid_slug(""));
    }

    #[test]
    fn duplicate_names_get_deterministic_suffixes() {
        let mut factory = SlugFactory::new();
        assert_eq!(factory.make("Joe Bloggs", "player"), "joe-bloggs");
        assert_eq!(factory.make("Joe Bloggs", "player"), "joe-bloggs-2");
        assert_eq!(factory.make("Joe Bloggs", "player"), "joe-bloggs-3");
        assert_eq!(factory.make("###", "player 7"), "player-7");
    }

    #[test]
    fn long_names_are_truncated_to_valid_slugs() {
        let long_name = "very-long-football-club-name ".repeat(20);
        let mut factory = SlugFactory::new();
        let first = factory.make(&long_name, "club");
        let second = factory.make(&long_name, "club");
        assert!(is_valid_slug(&first), "{first}");
        assert!(is_valid_slug(&second), "{second}");
        assert!(first.len() <= MAX_SLUG_LENGTH);
        assert!(second.len() <= MAX_SLUG_LENGTH);
        assert_ne!(first, second);
    }
}
